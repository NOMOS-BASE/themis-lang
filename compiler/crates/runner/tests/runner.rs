// SPDX-License-Identifier: Apache-2.0

//! Black-box tests of the `themis-run` wrapper against the `themis-run-probe`
//! fixture binary. These tests do not need the native host runtime: they
//! exercise policy, flag/environment/config precedence, environment
//! translation, pass-through arguments, exit-status mapping, signal forwarding
//! and the best-effort watchdog.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use themis_runner::detect::detect;
use themis_runner::env::{
    ENV_CPU_BUDGET_US, ENV_CPU_RATE_PERCENT, ENV_JOBS, ENV_MAX_TASKS, ENV_MAX_THREADS,
    ENV_MEMORY_LIMIT_BYTES, ENV_MEMORY_METRIC, ENV_POLICY,
};

fn runner() -> &'static str {
    env!("CARGO_BIN_EXE_themis-run")
}

fn probe() -> &'static str {
    env!("CARGO_BIN_EXE_themis-run-probe")
}

fn clean(command: &mut Command) {
    for name in [
        ENV_CPU_BUDGET_US,
        ENV_CPU_RATE_PERCENT,
        ENV_JOBS,
        ENV_MAX_TASKS,
        ENV_MAX_THREADS,
        ENV_MEMORY_LIMIT_BYTES,
        ENV_MEMORY_METRIC,
        ENV_POLICY,
        "THEMIS_RESOURCE_TOTAL_CORES",
        "THEMIS_RESOURCE_USABLE_CORES",
    ] {
        command.env_remove(name);
    }
}

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(runner());
    clean(&mut command);
    command.args(args);
    command.output().expect("spawn themis-run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn env_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(&format!("{}=", key)))
}

fn temp_path(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let unique = COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "themis-run-test-{}-{}-{}.json",
        std::process::id(),
        unique,
        label
    ))
}

fn report_block<'a>(record: &'a str, start: &str, next: &str) -> &'a str {
    let begin = record
        .find(start)
        .unwrap_or_else(|| panic!("missing block {} in {}", start, record));
    let end = record[begin..]
        .find(next)
        .map(|offset| begin + offset)
        .unwrap_or(record.len());
    &record[begin..end]
}

fn report_number(block: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{}\": ", key);
    let start = block.find(&needle)? + needle.len();
    let value = block[start..]
        .split(|ch: char| ch == ',' || ch == '\n' || ch == '}')
        .next()?
        .trim();
    if value == "null" {
        None
    } else {
        Some(value.parse::<u64>().expect("numeric report field"))
    }
}

#[test]
fn explicit_flags_reach_the_child_and_program_args_pass_through() {
    let output = run(&[
        "--jobs",
        "2",
        "--tasks",
        "8",
        "--threads",
        "4",
        "--memory-limit",
        "64MiB",
        "--cpu-budget",
        "5s",
        "--cpu-rate",
        "50",
        probe(),
        "env",
        "--jobs",
        "9",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_JOBS"), Some("2"));
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_MAX_TASKS"), Some("8"));
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_MAX_THREADS"), Some("4"));
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES"),
        Some("67108864")
    );
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_CPU_BUDGET_US"),
        Some("5000000")
    );
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_CPU_RATE_PERCENT"),
        Some("50")
    );
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_POLICY"), Some("explicit"));
    // Arguments after the program are never parsed by the wrapper.
    assert!(text.contains("ARG=--jobs"));
    assert!(text.contains("ARG=9"));
    for key in [
        "THEMIS_RESOURCE_TOTAL_CORES",
        "THEMIS_RESOURCE_USABLE_CORES",
    ] {
        let value: u32 = env_value(&text, key)
            .unwrap_or_else(|| panic!("missing {} in {}", key, text))
            .parse()
            .expect("numeric core count");
        assert!(value >= 1);
    }
}

#[test]
fn default_policy_is_auto_and_bounded() {
    let output = run(&[probe(), "env"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_POLICY"), Some("auto"));
    let jobs: u32 = env_value(&text, "THEMIS_RESOURCE_JOBS")
        .unwrap()
        .parse()
        .unwrap();
    let tasks: u32 = env_value(&text, "THEMIS_RESOURCE_MAX_TASKS")
        .unwrap()
        .parse()
        .unwrap();
    let threads: u32 = env_value(&text, "THEMIS_RESOURCE_MAX_THREADS")
        .unwrap()
        .parse()
        .unwrap();
    let memory: u64 = env_value(&text, "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES")
        .unwrap()
        .parse()
        .unwrap();
    let rate: u32 = env_value(&text, "THEMIS_RESOURCE_CPU_RATE_PERCENT")
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=256).contains(&jobs));
    assert_eq!(threads, jobs + 2);
    assert_eq!(
        tasks,
        jobs.saturating_add(jobs.saturating_mul(4).max(64))
            .min(4096)
    );
    assert_eq!(rate, 85);
    // No absolute CPU budget is rendered as `auto`; the runtime rejects an
    // explicit 0 (task-30 contract).
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_CPU_BUDGET_US"),
        Some("auto")
    );
    assert!(memory >= 16 * 1024 * 1024);
    let detected = detect();
    if detected.detection == "os" {
        // On the same machine the default worker count is deterministic.
        let expected = detected
            .cores_usable
            .min((85u64 * detected.cores_total as u64 / 100) as u32)
            .clamp(1, 256);
        assert_eq!(jobs, expected);
        assert!(memory <= detected.total_ram_bytes);
    }
}

#[test]
fn pass_through_arguments_and_normal_exit_codes() {
    let output = run(&[probe(), "args", "--jobs", "9", "-x"]);
    assert_eq!(stdout(&output), "--jobs\n9\n-x\n");
    assert_eq!(output.status.code(), Some(0));

    let output = run(&[probe(), "exit", "42"]);
    assert_eq!(output.status.code(), Some(42));

    let output = run(&["--", probe(), "args", "--memory-limit", "1GiB"]);
    assert_eq!(stdout(&output), "--memory-limit\n1GiB\n");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn child_stdin_stdout_and_stderr_are_inherited() {
    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .args([probe(), "stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("spawn runner");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"themis stdin\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "themis stdin\n");
}

#[test]
fn runtime_fail_fast_statuses_pass_through() {
    let output = run(&[probe(), "oom-fail-fast"]);
    assert_eq!(output.status.code(), Some(70));
    assert!(stderr(&output).contains("RES-E-MEMORY-QUOTA"));

    let output = run(&[probe(), "cpu-fail-fast"]);
    assert_eq!(output.status.code(), Some(71));
    assert!(stderr(&output).contains("RES-E-CPU-BUDGET"));

    let output = run(&[probe(), "task-fail-fast"]);
    assert_eq!(output.status.code(), Some(72));
}

#[cfg(unix)]
#[test]
fn child_killed_by_signal_is_reported() {
    let output = run(&[probe(), "abort"]);
    assert_eq!(output.status.code(), Some(134));
    let text = stderr(&output);
    assert!(text.contains("RES-E-APP-SIGNAL"), "stderr: {}", text);
    assert!(text.contains("SIGABRT"), "stderr: {}", text);
}

#[test]
fn flag_validation_is_usage_status_two() {
    for (args, code) in [
        (vec!["--jobs", "0", probe()], "RES-E-JOBS-RANGE"),
        (vec!["--jobs", "abc", probe()], "RES-E-JOBS-RANGE"),
        (vec!["--tasks", "0", probe()], "RES-E-TASKS-RANGE"),
        (vec!["--threads", "2", probe()], "RES-E-THREADS-RANGE"),
        (
            vec!["--memory-limit", "12XB", probe()],
            "RES-E-MEMORY-FORMAT",
        ),
        (
            vec!["--memory-limit", "8MiB", probe()],
            "RES-E-MEMORY-RANGE",
        ),
        (
            vec!["--cpu-budget", "nope", probe()],
            "RES-E-CPU-BUDGET-FORMAT",
        ),
        (vec!["--cpu-rate", "101", probe()], "RES-E-CPU-RATE-RANGE"),
        (vec!["--bogus", probe()], "RES-E-USAGE"),
        (
            vec!["--jobs", "2", "--jobs", "3", probe()],
            "RES-E-USAGE-DUPLICATE",
        ),
        (vec!["--jobs"], "RES-E-USAGE"),
        (vec![], "RES-E-USAGE"),
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "argv {:?}", args);
        let text = stderr(&output);
        assert!(text.contains(code), "argv {:?}: {}", args, text);
    }
}

#[test]
fn ambient_environment_is_read_and_cli_overrides_it() {
    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .env(ENV_JOBS, "3")
        .env(ENV_MAX_TASKS, "7")
        .args([probe(), "env"]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_JOBS"), Some("3"));
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_MAX_TASKS"), Some("7"));
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_POLICY"), Some("explicit"));

    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .env(ENV_JOBS, "3")
        .env(ENV_MAX_TASKS, "7")
        .args(["--jobs", "5", probe(), "env"]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_JOBS"), Some("5"));
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_MAX_TASKS"), Some("7"));

    // An explicit `auto` on the command line suppresses the ambient value.
    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .env(ENV_JOBS, "3")
        .args(["--jobs=auto", probe(), "env"]);
    let output = command.output().expect("run");
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_POLICY"), Some("auto"));
    assert_ne!(env_value(&text, "THEMIS_RESOURCE_JOBS"), Some("3"));

    // Invalid ambient values are configuration errors before the child runs.
    let mut command = Command::new(runner());
    clean(&mut command);
    command.env(ENV_JOBS, "abc").args([probe(), "env"]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("RES-E-JOBS-RANGE"));
}

#[test]
fn config_file_is_lowest_precedence_and_cli_overrides_it() {
    let path = temp_path("config");
    std::fs::write(
        &path,
        r#"{"jobs": 2, "memory_limit": "64MiB", "cpu_budget": "2s"}"#,
    )
    .expect("write config");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&["--resource-config", &path_text, probe(), "env"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_JOBS"), Some("2"));
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES"),
        Some("67108864")
    );
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_CPU_BUDGET_US"),
        Some("2000000")
    );
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_MAX_THREADS"), Some("4"));

    let output = run(&[
        "--resource-config",
        &path_text,
        "--jobs",
        "3",
        probe(),
        "env",
    ]);
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_JOBS"), Some("3"));

    let bad = temp_path("bad-config");
    std::fs::write(&bad, r#"{"bogus": 1}"#).expect("write bad config");
    let output = run(&["--resource-config", bad.to_str().unwrap(), probe(), "env"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("RES-E-CONFIG"));
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(bad);
}

#[test]
fn resource_report_records_effective_limits_and_outcome() {
    let path = temp_path("report");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&[
        "--jobs",
        "2",
        "--threads",
        "4",
        "--memory-limit",
        "64MiB",
        "--resource-report",
        &path_text,
        probe(),
        "hello",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(
        record.contains("\"record_kind\": \"runtime_resources\""),
        "{}",
        record
    );
    assert!(record.contains("\"schema_version\": \"1.0\""), "{}", record);
    assert!(record.contains("\"jobs\": 2"), "{}", record);
    assert!(
        record.contains("\"memory_limit_bytes\": 67108864"),
        "{}",
        record
    );
    assert!(record.contains("\"exit_status\": 0"), "{}", record);
    assert!(record.contains("\"argc\": 1"), "{}", record);
    assert!(record.contains("\"triggered\": false"), "{}", record);
    assert!(record.contains("\"memory_metric\": \"auto\""), "{}", record);
    assert!(
        record.contains("\"memory_metric\": \"footprint\""),
        "{}",
        record
    );
    assert!(
        record.contains("hello") || record.contains("themis-run-probe"),
        "{}",
        record
    );
    let _ = std::fs::remove_file(&path);

    // A nonzero application status is recorded too.
    let path = temp_path("report-fail");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&["--resource-report", &path_text, probe(), "exit", "9"]);
    assert_eq!(output.status.code(), Some(9));
    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(record.contains("\"exit_status\": 9"), "{}", record);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn report_records_both_memory_metrics_and_selected_metric() {
    let path = temp_path("report-metrics-rss");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&[
        "--memory-metric",
        "rss",
        "--memory-limit",
        "64MiB",
        "--resource-report",
        &path_text,
        probe(),
        "alloc-mb",
        "8",
        "120",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(
        record.matches("\"memory_metric\": \"rss\"").count() >= 3,
        "requested/effective/watchdog must record rss: {}",
        record
    );
    let child = report_block(&record, "\"child\": {", "\"watchdog\": {");
    let resident = report_number(child, "resident_bytes").expect("child resident sample");
    let footprint = report_number(child, "footprint_bytes").expect("child footprint sample");
    assert!(resident > 0, "resident sample: {}", resident);
    assert!(footprint > 0, "footprint sample: {}", footprint);
    assert_eq!(
        report_number(child, "peak_rss_bytes"),
        Some(resident),
        "rss selection makes legacy peak_rss_bytes the resident peak: {}",
        child
    );
    assert!(
        report_number(child, "footprint_bytes").is_some(),
        "footprint still reported"
    );

    let path_default = temp_path("report-metrics-footprint");
    let path_default_text = path_default.to_str().expect("path").to_string();
    let output = run(&[
        "--memory-limit",
        "64MiB",
        "--resource-report",
        &path_default_text,
        probe(),
        "alloc-mb",
        "8",
        "120",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let record = std::fs::read_to_string(&path_default).expect("report written");
    assert!(
        record.contains("\"memory_metric\": \"auto\""),
        "requested metric stays auto: {}",
        record
    );
    assert!(
        record.matches("\"memory_metric\": \"footprint\"").count() >= 2,
        "effective/watchdog default to footprint: {}",
        record
    );
    let child = report_block(&record, "\"child\": {", "\"watchdog\": {");
    let resident = report_number(child, "resident_bytes").expect("child resident sample");
    let footprint = report_number(child, "footprint_bytes").expect("child footprint sample");
    assert!(resident > 0 && footprint > 0);
    assert_eq!(
        report_number(child, "peak_rss_bytes"),
        Some(footprint),
        "default selection makes legacy peak_rss_bytes the footprint peak: {}",
        child
    );
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&path_default);
}

#[test]
fn memory_metric_env_and_cli_precedence_reaches_the_report() {
    let path = temp_path("report-metrics-env");
    let path_text = path.to_str().expect("path").to_string();
    let mut command = Command::new(runner());
    clean(&mut command);
    command.env(ENV_MEMORY_METRIC, "rss").args([
        "--memory-limit",
        "64MiB",
        "--resource-report",
        &path_text,
        probe(),
        "alloc-mb",
        "8",
        "120",
    ]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(
        record.matches("\"memory_metric\": \"rss\"").count() >= 3,
        "env rss recorded: {}",
        record
    );

    let path_cli = temp_path("report-metrics-env-cli");
    let path_cli_text = path_cli.to_str().expect("path").to_string();
    let mut command = Command::new(runner());
    clean(&mut command);
    command.env(ENV_MEMORY_METRIC, "rss").args([
        "--memory-metric",
        "footprint",
        "--memory-limit",
        "64MiB",
        "--resource-report",
        &path_cli_text,
        probe(),
        "alloc-mb",
        "8",
        "120",
    ]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let record = std::fs::read_to_string(&path_cli).expect("report written");
    assert!(
        record.matches("\"memory_metric\": \"footprint\"").count() >= 3,
        "cli footprint overrides env rss: {}",
        record
    );
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&path_cli);
}

#[test]
fn rss_watchdog_terminates_a_memory_hog_and_records_both_samples() {
    let path = temp_path("report-watchdog-rss");
    let path_text = path.to_str().expect("path").to_string();
    let started = Instant::now();
    let output = run(&[
        "--memory-metric",
        "rss",
        "--memory-limit",
        "32MiB",
        "--resource-report",
        &path_text,
        probe(),
        "alloc-mb",
        "96",
        "5000",
    ]);
    let elapsed = started.elapsed();
    assert_eq!(
        output.status.code(),
        Some(70),
        "stderr: {}",
        stderr(&output)
    );
    let text = stderr(&output);
    assert!(text.contains("RES-E-MEMORY-QUOTA"), "stderr: {}", text);
    assert!(text.contains("metric=rss"), "stderr: {}", text);
    assert!(
        elapsed < Duration::from_secs(4),
        "rss watchdog did not stop the allocation in time: {:?}",
        elapsed
    );
    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(
        record.matches("\"memory_metric\": \"rss\"").count() >= 3,
        "report metric rss: {}",
        record
    );
    let watchdog = report_block(&record, "\"watchdog\": {", "\"result\": {");
    assert!(watchdog.contains("\"triggered\": true"), "{}", watchdog);
    assert!(watchdog.contains("\"kind\": \"memory\""), "{}", watchdog);
    let observed = report_number(watchdog, "observed_bytes").expect("observed bytes");
    let resident = report_number(watchdog, "resident_bytes").expect("trigger resident");
    let footprint = report_number(watchdog, "footprint_bytes").expect("trigger footprint");
    assert!(observed > 32 * 1024 * 1024, "observed {}", observed);
    assert_eq!(
        observed, resident,
        "rss selection observes the resident sample: {}",
        watchdog
    );
    assert!(footprint > 0, "footprint sample at trigger: {}", footprint);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn memory_metric_invalid_values_are_usage_errors() {
    for args in [
        vec!["--memory-metric", "bogus", probe()],
        vec!["--memory-metric", probe()],
        vec![
            "--memory-metric",
            "rss",
            "--memory-metric",
            "footprint",
            probe(),
        ],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "argv {:?}", args);
        assert!(
            stderr(&output).contains("RES-E-USAGE"),
            "argv {:?}: {}",
            args,
            stderr(&output)
        );
    }
    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .env(ENV_MEMORY_METRIC, "resident")
        .args([probe(), "hello"]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("RES-E-USAGE")
            && stderr(&output).contains("THEMIS_RESOURCE_MEMORY_METRIC"),
        "stderr: {}",
        stderr(&output)
    );
}

#[test]
fn report_write_failure_is_a_runner_io_error() {
    let path = temp_path("missing-dir").join("nested").join("report.json");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&["--resource-report", &path_text, probe(), "hello"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("RES-E-IO"));
}

#[test]
fn missing_program_is_a_spawn_error() {
    let output = run(&["/definitely/not/a/themis/program"]);
    assert_eq!(output.status.code(), Some(127));
    assert!(stderr(&output).contains("RES-E-SPAWN"));
}

#[test]
fn watchdog_terminates_a_memory_hog_with_clean_status() {
    let started = Instant::now();
    let output = run(&["--memory-limit", "32MiB", probe(), "alloc-mb", "96", "5000"]);
    let elapsed = started.elapsed();
    assert_eq!(
        output.status.code(),
        Some(70),
        "stderr: {}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("RES-E-MEMORY-QUOTA"),
        "stderr: {}",
        stderr(&output)
    );
    assert!(
        elapsed < Duration::from_secs(4),
        "watchdog did not stop the allocation in time: {:?}",
        elapsed
    );
}

#[test]
fn watchdog_terminates_a_cpu_hog_with_clean_status() {
    let started = Instant::now();
    let output = run(&["--cpu-budget", "100ms", probe(), "busy-ms", "4000"]);
    let elapsed = started.elapsed();
    assert_eq!(
        output.status.code(),
        Some(71),
        "stderr: {}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("RES-E-CPU-BUDGET"),
        "stderr: {}",
        stderr(&output)
    );
    assert!(
        elapsed < Duration::from_secs(3),
        "watchdog did not stop the CPU hog in time: {:?}",
        elapsed
    );
}

#[cfg(unix)]
fn kill_signal(pid: u32, signal: i32) {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    unsafe {
        kill(pid as i32, signal);
    }
}

#[cfg(unix)]
#[test]
fn sigint_is_forwarded_to_the_application_process_group() {
    let mut command = Command::new(runner());
    clean(&mut command);
    command.args([probe(), "sleep", "5000"]);
    let mut child = command.spawn().expect("spawn runner");
    // Let the child start and install handlers before interrupting.
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => panic!("runner exited before the signal: {:?}", status),
            Ok(None) => {}
            Err(error) => panic!("wait failed: {}", error),
        }
        std::thread::sleep(Duration::from_millis(20));
        if Instant::now() > deadline - Duration::from_millis(1600) {
            break;
        }
    }
    kill_signal(child.id(), 2);
    let deadline = Instant::now() + Duration::from_secs(3);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() > deadline {
                    let _ = child.kill();
                    panic!("runner did not exit after SIGINT");
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => panic!("wait failed: {}", error),
        }
    };
    assert_eq!(status.code(), Some(130));
}

#[test]
fn env_values_are_the_only_resource_variables_the_child_sees() {
    // An inherited variable outside the contract prefix is preserved; every
    // THEMIS_RESOURCE_* value is replaced by the effective contract.
    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .env("THEMIS_RESOURCE_STALE", "1")
        .env("THEMIS_KEEP_ME", "kept")
        .args(["--jobs", "2", probe(), "env-value", "THEMIS_RESOURCE_STALE"]);
    let output = command.output().expect("run");
    assert_eq!(stdout(&output).trim(), "THEMIS_RESOURCE_STALE=<unset>");

    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .env("THEMIS_KEEP_ME", "kept")
        .args([probe(), "env-value", "THEMIS_KEEP_ME"]);
    let output = command.output().expect("run");
    assert_eq!(stdout(&output).trim(), "THEMIS_KEEP_ME=kept");
}

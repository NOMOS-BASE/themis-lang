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
    ENV_CPU_BUDGET_US, ENV_CPU_RATE_PERCENT, ENV_HOST_PREFLIGHT, ENV_JOBS, ENV_MAX_TASKS,
    ENV_MAX_THREADS, ENV_MEMORY_LIMIT_BYTES, ENV_MEMORY_METRIC, ENV_POLICY,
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
        ENV_HOST_PREFLIGHT,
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

fn preflight_block<'a>(record: &'a str) -> &'a str {
    let start = record
        .find("\"preflight\": {")
        .unwrap_or_else(|| panic!("missing preflight block in {}", record));
    &record[start..]
}

#[test]
fn memory_preflight_refuse_passes_a_small_limit_and_records_the_sample() {
    let path = temp_path("preflight-pass");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&[
        "--memory-preflight",
        "refuse",
        "--memory-limit",
        "64MiB",
        "--resource-report",
        &path_text,
        "--verbose",
        probe(),
        "env",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(env_value(&text, "THEMIS_RESOURCE_POLICY"), Some("explicit"));
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES"),
        Some("67108864")
    );
    // The preflight mode is wrapper-only and never reaches the child.
    assert!(
        env_value(&text, ENV_HOST_PREFLIGHT).is_none(),
        "child saw {}: {}",
        ENV_HOST_PREFLIGHT,
        text
    );
    let diagnostics = stderr(&output);
    assert!(
        diagnostics.contains("host_preflight mode=refuse decision=pass"),
        "verbose preflight line missing: {}",
        diagnostics
    );
    assert!(
        diagnostics.contains("available_bytes=")
            && diagnostics.contains("free_bytes=")
            && diagnostics.contains("total_bytes=")
            && diagnostics.contains("swap_used_bytes="),
        "verbose preflight sample missing: {}",
        diagnostics
    );
    assert!(
        !diagnostics.contains("RES-W-HOST-MEMORY"),
        "{}",
        diagnostics
    );
    assert!(
        !diagnostics.contains("RES-E-HOST-MEMORY"),
        "{}",
        diagnostics
    );

    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(
        record.contains("\"host_memory_preflight\": \"refuse\""),
        "{}",
        record
    );
    assert!(record.contains("\"schema_version\": \"1.0\""), "{}", record);
    let preflight = preflight_block(&record);
    assert!(preflight.contains("\"mode\": \"refuse\""), "{}", preflight);
    assert!(
        preflight.contains("\"decision\": \"pass\""),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"explicit_limit\": true"),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"reserve_bytes\": 536870912"),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"required_bytes\": 603979776"),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"min_free_percent\": 15"),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"min_swap_free_mb\": 256"),
        "{}",
        preflight
    );
    assert!(preflight.contains("\"reasons\": []"), "{}", preflight);
    let total = report_number(preflight, "total_bytes").expect("total sample");
    let available = report_number(preflight, "available_bytes").expect("available sample");
    let free = report_number(preflight, "free_bytes").expect("free sample");
    let percent = report_number(preflight, "free_percent").expect("free percent");
    assert!(total > 0, "total sample: {}", total);
    assert!(
        available > 0 && available <= total,
        "available: {}",
        available
    );
    assert!(free > 0 && free <= total, "free: {}", free);
    assert!(percent <= 100, "percent: {}", percent);
    // The report still records the normal child outcome.
    let result = report_block(&record, "\"result\": {", "\"preflight\": {");
    assert!(
        report_number(result, "exit_status") == Some(0),
        "{}",
        result
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn memory_preflight_refuse_blocks_launch_and_has_no_child_side_effect() {
    // A request far above available memory clamps to the hard ceiling H; the
    // preflight then refuses because H + reserve cannot fit in available host
    // memory. `--host-min-free-percent 0` isolates the headroom condition.
    let path = temp_path("preflight-refuse");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&[
        "--memory-preflight",
        "refuse",
        "--memory-limit",
        "1024GiB",
        "--host-min-free-percent",
        "0",
        "--resource-report",
        &path_text,
        probe(),
        "hello",
    ]);
    assert_eq!(
        output.status.code(),
        Some(73),
        "stderr: {}",
        stderr(&output)
    );
    assert!(
        stdout(&output).is_empty(),
        "child ran despite the refusal: {}",
        stdout(&output)
    );
    let diagnostics = stderr(&output);
    assert!(diagnostics.contains("RES-E-HOST-MEMORY"), "{}", diagnostics);
    assert!(
        diagnostics.contains("host memory preflight refused"),
        "{}",
        diagnostics
    );
    assert!(
        diagnostics.contains("RES-W-MEMORY-CLAMPED"),
        "the clamp warning still precedes the refusal: {}",
        diagnostics
    );
    assert!(
        !diagnostics.contains("RES-E-SPAWN"),
        "refusal must not attempt a spawn: {}",
        diagnostics
    );

    let record = std::fs::read_to_string(&path).expect("refusal report written");
    assert!(record.contains("\"exit_status\": 73"), "{}", record);
    assert!(
        record.contains("\"code\": \"RES-E-HOST-MEMORY\""),
        "{}",
        record
    );
    let preflight = preflight_block(&record);
    assert!(preflight.contains("\"mode\": \"refuse\""), "{}", preflight);
    assert!(
        preflight.contains("\"decision\": \"refuse\""),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"explicit_limit\": true"),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("below the requested limit"),
        "reasons must explain the headroom refusal: {}",
        preflight
    );
    let result = report_block(&record, "\"result\": {", "\"preflight\": {");
    assert_eq!(report_number(result, "exit_status"), Some(73), "{}", result);
    assert!(
        result.contains("\"code\": \"RES-E-HOST-MEMORY\""),
        "{}",
        result
    );
    // No child was launched: the child block is all null/zero.
    let child = report_block(&record, "\"child\": {", "\"watchdog\": {");
    assert_eq!(report_number(child, "exit_code"), None, "{}", child);
    assert_eq!(report_number(child, "signal"), None, "{}", child);
    assert_eq!(report_number(child, "resident_bytes"), None, "{}", child);
    assert_eq!(report_number(child, "wall_us"), Some(0), "{}", child);
    let _ = std::fs::remove_file(&path);

    // A nonexistent program is still refused with 73, not spawn-failed with
    // 127: the refusal precedes any spawn attempt.
    let missing = temp_path("preflight-missing-program");
    let missing_text = missing.to_str().expect("path").to_string();
    let output = run(&[
        "--memory-preflight",
        "refuse",
        "--memory-limit",
        "1024GiB",
        "--host-min-free-percent",
        "0",
        &missing_text,
    ]);
    assert_eq!(
        output.status.code(),
        Some(73),
        "stderr: {}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("RES-E-HOST-MEMORY"));
}

#[test]
fn memory_preflight_forced_refuse_via_free_percent_floor() {
    // 100% is a deterministic forced-refusal floor: available memory never
    // equals total while the OS runs, independent of current host load.
    let output = run(&[
        "--memory-preflight=refuse",
        "--host-min-free-percent=100",
        "--memory-limit=64MiB",
        probe(),
        "hello",
    ]);
    assert_eq!(
        output.status.code(),
        Some(73),
        "stderr: {}",
        stderr(&output)
    );
    assert!(stdout(&output).is_empty(), "{}", stdout(&output));
    let diagnostics = stderr(&output);
    assert!(diagnostics.contains("RES-E-HOST-MEMORY"), "{}", diagnostics);
    assert!(
        diagnostics.contains("minimum free percentage 100%"),
        "{}",
        diagnostics
    );
    // The floor applies to an explicit small limit too (not only to clamped
    // requests) and to an auto budget.
    let output = run(&[
        "--memory-preflight",
        "refuse",
        "--host-min-free-percent",
        "100",
        probe(),
        "hello",
    ]);
    assert_eq!(
        output.status.code(),
        Some(73),
        "stderr: {}",
        stderr(&output)
    );
    assert!(stdout(&output).is_empty(), "{}", stdout(&output));
}

#[test]
fn memory_preflight_warn_mode_prints_warning_and_runs() {
    let path = temp_path("preflight-warn");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&[
        "--memory-preflight",
        "warn",
        "--host-min-free-percent",
        "100",
        "--memory-limit",
        "64MiB",
        "--resource-report",
        &path_text,
        probe(),
        "hello",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "hello\n");
    let diagnostics = stderr(&output);
    assert!(diagnostics.contains("RES-W-HOST-MEMORY"), "{}", diagnostics);
    assert!(
        diagnostics.contains("host memory preflight warning"),
        "{}",
        diagnostics
    );
    assert!(
        diagnostics.contains("minimum free percentage 100%"),
        "{}",
        diagnostics
    );
    assert!(
        !diagnostics.contains("RES-E-HOST-MEMORY"),
        "{}",
        diagnostics
    );

    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(
        record.contains("\"host_memory_preflight\": \"warn\""),
        "{}",
        record
    );
    let preflight = preflight_block(&record);
    assert!(preflight.contains("\"mode\": \"warn\""), "{}", preflight);
    assert!(
        preflight.contains("\"decision\": \"warn\""),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("below the configured minimum free percentage 100%"),
        "{}",
        preflight
    );
    // The warning is also a record event, before the result block.
    let events = report_block(&record, "\"events\": [", "\"child\": {");
    assert!(events.contains("RES-W-HOST-MEMORY"), "{}", events);
    let result = report_block(&record, "\"result\": {", "\"preflight\": {");
    assert_eq!(report_number(result, "exit_status"), Some(0), "{}", result);
    let child = report_block(&record, "\"child\": {", "\"watchdog\": {");
    assert_eq!(report_number(child, "exit_code"), Some(0), "{}", child);
    let _ = std::fs::remove_file(&path);

    // A warned run still passes the application's own exit status through.
    let output = run(&[
        "--memory-preflight",
        "warn",
        "--host-min-free-percent",
        "100",
        probe(),
        "exit",
        "7",
    ]);
    assert_eq!(output.status.code(), Some(7), "stderr: {}", stderr(&output));
    assert!(stderr(&output).contains("RES-W-HOST-MEMORY"));
}

#[test]
fn memory_preflight_env_and_config_precedence_and_wrapper_only_env() {
    let config = temp_path("preflight-config");
    std::fs::write(
        &config,
        r#"{"memory_limit": "64MiB", "host_memory_preflight": "refuse"}"#,
    )
    .expect("write config");
    let config_text = config.to_str().expect("path").to_string();

    // Config alone (with a forced floor): refuse with 73.
    let output = run(&[
        "--resource-config",
        &config_text,
        "--host-min-free-percent",
        "100",
        probe(),
        "hello",
    ]);
    assert_eq!(
        output.status.code(),
        Some(73),
        "stderr: {}",
        stderr(&output)
    );
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).contains("RES-E-HOST-MEMORY"));

    // Ambient env `warn` overrides the config's `refuse`: the child runs and
    // the wrapper-only variable is not exported to it.
    let mut command = Command::new(runner());
    clean(&mut command);
    command.env(ENV_HOST_PREFLIGHT, "warn").args([
        "--resource-config",
        &config_text,
        "--host-min-free-percent",
        "100",
        probe(),
        "env",
    ]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(
        env_value(&text, "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES"),
        Some("67108864")
    );
    assert!(
        env_value(&text, ENV_HOST_PREFLIGHT).is_none(),
        "wrapper-only preflight env leaked to the child: {}",
        text
    );
    assert!(
        stderr(&output).contains("RES-W-HOST-MEMORY"),
        "stderr: {}",
        stderr(&output)
    );

    // Explicit `--memory-preflight off` overrides env `warn` and the config:
    // no sample, no warning, child runs.
    let mut command = Command::new(runner());
    clean(&mut command);
    command.env(ENV_HOST_PREFLIGHT, "warn").args([
        "--memory-preflight",
        "off",
        "--resource-config",
        &config_text,
        "--host-min-free-percent",
        "100",
        probe(),
        "hello",
    ]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "hello\n");
    assert!(
        !stderr(&output).contains("HOST-MEMORY"),
        "off must not emit a preflight diagnostic: {}",
        stderr(&output)
    );
    let _ = std::fs::remove_file(&config);
}

#[test]
fn memory_preflight_invalid_values_are_usage_or_config_errors() {
    for args in [
        vec!["--memory-preflight", "bogus", probe(), "hello"],
        vec!["--memory-preflight=auto", probe(), "hello"],
        vec!["--memory-preflight", probe(), "hello"],
        vec!["--host-min-free-percent", "-1", probe(), "hello"],
        vec!["--host-min-free-percent", "101", probe(), "hello"],
        vec!["--host-min-free-percent", "abc", probe(), "hello"],
        vec!["--host-min-swap-free-mb", "-1", probe(), "hello"],
        vec!["--host-min-swap-free-mb", "abc", probe(), "hello"],
        vec![
            "--memory-preflight",
            "warn",
            "--memory-preflight",
            "refuse",
            probe(),
            "hello",
        ],
        vec![
            "--host-min-free-percent",
            "20",
            "--host-min-free-percent",
            "30",
            probe(),
            "hello",
        ],
        vec![
            "--host-min-swap-free-mb",
            "256",
            "--host-min-swap-free-mb",
            "512",
            probe(),
            "hello",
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
        assert!(stdout(&output).is_empty(), "argv {:?}", args);
    }

    // Invalid ambient env value: RES-E-USAGE, exit 2, no child.
    let mut command = Command::new(runner());
    clean(&mut command);
    command
        .env(ENV_HOST_PREFLIGHT, "block")
        .args([probe(), "hello"]);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    let diagnostics = stderr(&output);
    assert!(diagnostics.contains("RES-E-USAGE"), "{}", diagnostics);
    assert!(
        diagnostics.contains(ENV_HOST_PREFLIGHT),
        "env name missing: {}",
        diagnostics
    );
    assert!(stdout(&output).is_empty());

    // Invalid config value: RES-E-CONFIG, exit 2, no child.
    for text in [
        r#"{"host_memory_preflight": "block"}"#,
        r#"{"host_memory_preflight": 1}"#,
        r#"{"host_memory_preflight": true}"#,
    ] {
        let config = temp_path("preflight-bad-config");
        std::fs::write(&config, text).expect("write config");
        let config_text = config.to_str().expect("path").to_string();
        let output = run(&["--resource-config", &config_text, probe(), "hello"]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "config {}: {}",
            text,
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("RES-E-CONFIG"),
            "config {}: {}",
            text,
            stderr(&output)
        );
        assert!(stdout(&output).is_empty(), "config {}", text);
        let _ = std::fs::remove_file(&config);
    }
}

#[test]
fn memory_preflight_default_off_preserves_existing_behavior() {
    // Default (no flag/env/config): the preflight is off. A clamped huge limit
    // still launches the child and exits 0 as before; the report records the
    // skipped decision and null host samples.
    let path = temp_path("preflight-default-off");
    let path_text = path.to_str().expect("path").to_string();
    let output = run(&[
        "--memory-limit",
        "1024GiB",
        "--resource-report",
        &path_text,
        probe(),
        "hello",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "hello\n");
    let diagnostics = stderr(&output);
    assert!(
        diagnostics.contains("RES-W-MEMORY-CLAMPED"),
        "{}",
        diagnostics
    );
    assert!(!diagnostics.contains("HOST-MEMORY"), "{}", diagnostics);

    let record = std::fs::read_to_string(&path).expect("report written");
    assert!(
        record.contains("\"host_memory_preflight\": \"auto\""),
        "{}",
        record
    );
    let preflight = preflight_block(&record);
    assert!(preflight.contains("\"mode\": \"off\""), "{}", preflight);
    assert!(
        preflight.contains("\"decision\": \"skipped\""),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"explicit_limit\": true"),
        "{}",
        preflight
    );
    assert!(
        preflight.contains("\"available_bytes\": null"),
        "{}",
        preflight
    );
    assert!(preflight.contains("\"free_bytes\": null"), "{}", preflight);
    assert!(preflight.contains("\"total_bytes\": null"), "{}", preflight);
    assert!(
        preflight.contains("\"swap_total_bytes\": null"),
        "{}",
        preflight
    );
    assert!(preflight.contains("\"reasons\": []"), "{}", preflight);
    let _ = std::fs::remove_file(&path);

    // Explicit `off` ignores a forced floor and prints only the off verbose
    // line; the child still runs.
    let output = run(&[
        "--memory-preflight",
        "off",
        "--host-min-free-percent",
        "100",
        "--verbose",
        probe(),
        "hello",
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert_eq!(stdout(&output), "hello\n");
    let diagnostics = stderr(&output);
    assert!(
        diagnostics.contains("host_preflight mode=off decision=skipped"),
        "{}",
        diagnostics
    );
    assert!(!diagnostics.contains("HOST-MEMORY"), "{}", diagnostics);
}

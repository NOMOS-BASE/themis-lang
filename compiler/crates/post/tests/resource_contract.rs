//! Runtime resource contract (`THEMIS_RESOURCE_*`) evidence for themis-post-run.
//!
//! Each case runs the real binary in a child process so startup configuration
//! exits (2), CPU-budget fail-fast exits (71) and POST-RUN-* task-limit reports
//! are observed exactly as an application would see them.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output};

use themis_post::{run_source, Options};

const BIN: &str = env!("CARGO_BIN_EXE_themis-post-run");

const SIMPLE: &str = "module m id \"themis.post.res.simple\" generation 1 aliasing tree_borrows do\n  fn main() -> Int effects none do\n    ret 0\n  end\nend\n";

const TASKS: &str = "module m id \"themis.post.res.tasks\" generation 1 aliasing tree_borrows do\n  fn main() -> Int effects none do\n    detached task t1 do\n      sleep_ms(5)\n    end\n    detached task t2 do\n      sleep_ms(5)\n    end\n    detached task t3 do\n      sleep_ms(5)\n    end\n    ret 0\n  end\nend\n";

fn temp_file(label: &str, source: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "themis-post-res-{}-{}-{}.themis",
        label,
        std::process::id(),
        nanos
    ));
    std::fs::write(&path, source).expect("write source");
    path
}

fn run(args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(BIN);
    command.args(args);
    command.env_clear();
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("run themis-post-run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn child_post_large_text_memory() {
    if std::env::var("THEMIS_POST_RESOURCE_CHILD").ok().as_deref() != Some("1") {
        return;
    }
    let big = "x".repeat(15 * 1024 * 1024);
    let source = format!(
        "module m id \"themis.post.res.big\" generation 1 aliasing tree_borrows do\n  fn main() -> Int effects none do\n    let big: Text = \"{}\"\n    ret 0\n  end\nend\n",
        big
    );
    println!("before-post-memory-fail");
    let _ = std::io::stdout().flush();
    let report = run_source(&source, &Options::default(), "post-memory-big");
    println!("unexpected ok={}", report.ok);
}

#[test]
fn child_post_small_under_memory_limit() {
    if std::env::var("THEMIS_POST_RESOURCE_CHILD").ok().as_deref() != Some("1") {
        return;
    }
    for _ in 0..100 {
        let report = run_source(SIMPLE, &Options::default(), "post-memory-small");
        assert!(report.ok, "small run failed: {:?}", report.error);
    }
    let (used, peak, capacity, limit) = themis_post::resource::memory_snapshot();
    assert_eq!(used, 0, "post memory ledger leaked");
    assert!(capacity > 0 && capacity < limit);
    assert!(peak <= capacity, "peak {peak} > capacity {capacity}");
    println!("POST_SMALL_OK peak={peak} capacity={capacity}");
}

fn run_post_resource_child(test_name: &str, envs: &[(&str, &str)]) -> Output {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .arg("--exact")
        .arg(test_name)
        .arg("--nocapture")
        .arg("--test-threads=1");
    command.env_clear();
    command.env("THEMIS_POST_RESOURCE_CHILD", "1");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("spawn child test process")
}

#[test]
fn low_cap_memory_fail_fast_exits_70_and_preserves_stdout() {
    let output = run_post_resource_child(
        "child_post_large_text_memory",
        &[
            ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(70),
        "expected clean exit 70 (not a signal/abort)\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    assert!(stderr(&output).contains("themis-runtime: RES-E-MEMORY-QUOTA:"));
    assert!(
        stdout(&output).contains("before-post-memory-fail"),
        "stdout before fail-fast not preserved:\n{}",
        stdout(&output)
    );
}

#[test]
fn small_program_fits_16mib_contract_and_releases_charges() {
    let output = run_post_resource_child(
        "child_post_small_under_memory_limit",
        &[
            ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "child failed: stdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    assert!(stdout(&output).contains("POST_SMALL_OK"));
    assert!(stderr(&output).is_empty());
}

#[test]
fn cpu_budget_fail_fast_exits_71() {
    let path = temp_file("cpu-budget", SIMPLE);
    let output = run(
        &["--json", path.to_str().unwrap()],
        &[("THEMIS_RESOURCE_CPU_BUDGET_US", "1")],
    );
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(71),
        "expected exit 71\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let err = stderr(&output);
    assert!(
        err.contains("themis-runtime: RES-E-CPU-BUDGET:"),
        "stderr:\n{err}"
    );
    assert!(err.contains("microseconds"), "stderr:\n{err}");
}

#[test]
fn explicit_zero_cpu_budget_is_a_configuration_error() {
    let path = temp_file("cpu-zero", SIMPLE);
    let output = run(
        &["--json", path.to_str().unwrap()],
        &[("THEMIS_RESOURCE_CPU_BUDGET_US", "0")],
    );
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(2),
        "expected exit 2\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let err = stderr(&output);
    assert!(err.contains("RES-E-CPU-BUDGET-FORMAT"), "stderr:\n{err}");
    assert!(err.contains("positive"), "stderr:\n{err}");
}

#[test]
fn malformed_memory_limit_is_a_configuration_error() {
    let path = temp_file("mem-bad", SIMPLE);
    let output = run(
        &["--json", path.to_str().unwrap()],
        &[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "abc")],
    );
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr:\n{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("RES-E-MEMORY-FORMAT"));
}

#[test]
fn resource_max_tasks_caps_detached_tasks() {
    let path = temp_file("max-tasks", TASKS);
    let output = run(
        &["--json", path.to_str().unwrap()],
        &[("THEMIS_RESOURCE_MAX_TASKS", "2")],
    );
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(1),
        "expected run failure exit 1\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let out = stdout(&output);
    assert!(out.contains("\"POST-RUN-TASK-LIMIT\""), "stdout:\n{out}");
    assert!(out.contains("\"tasks_spawned\":2"), "stdout:\n{out}");
    assert!(
        out.contains("resource contract limit of 2 tasks"),
        "stdout:\n{out}"
    );
}

#[test]
fn resource_max_threads_caps_detached_tasks() {
    let path = temp_file("max-threads", TASKS);
    let output = run(
        &["--json", path.to_str().unwrap()],
        &[("THEMIS_RESOURCE_MAX_THREADS", "3")],
    );
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(1),
        "expected run failure exit 1\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let out = stdout(&output);
    assert!(out.contains("\"POST-RUN-TASK-LIMIT\""), "stdout:\n{out}");
    assert!(out.contains("\"tasks_spawned\":2"), "stdout:\n{out}");
}

#[test]
fn explicit_generous_budget_and_rate_allow_normal_run() {
    let path = temp_file("normal", SIMPLE);
    let output = run(
        &["--json", path.to_str().unwrap()],
        &[
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "60000000"),
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "85"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
            ("THEMIS_RESOURCE_MAX_TASKS", "8"),
            ("THEMIS_RESOURCE_MAX_THREADS", "4"),
        ],
    );
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "expected success\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    assert!(
        stdout(&output).contains("\"ok\":true"),
        "stdout:\n{}",
        stdout(&output)
    );
    assert!(stderr(&output).is_empty(), "stderr:\n{}", stderr(&output));
}

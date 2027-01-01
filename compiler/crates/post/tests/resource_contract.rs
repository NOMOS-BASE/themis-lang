//! Runtime resource contract (`THEMIS_RESOURCE_*`) evidence for themis-post-run.
//!
//! Each case runs the real binary in a child process so startup configuration
//! exits (2), CPU-budget fail-fast exits (71) and POST-RUN-* task-limit reports
//! are observed exactly as an application would see them.

use std::path::PathBuf;
use std::process::{Command, Output};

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

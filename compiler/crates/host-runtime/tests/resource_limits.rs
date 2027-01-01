//! R2 CPU budget/rate and task/thread admission tests.
//!
//! The runtime's fail-fast paths terminate the process (exit 71 for the CPU
//! budget), so each enforced-limit scenario runs in a child test process
//! re-executed from this test binary with its own `THEMIS_RESOURCE_*`
//! environment. The parent tests assert the child's exit status, stderr
//! diagnostic and success output.

use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use themis_host_runtime::{init_runtime, scheduler_stats, task_checkpoint, task_join, task_spawn};

static CHILD_MARKER: &str = "THEMIS_TEST_CHILD";
static RELEASE_BLOCKERS: AtomicBool = AtomicBool::new(false);
static BLOCKERS_RUNNING: AtomicUsize = AtomicUsize::new(0);

fn is_child() -> bool {
    std::env::var(CHILD_MARKER).ok().as_deref() == Some("1")
}

fn run_child(test_name: &str, envs: &[(&str, &str)]) -> Output {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .arg("--exact")
        .arg(test_name)
        .arg("--nocapture")
        .arg("--test-threads=1");
    command.env_clear();
    command.env(CHILD_MARKER, "1");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("spawn child test process")
}

fn child_stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn child_stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn wait_until<F: Fn() -> bool>(what: &str, condition: F) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        if Instant::now() > deadline {
            panic!("timed out waiting for {what}");
        }
        thread::sleep(Duration::from_millis(1));
    }
}

extern "C-unwind" fn blocked_child(_env: i64) -> i64 {
    BLOCKERS_RUNNING.fetch_add(1, Ordering::SeqCst);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !RELEASE_BLOCKERS.load(Ordering::SeqCst) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
    }
    0
}

extern "C-unwind" fn quick_child(_env: i64) -> i64 {
    0
}

#[test]
fn child_task_and_thread_limits() {
    if !is_child() {
        return;
    }
    RELEASE_BLOCKERS.store(false, Ordering::SeqCst);
    BLOCKERS_RUNNING.store(0, Ordering::SeqCst);
    let scope = 96_001i64;
    let mut handles = Vec::new();
    for _ in 0..2 {
        let handle = task_spawn(scope, blocked_child as *const () as usize as i64, 0);
        assert_ne!(handle, 0, "blocker spawn refused");
        handles.push(handle);
    }
    wait_until("two blockers running", || {
        BLOCKERS_RUNNING.load(Ordering::SeqCst) == 2
    });
    for _ in 0..4 {
        let handle = task_spawn(scope, quick_child as *const () as usize as i64, 0);
        assert_ne!(handle, 0, "queued spawn refused before the queue bound");
        handles.push(handle);
    }
    let stats = scheduler_stats();
    assert_eq!(
        stats.workers_effective, 2,
        "MAX_THREADS=4 caps workers at 2"
    );
    assert!(stats.workers_started <= 2);
    assert_eq!(stats.max_threads, 4);
    assert_eq!(stats.max_tasks, 6);
    assert_eq!(stats.queue_capacity, 4);
    assert_eq!(stats.live_tasks, 6);
    assert_eq!(stats.peak_live_tasks, 6);
    assert_eq!(stats.queued, 4);
    // A seventh live task would exceed max_tasks = 6 and the queue is full;
    // the spawn is refused with status 0 (no crash, no extra thread).
    assert_eq!(
        task_spawn(scope, quick_child as *const () as usize as i64, 0),
        0
    );
    let stats = scheduler_stats();
    assert!(stats.refused_capacity >= 1 || stats.refused_tasks >= 1);
    assert!(stats.live_tasks <= stats.max_tasks);
    RELEASE_BLOCKERS.store(true, Ordering::SeqCst);
    for handle in handles {
        assert_eq!(task_join(handle), 0);
    }
    wait_until("live tasks drained", || {
        let stats = scheduler_stats();
        stats.live_tasks == 0 && stats.queued == 0 && stats.running == 0
    });
    println!("OK task-and-thread-limits");
}

#[test]
fn child_thread_cap_auto_workers() {
    if !is_child() {
        return;
    }
    let scope = 96_002i64;
    let handle = task_spawn(scope, quick_child as *const () as usize as i64, 0);
    assert_ne!(handle, 0);
    assert_eq!(task_join(handle), 0);
    wait_until("one worker started", || {
        scheduler_stats().workers_started == 1
    });
    let stats = scheduler_stats();
    // JOBS is absent: the automatic policy is 8 on 10 cores, but
    // MAX_THREADS=3 reserves the main and monitor threads and leaves one
    // worker.
    assert_eq!(stats.workers_policy, 8);
    assert_eq!(stats.workers_effective, 1);
    assert_eq!(stats.workers_started, 1);
    assert_eq!(stats.max_threads, 3);
    assert!(stats.workers_started + 2 <= stats.max_threads);
    println!("OK thread-cap-auto");
}

#[test]
fn child_core_env_mirror() {
    if !is_child() {
        return;
    }
    let scope = 96_003i64;
    let handle = task_spawn(scope, quick_child as *const () as usize as i64, 0);
    assert_ne!(handle, 0);
    assert_eq!(task_join(handle), 0);
    let resources = themis_host_runtime::resources::config();
    let stats = scheduler_stats();
    assert_eq!(stats.workers_effective, resources.jobs as usize);
    assert_eq!(stats.workers_policy, resources.jobs as usize);
    assert_eq!(stats.workers_source, themis_host_runtime::ConfigSource::Env);
    assert_eq!(stats.max_threads, resources.max_threads as usize);
    assert_eq!(stats.max_tasks, resources.max_tasks as usize);
    assert_eq!(
        stats.queue_capacity,
        (resources.max_tasks as usize)
            .saturating_sub(resources.jobs as usize)
            .max(1)
    );
    assert_eq!(stats.cpu_total_cores, resources.total_cores);
    assert_eq!(stats.cpu_total, resources.total_cores as usize);
    assert_eq!(stats.cpu_usable, resources.usable_cores as usize);
    println!(
        "OK core-mirror jobs={} threads={} tasks={} queue={} total_cores={} usable={}",
        stats.workers_effective,
        stats.max_threads,
        stats.max_tasks,
        stats.queue_capacity,
        stats.cpu_total,
        stats.cpu_usable
    );
}

#[test]
fn child_cpu_budget_zero_rejected() {
    if !is_child() {
        return;
    }
    // The resource manager validates the contract on first use and exits 2
    // with RES-E-CPU-BUDGET-FORMAT for an explicit zero budget.
    let _ = task_checkpoint(96_030);
}

#[test]
fn child_cpu_budget_checkpoint() {
    if !is_child() {
        return;
    }
    let scope = 96_010i64;
    loop {
        let until = Instant::now() + Duration::from_micros(500);
        while Instant::now() < until {
            std::hint::spin_loop();
        }
        let _ = task_checkpoint(scope);
    }
}

#[test]
fn child_cpu_budget_monitor() {
    if !is_child() {
        return;
    }
    // init_runtime calls resources::init(), which starts the CPU monitor when
    // an absolute budget is configured. This loop never calls a runtime
    // checkpoint or host call, so only the monitor can enforce the budget.
    assert_eq!(init_runtime(&[]), 0);
    loop {
        std::hint::spin_loop();
    }
}

#[test]
fn child_cpu_rate_throttles() {
    if !is_child() {
        return;
    }
    let scope = 96_020i64;
    let start = Instant::now();
    loop {
        let until = Instant::now() + Duration::from_micros(200);
        while Instant::now() < until {
            std::hint::spin_loop();
        }
        let _ = task_checkpoint(scope);
        let snapshot = themis_host_runtime::resources::cpu_snapshot();
        if snapshot.rate_cpu_us >= 20_000 || start.elapsed() > Duration::from_secs(8) {
            break;
        }
    }
    let snapshot = themis_host_runtime::resources::cpu_snapshot();
    let elapsed = start.elapsed();
    assert!(
        snapshot.throttled > 0,
        "rate limit did not throttle: {snapshot:?}"
    );
    assert!(snapshot.throttle_sleep_us > 0);
    assert!(snapshot.rate_cpu_us >= 20_000, "rate sample: {snapshot:?}");
    // 1 percent of 10 cores allows 0.1 CPU-seconds per wall second: about
    // 20 ms of CPU needs at least 150 ms of wall time after throttling.
    assert!(
        elapsed >= Duration::from_millis(150),
        "elapsed {:?} without rate throttling: {snapshot:?}",
        elapsed
    );
    println!(
        "OK cpu-rate elapsed_ms={} throttled={} sleep_us={} rate_cpu_us={}",
        elapsed.as_millis(),
        snapshot.throttled,
        snapshot.throttle_sleep_us,
        snapshot.rate_cpu_us
    );
}

#[test]
fn child_cpu_rate_default_not_throttled() {
    if !is_child() {
        return;
    }
    let scope = 96_021i64;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(12) {
        let until = Instant::now() + Duration::from_micros(200);
        while Instant::now() < until {
            std::hint::spin_loop();
        }
        let _ = task_checkpoint(scope);
    }
    let snapshot = themis_host_runtime::resources::cpu_snapshot();
    assert_eq!(snapshot.rate_percent, 85);
    assert_eq!(
        snapshot.throttled, 0,
        "default rate throttled: {snapshot:?}"
    );
    println!(
        "OK cpu-rate-default rate_cpu_us={} elapsed_ms={}",
        snapshot.rate_cpu_us,
        start.elapsed().as_millis()
    );
}

#[test]
fn core_env_mirrors_resources_config() {
    for (total_cores, usable_cores) in [("10", "2"), ("4", "4")] {
        let output = run_child(
            "child_core_env_mirror",
            &[
                ("THEMIS_RESOURCE_TOTAL_CORES", total_cores),
                ("THEMIS_RESOURCE_USABLE_CORES", usable_cores),
            ],
        );
        assert!(
            output.status.success(),
            "child failed for total={total_cores} usable={usable_cores}: status {:?}\nstdout:\n{}\nstderr:\n{}",
            output.status.code(),
            child_stdout(&output),
            child_stderr(&output)
        );
        assert!(
            child_stdout(&output).contains("OK core-mirror"),
            "missing OK marker:\n{}",
            child_stdout(&output)
        );
    }
}

#[test]
fn cpu_budget_zero_is_rejected_as_config_error() {
    let output = run_child(
        "child_cpu_budget_zero_rejected",
        &[("THEMIS_RESOURCE_CPU_BUDGET_US", "0")],
    );
    assert_eq!(
        output.status.code(),
        Some(2),
        "expected exit 2\nstdout:\n{}\nstderr:\n{}",
        child_stdout(&output),
        child_stderr(&output)
    );
    let stderr = child_stderr(&output);
    assert!(
        stderr.contains("RES-E-CPU-BUDGET-FORMAT"),
        "stderr lacks RES-E-CPU-BUDGET-FORMAT:\n{stderr}"
    );
    assert!(
        stderr.contains("must be positive"),
        "stderr lacks positive-required message:\n{stderr}"
    );
}

#[test]
fn cpu_budget_auto_is_accepted_as_no_cap() {
    let output = run_child(
        "child_cpu_rate_default_not_throttled",
        &[
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "85"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "auto"),
            ("THEMIS_RESOURCE_JOBS", "1"),
            ("THEMIS_RESOURCE_MAX_THREADS", "3"),
        ],
    );
    assert!(
        output.status.success(),
        "child failed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        child_stdout(&output),
        child_stderr(&output)
    );
    assert!(
        child_stdout(&output).contains("OK cpu-rate-default"),
        "missing OK marker:\n{}",
        child_stdout(&output)
    );
}

#[test]
fn task_and_thread_limits_are_enforced() {
    let output = run_child(
        "child_task_and_thread_limits",
        &[
            ("THEMIS_RESOURCE_JOBS", "4"),
            ("THEMIS_RESOURCE_MAX_TASKS", "6"),
            ("THEMIS_RESOURCE_MAX_THREADS", "4"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert!(
        output.status.success(),
        "child failed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        child_stdout(&output),
        child_stderr(&output)
    );
    assert!(
        child_stdout(&output).contains("OK task-and-thread-limits"),
        "missing OK marker:\n{}",
        child_stdout(&output)
    );
}

#[test]
fn max_threads_caps_auto_workers() {
    let output = run_child(
        "child_thread_cap_auto_workers",
        &[
            ("THEMIS_RESOURCE_MAX_THREADS", "3"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert!(
        output.status.success(),
        "child failed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        child_stdout(&output),
        child_stderr(&output)
    );
    assert!(
        child_stdout(&output).contains("OK thread-cap-auto"),
        "missing OK marker:\n{}",
        child_stdout(&output)
    );
}

fn assert_cpu_budget_fail_fast(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(71),
        "expected exit 71\nstdout:\n{}\nstderr:\n{}",
        child_stdout(output),
        child_stderr(output)
    );
    let stderr = child_stderr(output);
    assert!(
        stderr.contains("themis-runtime: RES-E-CPU-BUDGET:"),
        "stderr lacks runtime CPU diagnostic:\n{stderr}"
    );
    assert!(
        stderr.contains("microseconds exceeded the configured budget of"),
        "diagnostic lacks observed/configured microseconds:\n{stderr}"
    );
}

#[test]
fn cpu_budget_checkpoint_exits_71_cleanly() {
    let output = run_child(
        "child_cpu_budget_checkpoint",
        &[
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "150000"),
            ("THEMIS_RESOURCE_JOBS", "1"),
            ("THEMIS_RESOURCE_MAX_THREADS", "3"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert_cpu_budget_fail_fast(&output);
}

#[test]
fn cpu_budget_monitor_exits_71_cleanly() {
    let output = run_child(
        "child_cpu_budget_monitor",
        &[
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "150000"),
            ("THEMIS_RESOURCE_JOBS", "1"),
            ("THEMIS_RESOURCE_MAX_THREADS", "3"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert_cpu_budget_fail_fast(&output);
    assert!(
        child_stderr(&output).contains("detected at monitor"),
        "expected monitor-origin diagnostic:\n{}",
        child_stderr(&output)
    );
}

#[test]
fn cpu_rate_throttles_checkpoint_loop() {
    let output = run_child(
        "child_cpu_rate_throttles",
        &[
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "1"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "auto"),
            ("THEMIS_RESOURCE_JOBS", "1"),
            ("THEMIS_RESOURCE_MAX_THREADS", "3"),
        ],
    );
    assert!(
        output.status.success(),
        "child failed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        child_stdout(&output),
        child_stderr(&output)
    );
    assert!(
        child_stdout(&output).contains("OK cpu-rate"),
        "missing OK marker:\n{}",
        child_stdout(&output)
    );
}

#[test]
fn cpu_rate_default_does_not_throttle_single_thread() {
    let output = run_child(
        "child_cpu_rate_default_not_throttled",
        &[
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "85"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "auto"),
            ("THEMIS_RESOURCE_JOBS", "1"),
            ("THEMIS_RESOURCE_MAX_THREADS", "3"),
        ],
    );
    assert!(
        output.status.success(),
        "child failed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        child_stdout(&output),
        child_stderr(&output)
    );
    assert!(
        child_stdout(&output).contains("OK cpu-rate-default"),
        "missing OK marker:\n{}",
        child_stdout(&output)
    );
}

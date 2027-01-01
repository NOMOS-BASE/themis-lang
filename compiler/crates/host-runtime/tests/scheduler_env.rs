//! Environment-only scheduler configuration in its own process.
//!
//! The process scheduler initializes once per process, so each configuration
//! source is exercised in its own integration test binary.

use std::sync::atomic::{AtomicI64, Ordering};

use themis_host_runtime::{
    process_init, scheduler_stats, task_join, task_spawn, ConfigSource, WorkerPriority,
};

static CHILD_ENV_SEEN: AtomicI64 = AtomicI64::new(i64::MIN);

extern "C-unwind" fn child_ok(env: i64) -> i64 {
    CHILD_ENV_SEEN.store(env, Ordering::SeqCst);
    0
}

#[test]
fn env_flags_configure_pool_without_argv_flags() {
    // Canonical THEMIS_RESOURCE_* values from themis-run win over stale
    // THEMIS_RUNTIME_* aliases when both are present.
    std::env::set_var("THEMIS_RESOURCE_JOBS", "2");
    std::env::set_var("THEMIS_RESOURCE_MAX_TASKS", "7");
    std::env::set_var("THEMIS_RESOURCE_MAX_THREADS", "4");
    std::env::set_var("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "536870912");
    std::env::set_var("THEMIS_RESOURCE_TOTAL_CORES", "10");
    std::env::set_var("THEMIS_RESOURCE_USABLE_CORES", "10");
    std::env::set_var("THEMIS_RUNTIME_WORKERS", "9");
    std::env::set_var("THEMIS_RUNTIME_TASK_QUEUE", "44");
    std::env::set_var("THEMIS_RUNTIME_TASK_MEMORY", "2MiB");
    std::env::set_var("THEMIS_RUNTIME_TASK_PRIORITY", "utility");
    std::env::set_var("THEMIS_RUNTIME_AFFINITY", "off");

    let arg0 = std::ffi::CString::new("themis-env-test").unwrap();
    let arg1 = std::ffi::CString::new("app-arg").unwrap();
    let argv_ptrs = [arg0.as_ptr(), arg1.as_ptr()];
    assert_eq!(
        process_init(argv_ptrs.len() as i64, argv_ptrs.as_ptr() as usize as i64),
        0
    );

    let handle = task_spawn(91_001, child_ok as *const () as usize as i64, 7);
    assert_ne!(handle, 0);
    assert_eq!(task_join(handle), 0);
    assert_eq!(CHILD_ENV_SEEN.load(Ordering::SeqCst), 7);

    let stats = scheduler_stats();
    assert!(stats.initialized);
    assert_eq!(stats.workers_effective, 2);
    assert_eq!(stats.workers_source, ConfigSource::Env);
    assert_eq!(stats.queue_capacity, 5, "queue = max(1, max_tasks - jobs)");
    assert_eq!(stats.queue_source, ConfigSource::Env);
    assert_eq!(stats.max_tasks, 7);
    assert_eq!(stats.max_threads, 4);
    assert_eq!(stats.live_tasks, 0);
    assert_eq!(stats.peak_live_tasks, 1);
    assert_eq!(stats.cpu_budget_us, 0);
    assert_eq!(stats.cpu_rate_percent, 85);
    assert_eq!(stats.cpu_total_cores, 10);
    assert_eq!(stats.memory_budget_bytes, 512 * 1024 * 1024);
    assert_eq!(stats.memory_source, ConfigSource::Env);
    assert_eq!(stats.priority, WorkerPriority::Utility);
    assert_eq!(stats.priority_source, ConfigSource::Env);
    assert_eq!(stats.affinity, themis_host_runtime::AffinityMode::Off);
    assert_eq!(stats.affinity_source, ConfigSource::Env);
    assert_eq!(
        stats.affinity_status,
        themis_host_runtime::AffinityStatus::Disabled
    );
    assert!(stats.workers_started <= stats.workers_effective);
    assert_eq!(stats.completed, 1);
}

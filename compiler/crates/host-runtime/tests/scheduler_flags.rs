//! argv runtime-flag configuration, precedence over env, and consumption from
//! the process snapshot, in its own process.

use std::ffi::CString;
use std::sync::atomic::{AtomicI64, Ordering};

use themis_host_runtime::{
    process_init, register_capability_with_class, scheduler_stats, task_join, task_spawn,
    AffinityMode, ConfigSource, WorkerPriority,
};

static CHILD_ENV_SEEN: AtomicI64 = AtomicI64::new(i64::MIN);

extern "C-unwind" fn child_ok(env: i64) -> i64 {
    CHILD_ENV_SEEN.store(env, Ordering::SeqCst);
    0
}

extern "C" {
    fn themis_rt_process_arg_count(cap: i64) -> i64;
    fn themis_rt_process_args(cap: i64, index: i64, out_ptr: i64, out_cap: i64) -> i64;
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn argv_flags_override_env_and_are_consumed_from_process_snapshot() {
    std::env::set_var("THEMIS_RESOURCE_JOBS", "2");
    std::env::set_var("THEMIS_RESOURCE_MAX_TASKS", "9");
    std::env::set_var("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "536870912");
    std::env::set_var("THEMIS_RUNTIME_TASK_PRIORITY", "utility");

    let args = [
        "themis-flags-test",
        "--themis-runtime-workers=3",
        "--themis-runtime-task-queue",
        "7",
        "--themis-runtime-memory=256MiB",
        "--themis-runtime-priority=background",
        "--themis-runtime-affinity=off",
        "app-arg",
    ];
    let owned: Vec<CString> = args.iter().map(|arg| CString::new(*arg).unwrap()).collect();
    let ptrs: Vec<*const std::os::raw::c_char> = owned.iter().map(|arg| arg.as_ptr()).collect();
    assert_eq!(
        process_init(ptrs.len() as i64, ptrs.as_ptr() as usize as i64),
        0
    );

    // Recognized runtime flags are consumed, so the process snapshot keeps
    // argv[0] and the application argument only.
    let cap = register_capability_with_class(15, b"process_control", true);
    assert_eq!(unsafe { themis_rt_process_arg_count(cap) }, 2);
    let mut buf = [0u8; 32];
    let copied = unsafe {
        themis_rt_process_args(
            cap,
            1,
            buf.as_mut_ptr() as usize as i64,
            buf.len() as i64,
        )
    };
    assert_eq!(copied, 7);
    assert_eq!(&buf[..7], b"app-arg");

    let handle = task_spawn(92_001, child_ok as *const () as usize as i64, 11);
    assert_ne!(handle, 0);
    assert_eq!(task_join(handle), 0);
    assert_eq!(CHILD_ENV_SEEN.load(Ordering::SeqCst), 11);

    let stats = scheduler_stats();
    assert!(stats.initialized);
    assert_eq!(stats.workers_effective, 3);
    assert_eq!(stats.workers_source, ConfigSource::Argv);
    assert_eq!(stats.queue_capacity, 7);
    assert_eq!(stats.queue_source, ConfigSource::Argv);
    assert_eq!(stats.memory_budget_bytes, 256 * 1024 * 1024);
    assert_eq!(stats.memory_source, ConfigSource::Argv);
    assert_eq!(stats.priority, WorkerPriority::Background);
    assert_eq!(stats.priority_source, ConfigSource::Argv);
    assert_eq!(stats.affinity, AffinityMode::Off);
    assert_eq!(stats.affinity_source, ConfigSource::Argv);
    assert_eq!(stats.completed, 1);
}

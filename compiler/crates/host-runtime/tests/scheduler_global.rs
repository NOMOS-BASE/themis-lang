//! End-to-end scheduler behavior through the public ABI on the process-global
//! default pool. Unique scope IDs; one shared mutex serializes the tests so
//! pool-wide counters are deterministic.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use themis_host_runtime::{
    clock_monotonic, scheduler_stats, task_cancel, task_checkpoint, task_join, task_set_deadline,
    task_spawn,
};

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct CountState {
    count: AtomicUsize,
    threads: Mutex<Vec<thread::ThreadId>>,
}

extern "C-unwind" fn child_count(env: i64) -> i64 {
    let state = unsafe { &*(env as usize as *const CountState) };
    let id = thread::current().id();
    {
        let mut threads = state.threads.lock().unwrap_or_else(|e| e.into_inner());
        if !threads.contains(&id) {
            threads.push(id);
        }
    }
    state.count.fetch_add(1, Ordering::SeqCst);
    0
}

struct NestedEnv {
    scope: i64,
}

extern "C-unwind" fn child_leaf(_env: i64) -> i64 {
    0
}

extern "C-unwind" fn child_nested(env: i64) -> i64 {
    let nested = unsafe { &*(env as usize as *const NestedEnv) };
    let child = task_spawn(nested.scope, child_leaf as *const () as usize as i64, 0);
    if child <= 0 {
        return 90;
    }
    task_join(child)
}

static CANCEL_OBSERVED: AtomicBool = AtomicBool::new(false);
static DEADLINE_OBSERVED: AtomicBool = AtomicBool::new(false);

extern "C-unwind" fn child_observe_cancel(scope: i64) -> i64 {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if task_checkpoint(scope) == 1 {
            CANCEL_OBSERVED.store(true, Ordering::SeqCst);
            return 0;
        }
        thread::sleep(Duration::from_millis(1));
    }
    9
}

extern "C-unwind" fn child_observe_deadline(scope: i64) -> i64 {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if task_checkpoint(scope) == 2 {
            DEADLINE_OBSERVED.store(true, Ordering::SeqCst);
            return 0;
        }
        thread::sleep(Duration::from_millis(1));
    }
    9
}

extern "C-unwind" fn child_status(env: i64) -> i64 {
    env
}

#[test]
fn global_pool_spawn_burst_is_bounded_and_completes() {
    let _g = serial();
    let state = CountState {
        count: AtomicUsize::new(0),
        threads: Mutex::new(Vec::new()),
    };
    let env = &state as *const CountState as usize as i64;
    let scope = 93_001;
    let mut handles = Vec::new();
    for _batch in 0..7 {
        for _ in 0..32 {
            let handle = task_spawn(scope, child_count as *const () as usize as i64, env);
            assert_ne!(handle, 0, "spawn refused inside the default queue bound");
            handles.push(handle);
        }
        for handle in handles.drain(..) {
            assert_eq!(task_join(handle), 0);
        }
    }
    assert_eq!(state.count.load(Ordering::SeqCst), 224);
    let threads = state.threads.lock().unwrap().len();
    let stats = scheduler_stats();
    assert!(stats.workers_started >= 1);
    assert!(
        stats.workers_started <= stats.workers_policy,
        "workers_started {} exceeds policy {}",
        stats.workers_started,
        stats.workers_policy
    );
    assert!(
        threads <= stats.workers_started + 1,
        "expected at most worker threads plus a helping main thread, saw {threads} with {} workers",
        stats.workers_started
    );
    assert!(stats.completed >= 224);
    assert_eq!(stats.queued, 0);
    assert_eq!(stats.running, 0);
}

#[test]
fn global_pool_nested_scope_jobs_complete() {
    let _g = serial();
    let scope = 93_002;
    let nested = NestedEnv { scope };
    let parent = task_spawn(
        scope,
        child_nested as *const () as usize as i64,
        &nested as *const NestedEnv as usize as i64,
    );
    assert_ne!(parent, 0);
    assert_eq!(task_join(parent), 0);
    // A second-level nested task and a plain status task in the same scope.
    let parent2 = task_spawn(
        scope,
        child_nested as *const () as usize as i64,
        &nested as *const NestedEnv as usize as i64,
    );
    let status = task_spawn(scope, child_status as *const () as usize as i64, 42);
    assert_ne!(parent2, 0);
    assert_ne!(status, 0);
    assert_eq!(task_join(parent2), 0);
    assert_eq!(task_join(status), 42);
    let stats = scheduler_stats();
    assert_eq!(stats.queued, 0);
    assert_eq!(stats.running, 0);
}

#[test]
fn global_pool_cancel_and_deadline_still_observe_scope_state() {
    let _g = serial();
    CANCEL_OBSERVED.store(false, Ordering::SeqCst);
    let cancel_scope = 93_003;
    let handle = task_spawn(
        cancel_scope,
        child_observe_cancel as *const () as usize as i64,
        cancel_scope,
    );
    assert_ne!(handle, 0);
    assert_eq!(task_cancel(cancel_scope), 0);
    assert_eq!(task_join(handle), 0);
    assert!(CANCEL_OBSERVED.load(Ordering::SeqCst));
    // Spawn on a cancelled scope stays refused.
    assert_eq!(
        task_spawn(cancel_scope, child_status as *const () as usize as i64, 0),
        0
    );

    DEADLINE_OBSERVED.store(false, Ordering::SeqCst);
    let deadline_scope = 93_004;
    let handle = task_spawn(
        deadline_scope,
        child_observe_deadline as *const () as usize as i64,
        deadline_scope,
    );
    assert_ne!(handle, 0);
    assert_eq!(
        task_set_deadline(deadline_scope, clock_monotonic() + 20_000_000),
        0
    );
    assert_eq!(task_join(handle), 0);
    assert!(DEADLINE_OBSERVED.load(Ordering::SeqCst));

    // Cancellation precedence and the zero deadline remain intact on the pool.
    let deadline_scope2 = 93_005;
    assert_eq!(task_set_deadline(deadline_scope2, 0), 0);
    assert_eq!(task_checkpoint(deadline_scope2), 2);
    assert_eq!(task_cancel(deadline_scope2), 0);
    assert_eq!(task_checkpoint(deadline_scope2), 1);
}

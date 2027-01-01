use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use themis_host_runtime::{
    capability_check, capability_class, capability_derive, capability_grant, capability_revoke,
    clear_module_registry_for_test, clock_monotonic, fnv1a64, init_runtime, log_write_record,
    module_meta_lookup, module_meta_self, module_meta_value, panic_is_trap, panic_line,
    register_capability, register_capability_with_class, register_module_meta, release_capability,
    task_cancel, task_checkpoint, task_join, task_set_deadline, task_spawn, termination_requested,
    write_log_line,
};

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Converts a child entry function into the integer code pointer the ABI
/// `themis_rt_task_spawn` expects.
fn child_entry(entry: extern "C-unwind" fn(i64) -> i64) -> i64 {
    entry as usize as i64
}

static CHILD_ENV_SEEN: AtomicI64 = AtomicI64::new(i64::MIN);
static CHILD_FINISHED: AtomicBool = AtomicBool::new(false);
static CHILD_RELEASE: AtomicBool = AtomicBool::new(false);
static CHILD_CANCEL_OBSERVED: AtomicBool = AtomicBool::new(false);
static CHILD_DEADLINE_OBSERVED: AtomicBool = AtomicBool::new(false);

extern "C-unwind" fn child_ok(env: i64) -> i64 {
    CHILD_ENV_SEEN.store(env, Ordering::SeqCst);
    CHILD_FINISHED.store(true, Ordering::SeqCst);
    0
}

extern "C-unwind" fn child_status(env: i64) -> i64 {
    env
}

extern "C-unwind" fn child_sleep_then_status(env: i64) -> i64 {
    thread::sleep(Duration::from_millis(60));
    CHILD_FINISHED.store(true, Ordering::SeqCst);
    env
}

extern "C-unwind" fn child_panic(_env: i64) -> i64 {
    panic!("deliberate child body panic");
}

extern "C-unwind" fn child_wait_release(_env: i64) -> i64 {
    for _ in 0..500 {
        if CHILD_RELEASE.load(Ordering::SeqCst) {
            return 0;
        }
        thread::sleep(Duration::from_millis(1));
    }
    9
}

extern "C-unwind" fn child_observe_cancel(scope: i64) -> i64 {
    for _ in 0..2000 {
        if task_checkpoint(scope) == 1 {
            CHILD_CANCEL_OBSERVED.store(true, Ordering::SeqCst);
            return 0;
        }
        thread::sleep(Duration::from_millis(1));
    }
    9
}

extern "C-unwind" fn child_observe_deadline(scope: i64) -> i64 {
    for _ in 0..2000 {
        if task_checkpoint(scope) == 2 {
            CHILD_DEADLINE_OBSERVED.store(true, Ordering::SeqCst);
            return 0;
        }
        thread::sleep(Duration::from_millis(1));
    }
    9
}

extern "C" {
    fn themis_rt_init(meta_ptr: i64, meta_len: i64) -> i32;
    fn themis_rt_fini(status: i64) -> i32;
    fn themis_rt_alloc(allocator: i64, size: i64, align: i64) -> i64;
    fn themis_rt_alloc_checked(allocator: i64, size: i64, align: i64) -> i64;
    fn themis_rt_free(allocator: i64, ptr: i64, size: i64, align: i64);
    fn themis_rt_arena_create(scope: i64, size_hint: i64) -> i64;
    fn themis_rt_arena_destroy(handle: i64);
    fn themis_rt_capability_check(handle: i64, rights_mask: i64) -> i32;
    fn themis_rt_capability_class(handle: i64) -> i64;
    fn themis_rt_capability_derive(parent: i64, rights_mask: i64) -> i64;
    fn themis_rt_capability_revoke(handle: i64) -> i32;
    fn themis_rt_panic(record_ptr: i64, record_len: i64);
    fn themis_rt_clock_monotonic() -> i64;
    fn themis_rt_clock_wall() -> i64;
    fn themis_rt_log_write(sink: i64, severity: i64, ptr: i64, len: i64) -> i32;
    fn themis_rt_task_spawn(scope: i64, fn_ptr: i64, env_ptr: i64) -> i64;
    fn themis_rt_task_join(handle: i64) -> i64;
    fn themis_rt_task_cancel(scope: i64) -> i32;
    fn themis_rt_task_checkpoint(scope: i64) -> i32;
    fn themis_rt_task_set_deadline(scope: i64, deadline_ns: i64) -> i32;
    fn themis_rt_module_meta(module_ptr: i64, module_len: i64, out_ptr: i64, out_cap: i64) -> i64;
    fn themis_rt_module_meta_self(out_ptr: i64, out_cap: i64) -> i64;
    fn themis_rt_module_meta_value(field: i64) -> i64;
    fn themis_rt_fs_open(cap: i64, path_ptr: i64, path_len: i64, flags: i64) -> i64;
    fn themis_rt_fs_read(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64;
    fn themis_rt_fs_write(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64;
    fn themis_rt_fs_seek(cap: i64, handle: i64, offset: i64, whence: i64) -> i64;
    fn themis_rt_fs_stat(cap: i64, handle: i64, selector: i64) -> i64;
    fn themis_rt_fs_close(cap: i64, handle: i64) -> i64;
    fn themis_rt_fs_dir_open(cap: i64, path_ptr: i64, path_len: i64) -> i64;
    fn themis_rt_fs_dir_next(cap: i64, handle: i64) -> i64;
    fn themis_rt_fs_dir_create(cap: i64, path_ptr: i64, path_len: i64) -> i64;
    fn themis_rt_fs_dir_remove(cap: i64, path_ptr: i64, path_len: i64, mode: i64) -> i64;
    fn themis_rt_process_init(argc: i64, argv: i64) -> i32;
    fn themis_rt_process_arg_count(cap: i64) -> i64;
    fn themis_rt_process_args(cap: i64, index: i64, out_ptr: i64, out_cap: i64) -> i64;
    fn themis_rt_process_env(
        cap: i64,
        name_ptr: i64,
        name_len: i64,
        out_ptr: i64,
        out_cap: i64,
    ) -> i64;
    fn themis_rt_process_identity(cap: i64, selector: i64) -> i64;
    fn themis_rt_process_terminate(cap: i64, target: i64, signal: i64) -> i32;
    fn themis_rt_random(source: i64, ptr: i64, len: i64) -> i64;
    fn themis_rt_capability_grant(
        symbol_ptr: i64,
        symbol_len: i64,
        boundary_ptr: i64,
        boundary_len: i64,
    ) -> i64;
}

#[test]
fn init_registers_module_meta_and_is_idempotent() {
    let _g = serial();
    let key = b"init.key.alpha";
    let key_ptr = key.as_ptr() as usize as i64;
    let key_len = key.len() as i64;
    unsafe {
        assert_eq!(themis_rt_init(key_ptr, key_len), 0);
        assert_eq!(themis_rt_init(key_ptr, key_len), 0);
        assert_eq!(themis_rt_init(0, key_len), 1);
        assert_eq!(themis_rt_init(key_ptr, -1), 1);
        assert_eq!(themis_rt_init(0, 0), 0);
    }
    assert_eq!(module_meta_lookup(key), Some(key.to_vec()));
    assert_eq!(init_runtime(b""), 0);
}

#[test]
fn fini_returns_status_byte_and_preserves_state() {
    let _g = serial();
    let cap = register_capability(0b101);
    let key = b"fini.key.alpha";
    assert!(register_module_meta(key, b"meta-fini"));
    assert_eq!(unsafe { themis_rt_fini(0x1234) }, 0x34);
    assert_eq!(unsafe { themis_rt_fini(0) }, 0);
    assert_eq!(unsafe { themis_rt_fini(-1) }, 0xFF);
    assert_eq!(capability_check(cap, 0b101), 1);
    assert_eq!(module_meta_lookup(key), Some(b"meta-fini".to_vec()));
    assert!(release_capability(cap));
}

#[test]
fn alloc_default_heap_supports_valid_alignments() {
    let _g = serial();
    for align in [1i64, 2, 4, 8] {
        let ptr = unsafe { themis_rt_alloc(0, 8, align) };
        assert_ne!(ptr, 0);
        unsafe {
            *(ptr as usize as *mut u8) = 0xAB;
            assert_eq!(*(ptr as usize as *const u8), 0xAB);
            themis_rt_free(0, ptr, 8, align);
        }
    }
}

#[test]
fn alloc_rejects_invalid_arguments() {
    let _g = serial();
    // ABI 0.6.0: invalid arguments on the explicit checked path return the
    // closed status -1; an unknown allocator handle returns -3. The implicit
    // generated path fails fast instead of returning 0 (tested out of process
    // by tests/runtime-resources and the native fixtures).
    assert_eq!(unsafe { themis_rt_alloc_checked(0, 8, 3) }, -1);
    assert_eq!(unsafe { themis_rt_alloc_checked(0, 8, 16) }, -1);
    assert_eq!(unsafe { themis_rt_alloc_checked(0, 0, 8) }, -1);
    assert_eq!(unsafe { themis_rt_alloc_checked(0, -1, 8) }, -1);
    assert_eq!(unsafe { themis_rt_alloc_checked(0, i64::MAX, 8) }, -1);
    assert_eq!(unsafe { themis_rt_alloc_checked(0, 8, 0) }, -1);
    assert_eq!(unsafe { themis_rt_alloc_checked(999_999, 8, 8) }, -3);
    unsafe { themis_rt_free(0, 0, 8, 8) };
    unsafe { themis_rt_free(0, 0, -1, 3) };
}

#[test]
fn arena_create_alloc_destroy_lifecycle() {
    let _g = serial();
    let region = unsafe { themis_rt_arena_create(1, 0) };
    let generation = unsafe { themis_rt_arena_create(2, 64) };
    assert_ne!(region, 0);
    assert_ne!(generation, 0);
    assert_eq!(unsafe { themis_rt_arena_create(0, 0) }, 0);
    assert_eq!(unsafe { themis_rt_arena_create(3, 0) }, 0);

    let ptr = unsafe { themis_rt_alloc(region, 16, 8) };
    assert_ne!(ptr, 0);
    unsafe { themis_rt_free(region, ptr, 16, 8) };
    unsafe { themis_rt_arena_destroy(region) };
    assert_eq!(unsafe { themis_rt_alloc_checked(region, 16, 8) }, -3);
    unsafe { themis_rt_arena_destroy(region) };
    unsafe { themis_rt_arena_destroy(generation) };
    unsafe { themis_rt_arena_destroy(999_999) };
}

#[test]
fn capability_check_evaluates_rights_masks() {
    let _g = serial();
    let handle = register_capability(0b1011);
    assert_eq!(unsafe { themis_rt_capability_check(handle, 0b0001) }, 1);
    assert_eq!(unsafe { themis_rt_capability_check(handle, 0b0100) }, 0);
    assert_eq!(unsafe { themis_rt_capability_check(handle, 0) }, 1);
    assert_eq!(unsafe { themis_rt_capability_check(handle, -1) }, 0);
    assert!(release_capability(handle));
    assert_eq!(unsafe { themis_rt_capability_check(handle, 0b0001) }, 0);
    assert_eq!(unsafe { themis_rt_capability_check(999_998, 0) }, 0);
    assert!(!release_capability(handle));
}

#[test]
fn capability_class_reports_closed_class_tags_and_liveness() {
    let _g = serial();
    let filesystem = register_capability_with_class(3, b"filesystem", false);
    let network = register_capability_with_class(7, b"network", false);
    let process = register_capability_with_class(15, b"process_control", true);
    let ffi = register_capability_with_class(15, b"ffi", true);
    let device = register_capability_with_class(15, b"device", true);
    let generic = register_capability_with_class(3, b"generic", false);
    assert_eq!(capability_class(filesystem), 1);
    assert_eq!(capability_class(network), 2);
    assert_eq!(capability_class(process), 3);
    assert_eq!(capability_class(ffi), 4);
    assert_eq!(capability_class(device), 5);
    assert_eq!(capability_class(generic), 0);
    assert_eq!(capability_class(0), -1);
    assert_eq!(capability_class(999_997), -1);
    // The C wrapper agrees with the public API.
    assert_eq!(unsafe { themis_rt_capability_class(filesystem) }, 1);
    assert_eq!(unsafe { themis_rt_capability_class(999_997) }, -1);
    // A revoked capability is no longer live: the class query is -1.
    assert!(release_capability(filesystem));
    assert_eq!(capability_class(filesystem), -1);
    for handle in [network, process, ffi, device, generic] {
        assert!(release_capability(handle));
    }
}

#[test]
fn capability_derive_narrows_rights_and_refuses_widening_and_non_attenuable() {
    let _g = serial();
    let root = register_capability_with_class(3, b"filesystem", false);
    // Narrow to read only: fresh handle, same class, reduced rights mask.
    let read_only = capability_derive(root, 1);
    assert!(read_only > 0 && read_only != root);
    assert_eq!(capability_check(read_only, 1), 1);
    assert_eq!(capability_check(read_only, 2), 0);
    assert_eq!(capability_check(read_only, 3), 0);
    assert_eq!(capability_class(read_only), 1);
    // Widening or asking for a right the parent does not hold is refused.
    assert_eq!(capability_derive(read_only, 2), 0);
    assert_eq!(capability_derive(read_only, 3), 0);
    // An empty or out-of-set mask is refused.
    assert_eq!(capability_derive(root, 0), 0);
    assert_eq!(capability_derive(root, -1), 0);
    assert_eq!(capability_derive(root, 16), 0);
    // Narrowing a derived handle to a subset is allowed.
    let write_only = capability_derive(root, 2);
    assert!(write_only > 0);
    assert_eq!(capability_check(write_only, 2), 1);
    assert_eq!(capability_check(write_only, 1), 0);
    // Non-attenuable root-grant classes are refused even with all rights.
    let process = register_capability_with_class(15, b"process_control", true);
    let ffi = register_capability_with_class(15, b"ffi", true);
    let device = register_capability_with_class(15, b"device", true);
    assert_eq!(capability_derive(process, 15), 0);
    assert_eq!(capability_derive(process, 1), 0);
    assert_eq!(capability_derive(ffi, 1), 0);
    assert_eq!(capability_derive(device, 1), 0);
    // A network capability can be narrowed with the call right.
    let network = register_capability_with_class(7, b"network", false);
    let call_only = capability_derive(network, 4);
    assert!(call_only > 0);
    assert_eq!(capability_class(call_only), 2);
    assert_eq!(capability_check(call_only, 4), 1);
    assert_eq!(capability_check(call_only, 8), 0);
    // Unknown and zero parents are refused.
    assert_eq!(capability_derive(0, 1), 0);
    assert_eq!(capability_derive(999_996, 1), 0);
    // The C wrapper agrees with the public API.
    let wrapped = unsafe { themis_rt_capability_derive(root, 1) };
    assert!(wrapped > 0);
    assert_eq!(capability_check(wrapped, 1), 1);
    for handle in [
        root, read_only, write_only, process, ffi, device, network, call_only, wrapped,
    ] {
        assert!(release_capability(handle));
    }
}

#[test]
fn capability_revoke_marks_handles_dead_and_is_idempotent() {
    let _g = serial();
    let root = register_capability_with_class(3, b"filesystem", false);
    let derived = capability_derive(root, 1);
    assert!(derived > 0);
    assert_eq!(capability_check(derived, 1), 1);
    // Revoking the derived handle kills only the derived handle; the parent
    // stays live.
    assert_eq!(capability_revoke(derived), 0);
    assert_eq!(capability_check(derived, 1), 0);
    assert_eq!(capability_class(derived), -1);
    assert_eq!(capability_check(root, 3), 1);
    // A second revoke of the same handle reports not-live (1).
    assert_eq!(capability_revoke(derived), 1);
    // Zero, unknown and non-capability handles are not revoked.
    assert_eq!(capability_revoke(0), 1);
    assert_eq!(capability_revoke(999_995), 1);
    let arena = themis_host_runtime::arena_create(1, 0);
    assert!(arena > 0);
    assert_eq!(capability_revoke(arena), 1);
    themis_host_runtime::arena_destroy(arena);
    // Revoking a root grant handle kills it and makes the grant lookup fail
    // closed (0) while the grant record still exists.
    assert_eq!(capability_revoke(root), 0);
    assert_eq!(capability_check(root, 3), 0);
    assert_eq!(capability_revoke(root), 1);
    // The C wrapper agrees with the public API.
    let second = register_capability_with_class(1, b"filesystem", false);
    assert_eq!(unsafe { themis_rt_capability_revoke(second) }, 0);
    assert_eq!(unsafe { themis_rt_capability_revoke(second) }, 1);
}

#[test]
fn clock_monotonic_is_non_decreasing() {
    let _g = serial();
    let mut previous = 0i64;
    for _ in 0..100 {
        let now = unsafe { themis_rt_clock_monotonic() };
        assert!(now >= previous);
        previous = now;
    }
}

#[test]
fn clock_wall_is_positive() {
    let _g = serial();
    assert!(unsafe { themis_rt_clock_wall() } > 0);
}

#[test]
fn log_write_validates_inputs() {
    let _g = serial();
    let payload = b"hello-log";
    let ptr = payload.as_ptr() as usize as i64;
    let len = payload.len() as i64;
    assert_eq!(unsafe { themis_rt_log_write(0, 0, 0, 0) }, 0);
    assert_eq!(unsafe { themis_rt_log_write(0, 3, ptr, len) }, 0);
    assert_ne!(unsafe { themis_rt_log_write(0, 0, 0, 4) }, 0);
    assert_ne!(unsafe { themis_rt_log_write(0, 0, ptr, -1) }, 0);
    assert_ne!(unsafe { themis_rt_log_write(1, 0, ptr, len) }, 0);
}

#[test]
fn log_line_helpers_format_records() {
    let _g = serial();
    let mut buffer = Vec::new();
    write_log_line(&mut buffer, b"payload").unwrap();
    assert_eq!(buffer, b"payload\n".to_vec());
    assert_eq!(log_write_record(0, 7, b"payload"), 0);
    assert_eq!(log_write_record(1, 0, b"payload"), 1);
}

#[test]
fn task_spawn_requires_positive_scope_and_gives_distinct_handles() {
    let _g = serial();
    let entry = child_entry(child_ok);
    assert_eq!(unsafe { themis_rt_task_spawn(0, entry, 0) }, 0);
    assert_eq!(unsafe { themis_rt_task_spawn(-1, entry, 0) }, 0);
    // A null or negative code pointer is refused rather than launched (ABI
    // UB-10; valid code addresses are positive on the supported targets).
    assert_eq!(unsafe { themis_rt_task_spawn(70001, 0, 0) }, 0);
    assert_eq!(unsafe { themis_rt_task_spawn(70001, -1, 0) }, 0);
    let a = unsafe { themis_rt_task_spawn(70001, entry, 42) };
    let b = unsafe { themis_rt_task_spawn(70001, entry, 43) };
    assert_ne!(a, 0);
    assert_ne!(b, 0);
    assert_ne!(a, b);
    assert_eq!(unsafe { themis_rt_task_join(a) }, 0);
    assert_eq!(unsafe { themis_rt_task_join(b) }, 0);
    let c = task_spawn(70001, entry, 44);
    assert_ne!(c, 0);
    assert_eq!(task_join(c), 0);
}

#[test]
fn task_join_reports_status_and_rejects_other_handles() {
    let _g = serial();
    let handle = unsafe { themis_rt_task_spawn(70002, child_entry(child_status), 7) };
    assert_ne!(handle, 0);
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 7);
    // Join is idempotent and keeps returning the propagated child status.
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 7);
    assert_eq!(unsafe { themis_rt_task_join(999_997) }, -1);
    let arena = unsafe { themis_rt_arena_create(1, 0) };
    assert_eq!(unsafe { themis_rt_task_join(arena) }, -1);
    unsafe { themis_rt_arena_destroy(arena) };
    assert_eq!(task_join(999_996), -1);
}

#[test]
fn task_join_waits_for_child_and_passes_env_ptr() {
    let _g = serial();
    CHILD_FINISHED.store(false, Ordering::SeqCst);
    let started = Instant::now();
    let handle = unsafe { themis_rt_task_spawn(70005, child_entry(child_sleep_then_status), 13) };
    assert_ne!(handle, 0);
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 13);
    assert!(
        started.elapsed() >= Duration::from_millis(40),
        "join returned before the child body finished"
    );
    assert!(CHILD_FINISHED.load(Ordering::SeqCst));

    CHILD_ENV_SEEN.store(i64::MIN, Ordering::SeqCst);
    let env_handle = unsafe { themis_rt_task_spawn(70005, child_entry(child_ok), 987_654) };
    assert_eq!(unsafe { themis_rt_task_join(env_handle) }, 0);
    assert_eq!(CHILD_ENV_SEEN.load(Ordering::SeqCst), 987_654);
}

#[test]
fn task_children_execute_on_real_threads() {
    let _g = serial();
    CHILD_RELEASE.store(false, Ordering::SeqCst);
    let handle = unsafe { themis_rt_task_spawn(70006, child_entry(child_wait_release), 0) };
    assert_ne!(handle, 0);
    // If spawn ran the body inline this store would never be observed before
    // the child timed out and reported failure status 9.
    CHILD_RELEASE.store(true, Ordering::SeqCst);
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 0);
}

#[test]
fn task_join_is_safe_for_concurrent_joiners() {
    let _g = serial();
    let handle = unsafe { themis_rt_task_spawn(70014, child_entry(child_sleep_then_status), 21) };
    assert_ne!(handle, 0);
    let first = thread::spawn(move || task_join(handle));
    let second = thread::spawn(move || task_join(handle));
    assert_eq!(first.join().expect("first joiner thread"), 21);
    assert_eq!(second.join().expect("second joiner thread"), 21);
    // The completion cell keeps the status for later idempotent joins.
    assert_eq!(task_join(handle), 21);
}

#[test]
fn task_child_panic_is_reported_as_failure_status() {
    let _g = serial();
    let handle = unsafe { themis_rt_task_spawn(70007, child_entry(child_panic), 0) };
    assert_ne!(handle, 0);
    assert_eq!(unsafe { themis_rt_task_join(handle) }, -2);
}

#[test]
fn task_checkpoint_and_cancel_state_machine() {
    let _g = serial();
    let scope = 70003;
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 0);
    assert_eq!(
        unsafe { themis_rt_task_set_deadline(scope, clock_monotonic() + 10_000_000_000) },
        0
    );
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 0);
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    // Cancellation takes precedence over the deadline.
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 1);
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(unsafe { themis_rt_task_cancel(0) }, 1);
    assert_eq!(unsafe { themis_rt_task_cancel(-5) }, 1);
    assert_eq!(task_checkpoint(0), 0);
    assert_eq!(task_cancel(0), 1);
}

#[test]
fn task_deadline_setter_expires_at_checkpoint() {
    let _g = serial();
    // A zero deadline is already reached.
    assert_eq!(unsafe { themis_rt_task_set_deadline(70008, 0) }, 0);
    assert_eq!(unsafe { themis_rt_task_checkpoint(70008) }, 2);

    // A future deadline is normal until the monotonic clock reaches it.
    let scope = 70009;
    let deadline = clock_monotonic() + 40_000_000;
    assert_eq!(unsafe { themis_rt_task_set_deadline(scope, deadline) }, 0);
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 0);
    thread::sleep(Duration::from_millis(80));
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 2);

    // Setting a later deadline replaces the earlier one.
    assert_eq!(
        unsafe { themis_rt_task_set_deadline(scope, clock_monotonic() + 10_000_000_000) },
        0
    );
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 0);

    // Invalid setter arguments are refused and leave no deadline behind.
    assert_eq!(unsafe { themis_rt_task_set_deadline(0, 1) }, 1);
    assert_eq!(unsafe { themis_rt_task_set_deadline(-3, 1) }, 1);
    assert_eq!(unsafe { themis_rt_task_set_deadline(70010, -1) }, 1);
    assert_eq!(unsafe { themis_rt_task_checkpoint(70010) }, 0);
    assert_eq!(task_set_deadline(70011, 5), 0);
    assert_eq!(task_checkpoint(70011), 2);
}

#[test]
fn task_child_observes_cancellation_and_deadline() {
    let _g = serial();
    CHILD_CANCEL_OBSERVED.store(false, Ordering::SeqCst);
    let cancel_scope = 70012;
    let handle = unsafe {
        themis_rt_task_spawn(
            cancel_scope,
            child_entry(child_observe_cancel),
            cancel_scope,
        )
    };
    assert_ne!(handle, 0);
    assert_eq!(unsafe { themis_rt_task_cancel(cancel_scope) }, 0);
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 0);
    assert!(CHILD_CANCEL_OBSERVED.load(Ordering::SeqCst));

    CHILD_DEADLINE_OBSERVED.store(false, Ordering::SeqCst);
    let deadline_scope = 70013;
    let handle = unsafe {
        themis_rt_task_spawn(
            deadline_scope,
            child_entry(child_observe_deadline),
            deadline_scope,
        )
    };
    assert_ne!(handle, 0);
    assert_eq!(
        unsafe { themis_rt_task_set_deadline(deadline_scope, clock_monotonic() + 20_000_000) },
        0
    );
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 0);
    assert!(CHILD_DEADLINE_OBSERVED.load(Ordering::SeqCst));
}

#[test]
fn task_spawn_on_cancelled_scope_is_refused() {
    let _g = serial();
    let scope = 70004;
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(
        unsafe { themis_rt_task_spawn(scope, child_entry(child_ok), 0) },
        0
    );
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 1);
}

#[test]
fn module_meta_handles_lookup_and_output_buffers() {
    let _g = serial();
    let key = b"module.meta.key";
    let meta = b"module-metadata-value";
    assert!(register_module_meta(key, meta));
    assert!(!register_module_meta(key, meta));
    let key_ptr = key.as_ptr() as usize as i64;
    let key_len = key.len() as i64;

    let mut exact = vec![0u8; meta.len()];
    let n = unsafe {
        themis_rt_module_meta(
            key_ptr,
            key_len,
            exact.as_mut_ptr() as usize as i64,
            exact.len() as i64,
        )
    };
    assert_eq!(n, meta.len() as i64);
    assert_eq!(exact, meta.to_vec());

    let mut large = vec![0u8; meta.len() + 8];
    let n = unsafe {
        themis_rt_module_meta(
            key_ptr,
            key_len,
            large.as_mut_ptr() as usize as i64,
            large.len() as i64,
        )
    };
    assert_eq!(n, meta.len() as i64);
    assert_eq!(&large[..meta.len()], meta);

    let mut small = vec![0xAAu8; 4];
    let n = unsafe {
        themis_rt_module_meta(
            key_ptr,
            key_len,
            small.as_mut_ptr() as usize as i64,
            small.len() as i64,
        )
    };
    assert_eq!(n, 0);
    assert_eq!(small, vec![0xAAu8; 4]);

    let mut unknown_buf = [0u8; 8];
    let unknown = b"unknown.module";
    let n = unsafe {
        themis_rt_module_meta(
            unknown.as_ptr() as usize as i64,
            unknown.len() as i64,
            unknown_buf.as_mut_ptr() as usize as i64,
            unknown_buf.len() as i64,
        )
    };
    assert_eq!(n, 0);

    let n = unsafe { themis_rt_module_meta(0, key_len, exact.as_mut_ptr() as usize as i64, 64) };
    assert_eq!(n, 0);
    let n = unsafe { themis_rt_module_meta(key_ptr, key_len, 0, 64) };
    assert_eq!(n, 0);

    let init_key = b"init.module.registered";
    assert_eq!(
        unsafe { themis_rt_init(init_key.as_ptr() as usize as i64, init_key.len() as i64,) },
        0
    );
    let mut out = vec![0u8; init_key.len()];
    let n = unsafe {
        themis_rt_module_meta(
            init_key.as_ptr() as usize as i64,
            init_key.len() as i64,
            out.as_mut_ptr() as usize as i64,
            out.len() as i64,
        )
    };
    assert_eq!(n, init_key.len() as i64);
    assert_eq!(out, init_key.to_vec());
}

#[test]
fn panic_helpers_format_lines_and_detect_trap() {
    let _g = serial();
    assert_eq!(panic_line(b""), b"themis-runtime-check: \n".to_vec());
    assert_eq!(
        panic_line(b"boom"),
        b"themis-runtime-check: boom\n".to_vec()
    );
    assert!(panic_is_trap(b"kind=assert;failure_behavior=trap;reason=x"));
    assert!(!panic_is_trap(b"failure_behavior=recover;"));
    assert!(!panic_is_trap(b""));

    let panic_fn: unsafe extern "C" fn(i64, i64) = themis_rt_panic;
    assert_ne!(panic_fn as usize, 0);
}

#[test]
fn module_registry_can_be_cleared_for_tests() {
    let _g = serial();
    let key = b"clear.registry.key";
    assert!(register_module_meta(key, b"meta"));
    assert!(module_meta_lookup(key).is_some());
    clear_module_registry_for_test();
    assert!(module_meta_lookup(key).is_none());
    assert!(register_module_meta(key, b"meta"));
    assert!(module_meta_lookup(key).is_some());
}

#[test]
fn task_scopes_are_independent() {
    let _g = serial();
    let scope_a = 80001;
    let scope_b = 80002;
    let entry = child_entry(child_ok);
    let a = unsafe { themis_rt_task_spawn(scope_a, entry, 0) };
    let b = unsafe { themis_rt_task_spawn(scope_b, entry, 0) };
    assert_ne!(a, 0);
    assert_ne!(b, 0);
    assert_eq!(unsafe { themis_rt_task_join(a) }, 0);
    assert_eq!(unsafe { themis_rt_task_join(b) }, 0);
    assert_eq!(unsafe { themis_rt_task_cancel(scope_a) }, 0);
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope_a) }, 1);
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope_b) }, 0);
    let c = unsafe { themis_rt_task_spawn(scope_b, entry, 0) };
    assert_ne!(c, 0);
    assert_eq!(unsafe { themis_rt_task_join(c) }, 0);
    assert_eq!(unsafe { themis_rt_task_spawn(scope_a, entry, 0) }, 0);
}

const SAMPLE_META: &[u8] = br#"{"abi_profile_version":"0.0.1","export_table":{"exports":[{"export_name":"a","kind":"fn","native_symbol":"themis_pkg","symbol_id":"f0","version":1},{"export_name":"b","kind":"fn","native_symbol":"themis_pkg__b","symbol_id":"f1","version":1}],"schema_version":"0.0.7"},"generation_id":"g-1","module_id":"std.test.introspect","record_kind":"module_meta","schema_version":"1.0"}"#;

#[test]
fn fnv1a64_matches_reference_vectors() {
    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn module_meta_self_copies_current_record_and_handles_buffers() {
    let _g = serial();
    clear_module_registry_for_test();
    assert_eq!(module_meta_self(0, 0), 0);
    let _ = init_runtime(SAMPLE_META);

    let mut exact = vec![0u8; SAMPLE_META.len()];
    let n = module_meta_self(exact.as_mut_ptr() as usize as i64, exact.len() as i64);
    assert_eq!(n, SAMPLE_META.len() as i64);
    assert_eq!(exact, SAMPLE_META.to_vec());

    let mut small = vec![0xAAu8; 4];
    let n = module_meta_self(small.as_mut_ptr() as usize as i64, small.len() as i64);
    assert_eq!(n, 0);
    assert_eq!(small, vec![0xAAu8; 4]);

    let mut buffer = vec![0u8; SAMPLE_META.len() + 8];
    assert_eq!(module_meta_self(0, buffer.len() as i64), 0);
    assert_eq!(module_meta_self(buffer.as_mut_ptr() as usize as i64, -1), 0);
    clear_module_registry_for_test();
    assert_eq!(module_meta_self(0, 0), 0);
}

#[test]
fn module_meta_value_reads_string_export_and_length_fields() {
    let _g = serial();
    clear_module_registry_for_test();
    let _ = init_runtime(SAMPLE_META);
    assert_eq!(module_meta_value(1), fnv1a64(b"std.test.introspect") as i64);
    assert_eq!(module_meta_value(2), fnv1a64(b"g-1") as i64);
    assert_eq!(module_meta_value(3), 2);
    assert_eq!(module_meta_value(4), SAMPLE_META.len() as i64);
    clear_module_registry_for_test();
}

#[test]
fn module_meta_value_unknown_field_and_no_module_return_minus_one() {
    let _g = serial();
    clear_module_registry_for_test();
    for field in [-1i64, 0, 1, 2, 3, 4, 5, 99] {
        assert_eq!(module_meta_value(field), -1, "field {field}");
        assert_eq!(
            unsafe { themis_rt_module_meta_value(field) },
            -1,
            "extern field {field}"
        );
    }
    let _ = init_runtime(SAMPLE_META);
    assert_eq!(module_meta_value(0), -1);
    assert_eq!(module_meta_value(-1), -1);
    assert_eq!(module_meta_value(5), -1);
    clear_module_registry_for_test();
}

#[test]
fn module_meta_value_ignores_nested_keys_and_handles_escapes() {
    let _g = serial();
    clear_module_registry_for_test();
    let meta = br#"{"generation_id":"g\"q\\z","module_id":"top","nested":{"exports":[1,2,3],"module_id":"spoof"},"export_table":{"exports":[{"export_name":"}{\\\"x"},{"export_name":"b]}"}],"nested":{"exports":[9,9,9]}}}"#;
    let _ = init_runtime(meta);
    assert_eq!(module_meta_value(1), fnv1a64(b"top") as i64);
    assert_eq!(module_meta_value(2), fnv1a64(b"g\"q\\z") as i64);
    assert_eq!(module_meta_value(3), 2);
    assert_eq!(module_meta_value(4), meta.len() as i64);
    clear_module_registry_for_test();
}

#[test]
fn module_meta_value_is_robust_on_malformed_metadata() {
    let _g = serial();
    clear_module_registry_for_test();
    for meta in [
        &b"not json at all"[..],
        br#"{"module_id":"std.test.introspect""#,
        br#"[1,2,3]"#,
        br#"{"module_id":7,"export_table":[]}"#,
        &b""[..],
    ] {
        if !meta.is_empty() {
            let _ = init_runtime(meta);
            assert_eq!(module_meta_value(1), -1);
            assert_eq!(module_meta_value(2), -1);
            assert_eq!(module_meta_value(3), -1);
        }
    }
    // Valid JSON with the right key but a non-array `exports` value: field 3
    // fails soft while field 1 still reads the string `module_id`.
    let _ = init_runtime(br#"{"module_id":"m","export_table":{"exports":"nope"}}"#);
    assert_eq!(module_meta_value(1), fnv1a64(b"m") as i64);
    assert_eq!(module_meta_value(3), -1);
    clear_module_registry_for_test();
    assert_eq!(module_meta_value(4), -1);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
static TMP_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Temp directory under `std::env::temp_dir()` with a unique name; removed
/// best-effort on drop. Tests never write inside the repository or home.
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
struct TempDir {
    path: std::path::PathBuf,
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
impl TempDir {
    fn new(tag: &str) -> Self {
        let counter = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-host-rt-{}-{}-{}",
            std::process::id(),
            tag,
            counter
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        TempDir { path }
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn ptr_i64(bytes: &[u8]) -> i64 {
    bytes.as_ptr() as usize as i64
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn meta_with_grants(grants: &[(&str, &str, &str, bool)]) -> Vec<u8> {
    let items: Vec<String> = grants
        .iter()
        .map(|(symbol, boundary, class, audit)| {
            format!(
                "{{\"capability_symbol_id\":\"{}\",\"boundary\":\"{}\",\"class\":\"{}\",\"audit\":{}}}",
                symbol, boundary, class, audit
            )
        })
        .collect();
    format!(
        "{{\"module_id\":\"wp23.test\",\"generation_id\":\"g1\",\"entry_grants\":[{}]}}",
        items.join(",")
    )
    .into_bytes()
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn init_with_grants(grants: &[(&str, &str, &str, bool)]) {
    let meta = meta_with_grants(grants);
    assert_eq!(init_runtime(&meta), 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn filesystem_cap() -> i64 {
    init_with_grants(&[("filesystem_cap", "main", "filesystem", false)]);
    let handle = capability_grant(b"filesystem_cap", b"main");
    assert!(handle > 0);
    handle
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn process_control_cap() -> i64 {
    init_with_grants(&[("process_cap", "main", "process_control", true)]);
    let handle = capability_grant(b"process_cap", b"main");
    assert!(handle > 0);
    handle
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn fs_open_path(cap: i64, path: &[u8], flags: i64) -> i64 {
    unsafe { themis_rt_fs_open(cap, ptr_i64(path), path.len() as i64, flags) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn fs_dir_open_path(cap: i64, path: &[u8]) -> i64 {
    unsafe { themis_rt_fs_dir_open(cap, ptr_i64(path), path.len() as i64) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn fs_dir_create_path(cap: i64, path: &[u8]) -> i64 {
    unsafe { themis_rt_fs_dir_create(cap, ptr_i64(path), path.len() as i64) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn fs_dir_remove_path(cap: i64, path: &[u8], mode: i64) -> i64 {
    unsafe { themis_rt_fs_dir_remove(cap, ptr_i64(path), path.len() as i64, mode) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn process_env_raw(cap: i64, name: &[u8], out_ptr: i64, out_cap: i64) -> i64 {
    unsafe { themis_rt_process_env(cap, ptr_i64(name), name.len() as i64, out_ptr, out_cap) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fs_open_write_seek_read_stat_close_roundtrip() {
    let _g = serial();
    let tmp = TempDir::new("fsrt");
    let cap = filesystem_cap();
    assert_eq!(capability_check(cap, 3), 1);
    assert_eq!(capability_check(cap, 4), 0);

    let file_path = tmp.path().join("wp23_file.tmp");
    let path = file_path.to_str().unwrap().as_bytes();
    let handle = fs_open_path(cap, path, 1 | 2 | 4 | 8);
    assert!(handle > 0);

    let payload = b"themis";
    let written =
        unsafe { themis_rt_fs_write(cap, handle, ptr_i64(payload), payload.len() as i64) };
    assert_eq!(written, 6);

    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, 0, 0) }, 0);
    let mut buf = [0u8; 6];
    let read = unsafe {
        themis_rt_fs_read(
            cap,
            handle,
            buf.as_mut_ptr() as usize as i64,
            buf.len() as i64,
        )
    };
    assert_eq!(read, 6);
    assert_eq!(&buf, payload);

    assert_eq!(unsafe { themis_rt_fs_stat(cap, handle, 1) }, 1);
    assert_eq!(unsafe { themis_rt_fs_stat(cap, handle, 2) }, 6);
    assert!(unsafe { themis_rt_fs_stat(cap, handle, 3) } > 0);
    assert_ne!(unsafe { themis_rt_fs_stat(cap, handle, 4) } & 0o170000, 0);
    // Selector 5 (name length) is directory-entry-token only.
    assert_eq!(unsafe { themis_rt_fs_stat(cap, handle, 5) }, -4);
    assert_eq!(unsafe { themis_rt_fs_stat(cap, handle, 6) }, -4);
    assert_eq!(unsafe { themis_rt_fs_stat(cap, handle, 9) }, -4);

    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, -5);
    assert_eq!(unsafe { themis_rt_fs_read(cap, handle, 0, 0) }, -5);
    assert!(file_path.exists());
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fs_open_invalid_flags_and_absent_paths() {
    let _g = serial();
    let tmp = TempDir::new("fsbad");
    let cap = filesystem_cap();

    assert_eq!(fs_open_path(cap, b"", 1), -1);
    assert_eq!(fs_open_path(cap, b"a\0b", 1), -1);
    assert_eq!(fs_open_path(cap, b"wp23_missing.tmp", 1), -2);
    let file_path = tmp.path().join("wp23_file.tmp");
    let path = file_path.to_str().unwrap().as_bytes();
    assert_eq!(fs_open_path(cap, path, 16), -4);
    assert_eq!(fs_open_path(cap, path, -1), -4);
    // Null pointer with a positive length is an invalid path.
    assert_eq!(unsafe { themis_rt_fs_open(cap, 0, 4, 1) }, -1);
    assert_eq!(unsafe { themis_rt_fs_dir_open(cap, 0, 4) }, -1);
    assert_eq!(unsafe { themis_rt_fs_dir_create(cap, 0, 4) }, -1);
    assert_eq!(unsafe { themis_rt_fs_dir_remove(cap, 0, 4, 0) }, -1);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fs_write_on_readonly_handle_maps_fs04_and_rights_are_enforced() {
    let _g = serial();
    let tmp = TempDir::new("fsro");
    let cap = filesystem_cap();

    let file_path = tmp.path().join("readonly.tmp");
    let path = file_path.to_str().unwrap().as_bytes();
    std::fs::write(&file_path, b"data").unwrap();
    let handle = fs_open_path(cap, path, 1);
    assert!(handle > 0);
    let payload = b"x";
    let written =
        unsafe { themis_rt_fs_write(cap, handle, ptr_i64(payload), payload.len() as i64) };
    assert_eq!(written, -4);

    // Attenuated read-only filesystem capability refuses write-class ops -3.
    let read_only = register_capability_with_class(1, b"filesystem", false);
    let refused_write = unsafe { themis_rt_fs_write(cap, handle, 0, 0) };
    assert_eq!(refused_write, 0);
    let refused_write =
        unsafe { themis_rt_fs_write(read_only, handle, ptr_i64(payload), payload.len() as i64) };
    assert_eq!(refused_write, -3);
    let mut buf = [0u8; 4];
    assert_eq!(
        unsafe {
            themis_rt_fs_seek(cap, handle, 0, 0);
            themis_rt_fs_read(
                read_only,
                handle,
                buf.as_mut_ptr() as usize as i64,
                buf.len() as i64,
            )
        },
        4
    );
    assert_eq!(buf, *b"data");
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);

    // Wrong capability class is refused -3.
    let process_cap = register_capability_with_class(15, b"process_control", true);
    assert_eq!(fs_open_path(process_cap, path, 1), -3);
    assert_eq!(fs_open_path(0, path, 1), -3);
    assert_eq!(fs_open_path(999_999, path, 1), -3);
    assert_eq!(fs_dir_create_path(read_only, path), -3);
    assert_eq!(fs_dir_remove_path(read_only, path, 0), -3);
    // Read-only filesystem capability may open a directory for reading.
    let dir_bytes = tmp.path().to_str().unwrap().as_bytes();
    let dir_handle = fs_dir_open_path(read_only, dir_bytes);
    assert!(dir_handle > 0);
    assert_eq!(unsafe { themis_rt_fs_close(cap, dir_handle) }, 0);
    // A filesystem capability with no rights refuses both read and write ops.
    let no_rights = register_capability_with_class(0, b"filesystem", false);
    assert_eq!(fs_dir_open_path(no_rights, dir_bytes), -3);
    assert_eq!(fs_dir_create_path(no_rights, path), -3);
    assert_eq!(fs_dir_remove_path(no_rights, path, 0), -3);
    // `fs_open` checks the class only (ABI row names no right); the returned
    // handle exists but every right-bearing operation is refused -3.
    let opened = fs_open_path(no_rights, path, 1);
    assert!(opened > 0);
    assert_eq!(unsafe { themis_rt_fs_read(no_rights, opened, 0, 0) }, -3);
    assert_eq!(
        unsafe { themis_rt_fs_write(no_rights, opened, ptr_i64(b"x"), 1) },
        -3
    );
    assert_eq!(unsafe { themis_rt_fs_close(no_rights, opened) }, 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fs_seek_whence_bounds_and_closed_handle_refusals() {
    let _g = serial();
    let tmp = TempDir::new("fsseek");
    let cap = filesystem_cap();

    let file_path = tmp.path().join("seek.tmp");
    let path = file_path.to_str().unwrap().as_bytes();
    let handle = fs_open_path(cap, path, 1 | 2 | 4 | 8);
    assert!(handle > 0);
    let payload = b"abc";
    assert_eq!(
        unsafe { themis_rt_fs_write(cap, handle, ptr_i64(payload), payload.len() as i64) },
        3
    );
    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, 0, 2) }, 3);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, -3, 2) }, 0);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, 1, 1) }, 1);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, 0, 3) }, -4);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, -1, 0) }, -4);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, -100, 1) }, -4);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, 999_999, 0, 0) }, -5);
    assert_eq!(unsafe { themis_rt_fs_write(cap, 999_999, 0, 0) }, -5);
    assert_eq!(unsafe { themis_rt_fs_read(cap, 999_999, 0, 0) }, -5);
    assert_eq!(unsafe { themis_rt_fs_stat(cap, 999_999, 1) }, -5);

    let dir_path = tmp.path().to_str().unwrap().as_bytes();
    let dir_handle = fs_dir_open_path(cap, dir_path);
    assert!(dir_handle > 0);
    // Directory handle passed to file-only operations is a kind mismatch -6.
    assert_eq!(unsafe { themis_rt_fs_read(cap, dir_handle, 0, 0) }, -6);
    assert_eq!(unsafe { themis_rt_fs_write(cap, dir_handle, 0, 0) }, -6);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, dir_handle, 0, 0) }, -6);
    assert_eq!(unsafe { themis_rt_fs_stat(cap, dir_handle, 1) }, -6);
    assert_eq!(unsafe { themis_rt_fs_dir_next(cap, handle) }, -6);
    assert_eq!(unsafe { themis_rt_fs_close(cap, dir_handle) }, 0);

    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);
    assert_eq!(unsafe { themis_rt_fs_seek(cap, handle, 0, 0) }, -5);
    // Unknown handle close is -5; a capability handle is not a closable handle.
    assert_eq!(unsafe { themis_rt_fs_close(cap, 999_999) }, -5);
    assert_eq!(unsafe { themis_rt_fs_close(cap, cap) }, -5);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fs_dir_create_list_stat_remove_lifecycle() {
    let _g = serial();
    let tmp = TempDir::new("fsdir");
    let cap = filesystem_cap();

    let dir = tmp.path().join("wp23dir");
    let dir_path = dir.to_str().unwrap().as_bytes().to_vec();
    assert_eq!(fs_dir_create_path(cap, &dir_path), 0);
    assert_eq!(fs_dir_create_path(cap, &dir_path), -4);
    assert_eq!(fs_dir_create_path(cap, b""), -1);
    assert_eq!(
        fs_dir_create_path(
            cap,
            tmp.path()
                .join("missing")
                .join("x")
                .to_str()
                .unwrap()
                .as_bytes()
        ),
        -2
    );

    std::fs::write(dir.join("a.tmp"), b"abc").unwrap();
    std::fs::write(dir.join("b.tmp"), b"de").unwrap();

    let dir_handle = fs_dir_open_path(cap, &dir_path);
    assert!(dir_handle > 0);

    let mut tokens = Vec::new();
    loop {
        let token = unsafe { themis_rt_fs_dir_next(cap, dir_handle) };
        assert!(token >= 0);
        if token == 0 {
            break;
        }
        tokens.push(token);
    }
    assert_eq!(tokens.len(), 2);
    assert_eq!(unsafe { themis_rt_fs_dir_next(cap, dir_handle) }, 0);

    let mut sizes = Vec::new();
    for token in &tokens {
        assert_eq!(unsafe { themis_rt_fs_stat(cap, *token, 1) }, 1);
        sizes.push(unsafe { themis_rt_fs_stat(cap, *token, 2) });
        assert!(unsafe { themis_rt_fs_stat(cap, *token, 3) } > 0);
        assert_ne!(unsafe { themis_rt_fs_stat(cap, *token, 4) } & 0o170000, 0);
        assert_eq!(unsafe { themis_rt_fs_stat(cap, *token, 5) }, 5);
    }
    sizes.sort();
    assert_eq!(sizes, vec![2, 3]);
    assert_eq!(unsafe { themis_rt_fs_close(cap, dir_handle) }, 0);
    assert_eq!(unsafe { themis_rt_fs_close(cap, dir_handle) }, -5);
    assert_eq!(unsafe { themis_rt_fs_dir_next(cap, dir_handle) }, -5);

    // Entry tokens are closable and a closed token reports -5.
    let token = tokens[0];
    assert_eq!(unsafe { themis_rt_fs_close(cap, token) }, 0);
    assert_eq!(unsafe { themis_rt_fs_close(cap, token) }, -5);
    assert_eq!(unsafe { themis_rt_fs_stat(cap, token, 1) }, -5);
    assert_eq!(unsafe { themis_rt_fs_close(cap, tokens[1]) }, 0);

    assert_eq!(fs_dir_remove_path(cap, &dir_path, 0), -4);
    assert_eq!(fs_dir_remove_path(cap, &dir_path, 2), -4);
    for name in [b"a.tmp".as_slice(), b"b.tmp".as_slice()] {
        let file_path = dir.join(std::str::from_utf8(name).unwrap());
        let bytes = file_path.to_str().unwrap().as_bytes().to_vec();
        assert_eq!(fs_dir_remove_path(cap, &bytes, 1), 0);
        assert_eq!(fs_dir_remove_path(cap, &bytes, 1), -2);
    }
    assert_eq!(fs_dir_remove_path(cap, &dir_path, 0), 0);
    assert_eq!(fs_dir_remove_path(cap, &dir_path, 0), -2);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fs_dir_kind_mismatches_and_invalid_paths() {
    let _g = serial();
    let tmp = TempDir::new("fsdirmm");
    let cap = filesystem_cap();

    let file_path = tmp.path().join("plain.tmp");
    std::fs::write(&file_path, b"x").unwrap();
    let file_bytes = file_path.to_str().unwrap().as_bytes().to_vec();
    let dir_bytes = tmp.path().to_str().unwrap().as_bytes().to_vec();

    assert_eq!(fs_dir_open_path(cap, &file_bytes), -6);
    assert_eq!(fs_dir_open_path(cap, b""), -1);
    assert_eq!(fs_dir_open_path(cap, b"wp23_missing_dir"), -2);
    assert_eq!(fs_dir_open_path(cap, b"n\0ul"), -1);

    assert_eq!(fs_dir_remove_path(cap, &file_bytes, 0), -6);
    assert_eq!(fs_dir_remove_path(cap, &dir_bytes, 1), -6);
    assert_eq!(fs_dir_remove_path(cap, &file_bytes, 1), 0);

    let dir = tmp.path().join("empty_dir");
    std::fs::create_dir(&dir).unwrap();
    let empty = dir.to_str().unwrap().as_bytes().to_vec();
    let handle = fs_dir_open_path(cap, &empty);
    assert!(handle > 0);
    assert_eq!(unsafe { themis_rt_fs_dir_next(cap, handle) }, 0);
    assert_eq!(unsafe { themis_rt_fs_dir_next(cap, handle) }, 0);
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn process_init_refuses_negative_argc_and_null_argv() {
    let _g = serial();
    assert_eq!(unsafe { themis_rt_process_init(-1, 0) }, 1);
    assert_eq!(unsafe { themis_rt_process_init(1, 0) }, 1);
    assert_eq!(unsafe { themis_rt_process_init(2, -5) }, 1);
    assert_eq!(unsafe { themis_rt_process_init(4097, 1) }, 1);
    assert_eq!(unsafe { themis_rt_process_init(0, 0) }, 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn process_snapshot_args_roundtrip_and_queries() {
    let _g = serial();
    let cap = process_control_cap();

    let arg0 = b"stdlib-fixture\0";
    let arg1 = b"themis-fixture-arg\0";
    let table: [*const u8; 2] = [arg0.as_ptr(), arg1.as_ptr()];
    let argv = table.as_ptr() as usize as i64;
    assert_eq!(unsafe { themis_rt_process_init(2, argv) }, 0);

    assert_eq!(unsafe { themis_rt_process_arg_count(cap) }, 2);
    assert_eq!(unsafe { themis_rt_process_args(cap, 0, 0, 0) }, 14);
    assert_eq!(unsafe { themis_rt_process_args(cap, 1, 0, 0) }, 18);

    let mut buf = vec![0u8; 18];
    assert_eq!(
        unsafe {
            themis_rt_process_args(cap, 1, buf.as_mut_ptr() as usize as i64, buf.len() as i64)
        },
        18
    );
    assert_eq!(&buf, b"themis-fixture-arg");

    let mut large = vec![0u8; 32];
    assert_eq!(
        unsafe {
            themis_rt_process_args(
                cap,
                0,
                large.as_mut_ptr() as usize as i64,
                large.len() as i64,
            )
        },
        14
    );
    assert_eq!(&large[..14], b"stdlib-fixture");
    assert_eq!(large[14], 0);

    // Buffer too small: no partial copy, length still returned.
    let mut small = vec![0xAAu8; 4];
    assert_eq!(
        unsafe {
            themis_rt_process_args(
                cap,
                1,
                small.as_mut_ptr() as usize as i64,
                small.len() as i64,
            )
        },
        18
    );
    assert_eq!(small, vec![0xAAu8; 4]);

    assert_eq!(unsafe { themis_rt_process_args(cap, 2, 0, 0) }, -2);
    assert_eq!(unsafe { themis_rt_process_args(cap, -1, 0, 0) }, -2);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn process_env_snapshot_and_invalid_name_refusals() {
    let _g = serial();
    let cap = process_control_cap();

    std::env::set_var("THEMIS_HOST_RT_TEST_ENV", "fixture-value");
    assert_eq!(unsafe { themis_rt_process_init(0, 0) }, 0);
    std::env::remove_var("THEMIS_HOST_RT_TEST_ENV");

    let name = b"THEMIS_HOST_RT_TEST_ENV";
    assert_eq!(process_env_raw(cap, name, 0, 0), 13);
    let mut buf = vec![0u8; 13];
    assert_eq!(
        process_env_raw(cap, name, buf.as_mut_ptr() as usize as i64, 13),
        13
    );
    assert_eq!(&buf, b"fixture-value");

    let mut small = vec![0xAAu8; 4];
    assert_eq!(
        process_env_raw(cap, name, small.as_mut_ptr() as usize as i64, 4),
        13
    );
    assert_eq!(small, vec![0xAAu8; 4]);

    assert_eq!(process_env_raw(cap, b"THEMIS_STDLIB_MISSING", 0, 0), -1);
    assert_eq!(process_env_raw(cap, b"", 0, 0), -3);
    assert_eq!(process_env_raw(cap, b"A=B", 0, 0), -3);
    assert_eq!(process_env_raw(cap, b"A\0B", 0, 0), -3);
    assert_eq!(unsafe { themis_rt_process_env(cap, 0, 4, 0, 0) }, -3);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn process_identity_selectors_and_refusals() {
    let _g = serial();
    let cap = process_control_cap();
    assert_eq!(unsafe { themis_rt_process_init(0, 0) }, 0);

    let pid = unsafe { themis_rt_process_identity(cap, 1) };
    assert_eq!(pid, i64::from(std::process::id()));
    assert!(pid > 0);
    assert!(unsafe { themis_rt_process_identity(cap, 2) } > 0);
    assert!(unsafe { themis_rt_process_identity(cap, 3) } >= 0);
    assert!(unsafe { themis_rt_process_identity(cap, 4) } >= 0);
    for selector in [-1i64, 0, 5, 99] {
        assert_eq!(
            unsafe { themis_rt_process_identity(cap, selector) },
            -4,
            "selector {selector}"
        );
    }

    let filesystem = register_capability_with_class(3, b"filesystem", true);
    assert_eq!(unsafe { themis_rt_process_identity(filesystem, 1) }, -4);
    assert_eq!(unsafe { themis_rt_process_identity(0, 1) }, -4);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[allow(dead_code)]
mod sigterm_probe {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static HITS: AtomicUsize = AtomicUsize::new(0);

    extern "C" fn handler(_sig: i32) {
        HITS.fetch_add(1, Ordering::SeqCst);
    }

    extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }

    /// Installs a counting SIGTERM handler and returns the previous one so the
    /// test can observe real self-signal delivery without terminating.
    pub fn install() -> usize {
        unsafe { signal(15, handler as *const () as usize) }
    }

    pub fn restore(previous: usize) {
        unsafe {
            signal(15, previous);
        }
    }

    pub fn hits() -> usize {
        HITS.load(Ordering::SeqCst)
    }

    /// Waits briefly for the delivered signal's handler to run on whichever
    /// thread receives the process-directed SIGTERM (a test binary runs its
    /// tests on worker threads, so delivery may not be on the caller).
    pub fn wait_for(target: usize) -> bool {
        for _ in 0..2000 {
            if HITS.load(Ordering::SeqCst) >= target {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        false
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn process_terminate_v1_scope_records_self_request() {
    let _g = serial();
    let cap = process_control_cap();
    assert_eq!(unsafe { themis_rt_process_init(0, 0) }, 0);
    assert!(!termination_requested());

    // The host delivers SIGTERM to the calling process; install a counting
    // handler so the test observes the delivery instead of terminating.
    let previous = sigterm_probe::install();
    assert_eq!(unsafe { themis_rt_process_terminate(cap, 0, 15) }, 0);
    assert!(termination_requested());
    assert!(sigterm_probe::wait_for(1), "SIGTERM handler did not run");
    // Target other than 0 is outside the V1 profile.
    assert_eq!(unsafe { themis_rt_process_terminate(cap, 1, 15) }, 3);
    assert_eq!(unsafe { themis_rt_process_terminate(cap, -1, 15) }, 3);
    // Signal outside the closed set {15}.
    assert_eq!(unsafe { themis_rt_process_terminate(cap, 0, 9) }, 2);
    assert_eq!(unsafe { themis_rt_process_terminate(cap, 0, 0) }, 2);
    // Missing or non-process capability is refused with 1.
    assert_eq!(unsafe { themis_rt_process_terminate(0, 0, 15) }, 1);
    let filesystem = register_capability_with_class(3, b"filesystem", true);
    assert_eq!(unsafe { themis_rt_process_terminate(filesystem, 0, 15) }, 1);

    // Non-attenuable grant without audit is not provisioned at all.
    init_with_grants(&[("proc_no_audit", "main", "process_control", false)]);
    assert_eq!(capability_grant(b"proc_no_audit", b"main"), 0);
    // A fresh process_init resets the termination request flag.
    let cap2 = process_control_cap();
    assert_eq!(unsafe { themis_rt_process_terminate(cap2, 0, 15) }, 0);
    assert!(termination_requested());
    assert!(
        sigterm_probe::wait_for(2),
        "second SIGTERM handler did not run"
    );
    assert_eq!(unsafe { themis_rt_process_init(0, 0) }, 0);
    assert!(!termination_requested());
    sigterm_probe::restore(previous);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn process_symbols_require_audited_process_control_grant() {
    let _g = serial();
    assert_eq!(unsafe { themis_rt_process_init(0, 0) }, 0);

    // Right class but no audit marker: every process query is refused -4.
    let no_audit = register_capability_with_class(15, b"process_control", false);
    assert_eq!(unsafe { themis_rt_process_arg_count(no_audit) }, -4);
    assert_eq!(unsafe { themis_rt_process_args(no_audit, 0, 0, 0) }, -4);
    assert_eq!(process_env_raw(no_audit, b"PATH", 0, 0), -4);
    assert_eq!(unsafe { themis_rt_process_identity(no_audit, 1) }, -4);
    assert_eq!(unsafe { themis_rt_process_terminate(no_audit, 0, 15) }, 1);

    // Wrong class (filesystem, including the generic register_capability) is -4.
    let filesystem = register_capability(15);
    assert_eq!(unsafe { themis_rt_process_arg_count(filesystem) }, -4);
    assert_eq!(unsafe { themis_rt_process_args(filesystem, 0, 0, 0) }, -4);
    assert_eq!(process_env_raw(filesystem, b"PATH", 0, 0), -4);
    assert_eq!(unsafe { themis_rt_process_identity(filesystem, 1) }, -4);

    // Unknown and zero handles are refused too.
    for handle in [0i64, -3, 999_998] {
        assert_eq!(unsafe { themis_rt_process_arg_count(handle) }, -4);
        assert_eq!(unsafe { themis_rt_process_args(handle, 0, 0, 0) }, -4);
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn entropy_fill_returns_bytes_and_refusal_codes() {
    let mut buf = [0u8; 32];
    assert_eq!(
        unsafe { themis_rt_random(0, buf.as_mut_ptr() as usize as i64, buf.len() as i64) },
        32
    );
    assert!(buf.iter().any(|&byte| byte != 0));

    let mut one = [0xffu8; 16];
    assert_eq!(
        unsafe { themis_rt_random(0, one.as_mut_ptr() as usize as i64, 16) },
        16
    );
    assert_eq!(one.len(), 16);

    assert_eq!(
        unsafe { themis_rt_random(1, buf.as_mut_ptr() as usize as i64, 32) },
        -1
    );
    assert_eq!(
        unsafe { themis_rt_random(-1, buf.as_mut_ptr() as usize as i64, 32) },
        -1
    );
    assert_eq!(
        unsafe { themis_rt_random(0, buf.as_mut_ptr() as usize as i64, 0) },
        -2
    );
    assert_eq!(
        unsafe { themis_rt_random(0, buf.as_mut_ptr() as usize as i64, -5) },
        -2
    );
    assert_eq!(unsafe { themis_rt_random(0, 0, 8) }, -2);
    assert_eq!(unsafe { themis_rt_random(0, 0, 0) }, -2);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn capability_grant_provisions_handles_in_record_order_with_rights() {
    let _g = serial();
    init_with_grants(&[
        ("filesystem_cap", "main", "filesystem", false),
        ("process_cap", "main", "process_control", true),
        ("network_cap", "main", "network", false),
    ]);

    let fs = capability_grant(b"filesystem_cap", b"main");
    let process = capability_grant(b"process_cap", b"main");
    let network = capability_grant(b"network_cap", b"main");
    assert!(fs > 0 && process > 0 && network > 0);
    assert_eq!(process, fs + 1);
    assert_eq!(network, fs + 2);

    assert_eq!(capability_check(fs, 1), 1);
    assert_eq!(capability_check(fs, 2), 1);
    assert_eq!(capability_check(fs, 3), 1);
    assert_eq!(capability_check(fs, 4), 0);
    assert_eq!(capability_check(fs, 8), 0);

    assert_eq!(capability_check(process, 15), 1);
    assert_eq!(capability_check(process, 16), 0);
    assert_eq!(capability_check(process, 8), 1);

    assert_eq!(capability_check(network, 7), 1);
    assert_eq!(capability_check(network, 8), 0);

    // Exact pair lookup only.
    assert_eq!(capability_grant(b"filesystem_cap", b"other"), 0);
    assert_eq!(capability_grant(b"other", b"main"), 0);
    assert_eq!(capability_grant(b"fs", b"main"), 0);

    // Extern wrapper takes (ptr, len) pairs.
    let symbol = b"process_cap";
    let boundary = b"main";
    let via_ffi = unsafe {
        themis_rt_capability_grant(
            ptr_i64(symbol),
            symbol.len() as i64,
            ptr_i64(boundary),
            boundary.len() as i64,
        )
    };
    assert_eq!(via_ffi, process);
    assert_eq!(
        unsafe { themis_rt_capability_grant(0, 4, ptr_i64(boundary), 4) },
        0
    );
    assert_eq!(
        unsafe { themis_rt_capability_grant(ptr_i64(symbol), symbol.len() as i64, 0, 4) },
        0
    );
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn capability_grant_handles_malformed_records_and_replaces_previous_grants() {
    let _g = serial();
    let first = capability_grant(b"filesystem_cap", b"main");

    for meta in [
        &b"not json at all"[..],
        br#"{"entry_grants":{}}"#,
        br#"{"entry_grants":"nope"}"#,
        br#"{"entry_grants":[1,"x",null]}"#,
        br#"{"entry_grants":[{"capability_symbol_id":"a","boundary":"main","class":"filesystem"}]}"#,
        br#"{"entry_grants":[{"capability_symbol_id":"a","boundary":"main","class":"filesystem","audit":"true"}]}"#,
        br#"{"entry_grants":[{"boundary":"main","class":"filesystem","audit":false}]}"#,
        br#"{"entry_grants":[{"capability_symbol_id":"a","class":"filesystem","audit":false}]}"#,
        br#"{"entry_grants":[{"capability_symbol_id":"a","boundary":"main","class":"process_control","audit":false}]}"#,
        br#"{"entry_grants":[{"capability_symbol_id":"a","boundary":"main","class":"device","audit":true}]}"#,
    ] {
        assert_eq!(init_runtime(meta), 0);
        assert_eq!(capability_grant(b"a", b"main"), 0);
        assert_eq!(capability_grant(b"filesystem_cap", b"main"), 0);
        assert_eq!(capability_grant(b"capability_symbol_id", b"boundary"), 0);
    }
    // Previous provisioned handle is dropped when the record is replaced.
    if first > 0 {
        assert_eq!(capability_check(first, 0), 0);
    }

    init_with_grants(&[("filesystem_cap", "main", "filesystem", false)]);
    let again = capability_grant(b"filesystem_cap", b"main");
    assert!(again > 0);
    assert_eq!(capability_check(again, 3), 1);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fini_closes_open_file_and_dir_handles_and_keeps_capabilities() {
    let _g = serial();
    let tmp = TempDir::new("fsfini");
    let cap = filesystem_cap();

    let file_path = tmp.path().join("fini.tmp");
    let path = file_path.to_str().unwrap().as_bytes();
    let handle = fs_open_path(cap, path, 1 | 2 | 4 | 8);
    assert!(handle > 0);
    let dir_handle = fs_dir_open_path(cap, tmp.path().to_str().unwrap().as_bytes());
    assert!(dir_handle > 0);

    assert_eq!(unsafe { themis_rt_fini(0) }, 0);
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, -5);
    assert_eq!(unsafe { themis_rt_fs_close(cap, dir_handle) }, -5);
    assert_eq!(unsafe { themis_rt_fs_read(cap, handle, 0, 0) }, -5);
    assert_eq!(capability_check(cap, 3), 1);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn fs_dir_entry_tokens_report_entry_kinds_and_survive_dir_close() {
    let _g = serial();
    let tmp = TempDir::new("fsdirkind");
    let cap = filesystem_cap();

    let dir = tmp.path().join("mixed");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("f.tmp"), b"12345").unwrap();
    std::fs::create_dir(dir.join("sub")).unwrap();
    let dir_bytes = dir.to_str().unwrap().as_bytes().to_vec();

    let dir_handle = fs_dir_open_path(cap, &dir_bytes);
    assert!(dir_handle > 0);
    let mut tokens = Vec::new();
    loop {
        let token = unsafe { themis_rt_fs_dir_next(cap, dir_handle) };
        assert!(token >= 0);
        if token == 0 {
            break;
        }
        tokens.push(token);
    }
    assert_eq!(tokens.len(), 2);
    let mut kinds = Vec::new();
    for token in &tokens {
        kinds.push(unsafe { themis_rt_fs_stat(cap, *token, 1) });
        assert!(unsafe { themis_rt_fs_stat(cap, *token, 5) } >= 1);
    }
    kinds.sort();
    assert_eq!(kinds, vec![1, 2]);

    assert_eq!(unsafe { themis_rt_fs_close(cap, dir_handle) }, 0);
    // Entry tokens remain usable after the directory handle is closed.
    for token in &tokens {
        assert_eq!(unsafe { themis_rt_fs_stat(cap, *token, 1) } > 0, true);
        assert_eq!(unsafe { themis_rt_fs_close(cap, *token) }, 0);
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn process_args_snapshot_replacement_and_null_element() {
    let _g = serial();
    let cap = process_control_cap();

    let arg0 = b"one\0";
    let arg1 = b"two\0";
    let table: [*const u8; 2] = [arg0.as_ptr(), arg1.as_ptr()];
    assert_eq!(
        unsafe { themis_rt_process_init(2, table.as_ptr() as usize as i64) },
        0
    );
    assert_eq!(unsafe { themis_rt_process_arg_count(cap) }, 2);

    // A null argv element is captured as an empty argument (length 0).
    let table2: [*const u8; 2] = [arg0.as_ptr(), std::ptr::null()];
    assert_eq!(
        unsafe { themis_rt_process_init(2, table2.as_ptr() as usize as i64) },
        0
    );
    assert_eq!(unsafe { themis_rt_process_arg_count(cap) }, 2);
    assert_eq!(unsafe { themis_rt_process_args(cap, 1, 0, 0) }, 0);

    // Empty argument vector replaces the snapshot; any index is out of range.
    assert_eq!(unsafe { themis_rt_process_init(0, 0) }, 0);
    assert_eq!(unsafe { themis_rt_process_arg_count(cap) }, 0);
    assert_eq!(unsafe { themis_rt_process_args(cap, 0, 0, 0) }, -2);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn released_capability_grant_and_check_are_no_longer_live() {
    let _g = serial();
    let cap = filesystem_cap();
    assert_eq!(capability_check(cap, 0), 1);
    assert_eq!(capability_grant(b"filesystem_cap", b"main"), cap);
    assert!(release_capability(cap));
    assert_eq!(capability_check(cap, 0), 0);
    assert_eq!(capability_grant(b"filesystem_cap", b"main"), 0);
    assert_eq!(fs_open_path(cap, b"x", 1), -3);
    // Re-provisioning the record yields a fresh live handle.
    let again = filesystem_cap();
    assert!(again > 0);
    assert_eq!(capability_check(again, 1), 1);
}

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[test]
fn portable_stubs_return_refusal_codes_on_non_macos() {
    let _g = serial();
    let meta = br#"{"module_id":"wp23.test","entry_grants":[{"capability_symbol_id":"filesystem_cap","boundary":"main","class":"filesystem","audit":false}]}"#;
    assert_eq!(init_runtime(meta), 0);
    assert_eq!(capability_grant(b"filesystem_cap", b"main"), 0);
    assert_eq!(themis_host_runtime::fs_open(1, b"x", 1), -4);
    assert_eq!(themis_host_runtime::fs_read(1, 1, 0, 0), -4);
    assert_eq!(themis_host_runtime::fs_dir_create(1, b"x"), -4);
    assert_eq!(unsafe { themis_rt_process_init(-1, 0) }, 0);
    assert_eq!(unsafe { themis_rt_process_arg_count(1) }, -4);
    assert_eq!(unsafe { themis_rt_process_identity(1, 1) }, -4);
    assert_eq!(unsafe { themis_rt_process_terminate(1, 0, 15) }, -4);
    assert_eq!(themis_host_runtime::random_fill(0, 0, 4), -1);
}

#[test]
fn extern_module_meta_self_and_value_wrappers_roundtrip() {
    let _g = serial();
    clear_module_registry_for_test();
    let meta_ptr = SAMPLE_META.as_ptr() as usize as i64;
    assert_eq!(
        unsafe { themis_rt_init(meta_ptr, SAMPLE_META.len() as i64) },
        0
    );
    assert_eq!(unsafe { themis_rt_module_meta_value(3) }, 2);
    assert_eq!(
        unsafe { themis_rt_module_meta_value(4) },
        SAMPLE_META.len() as i64
    );
    let mut out = vec![0u8; SAMPLE_META.len()];
    let n =
        unsafe { themis_rt_module_meta_self(out.as_mut_ptr() as usize as i64, out.len() as i64) };
    assert_eq!(n, SAMPLE_META.len() as i64);
    assert_eq!(out, SAMPLE_META.to_vec());
    clear_module_registry_for_test();
    assert_eq!(unsafe { themis_rt_module_meta_self(0, 0) }, 0);
    assert_eq!(unsafe { themis_rt_module_meta_value(1) }, -1);
}

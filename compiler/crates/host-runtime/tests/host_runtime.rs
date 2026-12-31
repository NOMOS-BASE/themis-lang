use std::sync::{Mutex, MutexGuard};

use themis_host_runtime::{
    capability_check, clear_module_registry_for_test, fnv1a64, init_runtime, log_write_record,
    module_meta_lookup, module_meta_self, module_meta_value, panic_is_trap, panic_line,
    register_capability, register_module_meta, release_capability, task_cancel, task_checkpoint,
    task_join, task_spawn, write_log_line,
};

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

extern "C" {
    fn themis_rt_init(meta_ptr: i64, meta_len: i64) -> i32;
    fn themis_rt_fini(status: i64) -> i32;
    fn themis_rt_alloc(allocator: i64, size: i64, align: i64) -> i64;
    fn themis_rt_free(allocator: i64, ptr: i64, size: i64, align: i64);
    fn themis_rt_arena_create(scope: i64, size_hint: i64) -> i64;
    fn themis_rt_arena_destroy(handle: i64);
    fn themis_rt_capability_check(handle: i64, rights_mask: i64) -> i32;
    fn themis_rt_panic(record_ptr: i64, record_len: i64);
    fn themis_rt_clock_monotonic() -> i64;
    fn themis_rt_clock_wall() -> i64;
    fn themis_rt_log_write(sink: i64, severity: i64, ptr: i64, len: i64) -> i32;
    fn themis_rt_task_spawn(scope: i64, fn_ptr: i64, env_ptr: i64) -> i64;
    fn themis_rt_task_join(handle: i64) -> i64;
    fn themis_rt_task_cancel(scope: i64) -> i32;
    fn themis_rt_task_checkpoint(scope: i64) -> i32;
    fn themis_rt_module_meta(module_ptr: i64, module_len: i64, out_ptr: i64, out_cap: i64) -> i64;
    fn themis_rt_module_meta_self(out_ptr: i64, out_cap: i64) -> i64;
    fn themis_rt_module_meta_value(field: i64) -> i64;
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
    assert_eq!(unsafe { themis_rt_alloc(0, 8, 3) }, 0);
    assert_eq!(unsafe { themis_rt_alloc(0, 8, 16) }, 0);
    assert_eq!(unsafe { themis_rt_alloc(0, 0, 8) }, 0);
    assert_eq!(unsafe { themis_rt_alloc(0, -1, 8) }, 0);
    assert_eq!(unsafe { themis_rt_alloc(0, i64::MAX, 8) }, 0);
    assert_eq!(unsafe { themis_rt_alloc(0, 8, 0) }, 0);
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
    assert_eq!(unsafe { themis_rt_alloc(region, 16, 8) }, 0);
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
    assert_eq!(unsafe { themis_rt_task_spawn(0, 0, 0) }, 0);
    assert_eq!(unsafe { themis_rt_task_spawn(-1, 0, 0) }, 0);
    let a = unsafe { themis_rt_task_spawn(70001, 0, 0) };
    let b = unsafe { themis_rt_task_spawn(70001, 0, 0) };
    assert_ne!(a, 0);
    assert_ne!(b, 0);
    assert_ne!(a, b);
    assert_eq!(task_spawn(70001, 0, 0) != 0, true);
}

#[test]
fn task_join_reports_status_and_rejects_other_handles() {
    let _g = serial();
    let handle = unsafe { themis_rt_task_spawn(70002, 0, 0) };
    assert_ne!(handle, 0);
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 0);
    assert_eq!(unsafe { themis_rt_task_join(handle) }, 0);
    assert_eq!(unsafe { themis_rt_task_join(999_997) }, -1);
    let arena = unsafe { themis_rt_arena_create(1, 0) };
    assert_eq!(unsafe { themis_rt_task_join(arena) }, -1);
    unsafe { themis_rt_arena_destroy(arena) };
    assert_eq!(task_join(999_996), -1);
}

#[test]
fn task_checkpoint_and_cancel_state_machine() {
    let _g = serial();
    let scope = 70003;
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 0);
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope) }, 1);
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(unsafe { themis_rt_task_cancel(0) }, 1);
    assert_eq!(unsafe { themis_rt_task_cancel(-5) }, 1);
    assert_eq!(task_checkpoint(0), 0);
    assert_eq!(task_cancel(0), 1);
}

#[test]
fn task_spawn_on_cancelled_scope_is_refused() {
    let _g = serial();
    let scope = 70004;
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(unsafe { themis_rt_task_spawn(scope, 0, 0) }, 0);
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
    assert_eq!(unsafe { themis_rt_task_spawn(scope_a, 0, 0) } != 0, true);
    assert_eq!(unsafe { themis_rt_task_spawn(scope_b, 0, 0) } != 0, true);
    assert_eq!(unsafe { themis_rt_task_cancel(scope_a) }, 0);
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope_a) }, 1);
    assert_eq!(unsafe { themis_rt_task_checkpoint(scope_b) }, 0);
    assert_ne!(unsafe { themis_rt_task_spawn(scope_b, 0, 0) }, 0);
    assert_eq!(unsafe { themis_rt_task_spawn(scope_a, 0, 0) }, 0);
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

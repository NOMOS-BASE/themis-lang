// SPDX-License-Identifier: Apache-2.0

//! Native runtime resource-manager evidence for R1: explicit checked
//! allocation statuses, quota refusal, free/arena credits and the effective
//! contract. One test in its own process so the environment is read before
//! the tracker is first initialized.

use themis_host_runtime::resources;

const MIB: i64 = 1024 * 1024;

#[test]
fn memory_budget_ledger_and_checked_allocator_statuses() {
    // A 16 MiB contract budget: reserve = max(2 MiB, 10%) = 2 MiB, capacity =
    // 14 MiB. Set before any runtime allocation in this test process.
    std::env::set_var("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216");
    let config = resources::config();
    assert_eq!(config.limit_bytes, 16 * 1024 * 1024);
    assert_eq!(config.reserve_bytes, 2 * 1024 * 1024);
    assert_eq!(config.capacity_bytes, 14 * 1024 * 1024);
    assert_eq!(config.policy, "explicit");
    assert_eq!(config.cpu_rate_percent, 85);
    assert_eq!(config.cpu_budget_us, 0);

    // Invalid arguments and unknown allocators on the explicit path.
    assert_eq!(
        themis_host_runtime::rt_alloc_checked(0, 8, 3),
        resources::ALLOC_STATUS_INVALID
    );
    assert_eq!(
        themis_host_runtime::rt_alloc_checked(0, 0, 8),
        resources::ALLOC_STATUS_INVALID
    );
    assert_eq!(
        themis_host_runtime::rt_alloc_checked(999_999, 8, 8),
        resources::ALLOC_STATUS_DEAD_ALLOCATOR
    );

    // Fill the accounted capacity exactly: 10 MiB + 4 MiB = 14 MiB.
    let ten = themis_host_runtime::rt_alloc_checked(0, 10 * MIB, 8);
    assert!(ten > 0);
    let four = themis_host_runtime::rt_alloc_checked(0, 4 * MIB, 8);
    assert!(four > 0);
    let after_fill = resources::snapshot();
    assert_eq!(after_fill.accounted_bytes, 14 * 1024 * 1024);
    assert_eq!(after_fill.peak_accounted_bytes, 14 * 1024 * 1024);

    // Quota refusal is a clean -2 result, never an exit or an abort.
    let refused = themis_host_runtime::rt_alloc_checked(0, 1024, 8);
    assert_eq!(refused, resources::ALLOC_STATUS_EXHAUSTED);
    assert_eq!(resources::snapshot().refusals_explicit, 1);

    // Freeing credits the exact recorded size and allows a new allocation.
    themis_host_runtime::rt_free(0, ten, 10 * MIB, 8);
    let after_free = resources::snapshot();
    assert_eq!(after_free.accounted_bytes, 4 * 1024 * 1024);
    let eight = themis_host_runtime::rt_alloc_checked(0, 8 * MIB, 8);
    assert!(eight > 0);
    assert_eq!(resources::snapshot().accounted_bytes, 12 * 1024 * 1024);

    // Arena allocations are charged, refused at the quota, and credited as a
    // whole on arena_destroy.
    let arena = themis_host_runtime::arena_create(1, 0);
    assert!(arena > 0);
    let refused_arena = themis_host_runtime::rt_alloc_checked(arena, 3 * MIB, 8);
    assert_eq!(refused_arena, resources::ALLOC_STATUS_EXHAUSTED);
    themis_host_runtime::rt_free(0, four, 4 * MIB, 8);
    let arena_block = themis_host_runtime::rt_alloc_checked(arena, 3 * MIB, 8);
    assert!(arena_block > 0);
    assert_eq!(resources::snapshot().accounted_bytes, 11 * 1024 * 1024);
    themis_host_runtime::arena_destroy(arena);
    assert_eq!(resources::snapshot().accounted_bytes, 8 * 1024 * 1024);
    assert_eq!(
        themis_host_runtime::rt_alloc_checked(arena, 1024, 8),
        resources::ALLOC_STATUS_DEAD_ALLOCATOR
    );

    // Default-heap blocks are still owned by the caller; free them cleanly.
    themis_host_runtime::rt_free(0, eight, 8 * MIB, 8);
    assert_eq!(resources::snapshot().accounted_bytes, 0);
    // Unknown pointers and double frees are safe no-ops and never credit.
    themis_host_runtime::rt_free(0, 12345, 8, 8);
    themis_host_runtime::rt_free(0, eight, 8 * MIB, 8);
    assert_eq!(resources::snapshot().accounted_bytes, 0);

    // Allocation-backed host-buffer producers use the checked allocator: at
    // the quota they return HOST-E-RESOURCE (-11) instead of exiting, and
    // releasing the host buffer credits the recorded allocation.
    let cap = themis_host_runtime::register_capability_with_class(3, b"filesystem", false);
    assert!(cap > 0);
    let file_path = std::env::temp_dir().join(format!(
        "themis-resource-producer-{}.tmp",
        std::process::id()
    ));
    std::fs::write(&file_path, b"hello").unwrap();
    let fh = themis_host_runtime::fs_open(cap, file_path.to_str().unwrap().as_bytes(), 1);
    assert!(fh > 0);
    let fill = themis_host_runtime::rt_alloc_checked(0, 14 * MIB, 8);
    assert!(fill > 0);
    assert_eq!(resources::snapshot().accounted_bytes, 14 * 1024 * 1024);
    let refused = themis_host_runtime::fs_read_bytes(cap, fh, 0, 16);
    assert_eq!(refused, resources::HOST_E_RESOURCE);
    assert_eq!(refused, -11);
    assert_eq!(resources::snapshot().accounted_bytes, 14 * 1024 * 1024);
    themis_host_runtime::rt_free(0, fill, 14 * MIB, 8);
    assert_eq!(resources::snapshot().accounted_bytes, 0);

    let buf = themis_host_runtime::fs_read_bytes(cap, fh, 0, 16);
    assert!(buf > 0);
    assert_eq!(themis_host_runtime::buf_len(buf), 5);
    assert_eq!(resources::snapshot().accounted_bytes, 16);
    assert_eq!(themis_host_runtime::buf_release(buf), 0);
    assert_eq!(resources::snapshot().accounted_bytes, 0);
    assert_eq!(themis_host_runtime::buf_release(buf), -1);

    // An arena-owned host buffer is credited only when the arena is destroyed.
    let arena = themis_host_runtime::arena_create(1, 0);
    assert!(arena > 0);
    let arena_buf = themis_host_runtime::fs_read_bytes(cap, fh, arena, 16);
    assert!(arena_buf > 0);
    assert_eq!(resources::snapshot().accounted_bytes, 16);
    assert_eq!(themis_host_runtime::buf_release(arena_buf), 0);
    assert_eq!(resources::snapshot().accounted_bytes, 16);
    themis_host_runtime::arena_destroy(arena);
    assert_eq!(resources::snapshot().accounted_bytes, 0);

    // Output-sink capacity is charged before the file is created/truncated and
    // credited on close. A full budget refuses the sink without touching disk.
    let out_path =
        std::env::temp_dir().join(format!("themis-resource-output-{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&out_path);
    let fill = themis_host_runtime::rt_alloc_checked(0, 14 * MIB, 8);
    assert!(fill > 0);
    assert_eq!(
        themis_host_runtime::output_open_path(out_path.to_str().unwrap().as_bytes()),
        -1
    );
    assert!(!out_path.exists());
    themis_host_runtime::rt_free(0, fill, 14 * MIB, 8);
    assert_eq!(resources::snapshot().accounted_bytes, 0);
    let sink = themis_host_runtime::output_open_path(out_path.to_str().unwrap().as_bytes());
    assert!(sink > 0);
    assert_eq!(resources::snapshot().accounted_bytes, 64 * 1024);
    assert_eq!(themis_host_runtime::output_close(sink), 0);
    assert_eq!(resources::snapshot().accounted_bytes, 0);

    // Regression: a host buffer owned by an arena is invalidated when the
    // arena is destroyed even if the caller never called buf_release. The
    // stale handle must return -1 and buf_copy must not read the freed block.
    assert_eq!(themis_host_runtime::fs_seek(cap, fh, 0, 0), 0);
    let uaf_arena = themis_host_runtime::arena_create(1, 0);
    assert!(uaf_arena > 0);
    let uaf_buf = themis_host_runtime::fs_read_bytes(cap, fh, uaf_arena, 16);
    assert!(uaf_buf > 0);
    assert_eq!(themis_host_runtime::buf_len(uaf_buf), 5);
    let mut probe = [0u8; 16];
    assert_eq!(
        themis_host_runtime::buf_copy(uaf_buf, probe.as_mut_ptr() as usize as i64, 16),
        5
    );
    assert_eq!(&probe[..5], b"hello");
    themis_host_runtime::arena_destroy(uaf_arena);
    let mut after_destroy = [0u8; 16];
    assert_eq!(themis_host_runtime::buf_len(uaf_buf), -1);
    assert_eq!(
        themis_host_runtime::buf_copy(uaf_buf, after_destroy.as_mut_ptr() as usize as i64, 16),
        -1
    );
    assert_eq!(after_destroy, [0u8; 16]);
    assert_eq!(themis_host_runtime::buf_release(uaf_buf), -1);
    assert_eq!(resources::snapshot().accounted_bytes, 0);

    assert_eq!(themis_host_runtime::fs_close(cap, fh), 0);
    assert!(themis_host_runtime::release_capability(cap));
    let _ = std::fs::remove_file(&file_path);
    let _ = std::fs::remove_file(&out_path);

    // finish_runtime releases arenas and host buffers together; an unreleased
    // arena-owned buffer handle is invalid afterwards and never read/freed
    // twice.
    let fini_path =
        std::env::temp_dir().join(format!("themis-resource-fini-{}.tmp", std::process::id()));
    std::fs::write(&fini_path, b"world").unwrap();
    let fini_cap = themis_host_runtime::register_capability_with_class(3, b"filesystem", false);
    assert!(fini_cap > 0);
    let fini_fh = themis_host_runtime::fs_open(fini_cap, fini_path.to_str().unwrap().as_bytes(), 1);
    assert!(fini_fh > 0);
    let fini_arena = themis_host_runtime::arena_create(1, 0);
    assert!(fini_arena > 0);
    let fini_buf = themis_host_runtime::fs_read_bytes(fini_cap, fini_fh, fini_arena, 16);
    assert!(fini_buf > 0);
    assert_eq!(themis_host_runtime::buf_len(fini_buf), 5);
    assert_eq!(themis_host_runtime::finish_runtime(0), 0);
    assert_eq!(themis_host_runtime::buf_len(fini_buf), -1);
    assert_eq!(
        themis_host_runtime::buf_copy(fini_buf, probe.as_mut_ptr() as usize as i64, 16),
        -1
    );
    assert_eq!(themis_host_runtime::buf_release(fini_buf), -1);
    assert_eq!(resources::snapshot().accounted_bytes, 0);
    let _ = std::fs::remove_file(&fini_path);
}

//! Low-cap and soak stress for the native host runtime resource manager.
//!
//! Low-cap scenarios run in child processes so fail-fast exits (70/71) and
//! configuration exits (2) are observed cleanly. The soak test repeatedly
//! exercises every accounted class under the 16 MiB minimum budget and checks
//! the ledger returns to zero without drift.

use std::io::Write;
use std::process::{Command, Output};

static CHILD_MARKER: &str = "THEMIS_STRESS_CHILD";
const KIB: i64 = 1024;
const MIB: i64 = 1024 * 1024;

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

fn temp_path(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "themis-resource-stress-{}-{}-{}.tmp",
        label,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ))
}

#[test]
fn child_low_cap_matrix() {
    if !is_child() {
        return;
    }
    let limit: u64 = std::env::var("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES")
        .expect("memory limit env")
        .parse()
        .expect("memory limit integer");
    let config = themis_host_runtime::resources::config();
    assert_eq!(config.limit_bytes, limit);
    assert_eq!(config.capacity_bytes, limit - config.reserve_bytes);
    let cap = config.capacity_bytes as i64;
    assert!(cap > 0);

    // Explicit allocation exactly at capacity succeeds; one more byte is a
    // clean -2 refusal (never an abort or a process exit).
    let full = themis_host_runtime::rt_alloc_checked(0, cap, 8);
    assert!(full > 0, "exact-capacity allocation failed");
    assert_eq!(
        themis_host_runtime::rt_alloc_checked(0, 1, 8),
        themis_host_runtime::resources::ALLOC_STATUS_EXHAUSTED
    );
    assert_eq!(
        themis_host_runtime::resources::snapshot().accounted_bytes,
        cap as u64
    );
    themis_host_runtime::rt_free(0, full, cap, 8);
    assert_eq!(
        themis_host_runtime::resources::snapshot().accounted_bytes,
        0
    );

    // Output sink: its 64 KiB capacity is charged before the file is created.
    // Leaving 64 KiB - 1 bytes free refuses the sink without touching disk.
    let leave = cap - (64 * KIB - 1);
    let fill = themis_host_runtime::rt_alloc_checked(0, leave, 8);
    assert!(fill > 0);
    let out_path = temp_path("sink");
    let _ = std::fs::remove_file(&out_path);
    assert_eq!(
        themis_host_runtime::output_open_path(out_path.to_str().unwrap().as_bytes()),
        -1
    );
    assert!(!out_path.exists(), "refused sink created its file");
    themis_host_runtime::rt_free(0, fill, leave, 8);
    assert_eq!(
        themis_host_runtime::resources::snapshot().accounted_bytes,
        0
    );
    let sink = themis_host_runtime::output_open_path(out_path.to_str().unwrap().as_bytes());
    assert!(sink > 0);
    assert_eq!(
        themis_host_runtime::resources::snapshot().accounted_bytes,
        64 * 1024
    );
    assert_eq!(themis_host_runtime::output_append(sink, b"abc"), 0);
    assert_eq!(themis_host_runtime::output_close(sink), 0);
    assert_eq!(
        themis_host_runtime::resources::snapshot().accounted_bytes,
        0
    );

    // Host-buffer production and release under the same budget.
    let cap_handle = themis_host_runtime::register_capability_with_class(3, b"filesystem", false);
    assert!(cap_handle > 0);
    let file_path = temp_path("buf");
    std::fs::write(&file_path, b"hello").unwrap();
    let fh = themis_host_runtime::fs_open(cap_handle, file_path.to_str().unwrap().as_bytes(), 1);
    assert!(fh > 0);
    let hb = themis_host_runtime::fs_read_bytes(cap_handle, fh, 0, 16);
    assert!(hb > 0);
    assert_eq!(themis_host_runtime::buf_len(hb), 5);
    assert_eq!(
        themis_host_runtime::resources::snapshot().accounted_bytes,
        16
    );
    assert_eq!(themis_host_runtime::buf_release(hb), 0);
    assert_eq!(
        themis_host_runtime::resources::snapshot().accounted_bytes,
        0
    );
    assert_eq!(themis_host_runtime::fs_close(cap_handle, fh), 0);
    assert!(themis_host_runtime::release_capability(cap_handle));
    let _ = std::fs::remove_file(&file_path);
    let _ = std::fs::remove_file(&out_path);
    println!("OK low-cap-matrix limit={limit}");
}

#[test]
fn child_below_minimum_limit() {
    if !is_child() {
        return;
    }
    // 15 MiB explicit is below the 16 MiB minimum: configuration exit 2 with
    // RES-E-MEMORY-RANGE before any allocation.
    let _ = themis_host_runtime::resources::config();
    println!("unexpectedly accepted a below-minimum limit");
}

#[test]
fn child_implicit_fail_fast() {
    if !is_child() {
        return;
    }
    let config = themis_host_runtime::resources::config();
    let cap = config.capacity_bytes as i64;
    let full = themis_host_runtime::rt_alloc_checked(0, cap, 8);
    assert!(full > 0);
    println!("before-implicit-fail");
    let _ = std::io::stdout().flush();
    // The implicit/generated allocation path has no error channel: it must
    // fail fast with RES-E-MEMORY-QUOTA and exit 70, never return 0/abort.
    let _ = themis_host_runtime::rt_alloc(0, 1, 8);
    println!("unexpectedly returned from implicit allocation");
}

#[test]
fn child_soak_16mib() {
    if !is_child() {
        return;
    }
    let config = themis_host_runtime::resources::config();
    assert_eq!(config.limit_bytes, 16 * 1024 * 1024);
    assert_eq!(config.capacity_bytes, 14 * 1024 * 1024);
    let cap_handle = themis_host_runtime::register_capability_with_class(3, b"filesystem", false);
    assert!(cap_handle > 0);
    let file_path = temp_path("soak");
    let out_path = temp_path("soak-out");
    std::fs::write(&file_path, b"hello").unwrap();
    let fh = themis_host_runtime::fs_open(cap_handle, file_path.to_str().unwrap().as_bytes(), 1);
    assert!(fh > 0);

    let iterations = 400;
    for iteration in 0..iterations {
        // Default-heap allocate/release of several sizes.
        for size in [8 * KIB, 64 * KIB, 256 * KIB, 1 * MIB] {
            let ptr = themis_host_runtime::rt_alloc_checked(0, size, 8);
            assert!(ptr > 0, "iteration {iteration}: default alloc failed");
            themis_host_runtime::rt_free(0, ptr, size, 8);
        }
        // Arena allocate, arena-owned host buffer, then arena destroy credits
        // everything (including the unreleased host buffer handle).
        let arena = themis_host_runtime::arena_create(1, 0);
        assert!(arena > 0);
        let block = themis_host_runtime::rt_alloc_checked(arena, 128 * KIB, 8);
        assert!(block > 0);
        assert_eq!(themis_host_runtime::fs_seek(cap_handle, fh, 0, 0), 0);
        let arena_buf = themis_host_runtime::fs_read_bytes(cap_handle, fh, arena, 16);
        assert!(arena_buf > 0);
        assert_eq!(themis_host_runtime::buf_len(arena_buf), 5);
        themis_host_runtime::arena_destroy(arena);
        assert_eq!(themis_host_runtime::buf_len(arena_buf), -1);
        assert_eq!(themis_host_runtime::buf_release(arena_buf), -1);

        // Default-heap host buffer and release.
        assert_eq!(themis_host_runtime::fs_seek(cap_handle, fh, 0, 0), 0);
        let hb = themis_host_runtime::fs_read_bytes(cap_handle, fh, 0, 16);
        assert!(hb > 0);
        assert_eq!(themis_host_runtime::buf_len(hb), 5);
        assert_eq!(themis_host_runtime::buf_release(hb), 0);

        // Output sink charge, append and close credit.
        let sink = themis_host_runtime::output_open_path(out_path.to_str().unwrap().as_bytes());
        assert!(sink > 0, "iteration {iteration}: output sink open failed");
        assert_eq!(themis_host_runtime::output_append(sink, b"soak"), 0);
        assert_eq!(themis_host_runtime::output_close(sink), 0);

        let accounted = themis_host_runtime::resources::snapshot().accounted_bytes;
        assert_eq!(
            accounted, 0,
            "iteration {iteration}: ledger drifted to {accounted}"
        );
    }
    let snapshot = themis_host_runtime::resources::snapshot();
    assert_eq!(snapshot.accounted_bytes, 0);
    assert_eq!(snapshot.refusals_explicit, 0);
    assert_eq!(snapshot.refusals_implicit, 0);
    assert_eq!(snapshot.live_allocations, 0);
    assert!(snapshot.peak_accounted_bytes <= snapshot.capacity_bytes);
    assert_eq!(themis_host_runtime::fs_close(cap_handle, fh), 0);
    assert!(themis_host_runtime::release_capability(cap_handle));
    let _ = std::fs::remove_file(&file_path);
    let _ = std::fs::remove_file(&out_path);
    println!(
        "OK soak iterations={iterations} peak={}",
        snapshot.peak_accounted_bytes
    );
}

fn assert_ok(output: &Output, marker: &str) {
    assert!(
        output.status.success(),
        "child failed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        child_stdout(output),
        child_stderr(output)
    );
    assert!(
        child_stdout(output).contains(marker),
        "missing marker {marker}:\n{}",
        child_stdout(output)
    );
}

#[test]
fn low_cap_matrix_16_17_64_mib() {
    for limit in ["16777216", "17825792", "67108864"] {
        let output = run_child(
            "child_low_cap_matrix",
            &[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", limit)],
        );
        assert_ok(&output, &format!("OK low-cap-matrix limit={limit}"));
    }
}

#[test]
fn explicit_limit_below_16mib_is_configuration_error() {
    let output = run_child(
        "child_below_minimum_limit",
        &[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "15728640")],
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
        stderr.contains("RES-E-MEMORY-RANGE"),
        "stderr lacks RES-E-MEMORY-RANGE:\n{stderr}"
    );
}

#[test]
fn implicit_allocation_at_16mib_fails_fast_cleanly() {
    let output = run_child(
        "child_implicit_fail_fast",
        &[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216")],
    );
    assert_eq!(
        output.status.code(),
        Some(70),
        "expected clean exit 70 (not a signal/abort)\nstdout:\n{}\nstderr:\n{}",
        child_stdout(&output),
        child_stderr(&output)
    );
    let stderr = child_stderr(&output);
    assert!(
        stderr.contains("themis-runtime: RES-E-MEMORY-QUOTA:"),
        "stderr lacks RES-E-MEMORY-QUOTA:\n{stderr}"
    );
    assert!(
        child_stdout(&output).contains("before-implicit-fail"),
        "stdout before fail-fast was not preserved:\n{}",
        child_stdout(&output)
    );
}

#[test]
fn soak_every_accounted_class_at_16mib() {
    let output = run_child(
        "child_soak_16mib",
        &[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216")],
    );
    assert_ok(&output, "OK soak");
}

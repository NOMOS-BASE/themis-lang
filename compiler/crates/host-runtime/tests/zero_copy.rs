//! Host-runtime evidence for the ABI 0.6.0 direct-into zero-copy read family.
//!
//! The direct-into symbols borrow the caller-owned buffer for the call only,
//! allocate no host buffer and perform no `_themis_rt_buf_copy`. The
//! `host_buffer_stats` counters prove the distinction: the direct path leaves
//! `host_buf_allocations`/`buf_copy_calls`/`buf_copy_bytes` at zero and
//! increments the direct counters, while the old `*_bytes` + `buf_copy`
//! fallback increments the copy counters (see `host_buffer_fallback_counters`).

#![cfg(all(target_arch = "aarch64", target_os = "macos"))]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use themis_host_runtime::{
    host_buffer_stats, register_capability_with_class, release_capability, reset_host_buffer_stats,
    HostBufferStats,
};

const SERVER_CERT: &[u8] = include_bytes!("certs/server.crt");
const SERVER_KEY: &[u8] = include_bytes!("certs/server.key");
const CA_CERT: &[u8] = include_bytes!("certs/ca.crt");

static TEST_LOCK: Mutex<()> = Mutex::new(());
static COUNTER: AtomicU64 = AtomicU64::new(0);

fn serial() -> MutexGuard<'static, ()> {
    let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    reset_host_buffer_stats();
    guard
}

fn tmp_path(label: &str) -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "themis-zero-copy-{}-{}-{}",
        label,
        std::process::id(),
        n
    ))
}

fn ptr_i64(bytes: &[u8]) -> i64 {
    bytes.as_ptr() as usize as i64
}

fn fs_cap() -> i64 {
    register_capability_with_class(3, b"filesystem", false)
}

fn net_cap() -> i64 {
    register_capability_with_class(7, b"network", false)
}

fn stats() -> HostBufferStats {
    host_buffer_stats()
}

fn assert_zero_copy(before: HostBufferStats, after: HostBufferStats, min_bytes: u64) {
    assert_eq!(
        after.host_buf_allocations, before.host_buf_allocations,
        "direct path must not allocate a host buffer"
    );
    assert_eq!(
        after.buf_copy_calls, before.buf_copy_calls,
        "direct path must not call buf_copy"
    );
    assert_eq!(
        after.buf_copy_bytes, before.buf_copy_bytes,
        "direct path must not copy host-buffer bytes"
    );
    assert!(
        after.direct_read_calls > before.direct_read_calls,
        "direct path must record at least one direct read call"
    );
    assert!(
        after.direct_read_bytes >= before.direct_read_bytes + min_bytes,
        "direct read bytes {} < expected {}",
        after.direct_read_bytes - before.direct_read_bytes,
        min_bytes
    );
}

extern "C" {
    fn themis_rt_fs_open(cap: i64, path_ptr: i64, path_len: i64, flags: i64) -> i64;
    fn themis_rt_fs_read(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64;
    fn themis_rt_fs_read_bytes(cap: i64, handle: i64, heap: i64, max_len: i64) -> i64;
    fn themis_rt_fs_close(cap: i64, handle: i64) -> i64;
    fn themis_rt_fs_dir_open(cap: i64, path_ptr: i64, path_len: i64) -> i64;
    fn themis_rt_fs_dir_next(cap: i64, handle: i64) -> i64;
    fn themis_rt_fs_dir_name_into(cap: i64, token: i64, buf_ptr: i64, buf_len: i64) -> i64;
    fn themis_rt_net_bind(cap: i64, host_ptr: i64, host_len: i64, port: i64, transport: i64)
        -> i64;
    fn themis_rt_net_listen(
        cap: i64,
        handle: i64,
        backlog: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_accept(cap: i64, listener: i64, timeout_ms: i64, cancel_scope: i64) -> i64;
    fn themis_rt_net_connect(
        cap: i64,
        host_ptr: i64,
        host_len: i64,
        port: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_send(
        cap: i64,
        handle: i64,
        data_ptr: i64,
        data_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_recv_into(
        cap: i64,
        handle: i64,
        buf_ptr: i64,
        buf_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_udp_send(
        cap: i64,
        handle: i64,
        host_ptr: i64,
        host_len: i64,
        port: i64,
        payload_ptr: i64,
        payload_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_udp_recv_into(
        cap: i64,
        handle: i64,
        buf_ptr: i64,
        buf_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_close(cap: i64, handle: i64) -> i64;
    fn themis_rt_net_resolve_addr_into(
        cap: i64,
        name_ptr: i64,
        name_len: i64,
        family: i64,
        index: i64,
        timeout_ms: i64,
        cancel_scope: i64,
        buf_ptr: i64,
        buf_len: i64,
    ) -> i64;
    fn themis_rt_tls_loopback(
        cap: i64,
        cert_ptr: i64,
        cert_len: i64,
        key_ptr: i64,
        key_len: i64,
        server_name_ptr: i64,
        server_name_len: i64,
        anchors_ptr: i64,
        anchors_len: i64,
        verify_mode: i64,
        opt_in: i64,
        entropy_source: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_buf_len(handle: i64) -> i64;
    fn themis_rt_buf_copy(handle: i64, buf_ptr: i64, buf_len: i64) -> i64;
    fn themis_rt_buf_release(handle: i64) -> i64;
}

#[test]
fn fs_read_into_direct_large_no_host_buffer() {
    let _g = serial();
    let cap = fs_cap();
    let path = tmp_path("fs-direct.tmp");
    let pattern: Vec<u8> = vec![b'x'; 1_048_576];
    std::fs::write(&path, &pattern).expect("write temp file");
    let path_bytes = path.to_string_lossy().as_bytes().to_vec();
    let handle =
        unsafe { themis_rt_fs_open(cap, ptr_i64(&path_bytes), path_bytes.len() as i64, 1) };
    assert!(handle > 0, "fs_open returned {}", handle);

    let mut buf: Vec<u8> = vec![b'y'; 1_048_576];
    let before = stats();
    let n = unsafe { themis_rt_fs_read(cap, handle, buf.as_mut_ptr() as i64, buf.len() as i64) };
    let after = stats();
    assert_eq!(n, 1_048_576, "direct fs_read returned {}", n);
    assert!(buf.iter().all(|b| *b == b'x'));
    assert_zero_copy(before, after, 1_048_576);
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn fs_read_into_capacity_bound_rejects_zero_and_too_large() {
    let _g = serial();
    let cap = fs_cap();
    let path = tmp_path("fs-bound.tmp");
    std::fs::write(&path, b"abcdefgh").expect("write temp file");
    let path_bytes = path.to_string_lossy().as_bytes().to_vec();
    let handle =
        unsafe { themis_rt_fs_open(cap, ptr_i64(&path_bytes), path_bytes.len() as i64, 1) };
    assert!(handle > 0, "fs_open returned {}", handle);

    let mut buf: Vec<u8> = vec![b'z'; 1_048_577];
    let before = stats();
    // Direct-into file reads have a closed 1..=1048576 capacity bound; zero
    // is not a length query here and is rejected before any memory access.
    assert_eq!(
        unsafe { themis_rt_fs_read(cap, handle, buf.as_mut_ptr() as i64, 0) },
        -4
    );
    // Larger than 1 MiB is rejected before the read, with no partial write.
    assert_eq!(
        unsafe { themis_rt_fs_read(cap, handle, buf.as_mut_ptr() as i64, 1_048_577) },
        -4
    );
    assert!(
        buf.iter().all(|byte| *byte == b'z'),
        "a rejected over-large read wrote into the caller buffer"
    );
    assert_eq!(unsafe { themis_rt_fs_read(cap, handle, 0, 8) }, -4);
    assert_eq!(
        unsafe { themis_rt_fs_read(cap, handle, buf.as_mut_ptr() as i64, -1) },
        -4
    );
    // Exactly 1 MiB is accepted; the 8-byte file yields 8 bytes from offset 0,
    // proving the rejected calls consumed no file bytes.
    let n = unsafe { themis_rt_fs_read(cap, handle, buf.as_mut_ptr() as i64, 1_048_576) };
    assert_eq!(n, 8);
    assert_eq!(&buf[..8], b"abcdefgh");
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);

    let after = stats();
    assert_eq!(after.host_buf_allocations, before.host_buf_allocations);
    assert_eq!(after.buf_copy_calls, before.buf_copy_calls);
    assert!(after.direct_read_calls > before.direct_read_calls);
    assert!(release_capability(cap));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn net_recv_into_loopback_tcp_no_host_buffer() {
    let _g = serial();
    let cap = net_cap();
    let r = unsafe { themis_rt_net_bind(cap, ptr_i64(b"127.0.0.1"), 9, 0, 1) };
    let port = r >> 32;
    let listener = r & 0xffff_ffff;
    assert!(port >= 1 && listener > 0);
    assert_eq!(
        unsafe { themis_rt_net_listen(cap, listener, 8, 1000, 0) },
        0
    );
    let client = unsafe { themis_rt_net_connect(cap, ptr_i64(b"127.0.0.1"), 9, port, 1000, 0) };
    assert!(client > 0);
    let server = unsafe { themis_rt_net_accept(cap, listener, 1000, 0) };
    assert!(server > 0, "accept returned {}", server);

    let payload = vec![b'z'; 65_536];
    let sent = unsafe {
        themis_rt_net_send(
            cap,
            client,
            payload.as_ptr() as i64,
            payload.len() as i64,
            1000,
            0,
        )
    };
    assert_eq!(sent, 65_536);
    let mut buf = vec![0u8; 1_048_576];
    let before = stats();
    let n = unsafe {
        themis_rt_net_recv_into(
            cap,
            server,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
            1000,
            0,
        )
    };
    let after = stats();
    assert!(n > 0 && n <= 65_536);
    assert!(buf[..n as usize].iter().all(|b| *b == b'z'));
    assert_zero_copy(before, after, n as u64);
    for handle in [server, client, listener] {
        assert_eq!(unsafe { themis_rt_net_close(cap, handle) }, 0);
    }
}

#[test]
fn net_recv_into_loopback_tls_no_host_buffer() {
    let _g = serial();
    let cap = net_cap();
    let packed = unsafe {
        themis_rt_tls_loopback(
            cap,
            ptr_i64(SERVER_CERT),
            SERVER_CERT.len() as i64,
            ptr_i64(SERVER_KEY),
            SERVER_KEY.len() as i64,
            ptr_i64(b"localhost"),
            9,
            ptr_i64(CA_CERT),
            CA_CERT.len() as i64,
            1,
            0,
            0,
            4000,
            0,
        )
    };
    assert!(packed > 0, "tls_loopback returned {}", packed);
    let server_h = packed >> 32;
    let client_h = packed & 0xffff_ffff;
    assert!(server_h > 0 && client_h > 0);
    let payload = vec![b'q'; 65_536];
    let sent = unsafe {
        themis_rt_net_send(
            cap,
            client_h,
            payload.as_ptr() as i64,
            payload.len() as i64,
            2000,
            0,
        )
    };
    assert_eq!(sent, 65_536);
    let mut buf = vec![0u8; 1_048_576];
    let before = stats();
    let n = unsafe {
        themis_rt_net_recv_into(
            cap,
            server_h,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
            2000,
            0,
        )
    };
    let after = stats();
    assert!(n > 0 && n <= 65_536, "tls recv_into returned {}", n);
    assert!(buf[..n as usize].iter().all(|b| *b == b'q'));
    assert_zero_copy(before, after, n as u64);
    assert_eq!(unsafe { themis_rt_net_close(cap, server_h) }, 0);
    assert_eq!(unsafe { themis_rt_net_close(cap, client_h) }, 0);
}

#[test]
fn net_udp_recv_into_no_host_buffer() {
    let _g = serial();
    let cap = net_cap();
    let r = unsafe { themis_rt_net_bind(cap, ptr_i64(b"127.0.0.1"), 9, 0, 2) };
    let port = r >> 32;
    let socket = r & 0xffff_ffff;
    assert!(port >= 1 && socket > 0);
    let payload = b"direct-datagram";
    let sent = unsafe {
        themis_rt_net_udp_send(
            cap,
            socket,
            ptr_i64(b"127.0.0.1"),
            9,
            port,
            ptr_i64(payload),
            payload.len() as i64,
            1000,
            0,
        )
    };
    assert_eq!(sent, payload.len() as i64);
    let mut buf = vec![0u8; 64];
    let before = stats();
    let n = unsafe {
        themis_rt_net_udp_recv_into(
            cap,
            socket,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
            1000,
            0,
        )
    };
    let after = stats();
    assert_eq!(n, payload.len() as i64);
    assert_eq!(&buf[..payload.len()], payload);
    assert_zero_copy(before, after, payload.len() as u64);
    assert_eq!(unsafe { themis_rt_net_close(cap, socket) }, 0);
}

#[test]
fn net_resolve_addr_into_formats_and_refuses_small_buffer() {
    let _g = serial();
    let cap = net_cap();
    let mut buf = [0u8; 64];
    let before = stats();
    let n = unsafe {
        themis_rt_net_resolve_addr_into(
            cap,
            ptr_i64(b"127.0.0.1"),
            9,
            0,
            0,
            2000,
            0,
            buf.as_mut_ptr() as i64,
            buf.len() as i64,
        )
    };
    let after = stats();
    assert_eq!(n, 9);
    assert_eq!(&buf[..9], b"127.0.0.1");
    assert_zero_copy(before, after, 9);
    assert_eq!(after.host_buf_allocations, before.host_buf_allocations);

    let mut small = [b'A'; 4];
    let before = stats();
    let n = unsafe {
        themis_rt_net_resolve_addr_into(
            cap,
            ptr_i64(b"127.0.0.1"),
            9,
            0,
            0,
            2000,
            0,
            small.as_mut_ptr() as i64,
            small.len() as i64,
        )
    };
    let after = stats();
    assert_eq!(n, -10, "too-small DNS buffer must return -10");
    assert_eq!(small, [b'A'; 4], "too-small DNS buffer must be untouched");
    assert_eq!(after.host_buf_allocations, before.host_buf_allocations);
    assert_eq!(after.buf_copy_bytes, before.buf_copy_bytes);
    assert!(after.direct_read_calls > before.direct_read_calls);
}

#[test]
fn fs_dir_name_into_copies_and_refuses_small_buffer() {
    let _g = serial();
    let cap = fs_cap();
    let dir = tmp_path("fs-dir-direct");
    std::fs::create_dir_all(&dir).expect("create temp dir");
    std::fs::write(dir.join("zc_entry.txt"), b"data").expect("write entry");
    let dir_bytes = dir.to_string_lossy().as_bytes().to_vec();
    let handle = unsafe { themis_rt_fs_dir_open(cap, ptr_i64(&dir_bytes), dir_bytes.len() as i64) };
    assert!(handle > 0, "dir_open returned {}", handle);
    let token = unsafe { themis_rt_fs_dir_next(cap, handle) };
    assert!(token > 0, "dir_next returned {}", token);
    let mut buf = [0u8; 64];
    let before = stats();
    let n = unsafe {
        themis_rt_fs_dir_name_into(cap, token, buf.as_mut_ptr() as i64, buf.len() as i64)
    };
    let after = stats();
    assert_eq!(n, 12);
    assert_eq!(&buf[..12], b"zc_entry.txt");
    assert_zero_copy(before, after, 12);

    let mut small = [b'B'; 3];
    let before = stats();
    let n = unsafe {
        themis_rt_fs_dir_name_into(cap, token, small.as_mut_ptr() as i64, small.len() as i64)
    };
    let after = stats();
    assert_eq!(n, -4, "too-small directory buffer must return -4");
    assert_eq!(small, [b'B'; 3], "too-small directory buffer untouched");
    assert_eq!(after.host_buf_allocations, before.host_buf_allocations);
    assert_eq!(after.buf_copy_bytes, before.buf_copy_bytes);
    assert!(after.direct_read_calls > before.direct_read_calls);
    assert_eq!(unsafe { themis_rt_fs_close(cap, token) }, 0);
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn direct_into_rejects_bad_buffers_and_wrong_capability() {
    let _g = serial();
    let net = net_cap();
    let fs = fs_cap();
    let mut buf = [0u8; 64];
    // net_recv_into bounds: zero, > 1 MiB and null pointer are refused before I/O.
    for len in [0i64, 1_048_577, -1] {
        assert_eq!(
            unsafe { themis_rt_net_recv_into(net, 1, buf.as_mut_ptr() as i64, len, 1000, 0) },
            -10,
            "net_recv_into len {} must return -10",
            len
        );
    }
    assert_eq!(
        unsafe { themis_rt_net_recv_into(net, 1, 0, 64, 1000, 0) },
        -10
    );
    assert_eq!(
        unsafe { themis_rt_net_udp_recv_into(net, 1, buf.as_mut_ptr() as i64, 0, 1000, 0) },
        -10
    );
    assert_eq!(
        unsafe {
            themis_rt_net_resolve_addr_into(
                net,
                ptr_i64(b"127.0.0.1"),
                9,
                0,
                0,
                2000,
                0,
                buf.as_mut_ptr() as i64,
                0,
            )
        },
        -10
    );
    // Wrong capability class is refused with the existing ordinals.
    assert_eq!(
        unsafe { themis_rt_net_recv_into(fs, 1, buf.as_mut_ptr() as i64, 64, 1000, 0) },
        -10
    );
    assert_eq!(
        unsafe { themis_rt_fs_read(fs, 0, buf.as_mut_ptr() as i64, 64) },
        -5
    );
    assert_eq!(
        unsafe { themis_rt_fs_dir_name_into(net, 1, buf.as_mut_ptr() as i64, 64) },
        -3
    );
    // No direct call allocated a host buffer.
    let s = stats();
    assert_eq!(s.host_buf_allocations, 0);
    assert_eq!(s.buf_copy_calls, 0);
    assert_eq!(s.buf_copy_bytes, 0);
}

#[test]
fn host_buffer_fallback_counters() {
    let _g = serial();
    let cap = fs_cap();
    let path = tmp_path("fallback.tmp");
    std::fs::write(&path, b"fallback-bytes").expect("write temp file");
    let path_bytes = path.to_string_lossy().as_bytes().to_vec();
    let handle =
        unsafe { themis_rt_fs_open(cap, ptr_i64(&path_bytes), path_bytes.len() as i64, 1) };
    assert!(handle > 0);
    let before = stats();
    let hb = unsafe { themis_rt_fs_read_bytes(cap, handle, 0, 64) };
    assert!(hb > 0, "fs_read_bytes returned {}", hb);
    let len = unsafe { themis_rt_buf_len(hb) };
    assert!(len > 0);
    let mut out = vec![0u8; len as usize];
    let copied = unsafe { themis_rt_buf_copy(hb, out.as_mut_ptr() as i64, len) };
    assert_eq!(copied, len);
    assert_eq!(unsafe { themis_rt_buf_release(hb) }, 0);
    let after = stats();
    assert!(
        after.host_buf_allocations > before.host_buf_allocations,
        "the old path must allocate a host buffer"
    );
    assert!(
        after.buf_copy_calls > before.buf_copy_calls,
        "the old path must call buf_copy"
    );
    assert!(
        after.buf_copy_bytes >= before.buf_copy_bytes + len as u64,
        "the old path must copy the whole value"
    );
    assert_eq!(unsafe { themis_rt_fs_close(cap, handle) }, 0);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn stats_reset_and_capability_release_are_clean() {
    let _g = serial();
    let cap = fs_cap();
    assert!(release_capability(cap));
    let s = stats();
    assert_eq!(s, HostBufferStats::default());
    // A released capability is refused on the direct path.
    let mut buf = [0u8; 8];
    assert_eq!(
        unsafe { themis_rt_fs_read(cap, 1, buf.as_mut_ptr() as i64, 8) },
        -3
    );
}

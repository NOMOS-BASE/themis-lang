//! Host-runtime tests for the ABI 0.5.0 network closure: host-buffer handles,
//! socket receive bytes, DNS address formatting, the macOS TLS provider and
//! file read bytes. The TLS tests use the committed local certificate pair
//! under `tests/certs/` (`server.crt`/`server.key` self-signed for
//! `localhost`, `untrusted.crt`/`untrusted.key` for `untrusted.invalid`).

#![cfg(all(target_arch = "aarch64", target_os = "macos"))]

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use themis_host_runtime::{register_capability_with_class, release_capability};

const SERVER_CERT: &[u8] = include_bytes!("certs/server.crt");
const SERVER_KEY: &[u8] = include_bytes!("certs/server.key");
const CA_CERT: &[u8] = include_bytes!("certs/ca.crt");
const UNTRUSTED_CERT: &[u8] = include_bytes!("certs/untrusted.crt");
const UNTRUSTED_KEY: &[u8] = include_bytes!("certs/untrusted.key");

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn ptr_i64(bytes: &[u8]) -> i64 {
    bytes.as_ptr() as usize as i64
}

extern "C" {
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
    fn themis_rt_net_recv(
        cap: i64,
        handle: i64,
        heap: i64,
        max_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_recv_bytes(
        cap: i64,
        handle: i64,
        heap: i64,
        max_len: i64,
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
    fn themis_rt_net_udp_recv_bytes(
        cap: i64,
        handle: i64,
        heap: i64,
        max_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_close(cap: i64, handle: i64) -> i64;
    fn themis_rt_tls_handshake(
        cap: i64,
        conn: i64,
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
    fn themis_rt_tls_accept(
        cap: i64,
        listener: i64,
        cert_ptr: i64,
        cert_len: i64,
        key_ptr: i64,
        key_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_net_resolve_addr(
        cap: i64,
        name_ptr: i64,
        name_len: i64,
        family: i64,
        index: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_buf_len(handle: i64) -> i64;
    fn themis_rt_buf_copy(handle: i64, buf_ptr: i64, buf_len: i64) -> i64;
    fn themis_rt_buf_release(handle: i64) -> i64;
    fn themis_rt_fs_open(cap: i64, path_ptr: i64, path_len: i64, flags: i64) -> i64;
    fn themis_rt_fs_read_bytes(cap: i64, handle: i64, heap: i64, max_len: i64) -> i64;
    fn themis_rt_fs_dir_next(cap: i64, handle: i64) -> i64;
    fn themis_rt_fs_dir_open(cap: i64, path_ptr: i64, path_len: i64) -> i64;
    fn themis_rt_fs_dir_name_bytes(cap: i64, token: i64, heap: i64) -> i64;
    fn themis_rt_fs_close(cap: i64, handle: i64) -> i64;
    fn themis_rt_task_cancel(scope: i64) -> i32;
    fn themis_rt_fini(status: i64) -> i32;
}

fn net_cap() -> i64 {
    register_capability_with_class(7, b"network", false)
}

fn bind_tcp(cap: i64) -> (i64, i64) {
    let r = unsafe { themis_rt_net_bind(cap, ptr_i64(b"127.0.0.1"), 9, 0, 1) };
    let port = r >> 32;
    let handle = r & 0xffff_ffff;
    assert!((1..=65535).contains(&port));
    assert!(handle > 0);
    (port, handle)
}

fn bind_udp(cap: i64) -> (i64, i64) {
    let r = unsafe { themis_rt_net_bind(cap, ptr_i64(b"127.0.0.1"), 9, 0, 2) };
    let port = r >> 32;
    let handle = r & 0xffff_ffff;
    assert!((1..=65535).contains(&port));
    assert!(handle > 0);
    (port, handle)
}

fn listen(cap: i64, listener: i64) -> i64 {
    unsafe { themis_rt_net_listen(cap, listener, 8, 1000, 0) }
}

fn connect(cap: i64, port: i64) -> i64 {
    unsafe { themis_rt_net_connect(cap, ptr_i64(b"127.0.0.1"), 9, port, 1000, 0) }
}

fn send(cap: i64, handle: i64, data: &[u8]) -> i64 {
    unsafe { themis_rt_net_send(cap, handle, ptr_i64(data), data.len() as i64, 1000, 0) }
}

fn recv_bytes(cap: i64, handle: i64, max_len: i64) -> i64 {
    unsafe { themis_rt_net_recv_bytes(cap, handle, 0, max_len, 1000, 0) }
}

fn close(cap: i64, handle: i64) -> i64 {
    unsafe { themis_rt_net_close(cap, handle) }
}

#[allow(clippy::too_many_arguments)]
fn tls_handshake_call(
    cap: i64,
    conn: i64,
    server_name: &[u8],
    anchors: &[u8],
    verify_mode: i64,
    opt_in: i64,
    entropy_source: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    unsafe {
        themis_rt_tls_handshake(
            cap,
            conn,
            ptr_i64(server_name),
            server_name.len() as i64,
            ptr_i64(anchors),
            anchors.len() as i64,
            verify_mode,
            opt_in,
            entropy_source,
            timeout_ms,
            cancel_scope,
        )
    }
}

fn tls_accept_call(
    cap: i64,
    listener: i64,
    cert: &[u8],
    key: &[u8],
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    unsafe {
        themis_rt_tls_accept(
            cap,
            listener,
            ptr_i64(cert),
            cert.len() as i64,
            ptr_i64(key),
            key.len() as i64,
            timeout_ms,
            cancel_scope,
        )
    }
}

/// Reads a host buffer's bytes into a returned `Vec` and releases it.
fn take_buf(handle: i64) -> Vec<u8> {
    assert!(handle > 0, "expected host-buffer handle, got {}", handle);
    let len = unsafe { themis_rt_buf_len(handle) };
    assert!(len >= 0, "buf_len returned {}", len);
    let mut out = vec![0u8; len as usize];
    let copied = unsafe { themis_rt_buf_copy(handle, out.as_mut_ptr() as i64, len) };
    assert_eq!(copied, len);
    assert_eq!(unsafe { themis_rt_buf_release(handle) }, 0);
    out
}

// --- TLS provider ----------------------------------------------------------

#[test]
fn tls_loopback_handshake_verifies_and_transfers_bytes() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);

    // Server side in a thread: accept + server-side handshake with the local
    // cert/key pair.
    let server_thread = std::thread::spawn(move || {
        tls_accept_call(cap, listener, SERVER_CERT, SERVER_KEY, 4000, 0)
    });
    let client_tls = tls_handshake_call(cap, client_raw, b"localhost", CA_CERT, 1, 0, 0, 4000, 0);
    assert!(client_tls > 0, "client handshake returned {}", client_tls);
    let server_tls = server_thread.join().unwrap();
    assert!(server_tls > 0, "server tls_accept returned {}", server_tls);

    // Client -> server bytes are observable through the host-buffer handle.
    assert_eq!(send(cap, client_tls, b"ping"), 4);
    let h = recv_bytes(cap, server_tls, 64);
    assert_eq!(take_buf(h), b"ping");

    // Server -> client bytes are observable too (TLS handle usable by
    // net_send/net_recv and the new net_recv_bytes).
    assert_eq!(send(cap, server_tls, b"pong"), 4);
    let h = recv_bytes(cap, client_tls, 64);
    assert_eq!(take_buf(h), b"pong");

    // The legacy count-only net_recv remains compatible on a TLS handle.
    assert_eq!(send(cap, server_tls, b"abcd"), 4);
    assert_eq!(
        unsafe { themis_rt_net_recv(cap, client_tls, 0, 16, 1000, 0) },
        4
    );

    assert_eq!(close(cap, server_tls), 0);
    assert_eq!(close(cap, client_tls), 0);
    assert_eq!(close(cap, client_raw), 0);
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn tls_untrusted_chain_returns_minus_seven() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);
    let server_thread = std::thread::spawn(move || {
        tls_accept_call(cap, listener, UNTRUSTED_CERT, UNTRUSTED_KEY, 4000, 0)
    });
    let r = tls_handshake_call(cap, client_raw, b"localhost", CA_CERT, 1, 0, 0, 4000, 0);
    assert_eq!(r, -7, "untrusted chain must map to STD-E-NET-07");
    // Close the raw client handle so the server-side handshake fails promptly
    // instead of waiting for its timeout.
    assert_eq!(close(cap, client_raw), 0);
    let server = server_thread.join().unwrap();
    assert!(
        server < 0,
        "server tls_accept unexpectedly returned {}",
        server
    );
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn tls_verify_disabled_by_explicit_opt_in_succeeds() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);
    let server_thread = std::thread::spawn(move || {
        tls_accept_call(cap, listener, UNTRUSTED_CERT, UNTRUSTED_KEY, 4000, 0)
    });
    // verify_mode 2 with opt_in 1 and no anchors: the only path that disables
    // verification.
    let client_tls = tls_handshake_call(cap, client_raw, b"localhost", b"", 2, 1, 0, 4000, 0);
    assert!(client_tls > 0, "opt-in handshake returned {}", client_tls);
    let server_tls = server_thread.join().unwrap();
    assert!(server_tls > 0, "server tls_accept returned {}", server_tls);
    assert_eq!(send(cap, client_tls, b"hi"), 2);
    let h = recv_bytes(cap, server_tls, 8);
    assert_eq!(take_buf(h), b"hi");
    assert_eq!(close(cap, server_tls), 0);
    assert_eq!(close(cap, client_tls), 0);
    assert_eq!(close(cap, client_raw), 0);
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn tls_hostname_mismatch_returns_minus_seven() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);
    let server_thread = std::thread::spawn(move || {
        tls_accept_call(cap, listener, SERVER_CERT, SERVER_KEY, 4000, 0)
    });
    let r = tls_handshake_call(
        cap,
        client_raw,
        b"example.invalid",
        CA_CERT,
        1,
        0,
        0,
        4000,
        0,
    );
    assert_eq!(r, -7, "server-name mismatch must map to STD-E-NET-07");
    assert_eq!(close(cap, client_raw), 0);
    let server = server_thread.join().unwrap();
    assert!(
        server < 0,
        "server tls_accept unexpectedly returned {}",
        server
    );
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn tls_malformed_anchors_returns_minus_nine() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);
    let server_thread = std::thread::spawn(move || {
        tls_accept_call(cap, listener, SERVER_CERT, SERVER_KEY, 4000, 0)
    });
    // Guard lines present but the DER body is not a certificate.
    let bad_anchors = b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    let r = tls_handshake_call(cap, client_raw, b"localhost", bad_anchors, 1, 0, 0, 4000, 0);
    assert_eq!(r, -9, "malformed anchors must map to STD-E-NET-09");
    assert_eq!(close(cap, client_raw), 0);
    let _ = server_thread.join();
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn tls_handshake_timeout_and_cancel() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);

    // A pre-cancelled scope is refused with STD-E-NET-04 before any I/O.
    let scope = 73001;
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(
        tls_handshake_call(cap, client_raw, b"localhost", CA_CERT, 1, 0, 0, 1000, scope),
        -4
    );
    assert_eq!(close(cap, client_raw), 0);

    // No TLS peer ever answers on the accepted raw connection: the declared
    // timeout bounds the handshake and returns STD-E-NET-03.
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);
    let start = Instant::now();
    let r = tls_handshake_call(cap, client_raw, b"localhost", CA_CERT, 1, 0, 0, 80, 0);
    let elapsed = start.elapsed();
    assert_eq!(r, -3, "stalled handshake must return STD-E-NET-03");
    assert!(
        elapsed >= Duration::from_millis(40),
        "elapsed {:?}",
        elapsed
    );
    assert!(
        elapsed < Duration::from_millis(1500),
        "elapsed {:?}",
        elapsed
    );
    assert_eq!(close(cap, client_raw), 0);
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn tls_accept_rejects_malformed_identity() {
    let _g = serial();
    let cap = net_cap();
    let (_, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    // No PEM guard lines and no certificate body.
    assert_eq!(
        tls_accept_call(cap, listener, b"garbage", b"garbage", 1000, 0),
        -10
    );
    // Guarded certificate but a malformed key.
    assert_eq!(
        tls_accept_call(cap, listener, SERVER_CERT, b"garbage", 1000, 0),
        -10
    );
    // Valid identity but an unknown listener handle.
    assert_eq!(
        tls_accept_call(cap, 0, SERVER_CERT, SERVER_KEY, 1000, 0),
        -1
    );
    assert_eq!(close(cap, listener), 0);
}

// --- host-buffer handles ---------------------------------------------------

#[test]
fn host_buffer_len_copy_release_lifecycle() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);
    let server = unsafe { themis_rt_net_accept(cap, listener, 1000, 0) };
    assert!(server > 0);
    assert_eq!(send(cap, client_raw, b"hello"), 5);

    let handle = recv_bytes(cap, server, 16);
    assert!(handle > 0);
    assert_eq!(unsafe { themis_rt_buf_len(handle) }, 5);

    // A too-small target buffer returns the full length and copies nothing.
    let mut small = [0xEEu8; 2];
    assert_eq!(
        unsafe { themis_rt_buf_copy(handle, small.as_mut_ptr() as i64, 2) },
        5
    );
    assert_eq!(small, [0xEE, 0xEE]);
    // The length query (0, 0) copies nothing either.
    assert_eq!(unsafe { themis_rt_buf_copy(handle, 0, 0) }, 5);
    // An exact-size copy writes the whole value.
    let mut exact = [0u8; 5];
    assert_eq!(
        unsafe { themis_rt_buf_copy(handle, exact.as_mut_ptr() as i64, 5) },
        5
    );
    assert_eq!(&exact, b"hello");

    // Release removes the handle; a second release or any accessor is -1.
    assert_eq!(unsafe { themis_rt_buf_release(handle) }, 0);
    assert_eq!(unsafe { themis_rt_buf_release(handle) }, -1);
    assert_eq!(unsafe { themis_rt_buf_len(handle) }, -1);
    assert_eq!(
        unsafe { themis_rt_buf_copy(handle, exact.as_mut_ptr() as i64, 5) },
        -1
    );
    // Unknown handles are -1, and other handle kinds are not host buffers.
    assert_eq!(unsafe { themis_rt_buf_len(0) }, -1);
    assert_eq!(unsafe { themis_rt_buf_release(0) }, -1);
    assert_eq!(unsafe { themis_rt_buf_len(client_raw) }, -1);
    assert_eq!(unsafe { themis_rt_buf_release(client_raw) }, -1);
    // The connection handle survived the misdirected release attempt.
    assert_eq!(send(cap, client_raw, b"x"), 1);

    assert_eq!(close(cap, server), 0);
    assert_eq!(close(cap, client_raw), 0);
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn net_recv_bytes_eof_and_error_codes() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener), 0);
    let client_raw = connect(cap, port);
    assert!(client_raw > 0);
    let server = unsafe { themis_rt_net_accept(cap, listener, 1000, 0) };
    assert!(server > 0);

    // Closed-set and checkpoint validation.
    assert_eq!(recv_bytes(cap, server, 0), -10);
    assert_eq!(recv_bytes(cap, server, 65537), -10);
    assert_eq!(
        unsafe { themis_rt_net_recv_bytes(cap, server, 0, 8, 0, 0) },
        -3
    );
    let scope = 73002;
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(
        unsafe { themis_rt_net_recv_bytes(cap, server, 0, 8, 1000, scope) },
        -4
    );
    let write_only = register_capability_with_class(2, b"network", false);
    assert_eq!(
        unsafe { themis_rt_net_recv_bytes(write_only, server, 0, 8, 1000, 0) },
        -10
    );
    assert_eq!(
        unsafe { themis_rt_net_recv_bytes(cap, 999_999, 0, 8, 1000, 0) },
        -1
    );
    assert!(release_capability(write_only));

    // EOF: the peer closes, the returned host buffer has length 0.
    assert_eq!(close(cap, client_raw), 0);
    let eof = recv_bytes(cap, server, 16);
    assert!(
        eof > 0,
        "EOF must return a zero-length host buffer, got {}",
        eof
    );
    assert_eq!(unsafe { themis_rt_buf_len(eof) }, 0);
    let mut probe = [0u8; 4];
    assert_eq!(
        unsafe { themis_rt_buf_copy(eof, probe.as_mut_ptr() as i64, 4) },
        0
    );
    assert_eq!(unsafe { themis_rt_buf_release(eof) }, 0);

    assert_eq!(close(cap, server), 0);
    assert_eq!(close(cap, listener), 0);
}

#[test]
fn net_udp_recv_bytes_returns_datagram_bytes() {
    let _g = serial();
    let cap = net_cap();
    let (port, handle) = bind_udp(cap);
    assert_eq!(
        unsafe {
            themis_rt_net_udp_send(
                cap,
                handle,
                ptr_i64(b"127.0.0.1"),
                9,
                port,
                ptr_i64(b"pong"),
                4,
                1000,
                0,
            )
        },
        4
    );
    let h = unsafe { themis_rt_net_udp_recv_bytes(cap, handle, 0, 16, 1000, 0) };
    assert_eq!(take_buf(h), b"pong");
    assert_eq!(
        unsafe { themis_rt_net_udp_recv_bytes(cap, handle, 0, 0, 1000, 0) },
        -10
    );
    assert_eq!(
        unsafe { themis_rt_net_udp_recv_bytes(cap, handle, 0, 8, 0, 0) },
        -3
    );
    assert_eq!(close(cap, handle), 0);
}

// --- DNS address formatting ------------------------------------------------

fn resolve_addr(cap: i64, name: &[u8], family: i64, index: i64) -> i64 {
    unsafe {
        themis_rt_net_resolve_addr(
            cap,
            ptr_i64(name),
            name.len() as i64,
            family,
            index,
            2000,
            0,
        )
    }
}

#[test]
fn net_resolve_addr_formats_address_list() {
    let _g = serial();
    let cap = net_cap();

    let h = resolve_addr(cap, b"127.0.0.1", 0, 0);
    assert_eq!(take_buf(h), b"127.0.0.1");
    let h = resolve_addr(cap, b"127.0.0.1", 1, 0);
    assert_eq!(take_buf(h), b"127.0.0.1");
    // Family filter: IPv4 literal has no IPv6 element.
    assert_eq!(resolve_addr(cap, b"127.0.0.1", 2, 0), -6);

    let h = resolve_addr(cap, b"::1", 2, 0);
    assert_eq!(take_buf(h), b"::1");
    assert_eq!(resolve_addr(cap, b"::1", 1, 0), -6);

    // localhost resolves to at least one address; element 0 is a non-empty
    // formatted literal, and the existing count API agrees.
    let count = themis_host_runtime::net_resolve(cap, b"localhost", 0, 2000, 0);
    assert!((1..=8).contains(&count));
    let h = resolve_addr(cap, b"localhost", 0, 0);
    let text = take_buf(h);
    assert!(!text.is_empty());
    let text = String::from_utf8(text).unwrap();
    assert!(
        text.parse::<std::net::IpAddr>().is_ok(),
        "formatted address {} is not a literal",
        text
    );

    // Index and parameter errors.
    assert_eq!(resolve_addr(cap, b"127.0.0.1", 0, 1), -6);
    assert_eq!(resolve_addr(cap, b"127.0.0.1", 0, 9), -6);
    assert_eq!(resolve_addr(cap, b"127.0.0.1", 0, -1), -5);
    assert_eq!(resolve_addr(cap, b"bad name", 0, 0), -5);
    assert_eq!(resolve_addr(cap, b"localhost", 3, 0), -10);
    let write_only = register_capability_with_class(2, b"network", false);
    assert_eq!(resolve_addr(write_only, b"127.0.0.1", 0, 0), -10);
    assert_eq!(resolve_addr(cap, b"nonexistent.invalid", 0, 0), -6);
    // Cancel and timeout checkpoints.
    let scope = 73003;
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    assert_eq!(
        unsafe { themis_rt_net_resolve_addr(cap, ptr_i64(b"localhost"), 9, 0, 0, 1000, scope) },
        -4
    );
    assert_eq!(
        unsafe { themis_rt_net_resolve_addr(cap, ptr_i64(b"localhost"), 9, 0, 0, 0, 0) },
        -3
    );
    assert!(release_capability(write_only));
}

// --- file read bytes -------------------------------------------------------

fn unique_temp_file(tag: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "themis-host-runtime-{}-{}.txt",
        tag,
        std::process::id()
    ));
    path
}

#[test]
fn fs_read_bytes_returns_host_buffer_and_eof() {
    let _g = serial();
    let path = unique_temp_file("fs-read-bytes");
    std::fs::write(&path, b"hello world").unwrap();
    let cap = register_capability_with_class(3, b"filesystem", false);
    let path_bytes = path.as_os_str().as_encoded_bytes();
    let hfile = unsafe {
        themis_rt_fs_open(
            cap,
            path_bytes.as_ptr() as usize as i64,
            path_bytes.len() as i64,
            1,
        )
    };
    assert!(hfile > 0, "fs_open returned {}", hfile);

    let h = unsafe { themis_rt_fs_read_bytes(cap, hfile, 0, 16) };
    assert_eq!(take_buf(h), b"hello world");

    // A second read at EOF returns a zero-length host buffer.
    let eof = unsafe { themis_rt_fs_read_bytes(cap, hfile, 0, 16) };
    assert!(eof > 0);
    assert_eq!(unsafe { themis_rt_buf_len(eof) }, 0);
    assert_eq!(unsafe { themis_rt_buf_release(eof) }, 0);

    // Closed parameter/authority sets.
    assert_eq!(unsafe { themis_rt_fs_read_bytes(0, hfile, 0, 16) }, -3);
    let network_cap = net_cap();
    assert_eq!(
        unsafe { themis_rt_fs_read_bytes(network_cap, hfile, 0, 16) },
        -3
    );
    assert_eq!(unsafe { themis_rt_fs_read_bytes(cap, hfile, 0, 0) }, -4);
    assert_eq!(unsafe { themis_rt_fs_read_bytes(cap, hfile, 0, 65537) }, -4);
    assert_eq!(unsafe { themis_rt_fs_read_bytes(cap, 999_999, 0, 16) }, -5);
    assert_eq!(
        unsafe { themis_rt_fs_read_bytes(cap, network_cap, 0, 16) },
        -6
    );

    // fini releases any still-live host buffer without a second free.
    let stuck = unsafe { themis_rt_fs_read_bytes(cap, hfile, 0, 4) };
    assert!(stuck > 0);
    assert_eq!(unsafe { themis_rt_fini(0) }, 0);
    assert_eq!(unsafe { themis_rt_buf_len(stuck) }, -1);
    assert_eq!(unsafe { themis_rt_buf_release(stuck) }, -1);

    let _ = unsafe { themis_rt_fs_close(cap, hfile) };
    let _ = std::fs::remove_file(&path);
    assert!(release_capability(cap));
}

#[test]
fn fs_dir_name_bytes_returns_entry_name_bytes() {
    let _g = serial();
    let dir = std::env::temp_dir().join(format!("themis-host-runtime-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("alpha.txt"), b"x").unwrap();
    std::fs::create_dir_all(dir.join("beta")).unwrap();
    let cap = register_capability_with_class(3, b"filesystem", false);
    let path = dir.as_os_str().as_encoded_bytes();
    let hdir =
        unsafe { themis_rt_fs_dir_open(cap, path.as_ptr() as usize as i64, path.len() as i64) };
    assert!(hdir > 0, "fs_dir_open returned {}", hdir);
    let mut names = Vec::new();
    loop {
        let token = unsafe { themis_rt_fs_dir_next(cap, hdir) };
        assert!(token >= 0);
        if token == 0 {
            break;
        }
        let h = unsafe { themis_rt_fs_dir_name_bytes(cap, token, 0) };
        names.push(take_buf(h));
        // A directory handle is not a directory-entry token.
        assert_eq!(unsafe { themis_rt_fs_dir_name_bytes(cap, hdir, 0) }, -6);
        assert_eq!(unsafe { themis_rt_fs_dir_name_bytes(cap, 999_999, 0) }, -5);
        assert_eq!(unsafe { themis_rt_fs_dir_name_bytes(0, token, 0) }, -3);
        let _ = unsafe { themis_rt_fs_close(cap, token) };
    }
    names.sort();
    assert_eq!(names, vec![b"alpha.txt".to_vec(), b"beta".to_vec()]);
    let _ = unsafe { themis_rt_fs_close(cap, hdir) };
    let _ = std::fs::remove_dir_all(&dir);
    assert!(release_capability(cap));
}

#[test]
fn tls_loopback_pair_handshakes_and_observes_bytes_both_ways() {
    let _g = serial();
    let cap = net_cap();
    let r = unsafe {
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
    assert!(r > 0, "loopback pair returned {}", r);
    let server_tls = r >> 32;
    let client_tls = r & 0xffff_ffff;
    assert!(server_tls > 0 && client_tls > 0);

    assert_eq!(send(cap, client_tls, b"ping"), 4);
    let h = recv_bytes(cap, server_tls, 64);
    assert_eq!(take_buf(h), b"ping");
    assert_eq!(send(cap, server_tls, b"pong"), 4);
    let h = recv_bytes(cap, client_tls, 64);
    assert_eq!(take_buf(h), b"pong");

    assert_eq!(close(cap, server_tls), 0);
    assert_eq!(close(cap, client_tls), 0);

    // Untrusted chain: the loopback pair reports STD-E-NET-07.
    let r = unsafe {
        themis_rt_tls_loopback(
            cap,
            ptr_i64(UNTRUSTED_CERT),
            UNTRUSTED_CERT.len() as i64,
            ptr_i64(UNTRUSTED_KEY),
            UNTRUSTED_KEY.len() as i64,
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
    assert_eq!(r, -7);
    // Hostname mismatch: STD-E-NET-07.
    let r = unsafe {
        themis_rt_tls_loopback(
            cap,
            ptr_i64(SERVER_CERT),
            SERVER_CERT.len() as i64,
            ptr_i64(SERVER_KEY),
            SERVER_KEY.len() as i64,
            ptr_i64(b"example.invalid"),
            15,
            ptr_i64(CA_CERT),
            CA_CERT.len() as i64,
            1,
            0,
            0,
            4000,
            0,
        )
    };
    assert_eq!(r, -7);
    // Explicit opt-in disable: untrusted identity is accepted.
    let r = unsafe {
        themis_rt_tls_loopback(
            cap,
            ptr_i64(UNTRUSTED_CERT),
            UNTRUSTED_CERT.len() as i64,
            ptr_i64(UNTRUSTED_KEY),
            UNTRUSTED_KEY.len() as i64,
            ptr_i64(b"localhost"),
            9,
            ptr_i64(b""),
            0,
            2,
            1,
            0,
            4000,
            0,
        )
    };
    assert!(r > 0, "opt-in loopback pair returned {}", r);
    assert_eq!(close(cap, r >> 32), 0);
    assert_eq!(close(cap, r & 0xffff_ffff), 0);
    // Malformed anchors with verification active: STD-E-NET-09.
    let bad = b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    let r = unsafe {
        themis_rt_tls_loopback(
            cap,
            ptr_i64(SERVER_CERT),
            SERVER_CERT.len() as i64,
            ptr_i64(SERVER_KEY),
            SERVER_KEY.len() as i64,
            ptr_i64(b"localhost"),
            9,
            ptr_i64(bad),
            bad.len() as i64,
            1,
            0,
            0,
            4000,
            0,
        )
    };
    assert_eq!(r, -9);
    // Malformed identity: STD-E-NET-10.
    let r = unsafe {
        themis_rt_tls_loopback(
            cap,
            ptr_i64(b"garbage"),
            7,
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
    assert_eq!(r, -10);
}

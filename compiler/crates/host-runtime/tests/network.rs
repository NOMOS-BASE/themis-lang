use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use themis_host_runtime::{
    capability_check, capability_grant, init_runtime, register_capability_with_class,
    release_capability,
};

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
    fn themis_rt_net_close(cap: i64, handle: i64) -> i64;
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
    fn themis_rt_net_udp_recv(
        cap: i64,
        handle: i64,
        heap: i64,
        max_len: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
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
    fn themis_rt_net_resolve(
        cap: i64,
        name_ptr: i64,
        name_len: i64,
        family: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
    fn themis_rt_task_cancel(scope: i64) -> i32;
    fn themis_rt_fini(status: i64) -> i32;
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn bind(cap: i64, host: &[u8], port: i64, transport: i64) -> i64 {
    unsafe { themis_rt_net_bind(cap, ptr_i64(host), host.len() as i64, port, transport) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn listen(cap: i64, handle: i64, backlog: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    unsafe { themis_rt_net_listen(cap, handle, backlog, timeout_ms, cancel_scope) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn accept(cap: i64, listener: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    unsafe { themis_rt_net_accept(cap, listener, timeout_ms, cancel_scope) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn connect(cap: i64, host: &[u8], port: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    unsafe {
        themis_rt_net_connect(
            cap,
            ptr_i64(host),
            host.len() as i64,
            port,
            timeout_ms,
            cancel_scope,
        )
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn send(cap: i64, handle: i64, data: &[u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
    unsafe {
        themis_rt_net_send(
            cap,
            handle,
            ptr_i64(data),
            data.len() as i64,
            timeout_ms,
            cancel_scope,
        )
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn recv(cap: i64, handle: i64, heap: i64, max_len: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    unsafe { themis_rt_net_recv(cap, handle, heap, max_len, timeout_ms, cancel_scope) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn close(cap: i64, handle: i64) -> i64 {
    unsafe { themis_rt_net_close(cap, handle) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn udp_send(
    cap: i64,
    handle: i64,
    host: &[u8],
    port: i64,
    payload: &[u8],
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    unsafe {
        themis_rt_net_udp_send(
            cap,
            handle,
            ptr_i64(host),
            host.len() as i64,
            port,
            ptr_i64(payload),
            payload.len() as i64,
            timeout_ms,
            cancel_scope,
        )
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn udp_recv(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    unsafe { themis_rt_net_udp_recv(cap, handle, heap, max_len, timeout_ms, cancel_scope) }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[allow(clippy::too_many_arguments)]
fn tls(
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

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn resolve(cap: i64, name: &[u8], family: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    unsafe {
        themis_rt_net_resolve(
            cap,
            ptr_i64(name),
            name.len() as i64,
            family,
            timeout_ms,
            cancel_scope,
        )
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn net_cap() -> i64 {
    register_capability_with_class(7, b"network", false)
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn net_grant() -> i64 {
    let meta = br#"{"module_id":"wp24.test","entry_grants":[{"capability_symbol_id":"net_cap","boundary":"main","class":"network","audit":false}]}"#;
    assert_eq!(init_runtime(meta), 0);
    capability_grant(b"net_cap", b"main")
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn bind_tcp(cap: i64) -> (i64, i64) {
    let r = bind(cap, b"127.0.0.1", 0, 1);
    let port = r >> 32;
    let handle = r & 0xffff_ffff;
    assert!((1..=65535).contains(&port));
    assert!(handle > 0);
    (port, handle)
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn bind_udp(cap: i64) -> (i64, i64) {
    let r = bind(cap, b"127.0.0.1", 0, 2);
    let port = r >> 32;
    let handle = r & 0xffff_ffff;
    assert!((1..=65535).contains(&port));
    assert!(handle > 0);
    (port, handle)
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn loopback_tcp_full_sequence_single_thread() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener, 8, 1000, 0), 0);
    let start = Instant::now();
    let client = connect(cap, b"127.0.0.1", port, 1000, 0);
    assert!(client > 0);
    assert!(start.elapsed() < Duration::from_millis(500));
    let server = accept(cap, listener, 1000, 0);
    assert!(server > 0);
    assert_eq!(send(cap, client, b"ping", 1000, 0), 4);
    assert_eq!(recv(cap, server, 0, 8, 1000, 0), 4);
    assert_eq!(send(cap, server, b"pong", 1000, 0), 4);
    assert_eq!(recv(cap, client, 0, 8, 1000, 0), 4);
    assert_eq!(close(cap, server), 0);
    assert_eq!(close(cap, client), 0);
    assert_eq!(close(cap, listener), 0);
    assert_eq!(close(cap, listener), -1);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn udp_self_loopback_single_thread() {
    let _g = serial();
    let cap = net_cap();
    let (port, handle) = bind_udp(cap);
    assert_eq!(
        udp_send(cap, handle, b"127.0.0.1", port, b"pong", 1000, 0),
        4
    );
    assert_eq!(udp_recv(cap, handle, 0, 8, 1000, 0), 4);
    assert_eq!(close(cap, handle), 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn bind_in_use_returns_minus_two() {
    let _g = serial();
    let cap = net_cap();
    let (port, h1) = bind_tcp(cap);
    assert_eq!(bind(cap, b"127.0.0.1", port, 1), -2);
    assert_eq!(close(cap, h1), 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn connect_refused_returns_minus_one() {
    let _g = serial();
    let cap = net_cap();
    assert_eq!(connect(cap, b"127.0.0.1", 1, 2000, 0), -1);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn zero_timeout_returns_minus_three() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener, 8, 1000, 0), 0);
    assert_eq!(accept(cap, listener, 0, 0), -3);
    assert_eq!(connect(cap, b"127.0.0.1", port, 0, 0), -3);
    assert_eq!(listen(cap, listener, 8, 0, 0), -3);
    let (_, udp_handle) = bind_udp(cap);
    assert_eq!(udp_recv(cap, udp_handle, 0, 8, 0, 0), -3);
    assert_eq!(resolve(cap, b"localhost", 0, 0, 0), -3);
    assert_eq!(close(cap, udp_handle), 0);
    assert_eq!(close(cap, listener), 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn cancelled_scope_returns_minus_four() {
    let _g = serial();
    let cap = net_cap();
    let scope = 72001;
    assert_eq!(unsafe { themis_rt_task_cancel(scope) }, 0);
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener, 8, 1000, 0), 0);
    assert_eq!(connect(cap, b"127.0.0.1", port, 1000, scope), -4);
    assert_eq!(accept(cap, listener, 1000, scope), -4);
    assert_eq!(resolve(cap, b"localhost", 0, 1000, scope), -4);
    let valid_pem = b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    assert_eq!(
        tls(cap, 0, b"localhost", valid_pem, 1, 0, 0, 1000, scope),
        -4
    );
    assert_eq!(close(cap, listener), 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn invalid_address_and_port_return_minus_five() {
    let _g = serial();
    let cap = net_cap();
    assert_eq!(bind(cap, b"999.999.999.999", 0, 1), -5);
    assert_eq!(bind(cap, b"127.0.0.1", 70000, 1), -5);
    assert_eq!(bind(cap, b"127.0.0.1", -1, 1), -5);
    assert_eq!(bind(cap, b"localhost", 0, 1), -5);
    assert_eq!(bind(cap, b"127.0.0.01", 0, 1), -5);
    assert_eq!(connect(cap, b"999.999.999.999", 80, 1000, 0), -5);
    assert_eq!(connect(cap, b"127.0.0.1", 0, 1000, 0), -5);
    assert_eq!(resolve(cap, b"", 0, 1000, 0), -5);
    assert_eq!(resolve(cap, b"bad name", 0, 1000, 0), -5);
    assert_eq!(resolve(cap, b"bad\0name", 0, 1000, 0), -5);
    assert_eq!(udp_send(cap, 0, b"999.1.1.1", 80, b"x", 1000, 0), -5);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn resolve_localhost_and_literal_counts() {
    let _g = serial();
    let cap = net_cap();
    let count = resolve(cap, b"localhost", 0, 1000, 0);
    assert!((1..=8).contains(&count));
    assert_eq!(resolve(cap, b"127.0.0.1", 1, 1000, 0), 1);
    assert_eq!(resolve(cap, b"127.0.0.1", 0, 1000, 0), 1);
    assert_eq!(resolve(cap, b"127.0.0.1", 2, 1000, 0), -6);
    assert_eq!(resolve(cap, b"::1", 2, 1000, 0), 1);
    assert_eq!(resolve(cap, b"::1", 1, 1000, 0), -6);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn resolve_unresolvable_returns_minus_six() {
    let _g = serial();
    let cap = net_cap();
    assert_eq!(resolve(cap, b"nonexistent.invalid", 0, 2000, 0), -6);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn closed_sets_return_minus_ten() {
    let _g = serial();
    let cap = net_cap();
    assert_eq!(bind(cap, b"127.0.0.1", 0, 3), -10);
    assert_eq!(bind(cap, b"127.0.0.1", 0, 0), -10);
    assert_eq!(listen(cap, 0, 0, 1000, 0), -10);
    assert_eq!(listen(cap, 0, 129, 1000, 0), -10);
    assert_eq!(resolve(cap, b"localhost", 7, 1000, 0), -10);
    assert_eq!(resolve(cap, b"localhost", -1, 1000, 0), -10);
    assert_eq!(recv(cap, 0, 0, 0, 1000, 0), -10);
    assert_eq!(recv(cap, 0, 0, 65537, 1000, 0), -10);
    assert_eq!(udp_recv(cap, 0, 0, 0, 1000, 0), -10);
    assert_eq!(tls(cap, 0, b"localhost", b"", 0, 0, 0, 1000, 0), -10);
    assert_eq!(tls(cap, 0, b"localhost", b"", 3, 0, 0, 1000, 0), -10);
    assert_eq!(tls(cap, 0, b"localhost", b"", 2, 0, 0, 1000, 0), -10);
    assert_eq!(tls(cap, 0, b"localhost", b"", 1, 0, 5, 1000, 0), -10);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn tls_policy_anchors_and_handshake_refusal() {
    let _g = serial();
    let cap = net_cap();
    let (port, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener, 8, 1000, 0), 0);
    let client = connect(cap, b"127.0.0.1", port, 1000, 0);
    assert!(client > 0);
    assert_eq!(tls(cap, client, b"localhost", b"", 1, 0, 0, 1000, 0), -9);
    assert_eq!(
        tls(cap, client, b"localhost", b"garbage", 1, 0, 0, 1000, 0),
        -9
    );
    assert_eq!(
        tls(
            cap,
            client,
            b"localhost",
            b"-----END CERTIFICATE-----",
            1,
            0,
            0,
            1000,
            0
        ),
        -9
    );
    assert_eq!(
        tls(
            cap,
            client,
            b"localhost",
            b"-----END CERTIFICATE----- -----BEGIN CERTIFICATE-----",
            1,
            0,
            0,
            1000,
            0
        ),
        -9
    );
    let valid_pem = b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    // ABI 0.5.0 ships a real TLS provider: with the policy checks passed but
    // no TLS peer answering on the accepted raw connection, the handshake is
    // bounded by the declared timeout (STD-E-NET-03). The positive handshake,
    // STD-E-NET-07 verification failure and opt-in disable paths live in
    // `network_closure.rs` with the local CA-signed certificate pair.
    assert_eq!(
        tls(cap, client, b"localhost", valid_pem, 1, 0, 0, 50, 0),
        -3
    );
    assert_eq!(tls(cap, client, b"localhost", b"", 2, 1, 0, 50, 0), -3);
    assert_eq!(tls(cap, client, b"", valid_pem, 1, 0, 0, 1000, 0), -5);
    assert_eq!(
        tls(cap, client, b"bad name", valid_pem, 1, 0, 0, 1000, 0),
        -5
    );
    assert_eq!(tls(cap, 0, b"localhost", valid_pem, 1, 0, 0, 1000, 0), -1);
    assert_eq!(close(cap, client), 0);
    assert_eq!(close(cap, listener), 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn network_capability_guard_masks_and_class() {
    let _g = serial();
    let cap = net_cap();
    assert_eq!(capability_check(cap, 7), 1);
    let read_only = register_capability_with_class(1, b"network", false);
    let write_only = register_capability_with_class(2, b"network", false);
    let fs = register_capability_with_class(7, b"filesystem", false);
    assert_eq!(bind(read_only, b"127.0.0.1", 0, 1), -10);
    assert_eq!(resolve(write_only, b"localhost", 0, 1000, 0), -10);
    assert_eq!(send(read_only, 0, b"x", 1000, 0), -10);
    assert_eq!(recv(write_only, 0, 0, 8, 1000, 0), -10);
    assert_eq!(bind(fs, b"127.0.0.1", 0, 1), -10);
    assert_eq!(bind(0, b"127.0.0.1", 0, 1), -10);
    assert_eq!(close(read_only, 0), -1);
    assert_eq!(recv(read_only, 999_999, 0, 8, 1000, 0), -1);
    let grant = net_grant();
    assert!(grant > 0);
    assert_eq!(capability_check(grant, 7), 1);
    let packed = bind(grant, b"127.0.0.1", 0, 1);
    assert!(packed > 0);
    assert_eq!(close(grant, packed & 0xffff_ffff), 0);
    let old = net_cap();
    assert!(release_capability(old));
    assert_eq!(bind(old, b"127.0.0.1", 0, 1), -10);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn network_handle_close_and_fini_lifecycle() {
    let _g = serial();
    let cap = net_cap();
    let (_, h1) = bind_udp(cap);
    assert_eq!(close(cap, h1), 0);
    assert_eq!(close(cap, h1), -1);
    let (_, h2) = bind_udp(cap);
    assert_eq!(unsafe { themis_rt_fini(0) }, 0);
    assert_eq!(close(cap, h2), -1);
    assert_eq!(capability_check(cap, 7), 1);
}

#[test]
fn extern_wrappers_handle_bad_text_pointers_without_panic() {
    let _g = serial();
    unsafe {
        assert_eq!(themis_rt_net_bind(0, 0, 4, 0, 1), -5);
        assert_eq!(themis_rt_net_connect(0, 0, 4, 0, 1000, 0), -5);
        assert_eq!(themis_rt_net_send(0, 0, 0, 4, 1000, 0), -5);
        assert_eq!(themis_rt_net_udp_send(0, 0, 0, 4, 0, 0, 0, 1000, 0), -5);
        assert_eq!(
            themis_rt_tls_handshake(0, 0, 0, 4, 0, 0, 1, 0, 0, 1000, 0),
            -5
        );
        assert_eq!(themis_rt_net_resolve(0, 0, 4, 0, 1000, 0), -5);
        let host = b"127.0.0.1";
        assert_eq!(themis_rt_net_bind(0, ptr_i64(host), -1, 0, 1), -5);
    }
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn loopback_accept_times_out_on_empty_listener() {
    let _g = serial();
    let cap = net_cap();
    let (_, listener) = bind_tcp(cap);
    assert_eq!(listen(cap, listener, 8, 1000, 0), 0);
    let start = Instant::now();
    assert_eq!(accept(cap, listener, 20, 0), -3);
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_millis(10));
    assert!(elapsed < Duration::from_millis(1000));
    assert_eq!(close(cap, listener), 0);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn resolve_family_filter_applies_to_hostname() {
    let _g = serial();
    let cap = net_cap();
    let v4 = resolve(cap, b"localhost", 1, 1000, 0);
    assert!((1..=8).contains(&v4));
    let v6 = resolve(cap, b"localhost", 2, 1000, 0);
    assert!((1..=8).contains(&v6));
}

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[test]
fn portable_stubs_return_refusal_codes_on_non_macos() {
    let _g = serial();
    assert_eq!(themis_host_runtime::net_bind(1, b"127.0.0.1", 0, 1), -10);
    assert_eq!(themis_host_runtime::net_close(1, 1), -10);
    assert_eq!(
        themis_host_runtime::net_resolve(1, b"localhost", 0, 1000, 0),
        -10
    );
    assert_eq!(
        themis_host_runtime::tls_handshake(1, 1, b"localhost", b"", 1, 0, 0, 1000, 0),
        -8
    );
}

// SPDX-License-Identifier: Apache-2.0
//! Host-runtime blocking-I/O benchmark fixture for `tests/stdlib/network-perf`.
//!
//! Every subcommand drives the real public host-runtime API and prints one
//! JSON line with deterministic counters plus non-normative elapsed/latency
//! samples. The Python runner measures wall time and peak RSS around this
//! process; this binary never records wall-clock timestamps.
//!
//! Subcommands:
//!   tls-handshakes --mode loopback|accept --iterations N [--connections C]
//!   tls-roundtrips --roundtrips N --chunk-size BYTES
//!   http-roundtrips --requests N --connections C [--mode keepalive|close] [--tls]
//!   worker-blocking --blockers W [--cpu-tasks 1]
//!   tls-rotate
//!
//! The `tls-rotate` case is a security regression probe: the same listener
//! first serves the trusted certificate, then the untrusted certificate on the
//! same endpoint; a resumed session must not bypass verification for the new
//! identity.

use std::env;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use themis_host_runtime::{
    init_runtime, net_accept, net_bind, net_close, net_connect, net_listen, net_recv_into,
    net_send, register_capability_with_class, release_capability, scheduler_stats, task_join,
    task_spawn, tls_accept, tls_handshake, tls_loopback,
};

const SERVER_CERT: &[u8] =
    include_bytes!("../../../../../../compiler/crates/host-runtime/tests/certs/server.crt");
const SERVER_KEY: &[u8] =
    include_bytes!("../../../../../../compiler/crates/host-runtime/tests/certs/server.key");
const CA_CERT: &[u8] =
    include_bytes!("../../../../../../compiler/crates/host-runtime/tests/certs/ca.crt");
const UNTRUSTED_CERT: &[u8] =
    include_bytes!("../../../../../../compiler/crates/host-runtime/tests/certs/untrusted.crt");
const UNTRUSTED_KEY: &[u8] =
    include_bytes!("../../../../../../compiler/crates/host-runtime/tests/certs/untrusted.key");

const HTTP_REQUEST: &[u8] = b"GET /api/items?limit=10 HTTP/1.1\r\nHost: localhost\r\n\
Accept: */*\r\nConnection: keep-alive\r\n\r\n";
const HTTP_RESPONSE: &[u8] =
    b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: keep-alive\r\n\r\nwelcome";

fn parse_opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn parse_usize(args: &[String], name: &str, default: usize) -> usize {
    parse_opt(args, name)
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(default)
}

fn fail(message: &str) -> ! {
    eprintln!("network-bench: {}", message);
    process::exit(2);
}

fn percentile(samples: &mut [u64], pct: u64) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    samples.sort_unstable();
    let index = ((samples.len() as u64 - 1) * pct / 100) as usize;
    samples[index]
}

fn sched_fields() -> String {
    let stats = scheduler_stats();
    format!(
        "\"sched_workers_started\":{},\"sched_workers_effective\":{},\"sched_submitted\":{},\"sched_completed\":{}",
        stats.workers_started, stats.workers_effective, stats.submitted, stats.completed
    )
}

// ---------------------------------------------------------------------------
// TLS handshakes: loopback pairs and persistent-listener accept/handshake.
// ---------------------------------------------------------------------------

struct LoopEnv {
    cap: i64,
    iterations: usize,
    handshakes: AtomicU64,
    errors: AtomicU64,
}

unsafe extern "C-unwind" fn loop_handshake_child(env_ptr: i64) -> i64 {
    let env = unsafe { &*(env_ptr as usize as *const LoopEnv) };
    for _ in 0..env.iterations {
        let packed = tls_loopback(
            env.cap,
            SERVER_CERT,
            SERVER_KEY,
            b"localhost",
            CA_CERT,
            1,
            0,
            0,
            4000,
            0,
        );
        if packed <= 0 {
            env.errors.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let server = packed >> 32;
        let client = packed & 0xffff_ffff;
        let _ = net_close(env.cap, server);
        let _ = net_close(env.cap, client);
        env.handshakes.fetch_add(1, Ordering::Relaxed);
    }
    0
}

fn cmd_tls_handshakes(args: &[String]) -> i64 {
    let iterations = parse_usize(args, "--iterations", 64);
    let connections = parse_usize(args, "--connections", 1).max(1);
    let mode = parse_opt(args, "--mode").unwrap_or_else(|| "loopback".to_string());
    let cap = register_capability_with_class(7, b"network", false);
    if cap <= 0 {
        fail("network capability registration failed");
    }
    let started = Instant::now();
    let mut handshakes: u64 = 0;
    let mut errors: u64 = 0;
    if mode == "loopback" {
        if connections == 1 {
            for _ in 0..iterations {
                let packed = tls_loopback(
                    cap,
                    SERVER_CERT,
                    SERVER_KEY,
                    b"localhost",
                    CA_CERT,
                    1,
                    0,
                    0,
                    4000,
                    0,
                );
                if packed <= 0 {
                    errors += 1;
                    continue;
                }
                let server = packed >> 32;
                let client = packed & 0xffff_ffff;
                let _ = net_close(cap, server);
                let _ = net_close(cap, client);
                handshakes += 1;
            }
        } else {
            // Per-connection iteration counts are distributed across tasks;
            // each task gets its own env view over its atomics.
            let mut envs: Vec<Box<LoopEnv>> = Vec::new();
            let mut handles = Vec::new();
            for index in 0..connections {
                let per = iterations / connections
                    + if index < iterations % connections {
                        1
                    } else {
                        0
                    };
                envs.push(Box::new(LoopEnv {
                    cap,
                    iterations: per,
                    handshakes: AtomicU64::new(0),
                    errors: AtomicU64::new(0),
                }));
            }
            for env in &envs {
                let ptr = &**env as *const LoopEnv as usize as i64;
                let handle = task_spawn(
                    81_000,
                    loop_handshake_child as *const () as usize as i64,
                    ptr,
                );
                if handle > 0 {
                    handles.push(handle);
                } else {
                    errors += 1;
                }
            }
            for handle in handles {
                let _ = task_join(handle);
            }
            for env in &envs {
                handshakes += env.handshakes.load(Ordering::Relaxed);
                errors += env.errors.load(Ordering::Relaxed);
            }
        }
    } else if mode == "accept" {
        let bind = net_bind(cap, b"127.0.0.1", 0, 1);
        if bind <= 0 {
            fail("net_bind failed");
        }
        let port = bind >> 32;
        let listener = bind & 0xffff_ffff;
        if net_listen(cap, listener, 64, 4000, 0) != 0 {
            fail("net_listen failed");
        }
        let server = thread::spawn(move || -> (u64, u64) {
            let mut ok = 0u64;
            let mut err = 0u64;
            for _ in 0..iterations {
                let handle = tls_accept(cap, listener, SERVER_CERT, SERVER_KEY, 4000, 0);
                if handle > 0 {
                    ok += 1;
                    let _ = net_close(cap, handle);
                } else {
                    err += 1;
                }
            }
            (ok, err)
        });
        for _ in 0..iterations {
            let raw = net_connect(cap, b"127.0.0.1", port, 4000, 0);
            if raw <= 0 {
                errors += 1;
                continue;
            }
            let handle = tls_handshake(cap, raw, b"localhost", CA_CERT, 1, 0, 0, 4000, 0);
            if handle > 0 {
                handshakes += 1;
                let _ = net_close(cap, handle);
            } else {
                errors += 1;
            }
            let _ = net_close(cap, raw);
        }
        let (server_ok, server_errors) = match server.join() {
            Ok(value) => value,
            Err(_) => fail("accept server thread panicked"),
        };
        errors += server_errors;
        if server_ok != iterations as u64 {
            errors += iterations as u64 - server_ok.min(iterations as u64);
        }
        let _ = net_close(cap, listener);
    } else {
        fail("--mode must be loopback or accept");
    }
    let elapsed_us = started.elapsed().as_micros() as u64;
    let released = release_capability(cap);
    println!(
        "{{\"workload\":\"tls_handshakes\",\"mode\":\"{}\",\"iterations\":{},\"connections\":{},\"handshakes\":{},\"errors\":{},\"elapsed_us\":{},\"cap_released\":{},{}}}",
        mode,
        iterations,
        connections,
        handshakes,
        errors,
        elapsed_us,
        released,
        sched_fields()
    );
    if errors == 0 && handshakes == iterations as u64 && released {
        0
    } else {
        1
    }
}

// ---------------------------------------------------------------------------
// TLS steady-state roundtrips over one established session.
// ---------------------------------------------------------------------------

fn cmd_tls_roundtrips(args: &[String]) -> i64 {
    let roundtrips = parse_usize(args, "--roundtrips", 2000).max(1);
    let chunk_size = parse_usize(args, "--chunk-size", 4096).clamp(1, 1_048_576);
    let cap = register_capability_with_class(7, b"network", false);
    if cap <= 0 {
        fail("network capability registration failed");
    }
    let packed = tls_loopback(
        cap,
        SERVER_CERT,
        SERVER_KEY,
        b"localhost",
        CA_CERT,
        1,
        0,
        0,
        4000,
        0,
    );
    if packed <= 0 {
        fail("tls_loopback failed");
    }
    let server = packed >> 32;
    let client = packed & 0xffff_ffff;
    let echo = thread::spawn(move || -> u64 {
        let mut buf = vec![0u8; chunk_size];
        let mut echoed = 0u64;
        for _ in 0..roundtrips {
            let mut got = 0usize;
            while got < chunk_size {
                let n = net_recv_into(
                    cap,
                    server,
                    buf.as_mut_ptr().wrapping_add(got) as usize as i64,
                    (chunk_size - got) as i64,
                    5000,
                    0,
                );
                if n <= 0 {
                    return echoed;
                }
                got += n as usize;
            }
            let sent = net_send(cap, server, &buf[..chunk_size], 5000, 0);
            if sent != chunk_size as i64 {
                return echoed;
            }
            echoed += chunk_size as u64;
        }
        echoed
    });
    let payload = vec![b'x'; chunk_size];
    let mut recv_buf = vec![0u8; chunk_size];
    let mut samples = Vec::with_capacity(roundtrips);
    let mut bytes = 0u64;
    let mut errors = 0u64;
    let started = Instant::now();
    for _ in 0..roundtrips {
        let tick = Instant::now();
        let sent = net_send(cap, client, &payload, 5000, 0);
        if sent != chunk_size as i64 {
            errors += 1;
            break;
        }
        let mut got = 0usize;
        while got < chunk_size {
            let n = net_recv_into(
                cap,
                client,
                recv_buf.as_mut_ptr().wrapping_add(got) as usize as i64,
                (chunk_size - got) as i64,
                5000,
                0,
            );
            if n <= 0 {
                errors += 1;
                break;
            }
            got += n as usize;
        }
        if got != chunk_size {
            break;
        }
        bytes += (chunk_size * 2) as u64;
        samples.push(tick.elapsed().as_micros() as u64);
    }
    let echoed = match echo.join() {
        Ok(value) => value,
        Err(_) => fail("TLS echo thread panicked"),
    };
    let elapsed_us = started.elapsed().as_micros() as u64;
    let _ = net_close(cap, server);
    let _ = net_close(cap, client);
    let released = release_capability(cap);
    let p50 = percentile(&mut samples, 50);
    let p99 = percentile(&mut samples, 99);
    println!(
        "{{\"workload\":\"tls_roundtrips\",\"roundtrips\":{},\"completed\":{},\"chunk_size\":{},\"bytes\":{},\"echoed\":{},\"errors\":{},\"p50_us\":{},\"p99_us\":{},\"elapsed_us\":{},\"cap_released\":{}}}",
        roundtrips,
        samples.len(),
        chunk_size,
        bytes,
        echoed,
        errors,
        p50,
        p99,
        elapsed_us,
        released
    );
    let expected_echo = (chunk_size * roundtrips) as u64;
    if errors == 0
        && samples.len() == roundtrips
        && echoed == expected_echo
        && bytes == expected_echo * 2
        && released
    {
        0
    } else {
        1
    }
}

// ---------------------------------------------------------------------------
// HTTP/1.1 loops over TCP or TLS: one keep-alive connection vs one connection
// per request, with concurrent client connections driven by the task pool.
// ---------------------------------------------------------------------------

struct HttpEnv {
    cap: i64,
    port: i64,
    requests: usize,
    keepalive: bool,
    tls: bool,
    samples: Mutex<Vec<u64>>,
    errors: AtomicU64,
    bytes: AtomicU64,
}

fn http_roundtrip(env: &HttpEnv, conn: i64) -> bool {
    let tick = Instant::now();
    let sent = net_send(env.cap, conn, HTTP_REQUEST, 5000, 0);
    if sent != HTTP_REQUEST.len() as i64 {
        env.errors.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    let mut buf = vec![0u8; HTTP_RESPONSE.len()];
    let mut got = 0usize;
    while got < buf.len() {
        let n = net_recv_into(
            env.cap,
            conn,
            buf.as_mut_ptr().wrapping_add(got) as usize as i64,
            (buf.len() - got) as i64,
            5000,
            0,
        );
        if n <= 0 {
            env.errors.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        got += n as usize;
    }
    if &buf[..] != HTTP_RESPONSE {
        env.errors.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    env.bytes.fetch_add(
        (HTTP_REQUEST.len() + HTTP_RESPONSE.len()) as u64,
        Ordering::Relaxed,
    );
    env.samples
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(tick.elapsed().as_micros() as u64);
    true
}

fn http_client(env: &HttpEnv) {
    if env.keepalive {
        let conn = if env.tls {
            let raw = net_connect(env.cap, b"127.0.0.1", env.port, 5000, 0);
            if raw <= 0 {
                env.errors.fetch_add(1, Ordering::Relaxed);
                return;
            }
            let tls = tls_handshake(env.cap, raw, b"localhost", CA_CERT, 1, 0, 0, 5000, 0);
            let _ = net_close(env.cap, raw);
            if tls <= 0 {
                env.errors.fetch_add(1, Ordering::Relaxed);
                return;
            }
            tls
        } else {
            let conn = net_connect(env.cap, b"127.0.0.1", env.port, 5000, 0);
            if conn <= 0 {
                env.errors.fetch_add(1, Ordering::Relaxed);
                return;
            }
            conn
        };
        for _ in 0..env.requests {
            if !http_roundtrip(env, conn) {
                break;
            }
        }
        let _ = net_close(env.cap, conn);
    } else {
        for _ in 0..env.requests {
            let conn = if env.tls {
                let raw = net_connect(env.cap, b"127.0.0.1", env.port, 5000, 0);
                if raw <= 0 {
                    env.errors.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let tls = tls_handshake(env.cap, raw, b"localhost", CA_CERT, 1, 0, 0, 5000, 0);
                let _ = net_close(env.cap, raw);
                if tls <= 0 {
                    env.errors.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                tls
            } else {
                let conn = net_connect(env.cap, b"127.0.0.1", env.port, 5000, 0);
                if conn <= 0 {
                    env.errors.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                conn
            };
            let ok = http_roundtrip(env, conn);
            let _ = net_close(env.cap, conn);
            if !ok {
                return;
            }
        }
    }
}

unsafe extern "C-unwind" fn http_client_child(env_ptr: i64) -> i64 {
    let env = unsafe { &*(env_ptr as usize as *const HttpEnv) };
    http_client(env);
    0
}

fn serve_http_connection(cap: i64, conn: i64, keepalive: bool) -> (u64, u64) {
    let mut served = 0u64;
    let mut errors = 0u64;
    let mut buf = [0u8; 4096];
    loop {
        let mut have = 0usize;
        let head_end;
        loop {
            let n = net_recv_into(
                cap,
                conn,
                buf.as_mut_ptr().wrapping_add(have) as usize as i64,
                (buf.len() - have) as i64,
                5000,
                0,
            );
            if n <= 0 {
                if keepalive && have == 0 && n == 0 {
                    return (served, errors);
                }
                errors += 1;
                return (served, errors);
            }
            have += n as usize;
            if let Some(pos) = buf[..have]
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
            {
                head_end = pos + 4;
                break;
            }
            if have == buf.len() {
                errors += 1;
                return (served, errors);
            }
        }
        if head_end > have {
            errors += 1;
            return (served, errors);
        }
        let sent = net_send(cap, conn, HTTP_RESPONSE, 5000, 0);
        if sent != HTTP_RESPONSE.len() as i64 {
            errors += 1;
            return (served, errors);
        }
        served += 1;
        if !keepalive {
            return (served, errors);
        }
    }
}

fn cmd_http_roundtrips(args: &[String]) -> i64 {
    let requests = parse_usize(args, "--requests", 200).max(1);
    let connections = parse_usize(args, "--connections", 1).max(1);
    let mode = parse_opt(args, "--mode").unwrap_or_else(|| "keepalive".to_string());
    let keepalive = mode == "keepalive";
    if !keepalive && mode != "close" {
        fail("--mode must be keepalive or close");
    }
    let tls = args.iter().any(|arg| arg == "--tls");
    let cap = register_capability_with_class(7, b"network", false);
    if cap <= 0 {
        fail("network capability registration failed");
    }
    let bind = net_bind(cap, b"127.0.0.1", 0, 1);
    if bind <= 0 {
        fail("net_bind failed");
    }
    let port = bind >> 32;
    let listener = bind & 0xffff_ffff;
    if net_listen(cap, listener, 128, 5000, 0) != 0 {
        fail("net_listen failed");
    }
    let expected_connections = if keepalive {
        connections
    } else {
        connections * requests
    };
    let server = thread::spawn(move || -> (u64, u64, u64) {
        let mut connections_served = 0u64;
        let mut requests_served = 0u64;
        let mut errors = 0u64;
        let mut workers = Vec::new();
        for _ in 0..expected_connections {
            let conn = if tls {
                tls_accept(cap, listener, SERVER_CERT, SERVER_KEY, 15000, 0)
            } else {
                net_accept(cap, listener, 15000, 0)
            };
            if conn <= 0 {
                errors += 1;
                continue;
            }
            connections_served += 1;
            let handle = thread::spawn(move || serve_http_connection(cap, conn, keepalive));
            workers.push(handle);
        }
        for worker in workers {
            match worker.join() {
                Ok((served, errs)) => {
                    requests_served += served;
                    errors += errs;
                }
                Err(_) => errors += 1,
            }
        }
        (connections_served, requests_served, errors)
    });
    let env = Arc::new(HttpEnv {
        cap,
        port,
        requests,
        keepalive,
        tls,
        samples: Mutex::new(Vec::with_capacity(connections * requests)),
        errors: AtomicU64::new(0),
        bytes: AtomicU64::new(0),
    });
    let mut handles = Vec::new();
    if connections == 1 {
        http_client(&env);
    } else {
        for _ in 0..connections {
            let ptr = &*env as *const HttpEnv as usize as i64;
            let handle = task_spawn(82_000, http_client_child as *const () as usize as i64, ptr);
            if handle > 0 {
                handles.push(handle);
            } else {
                env.errors.fetch_add(1, Ordering::Relaxed);
            }
        }
        for handle in handles {
            let _ = task_join(handle);
        }
    }
    let (server_connections, server_requests, server_errors) = match server.join() {
        Ok(value) => value,
        Err(_) => fail("HTTP server thread panicked"),
    };
    let _ = net_close(cap, listener);
    let released = release_capability(cap);
    let mut samples = env
        .samples
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let p50 = percentile(&mut samples, 50);
    let p99 = percentile(&mut samples, 99);
    let errors = env.errors.load(Ordering::Relaxed) + server_errors;
    let bytes = env.bytes.load(Ordering::Relaxed);
    let completed = samples.len();
    println!(
        "{{\"workload\":\"http_roundtrips\",\"requests\":{},\"connections\":{},\"mode\":\"{}\",\"tls\":{},\"completed\":{},\"bytes\":{},\"server_connections\":{},\"server_requests\":{},\"errors\":{},\"p50_us\":{},\"p99_us\":{},\"cap_released\":{},{}}}",
        requests,
        connections,
        mode,
        tls,
        completed,
        bytes,
        server_connections,
        server_requests,
        errors,
        p50,
        p99,
        released,
        sched_fields()
    );
    let expected_total = requests * connections;
    if errors == 0
        && completed == expected_total
        && server_connections == expected_connections as u64
        && server_requests == expected_total as u64
        && released
    {
        0
    } else {
        1
    }
}

// ---------------------------------------------------------------------------
// Worker blocking: all pool workers wait in blocking receives while a CPU
// task is queued; unblocking the sockets lets the CPU task run.
// ---------------------------------------------------------------------------

struct BlockEnv {
    cap: i64,
    handle: i64,
}

unsafe extern "C-unwind" fn block_recv_child(env_ptr: i64) -> i64 {
    let env = unsafe { &*(env_ptr as usize as *const BlockEnv) };
    let mut buf = [0u8; 1];
    let n = net_recv_into(
        env.cap,
        env.handle,
        buf.as_mut_ptr() as usize as i64,
        1,
        5000,
        0,
    );
    if n == 1 {
        0
    } else {
        1
    }
}

unsafe extern "C-unwind" fn cpu_child(_env: i64) -> i64 {
    let mut value = 0u64;
    for index in 0..1000u64 {
        value = value.wrapping_add(index);
    }
    std::hint::black_box(value);
    0
}

fn cmd_worker_blocking(args: &[String]) -> i64 {
    let requested_blockers = parse_usize(args, "--blockers", 4).max(1);
    let cap = register_capability_with_class(7, b"network", false);
    if cap <= 0 {
        fail("network capability registration failed");
    }
    // Warm the scheduler so the worker count is observable.
    let warm_scope = 83_000;
    let warm = task_spawn(warm_scope, cpu_child as *const () as usize as i64, 0);
    if warm > 0 {
        let _ = task_join(warm);
    }
    // Worker startup is asynchronous: wait until every configured worker has
    // recorded its start before measuring the fully blocked pool.
    let mut workers = scheduler_stats().workers_started.max(1);
    for _ in 0..2000 {
        let stats = scheduler_stats();
        if stats.workers_started >= stats.workers_effective {
            workers = stats.workers_started;
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let effective = scheduler_stats().workers_effective;
    let blockers = requested_blockers.min(workers);

    // Baseline: one CPU task with idle workers, observed without joining.
    let baseline_scope = 83_010;
    let before = scheduler_stats().completed;
    let tick = Instant::now();
    let baseline_handle = task_spawn(baseline_scope, cpu_child as *const () as usize as i64, 0);
    if baseline_handle <= 0 {
        fail("baseline CPU task spawn refused");
    }
    let mut baseline_us = 0u64;
    for _ in 0..20_000 {
        if scheduler_stats().completed > before {
            baseline_us = tick.elapsed().as_micros() as u64;
            break;
        }
        thread::sleep(Duration::from_micros(100));
    }
    let _ = task_join(baseline_handle);

    // Prepare one TCP loopback pair per blocker. The blocker reads the server
    // side; main holds the client side and releases bytes after the probe.
    let mut pairs: Vec<(i64, i64)> = Vec::new();
    for _ in 0..blockers {
        let bind = net_bind(cap, b"127.0.0.1", 0, 1);
        if bind <= 0 {
            fail("net_bind failed");
        }
        let port = bind >> 32;
        let listener = bind & 0xffff_ffff;
        if net_listen(cap, listener, 8, 2000, 0) != 0 {
            fail("net_listen failed");
        }
        let client = net_connect(cap, b"127.0.0.1", port, 2000, 0);
        let server = net_accept(cap, listener, 2000, 0);
        let _ = net_close(cap, listener);
        if client <= 0 || server <= 0 {
            fail("blocking socket pair setup failed");
        }
        pairs.push((client, server));
    }
    let mut envs: Vec<Box<BlockEnv>> = Vec::new();
    let mut blocker_handles = Vec::new();
    for (_, server) in &pairs {
        envs.push(Box::new(BlockEnv {
            cap,
            handle: *server,
        }));
    }
    for env in &envs {
        let ptr = &**env as *const BlockEnv as usize as i64;
        let handle = task_spawn(83_020, block_recv_child as *const () as usize as i64, ptr);
        if handle > 0 {
            blocker_handles.push(handle);
        }
    }
    let mut blocked_running = 0usize;
    let mut queued_while_blocked = 0usize;
    for _ in 0..20_000 {
        let stats = scheduler_stats();
        blocked_running = stats.running;
        queued_while_blocked = stats.queued;
        if stats.running >= blockers && stats.queued == 0 {
            break;
        }
        thread::sleep(Duration::from_micros(100));
    }
    let completed_before_cpu = scheduler_stats().completed;
    let probe_scope = 83_030;
    let cpu_handle = task_spawn(probe_scope, cpu_child as *const () as usize as i64, 0);
    if cpu_handle <= 0 {
        fail("probe CPU task spawn refused");
    }
    // Give idle workers ample time to pick up the CPU task; if every worker is
    // blocked in a receive, the task stays queued during this window.
    thread::sleep(Duration::from_millis(150));
    let blocked_completed = scheduler_stats()
        .completed
        .saturating_sub(completed_before_cpu);
    let blocked_queued = scheduler_stats().queued;
    let unblock_tick = Instant::now();
    for (client, _) in &pairs {
        let _ = net_send(cap, *client, b"x", 1000, 0);
    }
    for handle in blocker_handles {
        let _ = task_join(handle);
    }
    let status = task_join(cpu_handle);
    let unblocked_us = unblock_tick.elapsed().as_micros() as u64;
    for (client, server) in &pairs {
        let _ = net_close(cap, *client);
        let _ = net_close(cap, *server);
    }
    let released = release_capability(cap);
    println!(
        "{{\"workload\":\"worker_blocking\",\"workers_started\":{},\"workers_effective\":{},\"blockers\":{},\"blocked_running\":{},\"queued_while_blocked\":{},\"blocked_completed\":{},\"blocked_queued\":{},\"probe_window_ms\":150,\"baseline_us\":{},\"unblocked_us\":{},\"probe_status\":{},\"cap_released\":{}}}",
        workers,
        effective,
        blockers,
        blocked_running,
        queued_while_blocked,
        blocked_completed,
        blocked_queued,
        baseline_us,
        unblocked_us,
        status,
        released
    );
    if blockers == workers
        && blocked_running >= blockers
        && blocked_completed == 0
        && blocked_queued >= 1
        && status == 0
        && released
    {
        0
    } else {
        1
    }
}

// ---------------------------------------------------------------------------
// TLS session-resumption rotation probe: same listener, different server cert.
// ---------------------------------------------------------------------------

fn cmd_tls_rotate() -> i64 {
    let cap = register_capability_with_class(7, b"network", false);
    if cap <= 0 {
        fail("network capability registration failed");
    }
    let bind = net_bind(cap, b"127.0.0.1", 0, 1);
    if bind <= 0 {
        fail("net_bind failed");
    }
    let port = bind >> 32;
    let listener = bind & 0xffff_ffff;
    if net_listen(cap, listener, 8, 4000, 0) != 0 {
        fail("net_listen failed");
    }
    let server = thread::spawn(move || -> (i64, i64) {
        let first = tls_accept(cap, listener, SERVER_CERT, SERVER_KEY, 4000, 0);
        if first > 0 {
            let _ = net_close(cap, first);
        }
        let second = tls_accept(cap, listener, UNTRUSTED_CERT, UNTRUSTED_KEY, 4000, 0);
        if second > 0 {
            let _ = net_close(cap, second);
        }
        (first, second)
    });
    let raw1 = net_connect(cap, b"127.0.0.1", port, 4000, 0);
    let first = if raw1 > 0 {
        let handle = tls_handshake(cap, raw1, b"localhost", CA_CERT, 1, 0, 0, 4000, 0);
        let _ = net_close(cap, raw1);
        if handle > 0 {
            let _ = net_close(cap, handle);
        }
        handle
    } else {
        raw1
    };
    let raw2 = net_connect(cap, b"127.0.0.1", port, 4000, 0);
    let second = if raw2 > 0 {
        let handle = tls_handshake(cap, raw2, b"localhost", CA_CERT, 1, 0, 0, 4000, 0);
        let _ = net_close(cap, raw2);
        if handle > 0 {
            let _ = net_close(cap, handle);
        }
        handle
    } else {
        raw2
    };
    let (server_first, server_second) = match server.join() {
        Ok(value) => value,
        Err(_) => fail("TLS rotation server thread panicked"),
    };
    let _ = net_close(cap, listener);
    let released = release_capability(cap);
    println!(
        "{{\"workload\":\"tls_rotate\",\"first\":{},\"second\":{},\"server_first\":{},\"server_second\":{},\"cap_released\":{}}}",
        first, second, server_first, server_second, released
    );
    if first > 0 && second == -7 && released {
        0
    } else {
        1
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        fail("usage: network-bench <tls-handshakes|tls-roundtrips|http-roundtrips|worker-blocking|tls-rotate> [options]");
    };
    let rest = &args[1..];
    let init = init_runtime(&[]);
    if init != 0 {
        fail("runtime init failed");
    }
    let status = match command {
        "tls-handshakes" => cmd_tls_handshakes(rest),
        "tls-roundtrips" => cmd_tls_roundtrips(rest),
        "http-roundtrips" => cmd_http_roundtrips(rest),
        "worker-blocking" => cmd_worker_blocking(rest),
        "tls-rotate" => cmd_tls_rotate(),
        _ => fail("unknown subcommand"),
    };
    process::exit(status as i32);
}

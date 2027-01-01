// SPDX-License-Identifier: Apache-2.0
//! Host-runtime benchmark fixture for `tests/runtime-perf`.
//!
//! The fixture runs real public host-runtime ABI calls and prints one JSON
//! line with deterministic counters. The Python runner measures wall time and
//! peak RSS around this process; this binary never records timestamps.
//!
//! Subcommands:
//!   scheduler --tasks N --batch B
//!   fs --file PATH --iterations N --chunk-size BYTES [--mode direct|fallback]
//!   tls --iterations N
//!   tcp --bytes N --chunk-size BYTES

use std::env;
use std::process;
use std::thread;

use themis_host_runtime::{
    init_runtime, register_capability_with_class, release_capability, task_join, task_spawn,
};

const SERVER_CERT: &[u8] =
    include_bytes!("../../../../../compiler/crates/host-runtime/tests/certs/server.crt");
const SERVER_KEY: &[u8] =
    include_bytes!("../../../../../compiler/crates/host-runtime/tests/certs/server.key");
const CA_CERT: &[u8] =
    include_bytes!("../../../../../compiler/crates/host-runtime/tests/certs/ca.crt");

extern "C" {
    fn themis_rt_fs_open(cap: i64, path_ptr: i64, path_len: i64, flags: i64) -> i64;
    fn themis_rt_fs_seek(cap: i64, handle: i64, offset: i64, whence: i64) -> i64;
    fn themis_rt_fs_read(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64;
    fn themis_rt_fs_read_bytes(cap: i64, handle: i64, heap: i64, max_len: i64) -> i64;
    fn themis_rt_fs_close(cap: i64, handle: i64) -> i64;
    fn themis_rt_buf_len(handle: i64) -> i64;
    fn themis_rt_buf_release(handle: i64) -> i64;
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
    fn themis_rt_net_close(cap: i64, handle: i64) -> i64;
    fn themis_rt_tls_loopback(
        cap: i64,
        cert_ptr: i64,
        cert_len: i64,
        key_ptr: i64,
        key_len: i64,
        name_ptr: i64,
        name_len: i64,
        anchors_ptr: i64,
        anchors_len: i64,
        verify_mode: i64,
        opt_in: i64,
        entropy_source: i64,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> i64;
}

fn ptr_i64(bytes: &[u8]) -> i64 {
    bytes.as_ptr() as usize as i64
}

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
    eprintln!("runtime-bench: {}", message);
    process::exit(2);
}

unsafe extern "C-unwind" fn scheduler_child(env_ptr: i64) -> i64 {
    let value = env_ptr.wrapping_add(1);
    std::hint::black_box(value);
    0
}

fn cmd_scheduler(args: &[String]) -> i64 {
    let tasks = parse_usize(args, "--tasks", 4096);
    let batch = parse_usize(args, "--batch", 64).max(1);
    let batches = tasks / batch;
    let mut joined: u64 = 0;
    let mut refused: u64 = 0;
    let mut bad_join: u64 = 0;
    let entry = scheduler_child as *const () as usize as i64;
    for batch_index in 0..batches {
        let scope = 10_000 + batch_index as i64;
        let mut handles: Vec<i64> = Vec::with_capacity(batch);
        for index in 0..batch {
            let handle = task_spawn(scope, entry, index as i64);
            if handle > 0 {
                handles.push(handle);
            } else {
                refused += 1;
            }
        }
        for handle in handles {
            let status = task_join(handle);
            if status == 0 {
                joined += 1;
            } else {
                bad_join += 1;
            }
        }
    }
    let spawned_tasks = batches * batch;
    println!(
        "{{\"workload\":\"scheduler\",\"tasks\":{},\"joined\":{},\"refused\":{},\"bad_join\":{}}}",
        spawned_tasks, joined, refused, bad_join
    );
    if refused == 0 && bad_join == 0 && joined as usize == spawned_tasks {
        0
    } else {
        1
    }
}

fn cmd_fs(args: &[String]) -> i64 {
    let path = match parse_opt(args, "--file") {
        Some(path) => path,
        None => fail("fs requires --file PATH"),
    };
    let iterations = parse_usize(args, "--iterations", 1);
    let chunk_size = parse_usize(args, "--chunk-size", 1024 * 1024);
    let mode = parse_opt(args, "--mode").unwrap_or_else(|| "direct".to_string());
    if !(1..=1024 * 1024).contains(&chunk_size) {
        fail("--chunk-size must be in 1..=1048576");
    }
    let path_bytes = path.as_bytes();
    let cap = register_capability_with_class(3, b"filesystem", false);
    if cap <= 0 {
        fail("filesystem capability registration failed");
    }
    let handle = unsafe { themis_rt_fs_open(cap, ptr_i64(path_bytes), path_bytes.len() as i64, 1) };
    if handle <= 0 {
        fail("fs_open failed");
    }
    let mut buf = vec![0u8; chunk_size];
    let mut bytes_read: u64 = 0;
    let mut eof_reads: u64 = 0;
    for _ in 0..iterations {
        if unsafe { themis_rt_fs_seek(cap, handle, 0, 0) } != 0 {
            fail("fs_seek failed");
        }
        if mode == "direct" {
            loop {
                let n = unsafe {
                    themis_rt_fs_read(
                        cap,
                        handle,
                        buf.as_mut_ptr() as usize as i64,
                        buf.len() as i64,
                    )
                };
                if n < 0 {
                    fail("fs_read failed");
                }
                if n == 0 {
                    eof_reads += 1;
                    break;
                }
                bytes_read += n as u64;
            }
        } else if mode == "fallback" {
            loop {
                let hb = unsafe { themis_rt_fs_read_bytes(cap, handle, 0, chunk_size as i64) };
                if hb <= 0 {
                    fail("fs_read_bytes failed");
                }
                let len = unsafe { themis_rt_buf_len(hb) };
                if unsafe { themis_rt_buf_release(hb) } != 0 {
                    fail("buf_release failed");
                }
                if len < 0 {
                    fail("buf_len failed");
                }
                if len == 0 {
                    eof_reads += 1;
                    break;
                }
                bytes_read += len as u64;
            }
        } else {
            fail("--mode must be direct or fallback");
        }
    }
    let closed = unsafe { themis_rt_fs_close(cap, handle) };
    let released = release_capability(cap);
    println!(
        "{{\"workload\":\"fs_{}\",\"iterations\":{},\"chunk_size\":{},\"bytes_read\":{},\"eof_reads\":{},\"closed\":{},\"cap_released\":{}}}",
        mode, iterations, chunk_size, bytes_read, eof_reads, closed, released
    );
    if closed == 0 && released {
        0
    } else {
        1
    }
}

fn cmd_tls(args: &[String]) -> i64 {
    let iterations = parse_usize(args, "--iterations", 64);
    let cap = register_capability_with_class(7, b"network", false);
    if cap <= 0 {
        fail("network capability registration failed");
    }
    let mut handshakes: u64 = 0;
    for _ in 0..iterations {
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
        if packed <= 0 {
            fail("tls_loopback failed");
        }
        let server = packed >> 32;
        let client = packed & 0xffff_ffff;
        if unsafe { themis_rt_net_close(cap, server) } != 0 {
            fail("net_close(server tls) failed");
        }
        if unsafe { themis_rt_net_close(cap, client) } != 0 {
            fail("net_close(client tls) failed");
        }
        handshakes += 1;
    }
    let released = release_capability(cap);
    println!(
        "{{\"workload\":\"tls\",\"handshakes\":{},\"cap_released\":{}}}",
        handshakes, released
    );
    if released {
        0
    } else {
        1
    }
}

fn cmd_tcp(args: &[String]) -> i64 {
    let total_bytes = parse_usize(args, "--bytes", 16 * 1024 * 1024);
    let chunk_size = parse_usize(args, "--chunk-size", 64 * 1024);
    if chunk_size == 0 || total_bytes == 0 {
        fail("--bytes and --chunk-size must be positive");
    }
    let cap = register_capability_with_class(7, b"network", false);
    if cap <= 0 {
        fail("network capability registration failed");
    }
    let host = b"127.0.0.1";
    let bind = unsafe { themis_rt_net_bind(cap, ptr_i64(host), host.len() as i64, 0, 1) };
    if bind <= 0 {
        fail("net_bind failed");
    }
    let port = bind >> 32;
    let listener = bind & 0xffff_ffff;
    if unsafe { themis_rt_net_listen(cap, listener, 8, 2000, 0) } != 0 {
        fail("net_listen failed");
    }
    let client =
        unsafe { themis_rt_net_connect(cap, ptr_i64(host), host.len() as i64, port, 2000, 0) };
    if client <= 0 {
        fail("net_connect failed");
    }
    let server = unsafe { themis_rt_net_accept(cap, listener, 2000, 0) };
    if server <= 0 {
        fail("net_accept failed");
    }
    let receiver = thread::spawn(move || {
        let mut buf = vec![0u8; chunk_size];
        let mut received: u64 = 0;
        while (received as usize) < total_bytes {
            let want = chunk_size.min(total_bytes - received as usize);
            let n = unsafe {
                themis_rt_net_recv_into(
                    cap,
                    server,
                    buf.as_mut_ptr() as usize as i64,
                    want as i64,
                    5000,
                    0,
                )
            };
            if n <= 0 {
                return Err(format!("net_recv_into returned {}", n));
            }
            received += n as u64;
        }
        Ok(received)
    });
    let payload = vec![b'p'; chunk_size];
    let mut sent: u64 = 0;
    while (sent as usize) < total_bytes {
        let want = chunk_size.min(total_bytes - sent as usize);
        let n = unsafe {
            themis_rt_net_send(
                cap,
                client,
                payload.as_ptr() as usize as i64,
                want as i64,
                5000,
                0,
            )
        };
        if n <= 0 {
            fail("net_send failed");
        }
        sent += n as u64;
    }
    let received = match receiver.join() {
        Ok(Ok(received)) => received,
        Ok(Err(error)) => fail(&error),
        Err(_) => fail("receiver thread panicked"),
    };
    let mut close_ok = true;
    for handle in [server, client, listener] {
        if unsafe { themis_rt_net_close(cap, handle) } != 0 {
            close_ok = false;
        }
    }
    let released = release_capability(cap);
    println!(
        "{{\"workload\":\"tcp\",\"bytes_sent\":{},\"bytes_received\":{},\"chunk_size\":{},\"closed\":{},\"cap_released\":{}}}",
        sent, received, chunk_size, close_ok, released
    );
    if sent == total_bytes as u64 && received == total_bytes as u64 && close_ok && released {
        0
    } else {
        1
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        fail("usage: runtime-bench <scheduler|fs|tls|tcp> [options]");
    };
    let rest = &args[1..];
    // The fixture is an executable application: initialize the runtime from
    // the inherited THEMIS_RESOURCE_* contract before any workload runs.
    let init = init_runtime(&[]);
    if init != 0 {
        fail("runtime init failed");
    }
    let status = match command {
        "scheduler" => cmd_scheduler(rest),
        "fs" => cmd_fs(rest),
        "tls" => cmd_tls(rest),
        "tcp" => cmd_tcp(rest),
        _ => fail("unknown subcommand"),
    };
    process::exit(status as i32);
}

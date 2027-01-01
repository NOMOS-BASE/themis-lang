// SPDX-License-Identifier: Apache-2.0
//! Regression for prompt return of `call --cancel-after-ms`.
//!
//! The fake node delays the dispatch by 100 ms and holds the cancel request
//! for 1.5 s. The dispatch therefore succeeds while the cancel helper is still
//! blocked inside its own cancel request. The CLI must return as soon as the
//! dispatch completes, without joining the helper: a bounded 250 ms join would
//! make the call take about 350 ms and an unbounded join about 520 ms. The test
//! runs the call three times and checks the fastest run so scheduler load does
//! not turn a prompt-return regression test into a timing flake.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const DISPATCH_DELAY_MS: u64 = 100;
const CANCEL_HOLD_MS: u64 = 1500;

fn temp_fake_response() -> &'static str {
    r#"{"caller":"cli","export":"math.add","node_id":"node-fake","record_kind":"dist_dispatch_response","request_id":"r-prompt","result":5,"schema_version":"1.0","status":"ok","timeout_ms":1500}"#
}

fn read_request(stream: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        let count = stream.read(&mut chunk).ok()?;
        if count == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..count]);
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let first_line = lines.next()?.to_string();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse::<usize>().unwrap_or(0);
            }
        }
    }
    let mut body = buffer[head_end + 4..].to_vec();
    while body.len() < content_length {
        let count = stream.read(&mut chunk).ok()?;
        if count == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..count]);
    }
    body.truncate(content_length);
    Some((first_line, body))
}

fn write_json(stream: &mut TcpStream, body: &str) {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn handle_connection(mut stream: TcpStream) {
    let Some((request_line, _body)) = read_request(&mut stream) else {
        return;
    };
    let mut parts = request_line.split(' ');
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    if method == "POST" && path == "/v1/dispatch" {
        thread::sleep(Duration::from_millis(DISPATCH_DELAY_MS));
        write_json(&mut stream, temp_fake_response());
    } else if method == "POST" && path == "/v1/cancel" {
        // Hold the helper's cancel request well beyond the dispatch completion
        // and beyond the helper's own 500 ms client timeout.
        thread::sleep(Duration::from_millis(CANCEL_HOLD_MS));
        let body = r#"{"node_id":"node-fake","record_kind":"dist_cancel_response","request_id":"r-prompt","schema_version":"1.0","status":"cancelled"}"#;
        write_json(&mut stream, body);
    } else {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
}

fn start_fake() -> (String, Arc<AtomicBool>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let accept_stop = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        while !accept_stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    thread::spawn(move || handle_connection(stream));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        }
    });
    (format!("http://{}", addr), stop, handle)
}

#[test]
fn successful_call_returns_without_waiting_for_the_cancel_helper() {
    let (url, stop, accept_loop) = start_fake();
    let mut fastest: Option<Duration> = None;
    for attempt in 0..3 {
        let started = Instant::now();
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_themis-dist"))
            .args([
                "call",
                "--node",
                &url,
                "--export",
                "math.add",
                "--args",
                "[2,3]",
                "--caller",
                "cli",
                "--capability",
                "cap-token",
                "--request-id",
                "r-prompt",
                "--timeout-ms",
                "1500",
                "--cancel-after-ms",
                "20",
            ])
            .output()
            .expect("run themis-dist call");
        let elapsed = started.elapsed();
        fastest = Some(match fastest {
            Some(current) if current <= elapsed => current,
            _ => elapsed,
        });
        assert!(
            output.status.success(),
            "call attempt {} failed: {}",
            attempt,
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("\"result\":5"),
            "attempt {} unexpected stdout: {}",
            attempt,
            stdout
        );
    }
    stop.store(true, Ordering::SeqCst);
    let _ = accept_loop.join();
    let elapsed = fastest.unwrap_or_default();
    assert!(
        elapsed < Duration::from_millis(300),
        "successful call waited for the cancel helper: fastest of 3 runs took {:?} (dispatch delay {} ms, cancel hold {} ms)",
        elapsed,
        DISPATCH_DELAY_MS,
        CANCEL_HOLD_MS
    );
}

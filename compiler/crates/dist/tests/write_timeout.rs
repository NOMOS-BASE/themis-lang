// SPDX-License-Identifier: Apache-2.0
//! Black-box regression for the separate response-write deadline and its
//! error reporting.
//!
//! A node is started with a short `--response-timeout-ms`; a client dispatches
//! an export that echoes a multi-megabyte value and then stops reading the
//! response. The node must stop writing at the response-write deadline, report
//! the failed write on standard error, and keep serving later requests.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use themis_dist::client::DistClient;
use themis_dist::protocol::{dispatch_request_value, DispatchRequest};
use themis_tir::{canonical_json, Value};

const NODE_CONFIG: &str = r#"{
  "schema_version": "1.0",
  "record_kind": "dist_node_config",
  "node_id": "node-write-test",
  "allowed_callers": ["cli"],
  "exports": [
    {
      "name": "echo.value",
      "module_id": "fixture.echo",
      "generation": "fixture.echo@g1",
      "params": [{"name": "v", "type": "value"}],
      "policy": {"class": "generic", "rights": ["call"], "audit": false},
      "body": {"var": "v"}
    }
  ],
  "capabilities": [
    {
      "caller_id": "cli",
      "token": "cap-token",
      "class": "generic",
      "rights": ["call"],
      "parent": null,
      "audit": false
    }
  ]
}"#;

#[test]
fn response_write_failure_is_reported_and_the_node_keeps_serving() {
    let root = std::env::temp_dir().join(format!("themis-dist-write-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let config = root.join("node.json");
    std::fs::write(&config, NODE_CONFIG).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_themis-dist"))
        .args([
            "serve",
            "--config",
            config.to_str().unwrap(),
            "--bind",
            "127.0.0.1:0",
            "--max-body-bytes",
            "16777216",
            "--max-timeout-ms",
            "10000",
            "--request-timeout-ms",
            "5000",
            "--response-timeout-ms",
            "100",
            "--drain-timeout-ms",
            "1000",
            "--admin-token",
            "admin-secret",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn themis-dist serve");

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let url = line
        .trim()
        .split_whitespace()
        .nth(1)
        .unwrap_or_else(|| panic!("unexpected readiness line: {:?}", line))
        .to_string();
    let authority = url.strip_prefix("http://").unwrap().to_string();

    // Dispatch an echo export with a multi-megabyte string result and then
    // never read the response.
    let big = "x".repeat(3 * 1024 * 1024);
    let request = DispatchRequest {
        request_id: "r-big".to_string(),
        caller: "cli".to_string(),
        capability: "cap-token".to_string(),
        export: "echo.value".to_string(),
        args: vec![Value::String(big)],
        timeout_ms: 5000,
    };
    let body = canonical_json(&dispatch_request_value(&request)).unwrap();
    let mut stream = TcpStream::connect(&authority).expect("connect to node");
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        stream,
        "POST /v1/dispatch HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        authority,
        body.len()
    )
    .unwrap();
    stream.write_all(&body).unwrap();
    stream.flush().unwrap();

    // The response write must give up at its own deadline and log the outcome.
    let started = Instant::now();
    let stderr = child.stderr.take().unwrap();
    let mut err_reader = BufReader::new(stderr);
    let mut log_line = String::new();
    err_reader.read_line(&mut log_line).unwrap();
    assert!(
        log_line.contains("themis-dist: response write failed: timed out after 100 ms"),
        "unexpected node diagnostic: {:?}",
        log_line
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "response write did not stop at its deadline: {:?}",
        started.elapsed()
    );
    drop(stream);

    // The failed write does not take the node down or poison later requests.
    let client = DistClient::new(&url, 2000).unwrap();
    let health = client.health().unwrap();
    assert_eq!(health.get("status").and_then(Value::as_str), Some("ok"));
    let shutdown = client.shutdown("admin-secret").unwrap();
    assert_eq!(
        shutdown.get("status").and_then(Value::as_str),
        Some("draining")
    );
    let status = child.wait().expect("wait for node server");
    assert!(status.success(), "node exit status: {:?}", status);
    let _ = std::fs::remove_dir_all(&root);
}

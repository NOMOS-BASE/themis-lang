// SPDX-License-Identifier: Apache-2.0
//! In-process loopback tests for the distributed runtime node and client:
//! dispatch, capability and authority denials, deterministic failures,
//! invocation timeout, cooperative cancellation, the process-isolated
//! executable bridge and graceful shutdown.

#![cfg(unix)]

use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use themis_dist::client::DistClient;
use themis_dist::error::{
    DIST_ERR_ARGS, DIST_ERR_AUTHORITY, DIST_ERR_CANCELLED, DIST_ERR_CAPABILITY_DENIED,
    DIST_ERR_CONNECTION, DIST_ERR_DUPLICATE_REQUEST, DIST_ERR_EXPORT_NOT_FOUND, DIST_ERR_REMOTE,
    DIST_ERR_TIMEOUT, DIST_ERR_UNAUTHORIZED, DIST_ERR_UNKNOWN_REQUEST,
};
use themis_dist::protocol::DispatchRequest;
use themis_dist::server::{serve_on, ServeConfig};
use themis_tir::Value;

fn temp_root(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!(
        "themis-dist-engine-test-{}-{}",
        std::process::id(),
        tag
    ));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

fn write_script(root: &Path, name: &str, body: &str) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, format!("#!/bin/sh\n{}\n", body)).unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).unwrap();
    path
}

fn config_json(probe: &Path, slow: &Path) -> String {
    let mut exports: Vec<String> = vec![
        r#"{"name":"math.add","module_id":"fixture.math","generation":"fixture.math@g1","params":[{"name":"a","type":"int"},{"name":"b","type":"int"}],"policy":{"class":"generic","rights":["call"],"audit":false},"body":{"op":"add","args":[{"var":"a"},{"var":"b"}]}}"#.to_string(),
        r#"{"name":"math.div","module_id":"fixture.math","generation":"fixture.math@g1","params":[{"name":"a","type":"int"},{"name":"b","type":"int"}],"policy":{"class":"generic","rights":["call"],"audit":false},"body":{"op":"div","args":[{"var":"a"},{"var":"b"}]}}"#.to_string(),
        r#"{"name":"slow.wait","module_id":"fixture.slow","generation":"fixture.slow@g1","params":[{"name":"ms","type":"int"}],"policy":{"class":"generic","rights":["call"],"audit":false},"body":{"op":"do","args":[{"op":"sleep","args":[{"var":"ms"}]},{"const":"done"}]}}"#.to_string(),
        r#"{"name":"guarded.export","module_id":"fixture.guard","generation":"fixture.guard@g1","params":[],"policy":{"class":"network","rights":["call","write"],"audit":false},"body":{"const":"guarded"}}"#.to_string(),
        format!(
            r#"{{"name":"exec.probe","module_id":"fixture.exec","generation":"fixture.exec@g1","kind":"exec","params":[],"policy":{{"class":"process_control","rights":["call"],"audit":true}},"executable":"{}"}}"#,
            probe.display()
        ),
        format!(
            r#"{{"name":"exec.slow","module_id":"fixture.exec","generation":"fixture.exec@g1","kind":"exec","params":[],"policy":{{"class":"process_control","rights":["call"],"audit":true}},"executable":"{}"}}"#,
            slow.display()
        ),
    ];
    exports.sort();
    let exports = exports.join(",");
    let capabilities = [
        r#"{"caller_id":"cli","token":"cap-generic-all","class":"generic","rights":["call","read","write","attenuate"],"parent":null,"audit":false}"#,
        r#"{"caller_id":"cli","token":"cap-generic-call","class":"generic","rights":["call"],"parent":"cap-generic-all","audit":false}"#,
        r#"{"caller_id":"cli","token":"cap-generic-read","class":"generic","rights":["read"],"parent":"cap-generic-all","audit":false}"#,
        r#"{"caller_id":"cli","token":"cap-net-call","class":"network","rights":["call"],"parent":null,"audit":false}"#,
        r#"{"caller_id":"cli","token":"cap-root-proc","class":"process_control","rights":["call"],"parent":null,"audit":true}"#,
        r#"{"caller_id":"other","token":"cap-other-call","class":"generic","rights":["call"],"parent":null,"audit":false}"#,
    ]
    .join(",");
    format!(
        r#"{{"schema_version":"1.0","record_kind":"dist_node_config","node_id":"node-a","allowed_callers":["cli","other"],"exports":[{}],"capabilities":[{}]}}"#,
        exports, capabilities
    )
}

struct Harness {
    client: DistClient,
    root: PathBuf,
    receiver: mpsc::Receiver<()>,
    handle: thread::JoinHandle<()>,
}

fn start(tag: &str) -> Harness {
    let root = temp_root(tag);
    let probe = write_script(&root, "probe.sh", "exit 7");
    let slow = write_script(&root, "slow.sh", "sleep 5\nexit 0");
    let config_path = root.join("node.json");
    fs::write(&config_path, config_json(&probe, &slow)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let mut config = ServeConfig::new(addr, config_path);
    config.admin_token = Some("admin-secret".to_string());
    config.max_body_bytes = 8192;
    config.max_timeout_ms = 5000;
    config.request_timeout_ms = 2000;
    config.drain_timeout_ms = 4000;
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let result = serve_on(listener, config, false);
        let _ = sender.send(());
        if let Err(error) = result {
            eprintln!("node stopped with {}", error);
        }
    });
    let client = DistClient::new(&format!("http://{}", addr), 5000).unwrap();
    Harness {
        client,
        root,
        receiver,
        handle,
    }
}

fn request(
    id: &str,
    export: &str,
    capability: &str,
    args: Vec<Value>,
    timeout_ms: u64,
) -> DispatchRequest {
    DispatchRequest {
        request_id: id.to_string(),
        caller: "cli".to_string(),
        capability: capability.to_string(),
        export: export.to_string(),
        args,
        timeout_ms,
    }
}

#[test]
fn dispatch_capabilities_failures_timeouts_and_shutdown() {
    let harness = start("dispatch");
    let client = &harness.client;

    let health = client.health().unwrap();
    assert_eq!(
        health.get("node_id").and_then(Value::as_str),
        Some("node-a")
    );
    let exports = client.exports().unwrap();
    let text = String::from_utf8(themis_tir::canonical_json(&exports).unwrap()).unwrap();
    assert!(text.contains("\"kind\":\"expr\""));
    assert!(text.contains("\"kind\":\"exec\""));
    assert!(
        !text.contains("probe.sh"),
        "executable host path must not be disclosed"
    );
    assert!(
        !text.contains("cap-generic-call"),
        "capability tokens must not be disclosed"
    );

    // Happy path: typed args, echoed identity and effective timeout.
    let response = client
        .dispatch(&request(
            "r-add",
            "math.add",
            "cap-generic-call",
            vec![Value::Int(2), Value::Int(3)],
            1000,
        ))
        .unwrap();
    assert_eq!(response.get("result"), Some(&Value::Int(5)));
    assert_eq!(
        response.get("node_id").and_then(Value::as_str),
        Some("node-a")
    );
    assert_eq!(
        response.get("timeout_ms").and_then(Value::as_i64),
        Some(1000)
    );
    assert_eq!(response.get("status").and_then(Value::as_str), Some("ok"));

    // Authority and capability denials.
    let error = client
        .dispatch(&request(
            "r-no-cap",
            "math.add",
            "",
            vec![Value::Int(1), Value::Int(1)],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_UNAUTHORIZED);
    let error = client
        .dispatch(&request(
            "r-unknown-cap",
            "math.add",
            "cap-bogus",
            vec![Value::Int(1), Value::Int(1)],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
    let error = client
        .dispatch(&request(
            "r-read",
            "math.add",
            "cap-generic-read",
            vec![Value::Int(1), Value::Int(1)],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
    let error = client
        .dispatch(&request(
            "r-network-with-generic",
            "guarded.export",
            "cap-generic-all",
            vec![],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
    let error = client
        .dispatch(&request(
            "r-net-missing-right",
            "guarded.export",
            "cap-net-call",
            vec![],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
    assert!(error.message.contains("write"));
    let mut wrong_caller = request(
        "r-wrong-caller",
        "math.add",
        "cap-generic-call",
        vec![Value::Int(1), Value::Int(1)],
        1000,
    );
    wrong_caller.caller = "other".to_string();
    let error = client.dispatch(&wrong_caller).unwrap_err();
    assert_eq!(error.code, DIST_ERR_AUTHORITY);
    let mut mallory = request(
        "r-mallory",
        "math.add",
        "cap-generic-call",
        vec![Value::Int(1), Value::Int(1)],
        1000,
    );
    mallory.caller = "mallory".to_string();
    let error = client.dispatch(&mallory).unwrap_err();
    assert_eq!(error.code, DIST_ERR_AUTHORITY);
    // The allowed "other" caller with its own capability works.
    let mut other = request(
        "r-other",
        "math.add",
        "cap-other-call",
        vec![Value::Int(4), Value::Int(5)],
        1000,
    );
    other.caller = "other".to_string();
    assert_eq!(
        client.dispatch(&other).unwrap().get("result"),
        Some(&Value::Int(9))
    );

    // Export lookup, typed arguments and remote evaluation failures.
    let error = client
        .dispatch(&request(
            "r-missing-export",
            "missing.export",
            "cap-generic-call",
            vec![],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_EXPORT_NOT_FOUND);
    let error = client
        .dispatch(&request(
            "r-arity",
            "math.add",
            "cap-generic-call",
            vec![Value::Int(1)],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_ARGS);
    let error = client
        .dispatch(&request(
            "r-type",
            "math.add",
            "cap-generic-call",
            vec![Value::String("x".to_string()), Value::Int(1)],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_ARGS);
    let error = client
        .dispatch(&request(
            "r-div-zero",
            "math.div",
            "cap-generic-call",
            vec![Value::Int(1), Value::Int(0)],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_REMOTE);
    assert!(error.message.contains("division by zero"));

    // Invocation timeout: the handler is stopped at the deadline.
    let started = Instant::now();
    let error = client
        .dispatch(&request(
            "r-timeout",
            "slow.wait",
            "cap-generic-call",
            vec![Value::Int(400)],
            80,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_TIMEOUT);
    assert!(started.elapsed() < Duration::from_millis(350));

    // Cooperative cancellation of an in-flight expression dispatch.
    let client_for_thread = client.clone();
    let cancel_request = request(
        "r-cancel",
        "slow.wait",
        "cap-generic-call",
        vec![Value::Int(900)],
        3000,
    );
    let handle = thread::spawn(move || client_for_thread.dispatch(&cancel_request));
    thread::sleep(Duration::from_millis(120));
    // A different capability of the same caller cannot cancel the request.
    let error = client
        .cancel("cli", "cap-generic-all", "r-cancel")
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_AUTHORITY);
    let cancelled = client
        .cancel("cli", "cap-generic-call", "r-cancel")
        .unwrap();
    assert_eq!(
        cancelled.get("status").and_then(Value::as_str),
        Some("cancelled")
    );
    let error = handle.join().unwrap().unwrap_err();
    assert_eq!(error.code, DIST_ERR_CANCELLED);
    let error = client
        .cancel("cli", "cap-generic-call", "r-cancel")
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_UNKNOWN_REQUEST);

    // Duplicate in-flight request ids are refused.
    let client_for_thread = client.clone();
    let dup_request = request(
        "r-dup",
        "slow.wait",
        "cap-generic-call",
        vec![Value::Int(900)],
        3000,
    );
    let handle = thread::spawn(move || client_for_thread.dispatch(&dup_request));
    thread::sleep(Duration::from_millis(120));
    let error = client
        .dispatch(&request(
            "r-dup",
            "slow.wait",
            "cap-generic-call",
            vec![Value::Int(10)],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_DUPLICATE_REQUEST);
    client.cancel("cli", "cap-generic-call", "r-dup").unwrap();
    let error = handle.join().unwrap().unwrap_err();
    assert_eq!(error.code, DIST_ERR_CANCELLED);

    // Process-isolated executable bridge: a real child process exit status is
    // the integer result; an audited process_control root grant is required.
    let error = client
        .dispatch(&request("r-exec-no-cap", "exec.probe", "", vec![], 1000))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_UNAUTHORIZED);
    let error = client
        .dispatch(&request(
            "r-exec-generic",
            "exec.probe",
            "cap-generic-call",
            vec![],
            1000,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
    let response = client
        .dispatch(&request(
            "r-exec",
            "exec.probe",
            "cap-root-proc",
            vec![],
            1000,
        ))
        .unwrap();
    assert_eq!(response.get("result"), Some(&Value::Int(7)));

    // Timeout and cancellation kill the child process.
    let started = Instant::now();
    let error = client
        .dispatch(&request(
            "r-exec-timeout",
            "exec.slow",
            "cap-root-proc",
            vec![],
            100,
        ))
        .unwrap_err();
    assert_eq!(error.code, DIST_ERR_TIMEOUT);
    assert!(started.elapsed() < Duration::from_millis(400));
    let client_for_thread = client.clone();
    let exec_request = request("r-exec-cancel", "exec.slow", "cap-root-proc", vec![], 3000);
    let handle = thread::spawn(move || client_for_thread.dispatch(&exec_request));
    thread::sleep(Duration::from_millis(120));
    client
        .cancel("cli", "cap-root-proc", "r-exec-cancel")
        .unwrap();
    let error = handle.join().unwrap().unwrap_err();
    assert_eq!(error.code, DIST_ERR_CANCELLED);

    // Admin shutdown: wrong token refused, right token drains the node.
    let error = client.shutdown("wrong").unwrap_err();
    assert_eq!(error.code, DIST_ERR_AUTHORITY);
    let shutdown = client.shutdown("admin-secret").unwrap();
    assert_eq!(
        shutdown.get("status").and_then(Value::as_str),
        Some("draining")
    );
    harness
        .receiver
        .recv_timeout(Duration::from_secs(6))
        .expect("node did not drain after shutdown");
    let _ = harness.handle.join();
    let error = client.health().unwrap_err();
    assert_eq!(error.code, DIST_ERR_CONNECTION);
    let _ = fs::remove_dir_all(&harness.root);
}

#[test]
fn grace_period_drains_an_in_flight_dispatch() {
    let harness = start("drain");
    let client = &harness.client;
    let client_for_thread = client.clone();
    let slow_request = request(
        "r-drain",
        "slow.wait",
        "cap-generic-call",
        vec![Value::Int(400)],
        3000,
    );
    let handle = thread::spawn(move || client_for_thread.dispatch(&slow_request));
    thread::sleep(Duration::from_millis(100));
    let shutdown = client.shutdown("admin-secret").unwrap();
    assert_eq!(
        shutdown.get("status").and_then(Value::as_str),
        Some("draining")
    );
    // The in-flight dispatch completes before the process exits.
    let response = handle.join().unwrap().unwrap();
    assert_eq!(
        response.get("result"),
        Some(&Value::String("done".to_string()))
    );
    harness
        .receiver
        .recv_timeout(Duration::from_secs(6))
        .expect("node did not drain after shutdown");
    let _ = harness.handle.join();
    let _ = fs::remove_dir_all(&harness.root);
}

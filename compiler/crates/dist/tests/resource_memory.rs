//! Runtime resource contract memory-budget evidence for the distributed node:
//! a low-cap invocation is refused with the closed `DIST-ERR-RESOURCE` error
//! while the node stays alive and releases the failed invocation's charge.

#![cfg(unix)]

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use themis_dist::client::DistClient;
use themis_dist::error::DIST_ERR_RESOURCE;
use themis_dist::protocol::DispatchRequest;
use themis_dist::server::{serve_on, ServeConfig};
use themis_tir::Value;

const CONFIG: &str = r#"{"schema_version":"1.0","record_kind":"dist_node_config","node_id":"node-memory","allowed_callers":["cli"],"exports":[{"name":"math.add","module_id":"fixture.math","generation":"fixture.math@g1","params":[{"name":"a","type":"int"},{"name":"b","type":"int"}],"policy":{"class":"generic","rights":["call"],"audit":false},"body":{"op":"add","args":[{"var":"a"},{"var":"b"}]}},{"name":"big.echo","module_id":"fixture.big","generation":"fixture.big@g1","params":[{"name":"x","type":"text"}],"policy":{"class":"generic","rights":["call"],"audit":false},"body":{"var":"x"}}],"capabilities":[{"caller_id":"cli","token":"cap-generic-all","class":"generic","rights":["call","read","write","attenuate"],"parent":null,"audit":false}]}"#;

fn temp_config() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "themis-dist-mem-{}-{}.json",
        std::process::id(),
        nanos
    ));
    fs::write(&path, CONFIG).expect("write config");
    path
}

#[test]
fn low_cap_invocation_refused_with_dist_err_resource_and_node_stays_alive() {
    // 16 MiB budget -> 2 MiB reserve -> 14 MiB usable capacity.
    std::env::set_var("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216");
    std::env::set_var("THEMIS_RESOURCE_TOTAL_CORES", "10");
    std::env::set_var("THEMIS_RESOURCE_USABLE_CORES", "10");
    let config_path = temp_config();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let mut config = ServeConfig::new(addr, config_path.clone());
    config.admin_token = Some("admin-secret".to_string());
    config.max_body_bytes = 20_000_000;
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let result = serve_on(listener, config, false);
        let _ = sender.send(());
        if let Err(error) = result {
            eprintln!("node stopped with {}", error);
        }
    });
    let client = DistClient::new(&format!("http://{}", addr), 20_000).expect("client");
    let big = DispatchRequest {
        request_id: "req-big-memory".to_string(),
        caller: "cli".to_string(),
        capability: "cap-generic-all".to_string(),
        export: "big.echo".to_string(),
        args: vec![Value::String("x".repeat(15 * 1024 * 1024))],
        timeout_ms: 10_000,
    };
    let error = client.dispatch(&big).expect_err("memory budget overrun");
    assert_eq!(error.code, DIST_ERR_RESOURCE, "error: {error}");
    assert!(
        error.message.contains(
            "exceeded the memory budget of 16777216 bytes while evaluating the invocation"
        ),
        "message: {}",
        error.message
    );
    // The node is still serving; the failed invocation's charge was released.
    let health = client.health().expect("health after memory refusal");
    assert!(format!("{:?}", health).contains("node-memory"));
    let small = DispatchRequest {
        request_id: "req-small-after-memory".to_string(),
        caller: "cli".to_string(),
        capability: "cap-generic-all".to_string(),
        export: "math.add".to_string(),
        args: vec![Value::Int(1), Value::Int(2)],
        timeout_ms: 5000,
    };
    let value = client
        .dispatch(&small)
        .expect("small dispatch after refusal");
    assert!(
        format!("{:?}", value).contains("Int(3)"),
        "small result: {:?}",
        value
    );
    client
        .shutdown("admin-secret")
        .expect("shutdown after memory refusal");
    let _ = receiver.recv_timeout(Duration::from_secs(5));
    let _ = handle.join();
    let _ = fs::remove_file(&config_path);
    let (used, peak, capacity, limit) = themis_dist::resource::memory_snapshot();
    assert_eq!(used, 0, "memory ledger leaked after shutdown");
    assert_eq!(limit, 16_777_216);
    assert!(capacity > 0 && capacity < limit);
    assert!(peak <= capacity, "peak {peak} > capacity {capacity}");
}

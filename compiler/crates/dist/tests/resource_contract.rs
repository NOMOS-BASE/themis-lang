//! Runtime resource contract (`THEMIS_RESOURCE_*`) evidence for the
//! distributed node: invalid ambient contract is a usage error (exit 2) at
//! startup, and an in-process CPU-budget overrun maps to the closed
//! `DIST-ERR-RESOURCE` invocation error while the node keeps serving.

#![cfg(unix)]

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use themis_dist::client::DistClient;
use themis_dist::error::DIST_ERR_RESOURCE;
use themis_dist::protocol::DispatchRequest;
use themis_dist::server::{serve_on, ServeConfig};
use themis_tir::Value;

const BIN: &str = env!("CARGO_BIN_EXE_themis-dist");

const CONFIG: &str = r#"{"schema_version":"1.0","record_kind":"dist_node_config","node_id":"node-resource","allowed_callers":["cli"],"exports":[{"name":"math.add","module_id":"fixture.math","generation":"fixture.math@g1","params":[{"name":"a","type":"int"},{"name":"b","type":"int"}],"policy":{"class":"generic","rights":["call"],"audit":false},"body":{"op":"add","args":[{"var":"a"},{"var":"b"}]}}],"capabilities":[{"caller_id":"cli","token":"cap-generic-all","class":"generic","rights":["call","read","write","attenuate"],"parent":null,"audit":false}]}"#;

fn temp_path(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "themis-dist-res-{}-{}-{}.json",
        label,
        std::process::id(),
        nanos
    ))
}

fn write_config() -> PathBuf {
    let path = temp_path("node");
    fs::write(&path, CONFIG).expect("write config");
    path
}

#[test]
fn invalid_ambient_contract_is_usage_exit_2() {
    let config = write_config();
    let output = Command::new(BIN)
        .args([
            "serve",
            "--config",
            config.to_str().unwrap(),
            "--bind",
            "127.0.0.1:0",
        ])
        .env_clear()
        .env("THEMIS_RESOURCE_CPU_BUDGET_US", "0")
        .output()
        .expect("run themis-dist serve");
    let _ = fs::remove_file(&config);
    assert_eq!(
        output.status.code(),
        Some(2),
        "expected usage exit 2\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(stderr.contains("DIST-ERR-USAGE"), "stderr:\n{stderr}");
    assert!(
        stderr.contains("RES-E-CPU-BUDGET-FORMAT"),
        "stderr:\n{stderr}"
    );
}

#[test]
fn cpu_budget_overrun_maps_to_dist_err_resource_and_node_stays_alive() {
    // One in-process node with a 1 microsecond process CPU budget: every
    // dispatch checkpoint overruns, but the node must stay alive.
    std::env::set_var("THEMIS_RESOURCE_CPU_BUDGET_US", "1");
    std::env::set_var("THEMIS_RESOURCE_TOTAL_CORES", "10");
    std::env::set_var("THEMIS_RESOURCE_USABLE_CORES", "10");
    let config_path = write_config();
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let mut config = ServeConfig::new(addr, config_path.clone());
    config.admin_token = Some("admin-secret".to_string());
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let result = serve_on(listener, config, false);
        let _ = sender.send(());
        if let Err(error) = result {
            eprintln!("node stopped with {}", error);
        }
    });
    let client = DistClient::new(&format!("http://{}", addr), 5000).expect("client");
    let request = DispatchRequest {
        request_id: "req-cpu-budget".to_string(),
        caller: "cli".to_string(),
        capability: "cap-generic-all".to_string(),
        export: "math.add".to_string(),
        args: vec![Value::Int(1), Value::Int(2)],
        timeout_ms: 5000,
    };
    let error = client.dispatch(&request).expect_err("CPU budget overrun");
    assert_eq!(error.code, DIST_ERR_RESOURCE, "error: {error}");
    assert!(
        error
            .message
            .contains("exceeded the CPU budget of 1 us at an evaluation checkpoint"),
        "message: {}",
        error.message
    );
    assert!(
        !error.message.contains("evaluation step budget"),
        "message: {}",
        error.message
    );
    // The node is still serving after the overrun.
    let health = client.health().expect("health after overrun");
    assert!(
        format!("{:?}", health).contains("node-resource"),
        "health: {:?}",
        health
    );
    // A second invocation also maps to DIST-ERR-RESOURCE (the active-request
    // entry for the failed request was released).
    let mut second = request.clone();
    second.request_id = "req-cpu-budget-2".to_string();
    let error = client.dispatch(&second).expect_err("second overrun");
    assert_eq!(error.code, DIST_ERR_RESOURCE, "error: {error}");
    client
        .shutdown("admin-secret")
        .expect("shutdown after overruns");
    let _ = receiver.recv_timeout(Duration::from_secs(5));
    let _ = handle.join();
    let _ = fs::remove_file(&config_path);
}

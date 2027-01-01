// SPDX-License-Identifier: Apache-2.0
//! Deterministic process-isolated executable-bridge tests.
//!
//! Covers load-time executable path validation (relative, missing, directory
//! and non-executable paths rejected; absolute and symlink paths accepted),
//! fresh path resolution at spawn with no cached metadata/symlink target,
//! immediate-exit, timeout, cancellation and node survival after an invalid
//! executable dispatch.

#![cfg(unix)]

use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use themis_dist::client::DistClient;
use themis_dist::config::{ExportKind, NodeConfig};
use themis_dist::error::{DIST_ERR_CANCELLED, DIST_ERR_CONFIG, DIST_ERR_EXEC, DIST_ERR_TIMEOUT};
use themis_dist::protocol::DispatchRequest;
use themis_dist::server::{serve_on, ServeConfig};
use themis_tir::Value;

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> TempDir {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "themis-dist-exec-bridge-{}-{}-{}",
            label,
            std::process::id(),
            nanos
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_script(path: &Path, body: &str, mode: u32) {
    fs::write(path, format!("#!/bin/sh\n{}\n", body)).expect("write script");
    let mut permissions = fs::metadata(path).expect("script metadata").permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions).expect("script permissions");
}

fn config_json(executable: &str) -> String {
    format!(
        r#"{{"schema_version":"1.0","record_kind":"dist_node_config","node_id":"node-exec","allowed_callers":["cli"],"exports":[{{"name":"exec.tiny","module_id":"fixture.exec","generation":"fixture.exec@g1","kind":"exec","params":[],"policy":{{"class":"process_control","rights":["call"],"audit":true}},"executable":"{}"}}],"capabilities":[{{"caller_id":"cli","token":"cap-root-proc","class":"process_control","rights":["call"],"parent":null,"audit":true}}]}}"#,
        executable
    )
}

fn write_config(dir: &Path, name: &str, executable: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, config_json(executable)).expect("write node config");
    path
}

fn request(request_id: &str, timeout_ms: u64) -> DispatchRequest {
    DispatchRequest {
        request_id: request_id.to_string(),
        caller: "cli".to_string(),
        capability: "cap-root-proc".to_string(),
        export: "exec.tiny".to_string(),
        args: Vec::new(),
        timeout_ms,
    }
}

struct RunningNode {
    url: String,
    done: mpsc::Receiver<()>,
    handle: thread::JoinHandle<()>,
}

fn start_node(config_path: &Path) -> RunningNode {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
    let addr = listener.local_addr().expect("listener address");
    let mut config = ServeConfig::new(addr, config_path.to_path_buf());
    config.admin_token = Some("admin-secret".to_string());
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let result = serve_on(listener, config, false);
        let _ = sender.send(());
        if let Err(error) = result {
            eprintln!("node stopped with {}", error);
        }
    });
    RunningNode {
        url: format!("http://{}", addr),
        done: receiver,
        handle,
    }
}

fn stop_node(node: RunningNode, client: &DistClient) {
    client.shutdown("admin-secret").expect("shutdown");
    node.done
        .recv_timeout(Duration::from_secs(5))
        .expect("node exit signal");
    node.handle.join().expect("join node thread");
}

fn assert_healthy(client: &DistClient) {
    let health = client.health().expect("health after exec failure");
    assert!(
        format!("{:?}", health).contains("node-exec"),
        "health: {:?}",
        health
    );
}

fn wait_for_pidfile(path: &Path) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(pid) = text.trim().parse::<u32>() {
                return pid;
            }
        }
        assert!(
            Instant::now() < deadline,
            "child did not write its pid file {}",
            path.display()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn process_alive(pid: u32) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("kill -0 {} 2>/dev/null", pid))
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn wait_until_dead(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while process_alive(pid) {
        assert!(
            Instant::now() < deadline,
            "exec child {} was not killed and reaped",
            pid
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn config_validation_rejects_relative_and_invalid_executables_and_accepts_absolute_and_symlink_paths(
) {
    let dir = TempDir::new("config");
    let ok = dir.0.join("ok-app");
    write_script(&ok, "exit 7", 0o755);
    let not_executable = dir.0.join("not-executable");
    write_script(&not_executable, "exit 7", 0o644);
    let directory = dir.0.join("directory");
    fs::create_dir_all(&directory).expect("create directory");
    let link = dir.0.join("link-app");
    symlink(&ok, &link).expect("create symlink");

    // Relative path is rejected at config load.
    let path = write_config(&dir.0, "relative.json", "relative-app");
    let error = NodeConfig::from_file(&path).expect_err("relative path");
    assert_eq!(error.code, DIST_ERR_CONFIG);
    assert!(
        error.message.contains("must be absolute"),
        "{}",
        error.message
    );

    // Missing path is rejected at config load.
    let missing = dir.0.join("missing-app");
    let path = write_config(&dir.0, "missing.json", &missing.display().to_string());
    let error = NodeConfig::from_file(&path).expect_err("missing path");
    assert_eq!(error.code, DIST_ERR_CONFIG);
    assert!(
        error.message.contains("does not exist"),
        "{}",
        error.message
    );

    // A directory is not a regular executable file.
    let path = write_config(&dir.0, "directory.json", &directory.display().to_string());
    let error = NodeConfig::from_file(&path).expect_err("directory path");
    assert_eq!(error.code, DIST_ERR_CONFIG);
    assert!(
        error.message.contains("not a regular file"),
        "{}",
        error.message
    );

    // A regular file without an execute bit is rejected.
    let path = write_config(
        &dir.0,
        "not-executable.json",
        &not_executable.display().to_string(),
    );
    let error = NodeConfig::from_file(&path).expect_err("non-executable path");
    assert_eq!(error.code, DIST_ERR_CONFIG);
    assert!(
        error.message.contains("not executable"),
        "{}",
        error.message
    );

    // An absolute executable path is accepted and retained as configured.
    let path = write_config(&dir.0, "absolute.json", &ok.display().to_string());
    let config = NodeConfig::from_file(&path).expect("absolute path");
    match &config.exports.get("exec.tiny").expect("export").kind {
        ExportKind::Exec { executable } => assert_eq!(executable, &ok),
        other => panic!("unexpected kind: {:?}", other),
    }

    // A symlink to an executable is accepted, but the symlink path itself is
    // retained (the target is not resolved or cached at config load).
    let path = write_config(&dir.0, "symlink.json", &link.display().to_string());
    let config = NodeConfig::from_file(&path).expect("symlink path");
    match &config.exports.get("exec.tiny").expect("export").kind {
        ExportKind::Exec { executable } => assert_eq!(executable, &link),
        other => panic!("unexpected kind: {:?}", other),
    }
}

#[test]
fn executable_changes_are_revalidated_at_spawn_and_the_node_stays_alive() {
    let dir = TempDir::new("spawn");
    let target_a = dir.0.join("target-a");
    let target_b = dir.0.join("target-b");
    write_script(&target_a, "exit 7", 0o755);
    write_script(&target_b, "exit 9", 0o755);
    let link = dir.0.join("link-app");
    symlink(&target_a, &link).expect("create symlink");
    let config_path = write_config(&dir.0, "node.json", &link.display().to_string());
    let node = start_node(&config_path);
    let client = DistClient::new(&node.url, 5000).expect("client");

    // The symlink target selected at dispatch time determines the result.
    let response = client
        .dispatch(&request("r-link-a", 5000))
        .expect("dispatch a");
    assert_eq!(response.get("result"), Some(&Value::Int(7)));

    // Repointing the symlink after config load is observed on the next spawn:
    // no resolved target or metadata is cached for dispatch.
    fs::remove_file(&link).expect("remove old link");
    symlink(&target_b, &link).expect("create new link");
    let response = client
        .dispatch(&request("r-link-b", 5000))
        .expect("dispatch b");
    assert_eq!(response.get("result"), Some(&Value::Int(9)));

    // Making the current target non-executable after load is observed at spawn
    // as a deterministic DIST-ERR-EXEC; the node remains healthy.
    let mut permissions = fs::metadata(&target_b).expect("metadata").permissions();
    permissions.set_mode(0o644);
    fs::set_permissions(&target_b, permissions).expect("chmod non-executable");
    let error = client
        .dispatch(&request("r-not-executable", 5000))
        .expect_err("non-executable at spawn");
    assert_eq!(error.code, DIST_ERR_EXEC);
    assert!(
        error.message.contains("spawn failed: permission denied"),
        "{}",
        error.message
    );
    assert_healthy(&client);

    // Restoring the execute bit makes the same path succeed again.
    let mut permissions = fs::metadata(&target_b).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&target_b, permissions).expect("chmod executable");
    let response = client
        .dispatch(&request("r-executable-again", 5000))
        .expect("dispatch after chmod");
    assert_eq!(response.get("result"), Some(&Value::Int(9)));

    // Removing the target while the symlink remains is a missing-executable
    // spawn failure; the node still serves health and shuts down cleanly.
    fs::remove_file(&target_b).expect("remove target");
    let error = client
        .dispatch(&request("r-missing-target", 5000))
        .expect_err("missing target at spawn");
    assert_eq!(error.code, DIST_ERR_EXEC);
    assert!(
        error.message.contains("spawn failed: executable not found"),
        "{}",
        error.message
    );
    assert_healthy(&client);
    stop_node(node, &client);
}

#[test]
fn timeout_and_cancel_kill_the_child_and_the_node_stays_alive() {
    let dir = TempDir::new("timeout");
    let pidfile = dir.0.join("child.pid");
    let slow = dir.0.join("slow-app");
    fs::write(
        &slow,
        format!(
            "#!/bin/sh\necho $$ > '{}'\nexec sleep 30\n",
            pidfile.display()
        ),
    )
    .expect("write slow script");
    let mut permissions = fs::metadata(&slow).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&slow, permissions).expect("chmod slow");
    let config_path = write_config(&dir.0, "node.json", &slow.display().to_string());
    let node = start_node(&config_path);
    let client = DistClient::new(&node.url, 5000).expect("client");

    // Invocation deadline: the child is killed and reaped and the node lives.
    let started = Instant::now();
    let error = client
        .dispatch(&request("r-timeout", 800))
        .expect_err("timeout");
    assert_eq!(error.code, DIST_ERR_TIMEOUT);
    assert!(started.elapsed() < Duration::from_secs(2));
    let timed_pid = wait_for_pidfile(&pidfile);
    wait_until_dead(timed_pid);
    assert_healthy(&client);

    // Out-of-band cancel: the child is killed and reaped and the node lives.
    fs::remove_file(&pidfile).expect("remove first pidfile");
    let thread_client = client.clone();
    let handle = thread::spawn(move || thread_client.dispatch(&request("r-cancel", 5000)));
    let cancelled_pid = wait_for_pidfile(&pidfile);
    client
        .cancel("cli", "cap-root-proc", "r-cancel")
        .expect("cancel");
    let error = handle
        .join()
        .expect("join dispatch")
        .expect_err("cancelled");
    assert_eq!(error.code, DIST_ERR_CANCELLED);
    wait_until_dead(cancelled_pid);
    assert_healthy(&client);
    stop_node(node, &client);
}

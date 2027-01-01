// SPDX-License-Identifier: Apache-2.0
//! In-process loopback round-trip tests for the registry server and client.

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use themis_pkg::digest::package_content_hash_from_files;
use themis_registry::blob::PackageBlob;
use themis_registry::client::RegistryClient;
use themis_registry::error::{
    REG_ERR_FORBIDDEN, REG_ERR_METHOD, REG_ERR_NOT_FOUND, REG_ERR_UNAUTHORIZED,
};
use themis_registry::json::obj;
use themis_registry::server::{serve_on, ServeConfig};
use themis_tir::Value;

fn temp_root(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!(
        "themis-registry-http-test-{}-{}",
        std::process::id(),
        tag
    ));
    let _ = fs::remove_dir_all(&base);
    base
}

fn package_dir(root: &Path, name: &str, version: &str, body: &[u8], revision: &str) -> PathBuf {
    let dir = root.join("pkg").join(format!("{}-{}", name, version));
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.ans"), body).unwrap();
    let files = vec![("src/lib.ans".to_string(), body.to_vec())];
    let content_hash = package_content_hash_from_files(&files).unwrap();
    let manifest = obj(vec![
        ("schema_version", Value::String("1.0".to_string())),
        ("record_kind", Value::String("package_manifest".to_string())),
        ("name", Value::String(name.to_string())),
        ("version", Value::String(version.to_string())),
        ("source_revision", Value::String(revision.to_string())),
        ("content_hash", content_hash.to_value()),
        ("dependencies", Value::Array(Vec::new())),
        (
            "targets",
            Value::Array(vec![obj(vec![
                (
                    "triple",
                    Value::String("arm64-apple-macosx14.0.0".to_string()),
                ),
                ("abi_profile_version", Value::String("0.0.1".to_string())),
                ("cpu", Value::String("generic".to_string())),
                ("features", Value::Array(Vec::new())),
            ])]),
        ),
        ("capability_requirements", Value::Array(Vec::new())),
        ("license", Value::String("Apache-2.0".to_string())),
        ("policy_metadata", Value::Null),
        ("provenance", Value::Null),
    ]);
    fs::write(
        dir.join("themis.manifest.json"),
        themis_tir::canonical_json(&manifest).unwrap(),
    )
    .unwrap();
    dir
}

fn start_server(
    tag: &str,
    token: Option<&str>,
    admin_token: Option<&str>,
    read_only: bool,
) -> (
    RegistryClient,
    PathBuf,
    mpsc::Receiver<()>,
    thread::JoinHandle<()>,
) {
    let root = temp_root(tag);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let mut config = ServeConfig::new(addr, root.clone());
    config.token = token.map(str::to_string);
    config.admin_token = admin_token.map(str::to_string);
    config.read_only = read_only;
    config.request_timeout_ms = 2000;
    config.drain_timeout_ms = 3000;
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let result = serve_on(listener, config, false);
        let _ = sender.send(());
        if let Err(error) = result {
            eprintln!("registry server stopped with {}", error);
        }
    });
    let client = RegistryClient::new(&format!("http://{}", addr), 5000).unwrap();
    (client, root, receiver, handle)
}

fn stop_server(
    client: &RegistryClient,
    root: &Path,
    receiver: mpsc::Receiver<()>,
    handle: thread::JoinHandle<()>,
) {
    let _ = client.shutdown("admin-secret");
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("server did not drain after shutdown");
    let _ = handle.join();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn publish_fetch_yank_roundtrip_over_loopback() {
    let (client, root, receiver, handle) =
        start_server("roundtrip", Some("secret"), Some("admin-secret"), false);
    let health = client.health().unwrap();
    assert_eq!(
        health.get("record_kind").and_then(Value::as_str),
        Some("registry_health")
    );
    assert_eq!(health.get("status").and_then(Value::as_str), Some("ok"));

    let pkg = package_dir(
        &root,
        "demo_lib",
        "1.0.0",
        b"fn answer() -> Int { 42 }",
        "rev-1",
    );
    let (blob, bytes, blob_hash) = PackageBlob::from_package_dir(&pkg).unwrap();

    // A mutation without the bearer token is refused.
    let error = client.publish(&blob, &bytes, None).unwrap_err();
    assert_eq!(error.code, REG_ERR_UNAUTHORIZED);
    // A wrong bearer token is refused.
    let error = client.publish(&blob, &bytes, Some("wrong")).unwrap_err();
    assert_eq!(error.code, REG_ERR_UNAUTHORIZED);

    let published = client.publish(&blob, &bytes, Some("secret")).unwrap();
    assert_eq!(
        published.get("record_kind").and_then(Value::as_str),
        Some("registry_publish_result")
    );
    assert_eq!(
        published.get("created").and_then(Value::as_bool),
        Some(true)
    );
    let again = client.publish(&blob, &bytes, Some("secret")).unwrap();
    assert_eq!(again.get("created").and_then(Value::as_bool), Some(false));

    let (record, fetched, fetched_bytes) = client.fetch_verified("demo_lib", "1.0.0").unwrap();
    assert_eq!(fetched.content_hash, blob.content_hash);
    assert_eq!(fetched_bytes, bytes);
    assert_eq!(fetched.files, blob.files);
    assert_eq!(record.get("yanked").and_then(Value::as_bool), Some(false));
    let echoed_blob_hash = record
        .get("blob_hash")
        .unwrap()
        .get("digest")
        .unwrap()
        .as_str()
        .unwrap();
    assert_eq!(echoed_blob_hash, blob_hash.digest);

    // Yank hides nothing from fetch: the blob stays readable with a warning
    // state in the record.
    let yanked = client
        .yank("demo_lib", "1.0.0", "broken build", None, Some("secret"))
        .unwrap();
    assert_eq!(
        yanked.get("record_kind").and_then(Value::as_str),
        Some("registry_yank_result")
    );
    assert_eq!(
        yanked
            .get("package")
            .unwrap()
            .get("yanked")
            .and_then(Value::as_bool),
        Some(true)
    );
    let (record, _fetched, _bytes) = client.fetch_verified("demo_lib", "1.0.0").unwrap();
    assert_eq!(record.get("yanked").and_then(Value::as_bool), Some(true));
    assert_eq!(
        record.get("yank_reason").and_then(Value::as_str),
        Some("broken build")
    );

    // An unknown package and an unknown method are deterministic errors.
    let error = client.package("missing", "1.0.0").unwrap_err();
    assert_eq!(error.code, REG_ERR_NOT_FOUND);
    let target = client.target().clone();
    let (status, body) = themis_registry::http::request(
        &target,
        "DELETE",
        "/v1/health",
        &[],
        None,
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(status, 405);
    let text = String::from_utf8(body).unwrap();
    assert!(text.contains(REG_ERR_METHOD), "unexpected body {}", text);

    stop_server(&client, &root, receiver, handle);
}

#[test]
fn read_only_mode_refuses_mutations_and_shutdown_requires_admin() {
    let (client, root, receiver, handle) =
        start_server("readonly", Some("secret"), Some("admin-secret"), true);
    let pkg = package_dir(&root, "demo_lib", "1.0.0", b"content", "rev-1");
    let (blob, bytes, _) = PackageBlob::from_package_dir(&pkg).unwrap();
    let error = client.publish(&blob, &bytes, Some("secret")).unwrap_err();
    assert_eq!(error.code, REG_ERR_FORBIDDEN);
    let error = client.publish(&blob, &bytes, None).unwrap_err();
    assert_eq!(error.code, REG_ERR_UNAUTHORIZED);
    // Shutdown without the admin token is refused.
    let error = client.shutdown("wrong").unwrap_err();
    assert_eq!(error.code, REG_ERR_FORBIDDEN);
    let target = client.target().clone();
    let (status, body) = themis_registry::http::request(
        &target,
        "POST",
        "/v1/shutdown",
        &[],
        None,
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(status, 401);
    assert!(String::from_utf8(body)
        .unwrap()
        .contains(REG_ERR_UNAUTHORIZED));
    stop_server(&client, &root, receiver, handle);
}

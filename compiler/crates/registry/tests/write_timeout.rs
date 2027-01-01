// SPDX-License-Identifier: Apache-2.0
//! Black-box regression for the separate response-write deadline and its
//! error reporting.
//!
//! The server is started with a short `--response-timeout-ms`; a client asks
//! for a large blob and then stops reading. The server must stop writing at
//! the response-write deadline, report the failed write on standard error
//! instead of discarding it, and keep serving later requests.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use themis_pkg::digest::package_content_hash_from_files;
use themis_registry::blob::PackageBlob;
use themis_registry::client::RegistryClient;
use themis_registry::json::obj;
use themis_registry::store::RegistryStore;
use themis_tir::Value;

fn temp_root(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!(
        "themis-registry-write-test-{}-{}",
        std::process::id(),
        tag
    ));
    let _ = fs::remove_dir_all(&base);
    base
}

fn package_dir(root: &Path, name: &str, version: &str, body: &[u8]) -> PathBuf {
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
        (
            "source_revision",
            Value::String("rev-write-test".to_string()),
        ),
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

fn listening_url(reader: &mut BufReader<std::process::ChildStdout>) -> (String, String) {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let url = line
        .trim()
        .strip_prefix("listening ")
        .unwrap_or_else(|| panic!("unexpected readiness line: {:?}", line))
        .to_string();
    let authority = url
        .strip_prefix("http://")
        .unwrap_or_else(|| panic!("unexpected listener URL: {:?}", url))
        .to_string();
    (url, authority)
}

#[test]
fn response_write_failure_is_reported_and_the_server_keeps_serving() {
    let root = temp_root("response-timeout");
    let big_body = vec![b'x'; 3 * 1024 * 1024];
    let pkg = package_dir(&root, "big_pkg", "1.0.0", &big_body);
    let (_blob, blob_bytes, blob_hash) = PackageBlob::from_package_dir(&pkg).unwrap();
    {
        let mut store = RegistryStore::open(&root).unwrap();
        store.publish(&blob_bytes).unwrap();
    }

    let mut child = Command::new(env!("CARGO_BIN_EXE_themis-registry"))
        .args([
            "serve",
            "--root",
            root.to_str().unwrap(),
            "--bind",
            "127.0.0.1:0",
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
        .expect("spawn themis-registry serve");

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let (url, authority) = listening_url(&mut reader);

    // Ask for a multi-megabyte blob and never read the response.
    let mut stream = TcpStream::connect(&authority).expect("connect to registry");
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        stream,
        "GET /v1/blobs/sha-256/{} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        blob_hash.digest, authority
    )
    .unwrap();
    stream.flush().unwrap();

    // The response write must give up at its own deadline and log the outcome.
    let started = Instant::now();
    let stderr = child.stderr.take().unwrap();
    let mut err_reader = BufReader::new(stderr);
    let mut log_line = String::new();
    err_reader.read_line(&mut log_line).unwrap();
    assert!(
        log_line.contains("themis-registry: response write failed: timed out after 100 ms"),
        "unexpected server diagnostic: {:?}",
        log_line
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "response write did not stop at its deadline: {:?}",
        started.elapsed()
    );
    drop(stream);

    // The failed write does not take the server down or poison later requests.
    let client = RegistryClient::new(&url, 2000).unwrap();
    let health = client.health().unwrap();
    assert_eq!(health.get("status").and_then(Value::as_str), Some("ok"));
    let shutdown = client.shutdown("admin-secret").unwrap();
    assert_eq!(
        shutdown.get("status").and_then(Value::as_str),
        Some("draining")
    );
    let status = child.wait().expect("wait for registry server");
    assert!(
        status.success(),
        "registry server exit status: {:?}",
        status
    );
    let _ = fs::remove_dir_all(&root);
}

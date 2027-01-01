// SPDX-License-Identifier: Apache-2.0
//! Loopback HTTP/1.1 registry server (`themis-registry serve`).
//!
//! The server binds loopback addresses only, serves one request per
//! connection and serializes mutations through one store mutex. It enforces a
//! loopback `Host` authority, refuses cross-origin `Origin` values (a browser
//! or DNS-rebinding defence), and requires `Content-Type: application/json`
//! on mutation bodies. A shutdown request with the admin token stops accepting
//! new connections and waits for in-flight connections up to the declared
//! drain deadline.

use std::io::Write;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use themis_pkg::semver::Version;
use themis_tir::{sha256, Value};

use crate::blob::PackageBlob;
use crate::digest::{require_sha256, CANONICALIZATION_VERSION};
use crate::error::{
    RegistryError, Result, REG_ERR_BIND, REG_ERR_FORBIDDEN, REG_ERR_IO, REG_ERR_METHOD,
    REG_ERR_NOT_FOUND, REG_ERR_OVERLOADED, REG_ERR_PATH_MISMATCH, REG_ERR_SCHEMA, REG_ERR_TIMEOUT,
    REG_ERR_UNAUTHORIZED,
};
use crate::http::{self, HttpError, Request};
use crate::json::{canonical, check_closed, is_lower_hex_64, need_str, need_value, parse_json};
use crate::records::{health_record, publish_result_record, shutdown_record, yank_result_record};
use crate::store::RegistryStore;

pub const DEFAULT_BIND: &str = "127.0.0.1:0";
pub const DEFAULT_ROOT: &str = ".themis/registry";
pub const DEFAULT_MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
pub const DEFAULT_REQUEST_TIMEOUT_MS: u64 = 5000;
pub const DEFAULT_RESPONSE_TIMEOUT_MS: u64 = 5000;
pub const DEFAULT_DRAIN_TIMEOUT_MS: u64 = 5000;
/// Default bound on concurrently served connections (handler threads).
pub const DEFAULT_MAX_CONNECTIONS: usize = 128;
/// Upper bound accepted for `--max-connections`.
pub const MAX_CONNECTIONS: usize = 4096;
/// Upper bound on writing a deterministic overload 503 on the accept path so a
/// non-reading over-limit client cannot stall the accept loop for long.
const OVERLOAD_WRITE_TIMEOUT_MS: u64 = 250;
/// Upper bound on `--request-timeout-ms` and the client `--timeout-ms`.
pub const MAX_TIMEOUT_MS: u64 = 3_600_000;
/// Upper bound on `--drain-timeout-ms` so the shutdown record stays a
/// non-negative 64-bit integer.
pub const MAX_DRAIN_TIMEOUT_MS: u64 = i64::MAX as u64;

#[derive(Debug, Clone)]
pub struct ServeConfig {
    pub bind: SocketAddr,
    pub root: PathBuf,
    pub token: Option<String>,
    pub admin_token: Option<String>,
    pub read_only: bool,
    pub max_body_bytes: usize,
    pub request_timeout_ms: u64,
    pub response_timeout_ms: u64,
    pub max_connections: usize,
    pub drain_timeout_ms: u64,
}

impl ServeConfig {
    pub fn new(bind: SocketAddr, root: PathBuf) -> ServeConfig {
        ServeConfig {
            bind,
            root,
            token: None,
            admin_token: None,
            read_only: false,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
            request_timeout_ms: DEFAULT_REQUEST_TIMEOUT_MS,
            response_timeout_ms: DEFAULT_RESPONSE_TIMEOUT_MS,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            drain_timeout_ms: DEFAULT_DRAIN_TIMEOUT_MS,
        }
    }
}

struct ServerState {
    store: Mutex<RegistryStore>,
    token: Option<String>,
    admin_token: Option<String>,
    read_only: bool,
    max_body_bytes: usize,
    request_timeout: Duration,
    response_timeout: Duration,
    max_connections: usize,
    limiter: Arc<ConnectionLimiter>,
    drain_timeout_ms: u64,
    port: u16,
    stop: AtomicBool,
}

/// Bounded admission for concurrent connections. A handler thread is started
/// only for a connection that acquires a permit, so the number of active
/// handler threads can never exceed the configured limit. Over-limit
/// connections are answered on the accept path with a deterministic 503 and
/// closed without a thread being created.
#[derive(Debug)]
pub struct ConnectionLimiter {
    active: AtomicUsize,
    max: usize,
}

/// RAII permit for one active connection handler. Dropping it releases the
/// slot, including when the handler thread exits or unwinds.
#[derive(Debug)]
pub struct ConnectionPermit {
    limiter: Arc<ConnectionLimiter>,
}

impl ConnectionLimiter {
    pub fn new(max: usize) -> ConnectionLimiter {
        ConnectionLimiter {
            active: AtomicUsize::new(0),
            max: max.max(1),
        }
    }

    pub fn max(&self) -> usize {
        self.max
    }

    pub fn active(&self) -> usize {
        self.active.load(Ordering::Acquire)
    }

    /// Try to reserve one handler slot. Returns `None` when the limit is
    /// reached; the caller then rejects the connection without spawning a
    /// thread.
    pub fn try_acquire(self: &Arc<Self>) -> Option<ConnectionPermit> {
        let mut current = self.active.load(Ordering::Acquire);
        loop {
            if current >= self.max {
                return None;
            }
            match self.active.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Some(ConnectionPermit {
                        limiter: Arc::clone(self),
                    })
                }
                Err(observed) => current = observed,
            }
        }
    }
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        let previous = self.limiter.active.fetch_sub(1, Ordering::AcqRel);
        debug_assert!(previous > 0, "connection permit released without a holder");
    }
}

enum Reply {
    Json(Value),
    Blob(Vec<u8>),
}

/// Fixed-length digest comparison: both tokens are hashed with SHA-256 and the
/// 32 digest bytes are XORed in a loop with no data-dependent early exit and
/// no length-dependent iteration count. Hashing itself takes time proportional
/// to the input length; this is not a formal constant-time guarantee against
/// every scheduler or cache side channel.
pub fn token_eq(expected: &str, provided: &str) -> bool {
    let expected_digest = sha256(expected.as_bytes());
    let provided_digest = sha256(provided.as_bytes());
    let mut difference = 0u8;
    for index in 0..32 {
        difference |= expected_digest[index] ^ provided_digest[index];
    }
    difference == 0
}

fn bearer_token(request: &Request) -> Option<&str> {
    let header = request.header("authorization")?.trim();
    let (scheme, token) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn unauthorized(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_UNAUTHORIZED, message)
}

fn forbidden(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_FORBIDDEN, message)
}

fn method_error(method: &str, target: &str) -> RegistryError {
    RegistryError::new(
        REG_ERR_METHOD,
        format!("method {} is not allowed for {}", method, target),
    )
}

fn require_mutation(state: &ServerState, request: &Request) -> Result<()> {
    if let Some(expected) = &state.token {
        let provided = bearer_token(request).ok_or_else(|| {
            unauthorized("publish and yank require an Authorization: Bearer token")
        })?;
        if !token_eq(expected, provided) {
            return Err(unauthorized("bearer token is not valid"));
        }
    }
    if state.read_only {
        return Err(forbidden(
            "registry is read-only; publish and yank are disabled",
        ));
    }
    Ok(())
}

/// Mutation bodies (publish and yank) must declare the JSON media type. A
/// `text/plain` body is a CORS "simple request" and is refused before parsing.
fn require_json_content_type(request: &Request) -> Result<()> {
    let value = request.header("content-type").ok_or_else(|| {
        RegistryError::new(
            REG_ERR_SCHEMA,
            "mutation body requires Content-Type: application/json",
        )
    })?;
    let media_type = value.split(';').next().unwrap_or("").trim();
    if !media_type.eq_ignore_ascii_case("application/json") {
        return Err(RegistryError::new(
            REG_ERR_SCHEMA,
            format!(
                "mutation body requires Content-Type: application/json, got '{}'",
                media_type
            ),
        ));
    }
    Ok(())
}

fn require_admin(state: &ServerState, request: &Request) -> Result<()> {
    let expected = state
        .admin_token
        .as_ref()
        .ok_or_else(|| forbidden("server has no admin authority configured"))?;
    let provided = bearer_token(request)
        .ok_or_else(|| unauthorized("shutdown requires an Authorization: Bearer admin token"))?;
    if !token_eq(expected, provided) {
        return Err(forbidden("admin bearer token is not valid"));
    }
    Ok(())
}

fn host_is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || IpAddr::from_str(host)
            .map(|ip| ip.is_loopback())
            .unwrap_or(false)
}

/// Parse an authority (`host:port`, `[v6]:port`) into `(host, port)`. A missing
/// port is `None`.
fn parse_authority(authority: &str) -> Option<(String, Option<u16>)> {
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let end = rest.find(']')?;
        let host = &rest[..end];
        let after = &rest[end + 1..];
        if after.is_empty() {
            return Some((host.to_string(), None));
        }
        let port_text = after.strip_prefix(':')?;
        let port = port_text.parse::<u16>().ok()?;
        return Some((host.to_string(), Some(port)));
    }
    match authority.rsplit_once(':') {
        Some((host, port_text)) => {
            if host.contains(':') || host.is_empty() {
                return None;
            }
            let port = port_text.parse::<u16>().ok()?;
            Some((host.to_string(), Some(port)))
        }
        None => Some((authority.to_string(), None)),
    }
}

fn origin_is_loopback(state: &ServerState, origin: &str) -> bool {
    let rest = match origin.strip_prefix("http://") {
        Some(rest) => rest,
        None => return false,
    };
    if rest.is_empty()
        || rest.contains('/')
        || rest.contains('?')
        || rest.contains('#')
        || rest.contains('@')
    {
        return false;
    }
    match parse_authority(rest) {
        Some((host, Some(port))) => host_is_loopback(&host) && port == state.port,
        _ => false,
    }
}

/// Browser and DNS-rebinding boundary of the registry:
///
/// - `Host` is required and MUST be a loopback authority for the port this
///   listener is bound to (`127.0.0.1:<port>`, `localhost:<port>` or
///   `[::1]:<port>`).
/// - A request that carries `Origin` MUST carry exactly the loopback origin
///   `http://<loopback>:<port>`; every other origin (including `null` and
///   `https://` origins) is refused.
///
/// The check applies to reads as well as mutations because DNS rebinding makes
/// a browser same-origin with the loopback port and would otherwise expose the
/// listing and package metadata.
fn validate_request_origin(state: &ServerState, request: &Request) -> Result<()> {
    let host = request
        .header("host")
        .ok_or_else(|| RegistryError::new(REG_ERR_SCHEMA, "missing Host header in HTTP request"))?;
    let trimmed = host.trim();
    if trimmed.is_empty() || trimmed.contains(' ') || trimmed.contains('\t') {
        return Err(RegistryError::new(REG_ERR_SCHEMA, "malformed Host header"));
    }
    let (hostname, port) = parse_authority(trimmed)
        .ok_or_else(|| RegistryError::new(REG_ERR_SCHEMA, "malformed Host header"))?;
    if !host_is_loopback(&hostname) || port != Some(state.port) {
        return Err(forbidden(format!(
            "request Host '{}' is not this loopback registry at port {}",
            trimmed, state.port
        )));
    }
    if let Some(origin) = request.header("origin") {
        if !origin_is_loopback(state, origin) {
            return Err(forbidden(format!(
                "request Origin '{}' is not the loopback origin http://<loopback>:{}",
                origin, state.port
            )));
        }
    }
    Ok(())
}

fn is_known_path(segments: &[&str]) -> bool {
    match segments {
        ["v1", "health"] => true,
        ["v1", "packages"] => true,
        ["v1", "packages", _] => true,
        ["v1", "packages", _, _] => true,
        ["v1", "packages", _, _, "yank"] => true,
        ["v1", "blobs", "sha-256", _] => true,
        ["v1", "shutdown"] => true,
        _ => false,
    }
}

fn parse_path_version(text: &str) -> Result<Version> {
    Version::parse(text).map_err(|e| RegistryError::new(REG_ERR_SCHEMA, e.message))
}

fn parse_yank_request(body: &[u8]) -> Result<(String, Option<String>)> {
    let value = parse_json(body).map_err(|e| {
        RegistryError::new(REG_ERR_SCHEMA, format!("yank request body: {}", e.message))
    })?;
    let ctx = "registry_yank_request";
    check_closed(
        &value,
        &["schema_version", "record_kind", "reason", "source_revision"],
        ctx,
    )?;
    let schema_version = need_str(&value, "schema_version", ctx)?;
    if schema_version != crate::records::SCHEMA_VERSION {
        return Err(RegistryError::new(
            REG_ERR_SCHEMA,
            format!("{}: unsupported schema_version '{}'", ctx, schema_version),
        ));
    }
    let record_kind = need_str(&value, "record_kind", ctx)?;
    if record_kind != crate::records::YANK_REQUEST_RECORD_KIND {
        return Err(RegistryError::new(
            REG_ERR_SCHEMA,
            format!(
                "{}: record_kind must be '{}'",
                ctx,
                crate::records::YANK_REQUEST_RECORD_KIND
            ),
        ));
    }
    let reason = need_str(&value, "reason", ctx)?.to_string();
    let source_revision = match need_value(&value, "source_revision", ctx)? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        _ => {
            return Err(RegistryError::new(
                REG_ERR_SCHEMA,
                format!("{}: source_revision must be a string or null", ctx),
            ))
        }
    };
    Ok((reason, source_revision))
}

fn route(state: &ServerState, request: &Request) -> Result<(u16, Reply)> {
    let raw = request.target.strip_prefix('/').unwrap_or("");
    let segments: Vec<&str> = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('/').collect()
    };
    let method = request.method.as_str();
    match (method, segments.as_slice()) {
        ("GET", ["v1", "health"]) => Ok((200, Reply::Json(health_record(state.read_only)))),
        ("GET", ["v1", "packages"]) => {
            let store = state
                .store
                .lock()
                .map_err(|_| RegistryError::new(REG_ERR_IO, "registry store lock poisoned"))?;
            Ok((200, Reply::Json(store.listing())))
        }
        ("GET", ["v1", "packages", name]) => {
            let store = state
                .store
                .lock()
                .map_err(|_| RegistryError::new(REG_ERR_IO, "registry store lock poisoned"))?;
            let value = store.package_list(name)?;
            Ok((200, Reply::Json(value)))
        }
        ("GET", ["v1", "packages", name, version]) => {
            let version = parse_path_version(version)?;
            let store = state
                .store
                .lock()
                .map_err(|_| RegistryError::new(REG_ERR_IO, "registry store lock poisoned"))?;
            let view = store.package(name, version)?;
            Ok((200, Reply::Json(view.to_value())))
        }
        ("PUT", ["v1", "packages", name, version]) => {
            require_mutation(state, request)?;
            require_json_content_type(request)?;
            let value = parse_json(&request.body).map_err(|e| {
                RegistryError::new(REG_ERR_SCHEMA, format!("publish body: {}", e.message))
            })?;
            let blob = PackageBlob::parse_value(value)?;
            let path_version = parse_path_version(version)?;
            let blob_version =
                Version::parse(&blob.version).map_err(RegistryError::server_from_pkg)?;
            if blob.name != *name || blob_version != path_version {
                return Err(RegistryError::new(
                    REG_ERR_PATH_MISMATCH,
                    format!(
                        "publish path names {}@{} but the blob names {}@{}",
                        name, version, blob.name, blob.version
                    ),
                ));
            }
            let mut store = state
                .store
                .lock()
                .map_err(|_| RegistryError::new(REG_ERR_IO, "registry store lock poisoned"))?;
            let outcome = store.publish(&request.body)?;
            let status = if outcome.created { 201 } else { 200 };
            Ok((
                status,
                Reply::Json(publish_result_record(outcome.created, &outcome.package)),
            ))
        }
        ("POST", ["v1", "packages", name, version, "yank"]) => {
            require_mutation(state, request)?;
            require_json_content_type(request)?;
            let path_version = parse_path_version(version)?;
            let (reason, source_revision) = parse_yank_request(&request.body)?;
            let mut store = state
                .store
                .lock()
                .map_err(|_| RegistryError::new(REG_ERR_IO, "registry store lock poisoned"))?;
            let outcome = store.yank(name, path_version, &reason, source_revision.as_deref())?;
            Ok((
                200,
                Reply::Json(yank_result_record(outcome.already_yanked, &outcome.package)),
            ))
        }
        ("GET", ["v1", "blobs", "sha-256", digest]) => {
            if !is_lower_hex_64(digest) {
                return Err(RegistryError::new(
                    REG_ERR_SCHEMA,
                    "blob digest must be 64 lowercase hex characters",
                ));
            }
            let parsed = themis_pkg::digest::Digest {
                canonicalization_version: CANONICALIZATION_VERSION.to_string(),
                hash_algorithm: "sha-256".to_string(),
                digest: digest.to_string(),
            };
            require_sha256(&parsed, "blob")?;
            let store = state
                .store
                .lock()
                .map_err(|_| RegistryError::new(REG_ERR_IO, "registry store lock poisoned"))?;
            let bytes = store.read_blob(&parsed)?;
            Ok((200, Reply::Blob(bytes)))
        }
        ("POST", ["v1", "shutdown"]) => {
            require_admin(state, request)?;
            state.stop.store(true, Ordering::SeqCst);
            Ok((200, Reply::Json(shutdown_record(state.drain_timeout_ms))))
        }
        _ => {
            if is_known_path(&segments) {
                Err(method_error(method, &request.target))
            } else {
                Err(RegistryError::new(
                    REG_ERR_NOT_FOUND,
                    format!("no registry resource at {}", request.target),
                ))
            }
        }
    }
}

/// Deterministic diagnostic text for a failed response write. The outcome is
/// reported on standard error; the connection is then closed.
fn response_write_failure_message(error: &http::WriteError, timeout: Duration) -> String {
    match error {
        http::WriteError::Timeout => format!(
            "response write failed: timed out after {} ms",
            timeout.as_millis()
        ),
        http::WriteError::Io(reason) => format!("response write failed: I/O error ({})", reason),
    }
}

fn report_response_write_error(error: &http::WriteError, timeout: Duration) {
    eprintln!(
        "themis-registry: {}",
        response_write_failure_message(error, timeout)
    );
}

fn write_http_response(
    stream: &mut TcpStream,
    state: &ServerState,
    status: u16,
    content_type: &str,
    body: &[u8],
) {
    if let Err(error) =
        http::write_response(stream, status, content_type, body, state.response_timeout)
    {
        report_response_write_error(&error, state.response_timeout);
    }
}

fn handle_connection(state: Arc<ServerState>, mut stream: TcpStream) {
    match http::read_request(&mut stream, state.request_timeout, state.max_body_bytes) {
        Ok(request) => {
            let (status, content_type, body) = match validate_request_origin(&state, &request)
                .and_then(|_| route(&state, &request))
            {
                Ok((status, reply)) => match reply {
                    Reply::Json(value) => match canonical(&value) {
                        Ok(bytes) => (status, "application/json", bytes),
                        Err(error) => {
                            let body = http::error_body(&error);
                            (500, "application/json", body)
                        }
                    },
                    Reply::Blob(bytes) => (status, "application/octet-stream", bytes),
                },
                Err(error) => {
                    let status = if error.status == 0 { 500 } else { error.status };
                    (status, "application/json", http::error_body(&error))
                }
            };
            write_http_response(&mut stream, &state, status, content_type, &body);
        }
        Err(error) => {
            let registry_error = match &error {
                HttpError::Timeout => RegistryError::new(
                    REG_ERR_TIMEOUT,
                    format!(
                        "registry request read timed out after {} ms",
                        state.request_timeout.as_millis()
                    ),
                ),
                other => http::http_error_to_registry(other, state.request_timeout),
            };
            let body = http::error_body(&registry_error);
            let status = if registry_error.status == 0 {
                500
            } else {
                registry_error.status
            };
            write_http_response(&mut stream, &state, status, "application/json", &body);
        }
    }
}

fn overload_message(max_connections: usize, thread_failure: bool) -> String {
    if thread_failure {
        "registry could not start a handler thread; retry later".to_string()
    } else {
        format!(
            "registry connection limit {} reached; retry later",
            max_connections
        )
    }
}

/// Answer an over-limit connection on the accept path without reading the
/// request and without spawning a handler thread. The response is a
/// deterministic HTTP/1.1 503 with `Retry-After: 1` and a closed
/// `themis.registry_error.v1` body.
fn reject_overload(state: &ServerState, mut stream: TcpStream, thread_failure: bool) {
    let error = RegistryError::new(
        REG_ERR_OVERLOADED,
        overload_message(state.max_connections, thread_failure),
    );
    let body = http::error_body(&error);
    let timeout = state
        .response_timeout
        .min(Duration::from_millis(OVERLOAD_WRITE_TIMEOUT_MS));
    if let Err(write_error) = http::write_overload_response(&mut stream, &body, timeout) {
        report_response_write_error(&write_error, timeout);
    }
    http::drain_overload_request(&mut stream);
}

fn run_listener(listener: TcpListener, state: Arc<ServerState>) -> Result<()> {
    let drain = Duration::from_millis(state.drain_timeout_ms);
    let mut handles: Vec<thread::JoinHandle<()>> = Vec::new();
    loop {
        handles.retain(|handle| !handle.is_finished());
        if state.stop.load(Ordering::SeqCst) {
            break;
        }
        match listener.accept() {
            Ok((stream, peer)) => {
                if !peer.ip().is_loopback() {
                    continue;
                }
                let Some(permit) = state.limiter.try_acquire() else {
                    // Over the concurrent-connection cap: reject on the accept
                    // path with no thread spawned and no request read.
                    reject_overload(&state, stream, false);
                    continue;
                };
                // Keep a duplicate handle so a failed thread spawn can still
                // carry the deterministic overload response.
                let spawn_stream = stream.try_clone().ok();
                let handler_state = Arc::clone(&state);
                let spawn_result = thread::Builder::new()
                    .name("themis-registry-conn".to_string())
                    .spawn(move || {
                        let _permit = permit;
                        handle_connection(handler_state, stream);
                    });
                match spawn_result {
                    Ok(handle) => handles.push(handle),
                    Err(_) => {
                        if let Some(spawn_stream) = spawn_stream {
                            reject_overload(&state, spawn_stream, true);
                        }
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                if state.stop.load(Ordering::SeqCst) {
                    break;
                }
                return Err(RegistryError::new(
                    REG_ERR_IO,
                    format!("registry accept failed: {}", error),
                ));
            }
        }
    }
    let started = Instant::now();
    while !handles.is_empty() && started.elapsed() < drain {
        handles.retain(|handle| !handle.is_finished());
        if handles.is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

fn build_state(config: &ServeConfig, port: u16) -> Result<Arc<ServerState>> {
    if !config.bind.ip().is_loopback() {
        return Err(RegistryError::new(
            REG_ERR_BIND,
            format!(
                "refusing to bind non-loopback address {}; the registry serves loopback only",
                config.bind
            ),
        ));
    }
    if config.request_timeout_ms == 0 {
        return Err(RegistryError::new(
            REG_ERR_SCHEMA,
            "request-timeout-ms must be at least 1",
        ));
    }
    if config.request_timeout_ms > MAX_TIMEOUT_MS {
        return Err(RegistryError::new(
            crate::error::REG_ERR_USAGE,
            format!(
                "request-timeout-ms {} exceeds the {} ms limit",
                config.request_timeout_ms, MAX_TIMEOUT_MS
            ),
        ));
    }
    if config.response_timeout_ms == 0 {
        return Err(RegistryError::new(
            REG_ERR_SCHEMA,
            "response-timeout-ms must be at least 1",
        ));
    }
    if config.response_timeout_ms > MAX_TIMEOUT_MS {
        return Err(RegistryError::new(
            crate::error::REG_ERR_USAGE,
            format!(
                "response-timeout-ms {} exceeds the {} ms limit",
                config.response_timeout_ms, MAX_TIMEOUT_MS
            ),
        ));
    }
    if config.max_connections == 0 {
        return Err(RegistryError::new(
            crate::error::REG_ERR_USAGE,
            "max-connections must be at least 1",
        ));
    }
    if config.max_connections > MAX_CONNECTIONS {
        return Err(RegistryError::new(
            crate::error::REG_ERR_USAGE,
            format!(
                "max-connections {} exceeds the {} connection limit",
                config.max_connections, MAX_CONNECTIONS
            ),
        ));
    }
    if config.drain_timeout_ms > MAX_DRAIN_TIMEOUT_MS {
        return Err(RegistryError::new(
            crate::error::REG_ERR_USAGE,
            format!(
                "drain-timeout-ms {} exceeds the {} ms limit",
                config.drain_timeout_ms, MAX_DRAIN_TIMEOUT_MS
            ),
        ));
    }
    let store = RegistryStore::open(&config.root)?;
    Ok(Arc::new(ServerState {
        store: Mutex::new(store),
        token: config.token.clone(),
        admin_token: config.admin_token.clone(),
        read_only: config.read_only,
        max_body_bytes: config.max_body_bytes.max(1),
        request_timeout: Duration::from_millis(config.request_timeout_ms),
        response_timeout: Duration::from_millis(config.response_timeout_ms),
        max_connections: config.max_connections,
        limiter: Arc::new(ConnectionLimiter::new(config.max_connections)),
        drain_timeout_ms: config.drain_timeout_ms,
        port,
        stop: AtomicBool::new(false),
    }))
}

fn announce(listener: &TcpListener) -> Result<()> {
    let addr = listener.local_addr().map_err(|e| {
        RegistryError::new(REG_ERR_BIND, format!("cannot read listener address: {}", e))
    })?;
    println!("listening http://{}", addr);
    let _ = std::io::stdout().flush();
    Ok(())
}

/// Bind and serve until a shutdown request (or process termination).
pub fn serve(config: ServeConfig) -> Result<()> {
    if !config.bind.ip().is_loopback() {
        return Err(RegistryError::new(
            REG_ERR_BIND,
            format!(
                "refusing to bind non-loopback address {}; the registry serves loopback only",
                config.bind
            ),
        ));
    }
    let listener = TcpListener::bind(config.bind).map_err(|e| {
        RegistryError::new(
            REG_ERR_BIND,
            format!("cannot bind registry listener at {}: {}", config.bind, e),
        )
    })?;
    let local = listener.local_addr().map_err(|e| {
        RegistryError::new(REG_ERR_BIND, format!("cannot read listener address: {}", e))
    })?;
    let state = build_state(&config, local.port())?;
    listener.set_nonblocking(true).map_err(|e| {
        RegistryError::new(REG_ERR_BIND, format!("cannot configure listener: {}", e))
    })?;
    announce(&listener)?;
    run_listener(listener, state)
}

/// Serve on a caller-supplied listener. Used by the crate's Rust tests and by
/// [`serve`]; the listener must be bound to a loopback address.
pub fn serve_on(listener: TcpListener, config: ServeConfig, print: bool) -> Result<()> {
    let addr = listener.local_addr().map_err(|e| {
        RegistryError::new(REG_ERR_BIND, format!("cannot read listener address: {}", e))
    })?;
    if !addr.ip().is_loopback() {
        return Err(RegistryError::new(
            REG_ERR_BIND,
            format!(
                "refusing to serve a non-loopback listener {}; the registry serves loopback only",
                addr
            ),
        ));
    }
    let state = build_state(&config, addr.port())?;
    listener.set_nonblocking(true).map_err(|e| {
        RegistryError::new(REG_ERR_BIND, format!("cannot configure listener: {}", e))
    })?;
    if print {
        announce(&listener)?;
    }
    run_listener(listener, state)
}

/// Parse a `--bind` value and enforce the loopback-only rule. A non-loopback
/// address is `REG-ERR-BIND`; a malformed address is a usage error.
pub fn parse_bind(text: &str) -> Result<SocketAddr> {
    let addr: SocketAddr = text.parse().map_err(|_| {
        RegistryError::new(
            crate::error::REG_ERR_USAGE,
            format!("invalid bind address '{}' (expected IP:PORT)", text),
        )
    })?;
    if !addr.ip().is_loopback() {
        return Err(RegistryError::new(
            REG_ERR_BIND,
            format!(
                "refusing to bind non-loopback address {}; the registry serves loopback only",
                addr
            ),
        ));
    }
    Ok(addr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::REG_ERR_USAGE;

    #[test]
    fn tokens_compare_without_length_dependent_loop() {
        assert!(token_eq("secret", "secret"));
        assert!(!token_eq("secret", "secreT"));
        assert!(!token_eq("secret", "secret-longer"));
        assert!(!token_eq("", "x"));
        assert!(token_eq("", ""));
    }

    #[test]
    fn bind_requires_loopback() {
        assert!(parse_bind("127.0.0.1:0").is_ok());
        assert!(parse_bind("[::1]:0").is_ok());
        let error = parse_bind("0.0.0.0:7878").unwrap_err();
        assert_eq!(error.code, REG_ERR_BIND);
        let error = parse_bind("not-an-address").unwrap_err();
        assert_eq!(error.code, REG_ERR_USAGE);
    }

    #[test]
    fn authority_and_origin_parsing() {
        assert_eq!(
            parse_authority("127.0.0.1:7878"),
            Some(("127.0.0.1".to_string(), Some(7878)))
        );
        assert_eq!(
            parse_authority("[::1]:7878"),
            Some(("::1".to_string(), Some(7878)))
        );
        assert_eq!(
            parse_authority("localhost:7878"),
            Some(("localhost".to_string(), Some(7878)))
        );
        assert_eq!(
            parse_authority("evil.example"),
            Some(("evil.example".to_string(), None))
        );
        assert!(parse_authority("user@127.0.0.1:1").is_none());
        assert!(parse_authority("[::1").is_none());
        assert!(host_is_loopback("127.0.0.1"));
        assert!(host_is_loopback("localhost"));
        assert!(host_is_loopback("::1"));
        assert!(!host_is_loopback("evil.example"));
    }

    #[test]
    fn connection_limiter_enforces_cap_and_releases_permits() {
        let limiter = Arc::new(ConnectionLimiter::new(2));
        assert_eq!(limiter.max(), 2);
        assert_eq!(limiter.active(), 0);
        let first = limiter.try_acquire().expect("first permit");
        let second = limiter.try_acquire().expect("second permit");
        assert_eq!(limiter.active(), 2);
        assert!(
            limiter.try_acquire().is_none(),
            "third permit must be refused"
        );
        assert_eq!(limiter.active(), 2);
        drop(first);
        assert_eq!(limiter.active(), 1);
        let third = limiter
            .try_acquire()
            .expect("released permit must be reusable");
        assert_eq!(limiter.active(), 2);
        drop(second);
        drop(third);
        assert_eq!(limiter.active(), 0);
        // A zero constructor value is clamped to one; CLI and server
        // validation reject zero before a limiter is built.
        let one = Arc::new(ConnectionLimiter::new(0));
        assert_eq!(one.max(), 1);
        let permit = one.try_acquire().expect("clamped permit");
        assert!(one.try_acquire().is_none());
        drop(permit);
        assert_eq!(one.active(), 0);
    }

    #[test]
    fn overload_messages_are_deterministic() {
        assert_eq!(
            overload_message(128, false),
            "registry connection limit 128 reached; retry later"
        );
        assert_eq!(
            overload_message(128, true),
            "registry could not start a handler thread; retry later"
        );
    }

    #[test]
    fn response_write_failure_messages_are_deterministic() {
        assert_eq!(
            response_write_failure_message(&http::WriteError::Timeout, Duration::from_millis(250)),
            "response write failed: timed out after 250 ms"
        );
        assert_eq!(
            response_write_failure_message(
                &http::WriteError::Io("BrokenPipe".to_string()),
                Duration::from_millis(250)
            ),
            "response write failed: I/O error (BrokenPipe)"
        );
    }

    #[test]
    fn known_paths_and_methods() {
        assert!(is_known_path(&["v1", "health"]));
        assert!(is_known_path(&["v1", "packages", "demo_lib"]));
        assert!(is_known_path(&["v1", "packages", "demo_lib", "1.0.0"]));
        assert!(is_known_path(&["v1", "blobs", "sha-256", "aa"]));
        assert!(!is_known_path(&["v1", "unknown"]));
    }
}

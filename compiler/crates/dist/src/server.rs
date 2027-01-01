// SPDX-License-Identifier: Apache-2.0
//! Loopback HTTP/1.1 node server (`themis-dist serve`).
//!
//! The node loads a `themis.dist_node_config.v1` file, binds a loopback
//! address only, and serves one request per connection. Dispatch runs on the
//! connection thread with a cooperative cancellation flag and a monotonic
//! invocation deadline; the cancel endpoint sets the flag from another
//! connection. Shutdown stops accepting new connections and waits for
//! in-flight connections up to the declared drain deadline.

use std::collections::BTreeMap;
use std::io::Write;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use themis_tir::{sha256, Value};

use crate::config::{check_policy, CapabilityGrant, ExportKind, NodeConfig};
use crate::error::{
    DistError, Result, DIST_ERR_AUTHORITY, DIST_ERR_BIND, DIST_ERR_CANCELLED,
    DIST_ERR_CAPABILITY_DENIED, DIST_ERR_DUPLICATE_REQUEST, DIST_ERR_EXEC,
    DIST_ERR_EXPORT_NOT_FOUND, DIST_ERR_INTERNAL, DIST_ERR_METHOD, DIST_ERR_NOT_FOUND,
    DIST_ERR_OVERLOADED, DIST_ERR_REMOTE, DIST_ERR_RESOURCE, DIST_ERR_SCHEMA, DIST_ERR_TIMEOUT,
    DIST_ERR_UNAUTHORIZED, DIST_ERR_UNKNOWN_REQUEST,
};
use crate::eval::{eval, EvalContext, EvalError, MAX_EVAL_STEPS};
use crate::exec::{run_executable, ExecError};
use crate::http::{self, Request};
use crate::json::{canonical, parse_json};
use crate::protocol::{
    cancel_response_record, dispatch_response_record, exports_record, health_record,
    parse_cancel_request, parse_dispatch_request, shutdown_record, DispatchRequest,
};

pub const DEFAULT_BIND: &str = "127.0.0.1:0";
pub const DEFAULT_MAX_BODY_BYTES: usize = 64 * 1024;
pub const DEFAULT_MAX_TIMEOUT_MS: u64 = 30_000;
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
pub const MAX_CLIENT_TIMEOUT_MS: u64 = 3_600_000;
/// Upper bound on `--max-timeout-ms` and `--request-timeout-ms`.
pub const MAX_TIMEOUT_MS: u64 = 3_600_000;
/// Upper bound on `--drain-timeout-ms` so the shutdown record stays a
/// non-negative 64-bit integer.
pub const MAX_DRAIN_TIMEOUT_MS: u64 = i64::MAX as u64;
/// Grace period after the drain deadline expires during which the node sets
/// every remaining in-flight cancellation flag and waits for dispatch threads
/// to kill and reap executable children before the process exits.
pub const SHUTDOWN_GRACE_MS: u64 = 500;

#[derive(Debug, Clone)]
pub struct ServeConfig {
    pub bind: SocketAddr,
    pub config_path: PathBuf,
    pub admin_token: Option<String>,
    pub max_body_bytes: usize,
    pub max_timeout_ms: u64,
    pub request_timeout_ms: u64,
    pub response_timeout_ms: u64,
    pub max_connections: usize,
    pub drain_timeout_ms: u64,
}

impl ServeConfig {
    pub fn new(bind: SocketAddr, config_path: PathBuf) -> ServeConfig {
        ServeConfig {
            bind,
            config_path,
            admin_token: None,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
            max_timeout_ms: DEFAULT_MAX_TIMEOUT_MS,
            request_timeout_ms: DEFAULT_REQUEST_TIMEOUT_MS,
            response_timeout_ms: DEFAULT_RESPONSE_TIMEOUT_MS,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            drain_timeout_ms: DEFAULT_DRAIN_TIMEOUT_MS,
        }
    }
}

struct Active {
    caller: String,
    capability: String,
    cancel: Arc<AtomicBool>,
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

struct ServerState {
    config: NodeConfig,
    admin_token: Option<String>,
    max_body_bytes: usize,
    max_timeout_ms: u64,
    request_timeout: Duration,
    response_timeout: Duration,
    max_connections: usize,
    limiter: Arc<ConnectionLimiter>,
    drain_timeout_ms: u64,
    port: u16,
    active: Mutex<BTreeMap<String, Active>>,
    stop: AtomicBool,
}

/// Fixed-length digest comparison: both values are hashed with SHA-256 and
/// the 32 digest bytes are XORed in a loop with no data-dependent early exit
/// and no length-dependent iteration count. Hashing itself takes time
/// proportional to the input length; this is not a formal constant-time
/// guarantee against every scheduler or cache side channel.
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

/// Check caller authority and capability authentication. The caller must be
/// allowlisted; the token must be a configured, non-empty capability bound to
/// that caller. Failure never invokes the handler.
fn authenticate<'a>(
    state: &'a ServerState,
    caller: &str,
    token: &str,
) -> Result<&'a CapabilityGrant> {
    if !state.config.caller_allowed(caller) {
        return Err(DistError::new(
            DIST_ERR_AUTHORITY,
            format!(
                "caller '{}' is not allowed to dispatch at node '{}'",
                caller, state.config.node_id
            ),
        ));
    }
    if token.is_empty() {
        return Err(DistError::new(
            DIST_ERR_UNAUTHORIZED,
            "dispatch requires a capability token",
        ));
    }
    // Scan the whole configured grant table without an early exit on a token
    // match; the table size is bounded (at most 256 grants) and the token
    // comparison is the fixed-length digest comparison of `token_eq`.
    let mut matched: Option<&CapabilityGrant> = None;
    for grant in state.config.capabilities.values() {
        if token_eq(&grant.token, token) {
            matched = Some(grant);
        }
    }
    let grant = matched.ok_or_else(|| {
        DistError::new(
            DIST_ERR_CAPABILITY_DENIED,
            "capability token is not recognized",
        )
    })?;
    if grant.caller_id != caller {
        return Err(DistError::new(
            DIST_ERR_AUTHORITY,
            format!("capability token is not bound to caller '{}'", caller),
        ));
    }
    Ok(grant)
}

fn lock_active(state: &ServerState) -> Result<std::sync::MutexGuard<'_, BTreeMap<String, Active>>> {
    state
        .active
        .lock()
        .map_err(|_| DistError::new(DIST_ERR_INTERNAL, "active request lock poisoned"))
}

enum DispatchFailure {
    Cancelled,
    TimedOut,
    Resource,
    CpuBudget { budget_us: u64 },
    Remote(String),
    Exec(String),
}

fn handle_dispatch(state: &ServerState, value: Value) -> Result<(u16, Value)> {
    let request = parse_dispatch_request(&value)?;
    let grant = authenticate(state, &request.caller, &request.capability)?;
    let export = state.config.export(&request.export).ok_or_else(|| {
        DistError::new(
            DIST_ERR_EXPORT_NOT_FOUND,
            format!(
                "export '{}' is not registered at node '{}'",
                request.export, state.config.node_id
            ),
        )
    })?;
    check_policy(grant, export)?;
    let bindings = export.bind(&request.args)?;
    let effective_timeout = request.timeout_ms.min(state.max_timeout_ms);
    // Charge the request payload against the explicit memory budget before
    // admitting the invocation; the guard releases on every return path.
    let mut invocation_memory = crate::resource::InvocationMemory::new();
    let request_bytes = crate::resource::value_bytes(&Value::Array(request.args.clone()))
        .saturating_add("themis.dist_dispatch_request.v1".len() as u64)
        .saturating_add(request.request_id.len() as u64)
        .saturating_add(request.caller.len() as u64)
        .saturating_add(request.capability.len() as u64)
        .saturating_add(request.export.len() as u64);
    if let Err(limit) = invocation_memory.charge(request_bytes) {
        return Err(DistError::new(
            DIST_ERR_RESOURCE,
            limit.dispatch_message(&request.request_id),
        ));
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = lock_active(state)?;
        if active.contains_key(&request.request_id) {
            return Err(DistError::new(
                DIST_ERR_DUPLICATE_REQUEST,
                format!("request '{}' is already in flight", request.request_id),
            ));
        }
        active.insert(
            request.request_id.clone(),
            Active {
                caller: request.caller.clone(),
                capability: request.capability.clone(),
                cancel: Arc::clone(&cancel),
            },
        );
    }
    let deadline = Instant::now() + Duration::from_millis(effective_timeout);
    let outcome: std::result::Result<Value, DispatchFailure> = match &export.kind {
        ExportKind::Expr { body } => {
            let mut context = EvalContext::new(deadline, Arc::clone(&cancel));
            eval(body, &bindings, &mut context).map_err(|error| match error {
                EvalError::Cancelled => DispatchFailure::Cancelled,
                EvalError::TimedOut => DispatchFailure::TimedOut,
                EvalError::Resource => DispatchFailure::Resource,
                EvalError::CpuBudget { budget_us } => DispatchFailure::CpuBudget { budget_us },
                EvalError::Remote(message) => DispatchFailure::Remote(message),
            })
        }
        ExportKind::Exec { executable } => {
            run_executable(executable, deadline, &cancel).map_err(|error| match error {
                ExecError::Cancelled => DispatchFailure::Cancelled,
                ExecError::TimedOut => DispatchFailure::TimedOut,
                ExecError::Failed(message) => DispatchFailure::Exec(message),
            })
        }
    };
    if let Ok(mut active) = state.active.lock() {
        active.remove(&request.request_id);
    }
    match outcome {
        Ok(result) => {
            if let Err(limit) = invocation_memory.charge(crate::resource::value_bytes(&result)) {
                return Err(DistError::new(
                    DIST_ERR_RESOURCE,
                    limit.dispatch_message(&request.request_id),
                ));
            }
            Ok((
                200,
                dispatch_response_record(
                    &state.config.node_id,
                    &request,
                    result,
                    effective_timeout,
                ),
            ))
        }
        Err(DispatchFailure::Cancelled) => Err(DistError::new(
            DIST_ERR_CANCELLED,
            format!(
                "dispatch '{}' was cancelled at a cancellation checkpoint",
                request.request_id
            ),
        )),
        Err(DispatchFailure::TimedOut) => Err(DistError::new(
            DIST_ERR_TIMEOUT,
            format!(
                "dispatch '{}' exceeded its {} ms invocation timeout",
                request.request_id, effective_timeout
            ),
        )),
        Err(DispatchFailure::Resource) => Err(DistError::new(
            DIST_ERR_RESOURCE,
            format!(
                "dispatch '{}' exceeded the evaluation step budget of {} steps",
                request.request_id, MAX_EVAL_STEPS
            ),
        )),
        Err(DispatchFailure::CpuBudget { budget_us }) => Err(DistError::new(
            DIST_ERR_RESOURCE,
            crate::resource::cpu_budget_dispatch_message(&request.request_id, budget_us),
        )),
        Err(DispatchFailure::Remote(message)) => Err(DistError::new(
            DIST_ERR_REMOTE,
            format!("export '{}' failed: {}", export.name, message),
        )),
        Err(DispatchFailure::Exec(message)) => Err(DistError::new(
            DIST_ERR_EXEC,
            format!("exec export '{}' failed: {}", export.name, message),
        )),
    }
}

fn handle_cancel(state: &ServerState, value: Value) -> Result<(u16, Value)> {
    let request = parse_cancel_request(&value)?;
    let _grant = authenticate(state, &request.caller, &request.capability)?;
    let active = lock_active(state)?;
    let entry = active.get(&request.request_id).ok_or_else(|| {
        DistError::new(
            DIST_ERR_UNKNOWN_REQUEST,
            format!("request '{}' is not in flight", request.request_id),
        )
    })?;
    if entry.caller != request.caller || !token_eq(&entry.capability, &request.capability) {
        return Err(DistError::new(
            DIST_ERR_AUTHORITY,
            format!(
                "capability for request '{}' does not match the in-flight dispatch capability",
                request.request_id
            ),
        ));
    }
    entry.cancel.store(true, Ordering::SeqCst);
    Ok((
        200,
        cancel_response_record(&state.config.node_id, &request.request_id),
    ))
}

fn handle_shutdown(state: &ServerState, request: &Request) -> Result<(u16, Value)> {
    let expected = state.admin_token.as_ref().ok_or_else(|| {
        DistError::new(DIST_ERR_AUTHORITY, "node has no admin authority configured")
    })?;
    let provided = bearer_token(request).ok_or_else(|| {
        DistError::new(
            DIST_ERR_UNAUTHORIZED,
            "shutdown requires an Authorization: Bearer admin token",
        )
    })?;
    if !token_eq(expected, provided) {
        return Err(DistError::new(
            DIST_ERR_AUTHORITY,
            "admin bearer token is not valid",
        ));
    }
    state.stop.store(true, Ordering::SeqCst);
    Ok((
        200,
        shutdown_record(&state.config.node_id, state.drain_timeout_ms),
    ))
}

fn host_is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || IpAddr::from_str(host)
            .map(|ip| ip.is_loopback())
            .unwrap_or(false)
}

/// Parse an authority (`host:port`, `[v6]:port`) into `(host, port)`.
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

/// Browser and DNS-rebinding boundary of a node:
///
/// - `Host` is required and MUST be a loopback authority for the port this
///   listener is bound to (`127.0.0.1:<port>`, `localhost:<port>` or
///   `[::1]:<port>`).
/// - A request that carries `Origin` MUST carry exactly the loopback origin
///   `http://<loopback>:<port>`; every other origin (including `null` and
///   `https://` origins) is refused.
///
/// A missing or malformed `Host` is `DIST-ERR-SCHEMA`; a Host or Origin that
/// is not this loopback endpoint is `DIST-ERR-AUTHORITY`.
fn validate_request_origin(state: &ServerState, request: &Request) -> Result<()> {
    let host = request
        .header("host")
        .ok_or_else(|| DistError::new(DIST_ERR_SCHEMA, "missing Host header in HTTP request"))?;
    let trimmed = host.trim();
    if trimmed.is_empty() || trimmed.contains(' ') || trimmed.contains('\t') {
        return Err(DistError::new(DIST_ERR_SCHEMA, "malformed Host header"));
    }
    let (hostname, port) = parse_authority(trimmed)
        .ok_or_else(|| DistError::new(DIST_ERR_SCHEMA, "malformed Host header"))?;
    if !host_is_loopback(&hostname) || port != Some(state.port) {
        return Err(DistError::new(
            DIST_ERR_AUTHORITY,
            format!(
                "request Host '{}' is not this loopback node at port {}",
                trimmed, state.port
            ),
        ));
    }
    if let Some(origin) = request.header("origin") {
        if !origin_is_loopback(state, origin) {
            return Err(DistError::new(
                DIST_ERR_AUTHORITY,
                format!(
                    "request Origin '{}' is not the loopback origin http://<loopback>:{}",
                    origin, state.port
                ),
            ));
        }
    }
    Ok(())
}

/// Dispatch and cancel bodies must declare the JSON media type; a `text/plain`
/// body is a CORS "simple request" and is refused before JSON parsing.
fn require_json_content_type(request: &Request) -> Result<()> {
    let value = request.header("content-type").ok_or_else(|| {
        DistError::new(
            DIST_ERR_SCHEMA,
            "request body requires Content-Type: application/json",
        )
    })?;
    let media_type = value.split(';').next().unwrap_or("").trim();
    if !media_type.eq_ignore_ascii_case("application/json") {
        return Err(DistError::new(
            DIST_ERR_SCHEMA,
            format!(
                "request body requires Content-Type: application/json, got '{}'",
                media_type
            ),
        ));
    }
    Ok(())
}

fn is_known_path(segments: &[&str]) -> bool {
    matches!(
        segments,
        ["v1", "health"]
            | ["v1", "exports"]
            | ["v1", "dispatch"]
            | ["v1", "cancel"]
            | ["v1", "shutdown"]
    )
}

fn route(state: &ServerState, request: &Request) -> Result<(u16, Value)> {
    let raw = request.target.strip_prefix('/').unwrap_or("");
    let segments: Vec<&str> = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('/').collect()
    };
    let method = request.method.as_str();
    match (method, segments.as_slice()) {
        ("GET", ["v1", "health"]) => Ok((200, health_record(&state.config.node_id))),
        ("GET", ["v1", "exports"]) => Ok((200, exports_record(&state.config))),
        ("POST", ["v1", "dispatch"]) => {
            require_json_content_type(request)?;
            let value = parse_json(&request.body).map_err(|e| {
                DistError::new(DIST_ERR_SCHEMA, format!("dispatch body: {}", e.message))
            })?;
            handle_dispatch(state, value)
        }
        ("POST", ["v1", "cancel"]) => {
            require_json_content_type(request)?;
            let value = parse_json(&request.body).map_err(|e| {
                DistError::new(DIST_ERR_SCHEMA, format!("cancel body: {}", e.message))
            })?;
            handle_cancel(state, value)
        }
        ("POST", ["v1", "shutdown"]) => handle_shutdown(state, request),
        _ => {
            if is_known_path(&segments) {
                Err(DistError::new(
                    DIST_ERR_METHOD,
                    format!("method {} is not allowed for {}", method, request.target),
                ))
            } else {
                Err(DistError::new(
                    DIST_ERR_NOT_FOUND,
                    format!("no runtime resource at {}", request.target),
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
        "themis-dist: {}",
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
            let (status, body) = match validate_request_origin(&state, &request)
                .and_then(|_| route(&state, &request))
            {
                Ok((status, value)) => match canonical(&value) {
                    Ok(bytes) => (status, bytes),
                    Err(error) => (500, http::error_body(&error)),
                },
                Err(error) => {
                    let status = if error.status == 0 { 500 } else { error.status };
                    (status, http::error_body(&error))
                }
            };
            write_http_response(&mut stream, &state, status, "application/json", &body);
        }
        Err(error) => {
            let dist_error = http::http_error_to_dist(&error, state.request_timeout);
            let body = http::error_body(&dist_error);
            let status = if dist_error.status == 0 {
                500
            } else {
                dist_error.status
            };
            write_http_response(&mut stream, &state, status, "application/json", &body);
        }
    }
}

fn overload_message(max_connections: usize, thread_failure: bool) -> String {
    if thread_failure {
        "node could not start a handler thread; retry later".to_string()
    } else {
        format!(
            "node connection limit {} reached; retry later",
            max_connections
        )
    }
}

/// Answer an over-limit connection on the accept path without reading the
/// request and without spawning a handler thread. The response is a
/// deterministic HTTP/1.1 503 with `Retry-After: 1` and a closed
/// `themis.dist_error.v1` body.
fn reject_overload(state: &ServerState, mut stream: TcpStream, thread_failure: bool) {
    let error = DistError::new(
        DIST_ERR_OVERLOADED,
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
                    .name("themis-dist-conn".to_string())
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
                return Err(DistError::new(
                    DIST_ERR_INTERNAL,
                    format!("node accept failed: {}", error),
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
    if !handles.is_empty() {
        // The drain deadline expired. Signal every remaining in-flight
        // dispatch to cancel so executable children are killed and reaped
        // instead of becoming orphans when the process exits, then allow a
        // short grace period for those threads to finish.
        if let Ok(active) = state.active.lock() {
            for entry in active.values() {
                entry.cancel.store(true, Ordering::SeqCst);
            }
        }
        let grace = Duration::from_millis(SHUTDOWN_GRACE_MS);
        let grace_started = Instant::now();
        while !handles.is_empty() && grace_started.elapsed() < grace {
            handles.retain(|handle| !handle.is_finished());
            if handles.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }
    Ok(())
}

fn build_state(config: &ServeConfig, port: u16) -> Result<Arc<ServerState>> {
    // Validate the ambient THEMIS_RESOURCE_* contract at node startup. An
    // invalid contract is a usage error (exit 2); node config file errors keep
    // their existing DIST-ERR-CONFIG exit 1.
    crate::resource::init_from_env()?;
    if !config.bind.ip().is_loopback() {
        return Err(DistError::new(
            DIST_ERR_BIND,
            format!(
                "refusing to bind non-loopback address {}; the node serves loopback only",
                config.bind
            ),
        ));
    }
    if config.max_body_bytes == 0 {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            "--max-body-bytes must be at least 1",
        ));
    }
    if config.max_timeout_ms == 0 {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            "--max-timeout-ms must be at least 1",
        ));
    }
    if config.request_timeout_ms == 0 {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            "--request-timeout-ms must be at least 1",
        ));
    }
    if config.max_timeout_ms > MAX_TIMEOUT_MS {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            format!(
                "--max-timeout-ms {} exceeds the {} ms limit",
                config.max_timeout_ms, MAX_TIMEOUT_MS
            ),
        ));
    }
    if config.request_timeout_ms > MAX_TIMEOUT_MS {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            format!(
                "--request-timeout-ms {} exceeds the {} ms limit",
                config.request_timeout_ms, MAX_TIMEOUT_MS
            ),
        ));
    }
    if config.response_timeout_ms == 0 {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            "--response-timeout-ms must be at least 1",
        ));
    }
    if config.response_timeout_ms > MAX_TIMEOUT_MS {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            format!(
                "--response-timeout-ms {} exceeds the {} ms limit",
                config.response_timeout_ms, MAX_TIMEOUT_MS
            ),
        ));
    }
    if config.max_connections == 0 {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            "--max-connections must be at least 1",
        ));
    }
    if config.max_connections > MAX_CONNECTIONS {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            format!(
                "--max-connections {} exceeds the {} connection limit",
                config.max_connections, MAX_CONNECTIONS
            ),
        ));
    }
    if config.drain_timeout_ms > MAX_DRAIN_TIMEOUT_MS {
        return Err(DistError::new(
            crate::error::DIST_ERR_USAGE,
            format!(
                "--drain-timeout-ms {} exceeds the {} ms limit",
                config.drain_timeout_ms, MAX_DRAIN_TIMEOUT_MS
            ),
        ));
    }
    let node_config = NodeConfig::from_file(&config.config_path)?;
    Ok(Arc::new(ServerState {
        config: node_config,
        admin_token: config.admin_token.clone(),
        max_body_bytes: config.max_body_bytes,
        max_timeout_ms: config.max_timeout_ms,
        request_timeout: Duration::from_millis(config.request_timeout_ms),
        response_timeout: Duration::from_millis(config.response_timeout_ms),
        max_connections: config.max_connections,
        limiter: Arc::new(ConnectionLimiter::new(config.max_connections)),
        drain_timeout_ms: config.drain_timeout_ms,
        port,
        active: Mutex::new(BTreeMap::new()),
        stop: AtomicBool::new(false),
    }))
}

/// Parse a `--bind` value and enforce the loopback-only rule.
pub fn parse_bind(text: &str) -> Result<SocketAddr> {
    let addr: SocketAddr = text.parse().map_err(|_| {
        DistError::new(
            crate::error::DIST_ERR_USAGE,
            format!("invalid bind address '{}' (expected IP:PORT)", text),
        )
    })?;
    if !addr.ip().is_loopback() {
        return Err(DistError::new(
            DIST_ERR_BIND,
            format!(
                "refusing to bind non-loopback address {}; the node serves loopback only",
                addr
            ),
        ));
    }
    Ok(addr)
}

fn announce(listener: &TcpListener, node_id: &str) -> Result<()> {
    let addr = listener.local_addr().map_err(|e| {
        DistError::new(
            DIST_ERR_BIND,
            format!("cannot read listener address: {}", e),
        )
    })?;
    println!("listening http://{} node {}", addr, node_id);
    let _ = std::io::stdout().flush();
    Ok(())
}

/// Load the node config, bind a loopback listener and serve until shutdown.
pub fn serve(config: ServeConfig) -> Result<()> {
    if !config.bind.ip().is_loopback() {
        return Err(DistError::new(
            DIST_ERR_BIND,
            format!(
                "refusing to bind non-loopback address {}; the node serves loopback only",
                config.bind
            ),
        ));
    }
    let listener = TcpListener::bind(config.bind).map_err(|e| {
        DistError::new(
            DIST_ERR_BIND,
            format!("cannot bind node listener at {}: {}", config.bind, e),
        )
    })?;
    let local = listener.local_addr().map_err(|e| {
        DistError::new(
            DIST_ERR_BIND,
            format!("cannot read listener address: {}", e),
        )
    })?;
    let state = build_state(&config, local.port())?;
    listener
        .set_nonblocking(true)
        .map_err(|e| DistError::new(DIST_ERR_BIND, format!("cannot configure listener: {}", e)))?;
    announce(&listener, &state.config.node_id)?;
    run_listener(listener, state)
}

/// Serve on a caller-supplied loopback listener. Used by [`serve`] and by the
/// crate's Rust tests.
pub fn serve_on(listener: TcpListener, config: ServeConfig, print: bool) -> Result<()> {
    let addr = listener.local_addr().map_err(|e| {
        DistError::new(
            DIST_ERR_BIND,
            format!("cannot read listener address: {}", e),
        )
    })?;
    if !addr.ip().is_loopback() {
        return Err(DistError::new(
            DIST_ERR_BIND,
            format!(
                "refusing to serve a non-loopback listener {}; the node serves loopback only",
                addr
            ),
        ));
    }
    let state = build_state(&config, addr.port())?;
    listener
        .set_nonblocking(true)
        .map_err(|e| DistError::new(DIST_ERR_BIND, format!("cannot configure listener: {}", e)))?;
    if print {
        announce(&listener, &state.config.node_id)?;
    }
    run_listener(listener, state)
}

/// Parse and validate a node configuration file without binding.
pub fn check_config(path: &PathBuf) -> Result<NodeConfig> {
    NodeConfig::from_file(path)
}

/// Build the dispatch request record from CLI options; exposed for tests.
pub fn dispatch_request(
    request_id: &str,
    caller: &str,
    capability: &str,
    export: &str,
    args: Vec<Value>,
    timeout_ms: u64,
) -> DispatchRequest {
    DispatchRequest {
        request_id: request_id.to_string(),
        caller: caller.to_string(),
        capability: capability.to_string(),
        export: export.to_string(),
        args,
        timeout_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::DIST_ERR_USAGE;

    #[test]
    fn tokens_compare_without_length_dependent_loop() {
        assert!(token_eq("secret", "secret"));
        assert!(!token_eq("secret", "secreT"));
        assert!(!token_eq("secret", "secret-longer"));
        assert!(token_eq("", ""));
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
        assert!(parse_authority("user@127.0.0.1:1").is_none());
        assert!(host_is_loopback("localhost"));
        assert!(!host_is_loopback("evil.example"));
    }

    #[test]
    fn bind_requires_loopback() {
        assert!(parse_bind("127.0.0.1:0").is_ok());
        let error = parse_bind("0.0.0.0:7878").unwrap_err();
        assert_eq!(error.code, DIST_ERR_BIND);
        let error = parse_bind("not-an-address").unwrap_err();
        assert_eq!(error.code, DIST_ERR_USAGE);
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
            "node connection limit 128 reached; retry later"
        );
        assert_eq!(
            overload_message(128, true),
            "node could not start a handler thread; retry later"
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
    fn known_paths() {
        assert!(is_known_path(&["v1", "dispatch"]));
        assert!(is_known_path(&["v1", "shutdown"]));
        assert!(!is_known_path(&["v1", "other"]));
    }
}

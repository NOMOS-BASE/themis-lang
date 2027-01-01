// SPDX-License-Identifier: Apache-2.0
//! Minimal bounded HTTP/1.1 server and client used by the registry.
//!
//! Scope: loopback HTTP/1.1, one request per connection (`Connection: close`),
//! `Content-Length` bodies only, a bounded head and a bounded body. Chunked
//! transfer encoding, TLS, HTTP/2, keep-alive pooling and redirects are out of
//! scope for registry version 0.1.0.
//!
//! Accepted sockets are explicitly switched back to blocking mode: on macOS a
//! socket returned by `accept()` on a non-blocking listener inherits
//! `O_NONBLOCK`, so a read timeout alone would turn the first unsatisfied read
//! into `WouldBlock` and a spurious immediate 408. Reads use a wall-clock
//! deadline for the whole request head and body, so a slow trickle cannot
//! extend the configured `--request-timeout-ms` budget.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::str::FromStr;
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{
    RegistryError, Result, REG_ERR_CONNECTION, REG_ERR_PROTOCOL, REG_ERR_SCHEMA, REG_ERR_TIMEOUT,
    REG_ERR_USAGE,
};

pub const MAX_REQUEST_HEAD_BYTES: usize = 8192;
pub const MAX_RESPONSE_HEAD_BYTES: usize = 16384;
pub const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub target: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }
}

#[derive(Debug, Clone)]
pub enum HttpError {
    Timeout,
    BadRequest(String),
    TooLarge(String),
    Connection(String),
}

fn io_error_kind(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
}

fn remaining_until(deadline: Instant) -> std::result::Result<Duration, HttpError> {
    let now = Instant::now();
    if now >= deadline {
        return Err(HttpError::Timeout);
    }
    let remaining = deadline - now;
    Ok(remaining.max(Duration::from_millis(1)))
}

fn set_read_deadline(
    stream: &mut TcpStream,
    deadline: Instant,
) -> std::result::Result<(), HttpError> {
    let remaining = remaining_until(deadline)?;
    stream.set_read_timeout(Some(remaining)).map_err(|error| {
        HttpError::Connection(format!("cannot set read timeout: {}", error.kind()))
    })
}

fn set_write_deadline(
    stream: &mut TcpStream,
    deadline: Instant,
) -> std::result::Result<(), HttpError> {
    let remaining = remaining_until(deadline)?;
    stream.set_write_timeout(Some(remaining)).map_err(|error| {
        HttpError::Connection(format!("cannot set write timeout: {}", error.kind()))
    })
}

fn find_head_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

/// Read a complete HTTP head before `deadline`. The returned buffer never
/// exceeds `limit + 4` bytes: the reader never asks for more than the remaining
/// head budget, so an oversized head cannot allocate far beyond the bound.
fn read_until_head(
    stream: &mut TcpStream,
    limit: usize,
    deadline: Instant,
    what: &str,
) -> std::result::Result<(Vec<u8>, Vec<u8>), HttpError> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        if let Some(position) = find_head_end(&buffer) {
            if position > limit {
                return Err(HttpError::BadRequest(format!(
                    "{} head exceeds {} bytes",
                    what, limit
                )));
            }
            let head = buffer[..position].to_vec();
            let rest = buffer[position + 4..].to_vec();
            return Ok((head, rest));
        }
        if buffer.len() > limit {
            return Err(HttpError::BadRequest(format!(
                "{} head exceeds {} bytes",
                what, limit
            )));
        }
        let allowed = (limit + 4).saturating_sub(buffer.len());
        if allowed == 0 {
            return Err(HttpError::BadRequest(format!(
                "{} head exceeds {} bytes",
                what, limit
            )));
        }
        let want = allowed.min(chunk.len());
        set_read_deadline(stream, deadline)?;
        match stream.read(&mut chunk[..want]) {
            Ok(0) => {
                return Err(HttpError::BadRequest(format!(
                    "connection closed before the {} head was complete",
                    what
                )))
            }
            Ok(count) => buffer.extend_from_slice(&chunk[..count]),
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) if io_error_kind(&error) => {
                if Instant::now() >= deadline {
                    return Err(HttpError::Timeout);
                }
            }
            Err(error) => {
                return Err(HttpError::Connection(format!(
                    "{} head read failed: {}",
                    what,
                    error.kind()
                )))
            }
        }
    }
}

fn is_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn trim_ows(text: &str) -> &str {
    text.trim_matches(|c| c == ' ' || c == '\t')
}

fn parse_headers(lines: &[&str]) -> std::result::Result<BTreeMap<String, String>, HttpError> {
    let mut headers = BTreeMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| HttpError::BadRequest(format!("malformed header line '{}'", line)))?;
        if name.is_empty() || !name.bytes().all(is_token_byte) {
            return Err(HttpError::BadRequest(format!(
                "invalid header name '{}'",
                name
            )));
        }
        let key = name.to_ascii_lowercase();
        let value = trim_ows(value);
        if value.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f) {
            return Err(HttpError::BadRequest(format!(
                "header '{}' contains a control character",
                name
            )));
        }
        if key == "content-length" {
            if headers.contains_key(&key) {
                return Err(HttpError::BadRequest(
                    "duplicate Content-Length header".to_string(),
                ));
            }
            if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(HttpError::BadRequest(format!(
                    "invalid Content-Length '{}'",
                    value
                )));
            }
        }
        headers.insert(key, value.to_string());
    }
    Ok(headers)
}

/// Read one bounded HTTP/1.1 request from a loopback connection.
pub fn read_request(
    stream: &mut TcpStream,
    timeout: Duration,
    max_body_bytes: usize,
) -> std::result::Result<Request, HttpError> {
    // Accepted sockets may inherit O_NONBLOCK from the non-blocking listener.
    // Clear it so the read timeout, not an immediate WouldBlock, governs I/O.
    stream.set_nonblocking(false).map_err(|error| {
        HttpError::Connection(format!(
            "cannot switch accepted socket to blocking mode: {}",
            error.kind()
        ))
    })?;
    let deadline = Instant::now()
        .checked_add(timeout)
        .ok_or_else(|| HttpError::BadRequest("request timeout is too large".to_string()))?;
    set_write_deadline(stream, deadline)?;
    let (head, leftover) = read_until_head(stream, MAX_REQUEST_HEAD_BYTES, deadline, "request")?;
    let head_text = std::str::from_utf8(&head)
        .map_err(|_| HttpError::BadRequest("request head is not valid UTF-8".to_string()))?;
    let mut lines = head_text.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| HttpError::BadRequest("missing request line".to_string()))?;
    let parts: Vec<&str> = request_line.split(' ').collect();
    if parts.len() != 3 {
        return Err(HttpError::BadRequest(format!(
            "malformed request line '{}'",
            request_line
        )));
    }
    let method = parts[0];
    let target = parts[1];
    let version = parts[2];
    if method.is_empty() || !method.bytes().all(|b| b.is_ascii_uppercase() || b == b'-') {
        return Err(HttpError::BadRequest(format!(
            "invalid request method '{}'",
            method
        )));
    }
    if !target.starts_with('/') || target.len() > 2048 {
        return Err(HttpError::BadRequest(
            "request target must be an origin-form path".to_string(),
        ));
    }
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(HttpError::BadRequest(format!(
            "unsupported HTTP version '{}'",
            version
        )));
    }
    let headers = parse_headers(&lines.collect::<Vec<_>>())?;
    if headers.contains_key("transfer-encoding") {
        return Err(HttpError::BadRequest(
            "Transfer-Encoding is not supported; send a Content-Length body".to_string(),
        ));
    }
    let content_length = match headers.get("content-length") {
        Some(text) => text
            .parse::<usize>()
            .map_err(|_| HttpError::BadRequest(format!("invalid Content-Length '{}'", text)))?,
        None => 0,
    };
    if content_length > max_body_bytes {
        return Err(HttpError::TooLarge(format!(
            "request body of {} bytes exceeds the {} byte limit",
            content_length, max_body_bytes
        )));
    }
    if let Some(expect) = headers.get("expect") {
        if expect.eq_ignore_ascii_case("100-continue") {
            set_write_deadline(stream, deadline)?;
            stream
                .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
                .and_then(|_| stream.flush())
                .map_err(|error| {
                    if io_error_kind(&error) {
                        HttpError::Timeout
                    } else {
                        HttpError::Connection("failed to write 100 Continue".to_string())
                    }
                })?;
        }
    }
    let mut body = leftover;
    if body.len() > content_length {
        body.truncate(content_length);
    }
    let mut chunk = [0u8; 4096];
    while body.len() < content_length {
        set_read_deadline(stream, deadline)?;
        let remaining = content_length - body.len();
        let want = remaining.min(chunk.len());
        match stream.read(&mut chunk[..want]) {
            Ok(0) => {
                return Err(HttpError::BadRequest(
                    "request body ended before Content-Length was satisfied".to_string(),
                ))
            }
            Ok(count) => {
                body.extend_from_slice(&chunk[..count]);
                if body.len() > max_body_bytes {
                    return Err(HttpError::TooLarge(format!(
                        "request body exceeds the {} byte limit",
                        max_body_bytes
                    )));
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) if io_error_kind(&error) => {
                if Instant::now() >= deadline {
                    return Err(HttpError::Timeout);
                }
            }
            Err(error) => {
                return Err(HttpError::Connection(format!(
                    "request body read failed: {}",
                    error.kind()
                )))
            }
        }
    }
    Ok(Request {
        method: method.to_string(),
        target: target.to_string(),
        headers,
        body,
    })
}

/// Upper bound on draining the client's request after an overload response so
/// that a normal client can read the 503 before the socket closes. The accept
/// path never spends more than this per over-limit connection.
pub const OVERLOAD_DRAIN_TIMEOUT_MS: u64 = 25;
/// Maximum request bytes drained after an overload response.
pub const OVERLOAD_DRAIN_MAX_BYTES: usize = 64 * 1024;

/// Half-close the write side and drain a bounded amount of an over-limit
/// client's request after the 503 response has been written. Without this, a
/// close with unread request bytes can reset the connection and discard the
/// response before the client reads it. The read is non-blocking and bounded
/// in both bytes and time so one over-limit client cannot hold the accept loop.
pub fn drain_overload_request(stream: &mut TcpStream) {
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_nonblocking(true);
    let started = Instant::now();
    let budget = Duration::from_millis(OVERLOAD_DRAIN_TIMEOUT_MS);
    let mut total = 0usize;
    let mut buffer = [0u8; 4096];
    while total < OVERLOAD_DRAIN_MAX_BYTES && started.elapsed() < budget {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => total += count,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) if io_error_kind(&error) => thread::sleep(Duration::from_millis(1)),
            Err(_) => break,
        }
    }
}

pub fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Payload Too Large",
        422 => "Unprocessable Content",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

/// Outcome of writing one HTTP response under the response-write deadline.
/// The server observes this outcome and reports failures on standard error
/// instead of discarding them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The whole response head and body did not fit in the response-write
    /// deadline (for example a client that stopped reading).
    Timeout,
    /// The connection failed while the response was being written.
    Io(String),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Timeout => write!(f, "timed out"),
            WriteError::Io(reason) => write!(f, "I/O error ({})", reason),
        }
    }
}

fn write_error_from_http(error: HttpError) -> WriteError {
    match error {
        HttpError::Timeout => WriteError::Timeout,
        HttpError::BadRequest(message)
        | HttpError::TooLarge(message)
        | HttpError::Connection(message) => WriteError::Io(message),
    }
}

/// Write all of `bytes` before `deadline`, deriving each per-call socket write
/// timeout from the remaining budget. This keeps the response head and body
/// inside one wall-clock response-write deadline instead of reusing the
/// request-read deadline or resetting a per-call timeout on every partial
/// write.
fn write_all_until(
    stream: &mut TcpStream,
    mut bytes: &[u8],
    deadline: Instant,
) -> std::result::Result<(), WriteError> {
    while !bytes.is_empty() {
        set_write_deadline(stream, deadline).map_err(write_error_from_http)?;
        match stream.write(bytes) {
            Ok(0) => return Err(WriteError::Io("write returned zero bytes".to_string())),
            Ok(count) => bytes = &bytes[count..],
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) if io_error_kind(&error) => {
                if Instant::now() >= deadline {
                    return Err(WriteError::Timeout);
                }
            }
            Err(error) => return Err(WriteError::Io(error.kind().to_string())),
        }
    }
    Ok(())
}

/// Write one complete HTTP/1.1 response under a response-write deadline that
/// is separate from the request-read deadline. `timeout` is the total budget
/// for the head, the body and the final flush. The stream is switched to
/// blocking mode and each write timeout is derived from the remaining budget.
fn write_head_and_body(
    stream: &mut TcpStream,
    head: &[u8],
    body: &[u8],
    timeout: Duration,
) -> std::result::Result<(), WriteError> {
    stream.set_nonblocking(false).map_err(|error| {
        WriteError::Io(format!(
            "cannot switch socket to blocking mode: {}",
            error.kind()
        ))
    })?;
    let deadline = Instant::now()
        .checked_add(timeout)
        .ok_or_else(|| WriteError::Io("response timeout is too large".to_string()))?;
    write_all_until(stream, head, deadline)?;
    write_all_until(stream, body, deadline)?;
    set_write_deadline(stream, deadline).map_err(write_error_from_http)?;
    stream.flush().map_err(|error| {
        if io_error_kind(&error) {
            WriteError::Timeout
        } else {
            WriteError::Io(error.kind().to_string())
        }
    })
}

pub fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
    timeout: Duration,
) -> std::result::Result<(), WriteError> {
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        status,
        reason_phrase(status),
        content_type,
        body.len()
    );
    write_head_and_body(stream, head.as_bytes(), body, timeout)
}

/// Deterministic overload response used when a connection is accepted while
/// the server is at its concurrent-connection limit (or a handler thread
/// cannot be started). It is a complete HTTP/1.1 503 with a closed error
/// record body and `Retry-After: 1`; the request is not read or parsed.
pub fn write_overload_response(
    stream: &mut TcpStream,
    body: &[u8],
    timeout: Duration,
) -> std::result::Result<(), WriteError> {
    let head = format!(
        "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        body.len()
    );
    write_head_and_body(stream, head.as_bytes(), body, timeout)
}

/// A parsed loopback registry base URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientTarget {
    pub addr: SocketAddr,
    pub host_header: String,
}

pub fn usage_error(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_USAGE, message)
}

fn parse_loopback_ip(host: &str) -> Result<IpAddr> {
    if host.eq_ignore_ascii_case("localhost") {
        return Ok(IpAddr::from([127, 0, 0, 1]));
    }
    IpAddr::from_str(host).map_err(|_| {
        usage_error(format!(
            "registry URL host '{}' is not a loopback address",
            host
        ))
    })
}

/// Parse `http://<loopback>:<port>` and reject every non-loopback host, TLS
/// URL and path-carrying URL.
pub fn parse_base_url(url: &str) -> Result<ClientTarget> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        usage_error(format!(
            "registry URL '{}' must use the http:// scheme on a loopback host",
            url
        ))
    })?;
    let (authority, path) = match rest.find('/') {
        Some(position) => (&rest[..position], &rest[position..]),
        None => (rest, ""),
    };
    if !path.is_empty() && path != "/" {
        return Err(usage_error(format!(
            "registry URL '{}' must not carry a path",
            url
        )));
    }
    if authority.is_empty() || authority.contains('@') {
        return Err(usage_error(format!(
            "registry URL '{}' has an unsupported authority",
            url
        )));
    }
    let (host, port_text) = if let Some(rest) = authority.strip_prefix('[') {
        let end = rest.find(']').ok_or_else(|| {
            usage_error(format!(
                "registry URL '{}' has an unclosed IPv6 literal",
                url
            ))
        })?;
        let host = &rest[..end];
        let after = &rest[end + 1..];
        let port = after.strip_prefix(':').ok_or_else(|| {
            usage_error(format!(
                "registry URL '{}' must carry an explicit port",
                url
            ))
        })?;
        (host, port)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host, port),
            None => (authority, "80"),
        }
    };
    let port = port_text
        .parse::<u16>()
        .map_err(|_| usage_error(format!("registry URL '{}' has an invalid port", url)))?;
    if port == 0 {
        return Err(usage_error(format!(
            "registry URL '{}' has an invalid port",
            url
        )));
    }
    let ip = parse_loopback_ip(host)?;
    if !ip.is_loopback() {
        return Err(usage_error(format!(
            "registry URL '{}' is not a loopback address; the registry binds and dials loopback only",
            url
        )));
    }
    let host_header = if ip.is_ipv6() {
        format!("[{}]:{}", ip, port)
    } else {
        format!("{}:{}", ip, port)
    };
    Ok(ClientTarget {
        addr: SocketAddr::new(ip, port),
        host_header,
    })
}

fn timeout_error(what: &str, timeout: Duration) -> RegistryError {
    RegistryError::new(
        REG_ERR_TIMEOUT,
        format!("{} timed out after {} ms", what, timeout.as_millis()),
    )
}

fn map_client_transport_error(
    error: HttpError,
    timeout: Duration,
    write_result: &std::io::Result<()>,
) -> RegistryError {
    match error {
        HttpError::Timeout => timeout_error("registry response", timeout),
        HttpError::BadRequest(message) => RegistryError::new(
            REG_ERR_PROTOCOL,
            format!("malformed registry response: {}", message),
        ),
        HttpError::TooLarge(message) | HttpError::Connection(message) => match write_result {
            Err(write_error) if io_error_kind(write_error) => {
                timeout_error("registry request write", timeout)
            }
            Err(_) => RegistryError::new(
                REG_ERR_CONNECTION,
                format!("registry request write failed: {}", message),
            ),
            Ok(()) => RegistryError::new(REG_ERR_CONNECTION, message),
        },
    }
}

/// Perform one bounded HTTP/1.1 request against a registry target. Returns the
/// HTTP status and body bytes; non-2xx statuses are returned, not mapped to
/// errors, so the caller can parse the registry error record.
pub fn request(
    target: &ClientTarget,
    method: &str,
    path: &str,
    body: &[u8],
    bearer: Option<&str>,
    timeout: Duration,
) -> Result<(u16, Vec<u8>)> {
    let deadline = Instant::now()
        .checked_add(timeout)
        .ok_or_else(|| timeout_error("registry connect", timeout))?;
    let connect_budget = deadline
        .saturating_duration_since(Instant::now())
        .max(Duration::from_millis(1));
    let mut stream = TcpStream::connect_timeout(&target.addr, connect_budget).map_err(|error| {
        if io_error_kind(&error) {
            timeout_error("registry connect", timeout)
        } else {
            RegistryError::new(
                REG_ERR_CONNECTION,
                format!(
                    "cannot connect to registry at {}: {}",
                    target.addr,
                    error.kind()
                ),
            )
        }
    })?;
    let _ = stream.set_nonblocking(false);
    let mut head = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: {}\r\nContent-Type: application/json\r\n",
        method, path, target.host_header, body.len()
    );
    if let Some(token) = bearer {
        head.push_str(&format!("Authorization: Bearer {}\r\n", token));
    }
    head.push_str("\r\n");
    set_write_deadline(&mut stream, deadline)
        .map_err(|error| map_client_transport_error(error, timeout, &Ok(())))?;
    let mut write_result = stream.write_all(head.as_bytes());
    if write_result.is_ok() {
        set_write_deadline(&mut stream, deadline)
            .map_err(|error| map_client_transport_error(error, timeout, &Ok(())))?;
        write_result = stream.write_all(body);
    }
    if write_result.is_ok() {
        write_result = stream.flush();
    }
    let (response_head, mut response_body) =
        read_until_head(&mut stream, MAX_RESPONSE_HEAD_BYTES, deadline, "response")
            .map_err(|error| map_client_transport_error(error, timeout, &write_result))?;
    let head_text = std::str::from_utf8(&response_head)
        .map_err(|_| RegistryError::new(REG_ERR_PROTOCOL, "registry response head is not UTF-8"))?;
    let mut lines = head_text.split("\r\n");
    let status_line = lines
        .next()
        .ok_or_else(|| RegistryError::new(REG_ERR_PROTOCOL, "missing registry status line"))?;
    let status_parts: Vec<&str> = status_line.split(' ').collect();
    if status_parts.len() < 2 || (status_parts[0] != "HTTP/1.1" && status_parts[0] != "HTTP/1.0") {
        return Err(RegistryError::new(
            REG_ERR_PROTOCOL,
            format!("malformed registry status line '{}'", status_line),
        ));
    }
    let status = status_parts[1].parse::<u16>().map_err(|_| {
        RegistryError::new(
            REG_ERR_PROTOCOL,
            format!("malformed registry status code '{}'", status_parts[1]),
        )
    })?;
    let headers = parse_headers(&lines.collect::<Vec<_>>()).map_err(|error| match error {
        HttpError::BadRequest(message) => RegistryError::new(
            REG_ERR_PROTOCOL,
            format!("malformed registry response: {}", message),
        ),
        _ => RegistryError::new(REG_ERR_PROTOCOL, "malformed registry response headers"),
    })?;
    let content_length = match headers.get("content-length") {
        Some(text) => text.parse::<usize>().map_err(|_| {
            RegistryError::new(
                REG_ERR_PROTOCOL,
                format!("malformed registry Content-Length '{}'", text),
            )
        })?,
        None => usize::MAX,
    };
    if content_length > MAX_RESPONSE_BYTES {
        return Err(RegistryError::new(
            REG_ERR_PROTOCOL,
            format!(
                "registry response of {} bytes exceeds the {} byte client limit",
                content_length, MAX_RESPONSE_BYTES
            ),
        ));
    }
    let mut chunk = [0u8; 8192];
    loop {
        let target_len = if content_length == usize::MAX {
            None
        } else {
            Some(content_length)
        };
        if let Some(target_len) = target_len {
            if response_body.len() > target_len {
                response_body.truncate(target_len);
            }
            if response_body.len() == target_len {
                break;
            }
        }
        set_read_deadline(&mut stream, deadline)
            .map_err(|error| map_client_transport_error(error, timeout, &write_result))?;
        match stream.read(&mut chunk) {
            Ok(0) => {
                if let Some(target_len) = target_len {
                    if response_body.len() < target_len {
                        return Err(RegistryError::new(
                            REG_ERR_CONNECTION,
                            "registry connection closed before the response body was complete",
                        ));
                    }
                }
                break;
            }
            Ok(count) => {
                response_body.extend_from_slice(&chunk[..count]);
                if response_body.len() > MAX_RESPONSE_BYTES {
                    return Err(RegistryError::new(
                        REG_ERR_PROTOCOL,
                        format!(
                            "registry response exceeds the {} byte client limit",
                            MAX_RESPONSE_BYTES
                        ),
                    ));
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) if io_error_kind(&error) => {
                if Instant::now() >= deadline {
                    return Err(timeout_error("registry response read", timeout));
                }
            }
            Err(error) => {
                return Err(RegistryError::new(
                    REG_ERR_CONNECTION,
                    format!("registry response read failed: {}", error.kind()),
                ))
            }
        }
    }
    // A failed write is tolerated when a complete response was read (for
    // example the server answered 413 before consuming the whole body).
    let _ = write_result;
    Ok((status, response_body))
}

/// Build an error response body from a `RegistryError`; used by the server.
pub fn error_body(error: &RegistryError) -> Vec<u8> {
    let value = crate::records::error_record(error);
    crate::json::canonical(&value).unwrap_or_else(|_| {
        b"{\"code\":\"REG-ERR-STORE\",\"message\":\"error record canonicalization failed\",\"record_kind\":\"registry_error\",\"schema_version\":\"1.0\"}".to_vec()
    })
}

/// Map a request-read failure to the deterministic server error record and
/// status. `REG-ERR-SCHEMA` covers malformed requests; an expired read
/// deadline is `REG-ERR-TIMEOUT`.
pub fn http_error_to_registry(error: &HttpError, timeout: Duration) -> RegistryError {
    match error {
        HttpError::Timeout => timeout_error("registry request read", timeout),
        HttpError::BadRequest(message) => RegistryError::new(REG_ERR_SCHEMA, message.clone()),
        HttpError::TooLarge(message) => {
            RegistryError::new(crate::error::REG_ERR_BODY_LIMIT, message.clone())
        }
        HttpError::Connection(message) => {
            RegistryError::new(crate::error::REG_ERR_IO, message.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_urls_only() {
        let target = parse_base_url("http://127.0.0.1:7878").unwrap();
        assert_eq!(target.addr.port(), 7878);
        assert_eq!(target.host_header, "127.0.0.1:7878");
        assert!(parse_base_url("http://example.com:7878").is_err());
        assert!(parse_base_url("https://127.0.0.1:7878").is_err());
        assert!(parse_base_url("http://127.0.0.1:7878/path").is_err());
        assert!(parse_base_url("http://127.0.0.1:0").is_err());
        assert!(parse_base_url("http://localhost:80").is_ok());
        assert!(parse_base_url("http://[::1]:7878").unwrap().addr.is_ipv6());
    }

    #[test]
    fn head_end_is_found() {
        assert_eq!(
            find_head_end(b"GET / HTTP/1.1\r\nHost: x\r\n\r\nbody"),
            Some(23)
        );
        assert_eq!(find_head_end(b"GET / HTTP/1.1\r\n"), None);
    }

    #[test]
    fn header_parsing_is_strict() {
        let ok = parse_headers(&["Content-Length: 12", "Host: 127.0.0.1:1"]).unwrap();
        assert_eq!(ok.get("content-length").map(String::as_str), Some("12"));
        assert!(parse_headers(&["Content-Length: +5"]).is_err());
        assert!(parse_headers(&["Content-Length: 5", "Content-Length: 5"]).is_err());
        assert!(parse_headers(&["Content-Length : 5"]).is_err());
        assert!(parse_headers(&["Bad Header: 1"]).is_err());
        assert!(parse_headers(&["X-Test: a\u{0007}b"]).is_err());
    }

    #[test]
    fn response_write_succeeds_within_its_deadline() {
        use std::io::Read;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client = TcpStream::connect(addr).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let body = b"{\"ok\":true}";
        write_response(
            &mut server,
            200,
            "application/json",
            body,
            Duration::from_millis(500),
        )
        .unwrap();
        drop(server);
        let mut response = Vec::new();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        client.read_to_end(&mut response).unwrap();
        let text = String::from_utf8(response).unwrap();
        assert!(
            text.starts_with("HTTP/1.1 200 OK\r\n"),
            "response: {}",
            text
        );
        assert!(text.ends_with("{\"ok\":true}"), "response: {}", text);
    }

    #[test]
    fn response_write_times_out_against_a_non_reading_peer() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = TcpStream::connect(addr).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let body = vec![b'x'; 16 * 1024 * 1024];
        let started = Instant::now();
        let error = write_response(
            &mut server,
            200,
            "application/octet-stream",
            &body,
            Duration::from_millis(50),
        )
        .unwrap_err();
        assert_eq!(error, WriteError::Timeout);
        assert!(started.elapsed() < Duration::from_secs(5));
        drop(client);
    }

    #[test]
    fn overload_response_is_503_with_retry_after() {
        use std::io::Read;
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client = TcpStream::connect(addr).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let body = b"{\"code\":\"REG-ERR-OVERLOADED\"}";
        write_overload_response(&mut server, body, Duration::from_millis(500)).unwrap();
        drop(server);
        let mut response = Vec::new();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        client.read_to_end(&mut response).unwrap();
        let text = String::from_utf8(response).unwrap();
        assert!(
            text.starts_with("HTTP/1.1 503 Service Unavailable\r\n"),
            "response: {}",
            text
        );
        assert!(text.contains("Retry-After: 1\r\n"), "response: {}", text);
        assert!(
            text.ends_with("{\"code\":\"REG-ERR-OVERLOADED\"}"),
            "response: {}",
            text
        );
    }

    #[test]
    fn response_write_reports_io_error_when_the_peer_is_gone() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = TcpStream::connect(addr).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        drop(client);
        let body = vec![b'x'; 8 * 1024 * 1024];
        let error = write_response(
            &mut server,
            200,
            "application/octet-stream",
            &body,
            Duration::from_millis(500),
        )
        .unwrap_err();
        match error {
            WriteError::Io(reason) => assert!(!reason.is_empty(), "empty I/O reason"),
            WriteError::Timeout => panic!("closed peer should not report a write timeout"),
        }
    }
}

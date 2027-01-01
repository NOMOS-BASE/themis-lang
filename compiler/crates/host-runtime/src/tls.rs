//! TLS provider for the 0.5.0 network symbols (macOS Security.framework).
//!
//! Compiled only under `#[cfg(all(target_arch = "aarch64", target_os = "macos"))]`.
//! Uses zero Cargo dependencies: local `extern "C"` declarations link the
//! system `Security` and `CoreFoundation` frameworks (SecureTransport for the
//! record layer, SecTrust for certificate verification). TLS 1.2 is fixed for
//! both sides.
//!
//! Verification policy (THEMIS-STDLIB-001 11.2):
//! - client handshake with `verify_mode == 1` (default): the server chain is
//!   evaluated against the caller-supplied trust anchors only (system roots
//!   are disabled) with an SSL server policy for the requested server name;
//!   a rejected chain or a name mismatch is `-7` (`STD-E-NET-07`), a missing
//!   or malformed anchor blob is `-9` (`STD-E-NET-09`);
//! - `verify_mode == 2` with `opt_in == 1`: certificate verification is
//!   disabled (the only path that disables it);
//! - any other handshake failure is `-8` (`STD-E-NET-08`);
//! - timeout/cancel map to `-3`/`-4` at the declared checkpoints.
//!
//! The server side builds a `SecIdentityRef` from the PEM certificate chain
//! and PEM RSA/EC private key supplied to `_themis_rt_tls_accept` with
//! `SecIdentityCreate` + `SecKeyCreateWithData`; no keychain is touched.

use std::ffi::c_void;
use std::io;
use std::net::TcpStream;
use std::os::unix::io::AsRawFd;
use std::time::{Duration, Instant};

use crate::task_checkpoint;

type CFAllocatorRef = *const c_void;
type CFTypeRef = *const c_void;
type CFArrayRef = *const c_void;
type CFDataRef = *const c_void;
type CFStringRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFErrorRef = *const c_void;
type SecCertificateRef = *const c_void;
type SecIdentityRef = *const c_void;
type SecKeyRef = *const c_void;
type SecPolicyRef = *const c_void;
type SecTrustRef = *const c_void;
type SSLContextRef = *const c_void;
type SSLConnectionRef = *const c_void;
type OSStatus = i32;

type SSLReadFunc = unsafe extern "C" fn(SSLConnectionRef, *mut c_void, *mut usize) -> OSStatus;
type SSLWriteFunc = unsafe extern "C" fn(SSLConnectionRef, *const c_void, *mut usize) -> OSStatus;

/// `poll` descriptor (macOS `struct pollfd`).
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

const POLLIN: i16 = 0x0001;
const POLLOUT: i16 = 0x0004;
const EINTR: i32 = 4;
const EAGAIN: i32 = 35;

const ERR_SSL_WOULD_BLOCK: OSStatus = -9803;
const ERR_SSL_CLOSED_GRACEFUL: OSStatus = -9805;
const ERR_SSL_CLOSED_ABORT: OSStatus = -9806;
const ERR_SSL_CLOSED_NO_NOTIFY: OSStatus = -9816;
const ERR_SSL_XCERT_CHAIN_INVALID: OSStatus = -9807;
const ERR_SSL_BAD_CERT: OSStatus = -9808;
const ERR_SSL_UNKNOWN_ROOT_CERT: OSStatus = -9812;
const ERR_SSL_NO_ROOT_CERT: OSStatus = -9813;
const ERR_SSL_CERT_EXPIRED: OSStatus = -9814;
const ERR_SSL_HOST_NAME_MISMATCH: OSStatus = -9843;
const ERR_SSL_PEER_AUTH_COMPLETED: OSStatus = -9841;
const IO_ERR: OSStatus = -36;

/// SecureTransport session options / protocol sides (SecProtocolTypes.h).
const K_SSL_SESSION_OPTION_BREAK_ON_SERVER_AUTH: i32 = 0;
const K_SSL_SERVER_SIDE: i32 = 0;
const K_SSL_CLIENT_SIDE: i32 = 1;
const K_SSL_STREAM_TYPE: i32 = 0;
const K_TLS_PROTOCOL_12: i32 = 8;

/// CoreFoundation UTF-8 string encoding (`kCFStringEncodingUTF8`).
const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

#[link(name = "Security", kind = "framework")]
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFArrayCreate(
        allocator: CFAllocatorRef,
        values: *const *const c_void,
        num_values: isize,
        callbacks: *const c_void,
    ) -> CFArrayRef;
    fn CFDataCreate(allocator: CFAllocatorRef, bytes: *const u8, length: isize) -> CFDataRef;
    fn CFStringCreateWithBytes(
        alloc: CFAllocatorRef,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external: u8,
    ) -> CFStringRef;
    fn CFDictionaryCreate(
        allocator: CFAllocatorRef,
        keys: *const *const c_void,
        values: *const *const c_void,
        num_values: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFDictionaryRef;
    static kCFTypeArrayCallBacks: c_void;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;

    fn SecCertificateCreateWithData(
        allocator: CFAllocatorRef,
        data: CFDataRef,
    ) -> SecCertificateRef;
    fn SecIdentityCreate(
        allocator: CFAllocatorRef,
        cert: SecCertificateRef,
        key: SecKeyRef,
    ) -> SecIdentityRef;
    fn SecKeyCreateWithData(
        data: CFDataRef,
        attrs: CFDictionaryRef,
        error: *mut CFErrorRef,
    ) -> SecKeyRef;
    fn SecPolicyCreateSSL(is_server: u8, hostname: CFStringRef) -> SecPolicyRef;
    fn SecTrustCreateWithCertificates(
        certs: CFTypeRef,
        policies: CFTypeRef,
        trust: *mut SecTrustRef,
    ) -> OSStatus;
    fn SecTrustSetAnchorCertificates(trust: SecTrustRef, anchors: CFArrayRef) -> OSStatus;
    fn SecTrustSetAnchorCertificatesOnly(trust: SecTrustRef, only: u8) -> OSStatus;
    fn SecTrustSetNetworkFetchAllowed(trust: SecTrustRef, allow: u8) -> OSStatus;
    fn SecTrustEvaluateWithError(trust: SecTrustRef, error: *mut CFErrorRef) -> bool;
    static kSecAttrKeyType: CFStringRef;
    static kSecAttrKeyClass: CFStringRef;
    static kSecAttrKeyTypeRSA: CFStringRef;
    static kSecAttrKeyTypeECSECPrimeRandom: CFStringRef;
    static kSecAttrKeyClassPrivate: CFStringRef;

    fn SSLCreateContext(alloc: CFAllocatorRef, side: i32, conn_type: i32) -> SSLContextRef;
    fn SSLSetIOFuncs(
        ctx: SSLContextRef,
        read_func: SSLReadFunc,
        write_func: SSLWriteFunc,
    ) -> OSStatus;
    fn SSLSetConnection(ctx: SSLContextRef, conn: SSLConnectionRef) -> OSStatus;
    fn SSLSetCertificate(ctx: SSLContextRef, cert_refs: CFArrayRef) -> OSStatus;
    fn SSLSetProtocolVersionMin(ctx: SSLContextRef, min: i32) -> OSStatus;
    fn SSLSetProtocolVersionMax(ctx: SSLContextRef, max: i32) -> OSStatus;
    fn SSLSetSessionOption(ctx: SSLContextRef, option: i32, value: u8) -> OSStatus;
    fn SSLSetEnableCertVerify(ctx: SSLContextRef, enable: u8) -> OSStatus;
    fn SSLHandshake(ctx: SSLContextRef) -> OSStatus;
    fn SSLRead(
        ctx: SSLContextRef,
        data: *mut c_void,
        data_len: usize,
        processed: *mut usize,
    ) -> OSStatus;
    fn SSLWrite(
        ctx: SSLContextRef,
        data: *const c_void,
        data_len: usize,
        processed: *mut usize,
    ) -> OSStatus;
    fn SSLClose(ctx: SSLContextRef) -> OSStatus;
    fn SSLCopyPeerCertificates(ctx: SSLContextRef, certs: *mut CFArrayRef) -> OSStatus;

    fn poll(fds: *mut PollFd, nfds: u32, timeout: i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: i32, buf: *const c_void, count: usize) -> isize;
}

/// Per-session I/O state addressed by the SecureTransport callbacks through a
/// stable heap pointer. `fd` is the raw descriptor of the `TcpStream` owned by
/// the session (which keeps it open for the session lifetime).
struct IoState {
    fd: i32,
    deadline: Option<Instant>,
    cancel_scope: i64,
    aborted: i64,
    timed_out: bool,
}

impl IoState {
    fn remaining(&self) -> Option<Duration> {
        match self.deadline {
            Some(deadline) => deadline
                .checked_duration_since(Instant::now())
                .filter(|d| !d.is_zero()),
            None => Some(Duration::from_millis(10)),
        }
    }
}

fn last_errno() -> i32 {
    io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

fn deadline_after(timeout_ms: i64) -> Instant {
    let clamped = timeout_ms.clamp(1, 86_400_000);
    let now = Instant::now();
    now.checked_add(Duration::from_millis(clamped as u64))
        .unwrap_or_else(|| now + Duration::from_millis(86_400_000))
}

unsafe extern "C" fn tls_read_cb(
    conn: SSLConnectionRef,
    data: *mut c_void,
    data_len: *mut usize,
) -> OSStatus {
    let io = &mut *(conn as *mut IoState);
    let want = *data_len;
    if want == 0 {
        return 0;
    }
    // SecureTransport's blocking read callback contract requires the full
    // requested byte count, not a short read: a blocking socket `read` may
    // return early (especially for a multi-record 64 KiB write), and
    // reporting that shortfall as success can make SSLRead fail with
    // errSecParam (-50). Accumulate until `want` bytes arrive, EOF, timeout
    // or cancellation, mirroring tls_write_cb.
    let base = data as *mut u8;
    let mut got = 0usize;
    while got < want {
        if task_checkpoint(io.cancel_scope) == 1 {
            io.aborted = -4;
            *data_len = got;
            return IO_ERR;
        }
        let rem = match io.remaining() {
            Some(rem) => rem,
            None => {
                io.timed_out = true;
                *data_len = got;
                return ERR_SSL_WOULD_BLOCK;
            }
        };
        let mut pfd = PollFd {
            fd: io.fd,
            events: POLLIN,
            revents: 0,
        };
        let ms = rem.as_millis().min(i32::MAX as u128) as i32;
        let rc = poll(&mut pfd, 1, ms.max(1));
        if rc < 0 {
            if last_errno() == EINTR {
                continue;
            }
            *data_len = got;
            return IO_ERR;
        }
        if rc == 0 {
            io.timed_out = true;
            *data_len = got;
            return ERR_SSL_WOULD_BLOCK;
        }
        let n = read(io.fd, base.add(got) as *mut c_void, want - got);
        if n < 0 {
            let err = last_errno();
            if err == EINTR || err == EAGAIN {
                continue;
            }
            *data_len = got;
            return IO_ERR;
        }
        if n == 0 {
            *data_len = got;
            return ERR_SSL_CLOSED_GRACEFUL;
        }
        got += n as usize;
    }
    *data_len = got;
    0
}

unsafe extern "C" fn tls_write_cb(
    conn: SSLConnectionRef,
    data: *const c_void,
    data_len: *mut usize,
) -> OSStatus {
    let io = &mut *(conn as *mut IoState);
    let total = *data_len;
    let mut written = 0usize;
    while written < total {
        if task_checkpoint(io.cancel_scope) == 1 {
            io.aborted = -4;
            *data_len = written;
            return IO_ERR;
        }
        let rem = match io.remaining() {
            Some(rem) => rem,
            None => {
                io.timed_out = true;
                *data_len = written;
                return ERR_SSL_WOULD_BLOCK;
            }
        };
        let mut pfd = PollFd {
            fd: io.fd,
            events: POLLOUT,
            revents: 0,
        };
        let ms = rem.as_millis().min(i32::MAX as u128) as i32;
        let rc = poll(&mut pfd, 1, ms.max(1));
        if rc < 0 {
            if last_errno() == EINTR {
                continue;
            }
            *data_len = written;
            return IO_ERR;
        }
        if rc == 0 {
            io.timed_out = true;
            *data_len = written;
            return ERR_SSL_WOULD_BLOCK;
        }
        let n = write(
            io.fd,
            (data as *const u8).add(written) as *const c_void,
            total - written,
        );
        if n < 0 {
            let err = last_errno();
            if err == EINTR || err == EAGAIN {
                continue;
            }
            *data_len = written;
            return IO_ERR;
        }
        if n == 0 {
            *data_len = written;
            return ERR_SSL_CLOSED_ABORT;
        }
        written += n as usize;
    }
    *data_len = written;
    0
}

/// One live TLS connection: the SecureTransport context, its I/O state and
/// the underlying TCP stream (a clone of the raw connection handle's stream).
pub struct TlsSession {
    ctx: SSLContextRef,
    io: Box<IoState>,
    stream: TcpStream,
    /// CF objects that must stay alive for the session lifetime (server
    /// identity, chain, key).
    retained: Vec<CFTypeRef>,
}

// SAFETY: the SecureTransport context is only accessed through `&mut
// TlsSession` (the handle table wraps the session in `Arc<Mutex<_>>`), and
// the raw CoreFoundation references are thread-safe object references.
unsafe impl Send for TlsSession {}

impl Drop for TlsSession {
    fn drop(&mut self) {
        if !self.ctx.is_null() {
            // Best-effort close_notify with a short bounded deadline so a
            // stalled peer cannot block teardown.
            self.io.deadline = Some(Instant::now() + Duration::from_millis(50));
            self.io.cancel_scope = 0;
            // SAFETY: ctx is a live SSLContextRef created by SSLCreateContext.
            unsafe {
                let _ = SSLClose(self.ctx);
                CFRelease(self.ctx as CFTypeRef);
            }
            self.ctx = std::ptr::null();
        }
        for object in self.retained.drain(..) {
            // SAFETY: each entry is a retained CoreFoundation object created
            // by this module and not released elsewhere.
            unsafe { CFRelease(object) };
        }
    }
}

impl TlsSession {
    fn create(stream: TcpStream, side: i32) -> Result<TlsSession, i64> {
        let fd = stream.as_raw_fd();
        let io = Box::new(IoState {
            fd,
            deadline: None,
            cancel_scope: 0,
            aborted: 0,
            timed_out: false,
        });
        // SAFETY: SSLCreateContext returns a retained context or null.
        let ctx = unsafe { SSLCreateContext(std::ptr::null(), side, K_SSL_STREAM_TYPE) };
        if ctx.is_null() {
            return Err(-8);
        }
        let session = TlsSession {
            ctx,
            io,
            stream,
            retained: Vec::new(),
        };
        // SAFETY: the callback connection pointer addresses the boxed IoState,
        // which is stable for the lifetime of the session.
        let conn_ptr = &*session.io as *const IoState as SSLConnectionRef;
        let ok = unsafe {
            SSLSetIOFuncs(ctx, tls_read_cb, tls_write_cb) == 0
                && SSLSetConnection(ctx, conn_ptr) == 0
                && SSLSetProtocolVersionMin(ctx, K_TLS_PROTOCOL_12) == 0
                && SSLSetProtocolVersionMax(ctx, K_TLS_PROTOCOL_12) == 0
        };
        if !ok {
            return Err(-8);
        }
        Ok(session)
    }

    fn begin_io(&mut self, timeout_ms: i64, cancel_scope: i64) {
        self.io.deadline = Some(deadline_after(timeout_ms));
        self.io.cancel_scope = cancel_scope;
        self.io.aborted = 0;
        self.io.timed_out = false;
    }

    /// Client-side TLS handshake. `verify` selects verification against the
    /// supplied PEM anchor blob; when false verification is disabled (only the
    /// explicit opt-in path reaches here).
    pub fn client(
        stream: TcpStream,
        server_name: &[u8],
        anchors_pem: &[u8],
        verify: bool,
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> Result<TlsSession, i64> {
        let mut session = TlsSession::create(stream, K_SSL_CLIENT_SIDE)?;
        session.begin_io(timeout_ms, cancel_scope);
        if verify {
            // Break after the server certificate flight so the peer chain is
            // evaluated with our own explicit anchors and hostname policy.
            // SAFETY: ctx is live; the option is a Boolean value.
            if unsafe {
                SSLSetSessionOption(session.ctx, K_SSL_SESSION_OPTION_BREAK_ON_SERVER_AUTH, 1)
            } != 0
            {
                return Err(-8);
            }
        } else {
            // Explicit opt-in disable: the only path that disables
            // verification.
            if unsafe { SSLSetEnableCertVerify(session.ctx, 0) } != 0 {
                return Err(-8);
            }
        }
        let verify_params = if verify {
            Some((server_name, anchors_pem))
        } else {
            None
        };
        match run_handshake(&mut session, verify_params) {
            Ok(()) => {
                session.io.deadline = None;
                Ok(session)
            }
            Err(code) => Err(code),
        }
    }

    /// Server-side TLS handshake with a PEM certificate chain and PEM private
    /// key. A malformed identity is `-10`; a failed handshake is `-8`.
    pub fn server(
        stream: TcpStream,
        cert_pem: &[u8],
        key_pem: &[u8],
        timeout_ms: i64,
        cancel_scope: i64,
    ) -> Result<TlsSession, i64> {
        let (identity, chain) = match build_identity(cert_pem, key_pem) {
            Some(parts) => parts,
            None => return Err(-10),
        };
        let mut session = TlsSession::create(stream, K_SSL_SERVER_SIDE)?;
        // certRefs[0] is the SecIdentityRef; the remaining entries are the
        // intermediate chain certificates (the leaf is carried by the
        // identity). Every CF object stays retained for the session lifetime.
        // `chain` holds the parsed certificates followed by the identity at
        // the last index. The array is [identity, intermediate certificates...].
        let mut refs: Vec<*const c_void> = Vec::with_capacity(chain.len());
        refs.push(identity);
        for cert in chain.iter().skip(1).take(chain.len().saturating_sub(2)) {
            refs.push(*cert);
        }
        session.retained = chain;
        // SAFETY: CFArrayCreate with kCFTypeArrayCallBacks retains the values;
        // refs points to valid CF objects retained by `session.retained`.
        let array = unsafe {
            CFArrayCreate(
                std::ptr::null(),
                refs.as_ptr(),
                refs.len() as isize,
                &kCFTypeArrayCallBacks as *const c_void,
            )
        };
        if array.is_null() {
            return Err(-8);
        }
        // SAFETY: ctx is live and array is a retained CFArray of identity and
        // chain certificates.
        let set = unsafe { SSLSetCertificate(session.ctx, array) };
        unsafe { CFRelease(array as CFTypeRef) };
        if set != 0 {
            return Err(-8);
        }
        session.begin_io(timeout_ms, cancel_scope);
        match run_handshake(&mut session, None) {
            Ok(()) => {
                session.io.deadline = None;
                Ok(session)
            }
            Err(code) => Err(code),
        }
    }

    /// Writes all of `data`; returns the byte count written, or a negative
    /// code (`-1` closed/broken, `-3` timeout, `-4` cancelled).
    pub fn write_all(&mut self, data: &[u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
        self.begin_io(timeout_ms, cancel_scope);
        if data.is_empty() {
            return 0;
        }
        let mut total = 0usize;
        loop {
            if task_checkpoint(cancel_scope) == 1 {
                return -4;
            }
            if self.io.remaining().is_none() {
                return if total > 0 { total as i64 } else { -3 };
            }
            let mut processed = 0usize;
            // SAFETY: ctx is live; the slice is valid for the declared length
            // and `processed` is a writable out-parameter.
            let status = unsafe {
                SSLWrite(
                    self.ctx,
                    data[total..].as_ptr() as *const c_void,
                    data.len() - total,
                    &mut processed,
                )
            };
            let n = processed;
            total += n;
            if status == 0 {
                if total >= data.len() {
                    return total as i64;
                }
                if n == 0 {
                    if self.io.aborted != 0 {
                        return self.io.aborted;
                    }
                    if self.io.timed_out || self.io.remaining().is_none() {
                        return if total > 0 { total as i64 } else { -3 };
                    }
                }
                continue;
            }
            if status == ERR_SSL_WOULD_BLOCK {
                if self.io.aborted != 0 {
                    return self.io.aborted;
                }
                if self.io.timed_out || self.io.remaining().is_none() {
                    return if total > 0 { total as i64 } else { -3 };
                }
                continue;
            }
            if status == ERR_SSL_CLOSED_GRACEFUL
                || status == ERR_SSL_CLOSED_NO_NOTIFY
                || status == ERR_SSL_CLOSED_ABORT
            {
                return if total > 0 { total as i64 } else { -1 };
            }
            return if total > 0 { total as i64 } else { -1 };
        }
    }

    /// Reads up to `out.len()` bytes; returns the byte count (`0` = orderly
    /// EOF) or a negative code (`-1` reset, `-3` timeout, `-4` cancelled).
    pub fn read(&mut self, out: &mut [u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
        self.begin_io(timeout_ms, cancel_scope);
        if out.is_empty() {
            return 0;
        }
        loop {
            if task_checkpoint(cancel_scope) == 1 {
                return -4;
            }
            if self.io.remaining().is_none() {
                return -3;
            }
            let mut processed = 0usize;
            // SAFETY: ctx is live; `out` is valid for `out.len()` writable
            // bytes and `processed` is a writable out-parameter.
            let status = unsafe {
                SSLRead(
                    self.ctx,
                    out.as_mut_ptr() as *mut c_void,
                    out.len(),
                    &mut processed,
                )
            };
            let n = processed;
            if status == 0 {
                if n > 0 {
                    return n as i64;
                }
                continue;
            }
            if status == ERR_SSL_WOULD_BLOCK {
                if n > 0 {
                    return n as i64;
                }
                if self.io.aborted != 0 {
                    return self.io.aborted;
                }
                if self.io.timed_out || self.io.remaining().is_none() {
                    return -3;
                }
                continue;
            }
            if status == ERR_SSL_CLOSED_GRACEFUL || status == ERR_SSL_CLOSED_NO_NOTIFY {
                return if n > 0 { n as i64 } else { 0 };
            }
            if status == ERR_SSL_CLOSED_ABORT {
                return if n > 0 { n as i64 } else { -1 };
            }
            return if n > 0 { n as i64 } else { -1 };
        }
    }

    /// Synchronous `_themis_rt_net_udp_recv_bytes`-style read into a
    /// preallocated buffer is not part of TLS; only `read`/`write_all` are
    /// used by the TCP/TLS connection symbols.
    #[allow(dead_code)]
    pub fn raw_fd(&self) -> i32 {
        self.stream.as_raw_fd()
    }
}

/// Runs a client handshake against a server handshake over a fresh in-process
/// loopback TCP pair, both using the same local certificate/key and policy.
/// Returns `(server_session, client_session)` or the client error code (`-7`
/// chain/hostname verification failure, `-9` malformed anchors, `-3` timeout,
/// `-4` cancelled, `-10` malformed identity, `-8` other handshake failure).
/// This is the local TLS peer used by the loopback TLS fixtures.
pub fn loopback_pair(
    cert_pem: &[u8],
    key_pem: &[u8],
    server_name: &[u8],
    verify: bool,
    anchors_pem: &[u8],
    timeout_ms: i64,
    cancel_scope: i64,
) -> Result<(TlsSession, TlsSession), i64> {
    use std::net::TcpListener;
    // Validate the server identity before any socket or thread is created.
    {
        let certs = parse_pem_certs(cert_pem);
        let ok_cert = !certs.is_empty();
        for cert in &certs {
            unsafe { CFRelease(*cert as CFTypeRef) };
        }
        let ok_key = match parse_private_key(key_pem) {
            Some((_, der)) => !der.is_empty(),
            None => false,
        };
        if !ok_cert || !ok_key {
            return Err(-10);
        }
    }
    let listener = match TcpListener::bind(("127.0.0.1", 0)) {
        Ok(listener) => listener,
        Err(_) => return Err(-1),
    };
    let port = match listener.local_addr() {
        Ok(addr) => addr.port(),
        Err(_) => return Err(-1),
    };
    let cert = cert_pem.to_vec();
    let key = key_pem.to_vec();
    let server_handle = std::thread::spawn(move || -> Result<TlsSession, i64> {
        let (stream, _) = match listener.accept() {
            Ok(pair) => pair,
            Err(_) => return Err(-8),
        };
        let _ = stream.set_nonblocking(false);
        TlsSession::server(stream, &cert, &key, timeout_ms, cancel_scope)
    });
    let stream = match TcpStream::connect(("127.0.0.1", port)) {
        Ok(stream) => stream,
        Err(_) => {
            let _ = server_handle.join();
            return Err(-1);
        }
    };
    let client = TlsSession::client(
        stream,
        server_name,
        anchors_pem,
        verify,
        timeout_ms,
        cancel_scope,
    );
    let server = match server_handle.join() {
        Ok(result) => result,
        Err(_) => Err(-8),
    };
    match client {
        Ok(client_session) => match server {
            Ok(server_session) => Ok((server_session, client_session)),
            Err(_) => Err(-8),
        },
        Err(code) => Err(code),
    }
}

fn classify_handshake_error(status: OSStatus) -> i64 {
    match status {
        ERR_SSL_XCERT_CHAIN_INVALID
        | ERR_SSL_BAD_CERT
        | ERR_SSL_UNKNOWN_ROOT_CERT
        | ERR_SSL_NO_ROOT_CERT
        | ERR_SSL_CERT_EXPIRED
        | ERR_SSL_HOST_NAME_MISMATCH => -7,
        _ => -8,
    }
}

fn run_handshake(session: &mut TlsSession, verify: Option<(&[u8], &[u8])>) -> Result<(), i64> {
    let mut verified = false;
    loop {
        if task_checkpoint(session.io.cancel_scope) == 1 {
            return Err(-4);
        }
        session.io.aborted = 0;
        session.io.timed_out = false;
        // SAFETY: ctx is a live SSLContextRef; callbacks address the stable
        // IoState.
        let status = unsafe { SSLHandshake(session.ctx) };
        if status == 0 {
            return Ok(());
        }
        if status == ERR_SSL_PEER_AUTH_COMPLETED {
            if let Some((server_name, anchors)) = verify {
                if !verified {
                    verify_peer(&session.ctx, server_name, anchors)?;
                    verified = true;
                    // Resume the handshake after application verification.
                    // SAFETY: ctx is live; clearing the break option is valid
                    // before the resumed SSLHandshake.
                    unsafe {
                        SSLSetSessionOption(
                            session.ctx,
                            K_SSL_SESSION_OPTION_BREAK_ON_SERVER_AUTH,
                            0,
                        );
                    }
                    continue;
                }
            }
            return Err(-8);
        }
        if status == ERR_SSL_WOULD_BLOCK {
            if session.io.aborted != 0 {
                return Err(session.io.aborted);
            }
            if session.io.timed_out || session.io.remaining().is_none() {
                return Err(-3);
            }
            continue;
        }
        if session.io.aborted != 0 {
            return Err(session.io.aborted);
        }
        if session.io.timed_out {
            return Err(-3);
        }
        return Err(classify_handshake_error(status));
    }
}

/// Evaluates the peer certificate chain against the explicit anchor blob and
/// the requested server name. Returns `Err(-7)` on any verification failure
/// and `Err(-9)` when the anchor blob does not parse.
fn verify_peer(ctx: &SSLContextRef, server_name: &[u8], anchors_pem: &[u8]) -> Result<(), i64> {
    let anchors = parse_pem_certs(anchors_pem);
    if anchors.is_empty() {
        return Err(-9);
    }
    let anchor_refs: Vec<*const c_void> = anchors.iter().map(|c| *c as *const c_void).collect();
    // SAFETY: CFArrayCreate retains the certificate values.
    let anchor_array = unsafe {
        CFArrayCreate(
            std::ptr::null(),
            anchor_refs.as_ptr(),
            anchor_refs.len() as isize,
            &kCFTypeArrayCallBacks as *const c_void,
        )
    };
    if anchor_array.is_null() {
        for cert in &anchors {
            unsafe { CFRelease(*cert as CFTypeRef) };
        }
        return Err(-7);
    }

    let mut peer: CFArrayRef = std::ptr::null();
    let copy = unsafe { SSLCopyPeerCertificates(*ctx, &mut peer) };
    if copy != 0 || peer.is_null() {
        unsafe {
            CFRelease(anchor_array as CFTypeRef);
            for cert in &anchors {
                CFRelease(*cert as CFTypeRef);
            }
        }
        return Err(-7);
    }

    let host = unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            server_name.as_ptr(),
            server_name.len() as isize,
            CF_STRING_ENCODING_UTF8,
            0,
        )
    };
    if host.is_null() {
        unsafe {
            CFRelease(peer as CFTypeRef);
            CFRelease(anchor_array as CFTypeRef);
            for cert in &anchors {
                CFRelease(*cert as CFTypeRef);
            }
        }
        return Err(-7);
    }
    // SAFETY: host is a retained CFString; is_server 1 selects the SSL server
    // policy (hostname matching).
    let policy = unsafe { SecPolicyCreateSSL(1, host) };
    let mut trust: SecTrustRef = std::ptr::null();
    let mut result = Err(-7);
    if !policy.is_null() {
        // SAFETY: peer is a retained CFArray of SecCertificateRef, policy a
        // retained SecPolicyRef; both are consumed by the trust object.
        let created = unsafe {
            SecTrustCreateWithCertificates(peer as CFTypeRef, policy as CFTypeRef, &mut trust)
        };
        if created == 0 && !trust.is_null() {
            unsafe {
                SecTrustSetAnchorCertificates(trust, anchor_array);
                SecTrustSetAnchorCertificatesOnly(trust, 1);
                SecTrustSetNetworkFetchAllowed(trust, 0);
            }
            let mut error: CFErrorRef = std::ptr::null();
            let ok = unsafe { SecTrustEvaluateWithError(trust, &mut error) };
            if !error.is_null() {
                unsafe { CFRelease(error as CFTypeRef) };
            }
            if ok {
                result = Ok(());
            }
        }
        if !trust.is_null() {
            unsafe { CFRelease(trust as CFTypeRef) };
        }
        unsafe { CFRelease(policy as CFTypeRef) };
    }
    unsafe {
        CFRelease(host as CFTypeRef);
        CFRelease(peer as CFTypeRef);
        CFRelease(anchor_array as CFTypeRef);
        for cert in &anchors {
            CFRelease(*cert as CFTypeRef);
        }
    }
    result
}

// --- PEM / DER key and certificate parsing (pure Rust) ---------------------

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Extracts every base64 body between `-----BEGIN <label>-----` and
/// `-----END <label>-----` (whitespace ignored).
fn pem_blocks(pem: &[u8], label: &str) -> Vec<Vec<u8>> {
    let begin = format!("-----BEGIN {}-----", label).into_bytes();
    let end = format!("-----END {}-----", label).into_bytes();
    let mut blocks = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = find_subslice(&pem[pos..], &begin) {
        let body_start = pos + rel + begin.len();
        match find_subslice(&pem[body_start..], &end) {
            Some(rel_end) => {
                let body = &pem[body_start..body_start + rel_end];
                if let Some(der) = base64_decode(body) {
                    if !der.is_empty() {
                        blocks.push(der);
                    }
                }
                pos = body_start + rel_end + end.len();
            }
            None => break,
        }
    }
    blocks
}

fn base64_decode(input: &[u8]) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::new();
    let mut quad = [0u8; 4];
    let mut count = 0usize;
    let mut padding = 0usize;
    for &byte in input {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            quad[count] = 0;
            count += 1;
            padding += 1;
        } else {
            if padding > 0 {
                return None;
            }
            quad[count] = value(byte)?;
            count += 1;
        }
        if count == 4 {
            let n = (u32::from(quad[0]) << 18)
                | (u32::from(quad[1]) << 12)
                | (u32::from(quad[2]) << 6)
                | u32::from(quad[3]);
            out.push((n >> 16) as u8);
            if padding < 2 {
                out.push((n >> 8) as u8);
            }
            if padding < 1 {
                out.push(n as u8);
            }
            count = 0;
            padding = 0;
        }
    }
    if count != 0 {
        return None;
    }
    Some(out)
}

/// Parses one DER TLV at `pos`: returns `(tag, content, next_pos)`.
fn read_tlv(data: &[u8], pos: usize) -> Option<(u8, &[u8], usize)> {
    if pos + 2 > data.len() {
        return None;
    }
    let tag = data[pos];
    let first = data[pos + 1];
    let (len, header) = if first < 0x80 {
        (first as usize, 2usize)
    } else {
        let count = (first & 0x7f) as usize;
        if count == 0 || count > 4 || pos + 2 + count > data.len() {
            return None;
        }
        let mut len = 0usize;
        for i in 0..count {
            len = (len << 8) | data[pos + 2 + i] as usize;
        }
        (len, 2 + count)
    };
    let start = pos + header;
    let end = start.checked_add(len)?;
    if end > data.len() {
        return None;
    }
    Some((tag, &data[start..end], end))
}

const OID_RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
const OID_EC_PUBLIC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];

/// Converts an SEC1 `ECPrivateKey` DER to the ANSI X9.63 form
/// `04 || X || Y || K` expected by `SecKeyCreateWithData`.
fn ec_sec1_to_x963(sec1: &[u8]) -> Option<Vec<u8>> {
    let (tag, seq, _) = read_tlv(sec1, 0)?;
    if tag != 0x30 {
        return None;
    }
    let (vtag, _version, mut pos) = read_tlv(seq, 0)?;
    if vtag != 0x02 {
        return None;
    }
    let (ptag, private, next) = read_tlv(seq, pos)?;
    if ptag != 0x04 {
        return None;
    }
    pos = next;
    let mut public: Option<&[u8]> = None;
    while pos < seq.len() {
        let (tag, content, next_pos) = read_tlv(seq, pos)?;
        if tag == 0xa1 {
            // [1] EXPLICIT BIT STRING publicKey
            let (btag, bits, _) = read_tlv(content, 0)?;
            if btag == 0x03 && bits.len() > 1 && bits[0] == 0 {
                public = Some(&bits[1..]);
            }
        }
        pos = next_pos;
    }
    let public = public?;
    if public.is_empty() || public[0] != 0x04 {
        return None;
    }
    let mut out = Vec::with_capacity(public.len() + private.len());
    out.extend_from_slice(public);
    out.extend_from_slice(private);
    Some(out)
}

#[derive(Clone, Copy)]
enum KeyKind {
    Rsa,
    Ec,
}

/// Parses a PEM private key (PKCS#1 `RSA PRIVATE KEY`, SEC1 `EC PRIVATE KEY`
/// or PKCS#8 `PRIVATE KEY`) into `(kind, SecKeyCreateWithData payload)`.
fn parse_private_key(pem: &[u8]) -> Option<(KeyKind, Vec<u8>)> {
    for block in pem_blocks(pem, "RSA PRIVATE KEY") {
        return Some((KeyKind::Rsa, block));
    }
    for block in pem_blocks(pem, "EC PRIVATE KEY") {
        return Some((KeyKind::Ec, ec_sec1_to_x963(&block)?));
    }
    for block in pem_blocks(pem, "PRIVATE KEY") {
        // PKCS#8 PrivateKeyInfo ::= SEQUENCE { version INTEGER,
        //   privateKeyAlgorithm AlgorithmIdentifier SEQUENCE { algorithm OID, ... },
        //   privateKey OCTET STRING }
        let (tag, seq, _) = read_tlv(&block, 0)?;
        if tag != 0x30 {
            return None;
        }
        let (vtag, _version, pos) = read_tlv(seq, 0)?;
        if vtag != 0x02 {
            return None;
        }
        let (atag, alg, pos) = read_tlv(seq, pos)?;
        if atag != 0x30 {
            return None;
        }
        let (oid_tag, oid, _) = read_tlv(alg, 0)?;
        if oid_tag != 0x06 {
            return None;
        }
        let (ktag, key_bytes, _) = read_tlv(seq, pos)?;
        if ktag != 0x04 {
            return None;
        }
        if oid == OID_RSA_ENCRYPTION {
            return Some((KeyKind::Rsa, key_bytes.to_vec()));
        }
        if oid == OID_EC_PUBLIC_KEY {
            return Some((KeyKind::Ec, ec_sec1_to_x963(key_bytes)?));
        }
        return None;
    }
    None
}

fn parse_pem_certs(pem: &[u8]) -> Vec<SecCertificateRef> {
    let mut certs = Vec::new();
    for der in pem_blocks(pem, "CERTIFICATE") {
        // SAFETY: CFDataCreate copies the DER bytes; the certificate retains
        // its own copy of the data.
        let data = unsafe { CFDataCreate(std::ptr::null(), der.as_ptr(), der.len() as isize) };
        if data.is_null() {
            continue;
        }
        let cert = unsafe { SecCertificateCreateWithData(std::ptr::null(), data) };
        unsafe { CFRelease(data as CFTypeRef) };
        if !cert.is_null() {
            certs.push(cert);
        }
    }
    certs
}

/// Builds `(identity, retained_objects)` from a PEM certificate chain and PEM
/// private key. `retained_objects` holds the chain certificates (leaf first)
/// and the identity, all retained for the session; the private key is retained
/// by the identity.
fn build_identity(cert_pem: &[u8], key_pem: &[u8]) -> Option<(SecIdentityRef, Vec<CFTypeRef>)> {
    let certs = parse_pem_certs(cert_pem);
    if certs.is_empty() {
        return None;
    }
    let (kind, key_der) = match parse_private_key(key_pem) {
        Some(parts) => parts,
        None => {
            for cert in &certs {
                unsafe { CFRelease(*cert as CFTypeRef) };
            }
            return None;
        }
    };
    // SAFETY: key_der is the external representation of the key; the
    // attribute dictionary names the key type and private class.
    let key = unsafe {
        let key_type = match kind {
            KeyKind::Rsa => kSecAttrKeyTypeRSA,
            KeyKind::Ec => kSecAttrKeyTypeECSECPrimeRandom,
        };
        let keys: [*const c_void; 2] = [kSecAttrKeyType, kSecAttrKeyClass];
        let values: [*const c_void; 2] = [key_type, kSecAttrKeyClassPrivate];
        let attrs = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            2,
            &kCFTypeDictionaryKeyCallBacks as *const c_void,
            &kCFTypeDictionaryValueCallBacks as *const c_void,
        );
        if attrs.is_null() {
            return None;
        }
        let data = CFDataCreate(std::ptr::null(), key_der.as_ptr(), key_der.len() as isize);
        if data.is_null() {
            CFRelease(attrs as CFTypeRef);
            return None;
        }
        let mut error: CFErrorRef = std::ptr::null();
        let key = SecKeyCreateWithData(data, attrs, &mut error);
        if !error.is_null() {
            CFRelease(error as CFTypeRef);
        }
        CFRelease(data as CFTypeRef);
        CFRelease(attrs as CFTypeRef);
        key
    };
    if key.is_null() {
        for cert in &certs {
            unsafe { CFRelease(*cert as CFTypeRef) };
        }
        return None;
    }
    // SAFETY: certs[0] is the leaf certificate and key its private key.
    let identity = unsafe { SecIdentityCreate(std::ptr::null(), certs[0], key) };
    unsafe { CFRelease(key as CFTypeRef) };
    if identity.is_null() {
        for cert in &certs {
            unsafe { CFRelease(*cert as CFTypeRef) };
        }
        return None;
    }
    let mut retained: Vec<CFTypeRef> = certs.iter().map(|c| *c as CFTypeRef).collect();
    retained.push(identity as CFTypeRef);
    Some((identity, retained))
}

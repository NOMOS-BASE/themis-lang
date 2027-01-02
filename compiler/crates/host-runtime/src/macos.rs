//! macOS `std` implementations for the WP-23 host runtime symbols.
//!
//! Compiled only under `#[cfg(all(target_arch = "aarch64", target_os = "macos"))]`.
//! Uses `std` only plus local `extern "C"` declarations for process identity
//! (`getppid`, `getuid`, `geteuid`) which resolve through the system libSystem
//! that Rust `std` already links; the crate stays zero-dependency.

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{
    IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket,
};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::io::AsRawFd;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use crate::resources::HOST_E_RESOURCE;
use crate::{
    cap_ok, copy_out_bytes, insert_host_buf, rt_alloc_checked, rt_free, state, task_checkpoint,
    DirData, EntryData, FileData, HandleEntry, NetData, ProcessSnapshot, CAP_CLASS_FILESYSTEM,
    CAP_CLASS_NETWORK, CAP_CLASS_PROCESS_CONTROL, RIGHTS_CALL, RIGHTS_READ, RIGHTS_WRITE,
};

/// Fixed bounds for the process snapshot and eager directory reads.
const MAX_ARGS: usize = 4096;
const MAX_ARG_BYTES: usize = 1 << 20;
const MAX_DIR_ENTRIES: usize = 65_536;

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

const POLLIN: i16 = 0x0001;
const EINTR: i32 = 4;

extern "C" {
    fn getppid() -> i32;
    fn getpid() -> i32;
    fn getuid() -> u32;
    fn geteuid() -> u32;
    fn listen(fd: i32, backlog: i32) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
    fn poll(fds: *mut PollFd, nfds: u32, timeout: i32) -> i32;
}

/// A path is valid when non-empty and free of NUL bytes (byte-opaque UTF-8
/// path bytes per ABI 3.4 text argument convention).
fn valid_path(path: &[u8]) -> bool {
    !path.is_empty() && !path.contains(&0)
}

/// Maps an `io::Error` to the closed FS failure ordinals: NotFound -2,
/// PermissionDenied -3, InvalidInput -1, NotADirectory/IsADirectory -6,
/// everything else (including AlreadyExists and DirectoryNotEmpty) -4.
fn map_io(err: &io::Error) -> i64 {
    match err.kind() {
        io::ErrorKind::NotFound => -2,
        io::ErrorKind::PermissionDenied => -3,
        io::ErrorKind::InvalidInput => -1,
        io::ErrorKind::AlreadyExists => -4,
        io::ErrorKind::NotADirectory | io::ErrorKind::IsADirectory => -6,
        io::ErrorKind::DirectoryNotEmpty => -4,
        _ => -4,
    }
}

fn scalar_from_metadata(meta: &fs::Metadata, selector: i64) -> i64 {
    match selector {
        1 => {
            let file_type = meta.file_type();
            if file_type.is_file() {
                1
            } else if file_type.is_dir() {
                2
            } else {
                0
            }
        }
        2 => i64::try_from(meta.len()).unwrap_or(i64::MAX),
        3 => {
            let secs = i128::from(meta.mtime());
            let nanos = i128::from(meta.mtime_nsec());
            let total = secs * 1_000_000_000 + nanos;
            total.clamp(0, i128::from(i64::MAX)) as i64
        }
        4 => i64::from(meta.mode()),
        _ => -4,
    }
}

/// `themis_rt_fs_open`: flags closed bit set 1 read, 2 write, 4 create,
/// 8 truncate. Requires a live `filesystem` capability (no specific right on
/// open itself; rights are enforced on read/write/seek/stat/close).
pub fn fs_open(cap: i64, path: &[u8], flags: i64) -> i64 {
    crate::resources::cpu_check_cached();
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, 0, false) {
        return -3;
    }
    if !valid_path(path) {
        return -1;
    }
    if flags < 0 || (flags & !0b1111) != 0 {
        return -4;
    }
    let mut options = OpenOptions::new();
    options.read(flags & 1 != 0);
    options.write(flags & 2 != 0);
    options.create(flags & 4 != 0);
    options.truncate(flags & 8 != 0);
    match options.open(OsStr::from_bytes(path)) {
        Ok(file) => {
            let handle = rt.alloc_handle();
            rt.handles
                .insert(handle, HandleEntry::File(FileData { file }));
            handle
        }
        Err(err) => map_io(&err),
    }
}

/// `themis_rt_fs_read`: requires the `read` right and a live file handle.
/// Reads up to `buf_len` bytes directly into the caller-owned buffer. The
/// file handle is cloned and the runtime table lock released before the
/// blocking read (the 0.6.0 direct-into zero-copy path; no host allocation and
/// no host-to-module copy).
pub fn fs_read(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    crate::resources::cpu_check_cached();
    {
        let rt = state();
        if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, RIGHTS_READ, false) {
            return -3;
        }
    }
    if handle <= 0 {
        return -5;
    }
    let mut file = {
        let rt = state();
        match rt.handles.get(&handle) {
            None => return -5,
            Some(HandleEntry::File(data)) => match data.file.try_clone() {
                Ok(file) => file,
                Err(_) => return -5,
            },
            Some(_) => return -6,
        }
    };
    // Direct file reads enforce the same closed 1..=1048576 capacity bound as
    // the other direct-into symbols. Zero, negative or larger lengths (and a
    // non-positive buffer pointer) are rejected with -4 before any read, so no
    // partial read or file-offset advance can occur.
    if !(1..=1_048_576).contains(&buf_len) || buf_ptr <= 0 {
        return -4;
    }
    let len = buf_len as usize;
    // SAFETY: the caller supplies a valid buffer of at least buf_len bytes per
    // the host-call contract; negative lengths and null pointers are rejected
    // above.
    let slice = unsafe { std::slice::from_raw_parts_mut(buf_ptr as usize as *mut u8, len) };
    match file.read(slice) {
        Ok(n) => i64::try_from(n).unwrap_or(-4),
        Err(err) => map_io(&err),
    }
}

/// `themis_rt_fs_write`: requires the `write` right and a live file handle.
pub fn fs_write(cap: i64, handle: i64, buf: &[u8]) -> i64 {
    crate::resources::cpu_check_cached();
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, RIGHTS_WRITE, false) {
        return -3;
    }
    if handle <= 0 {
        return -5;
    }
    match rt.handles.get_mut(&handle) {
        None => -5,
        Some(HandleEntry::File(data)) => {
            if buf.is_empty() {
                return 0;
            }
            match data.file.write_all(buf) {
                Ok(()) => i64::try_from(buf.len()).unwrap_or(-4),
                Err(err) => map_io(&err),
            }
        }
        Some(_) => -6,
    }
}

/// `themis_rt_fs_seek`: whence closed 0 start, 1 current, 2 end; invalid
/// whence or a negative resulting offset maps to `-4` (FS-04).
pub fn fs_seek(cap: i64, handle: i64, offset: i64, whence: i64) -> i64 {
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, 0, false) {
        return -3;
    }
    let position = match whence {
        0 => {
            if offset < 0 {
                return -4;
            }
            SeekFrom::Start(offset as u64)
        }
        1 => SeekFrom::Current(offset),
        2 => SeekFrom::End(offset),
        _ => return -4,
    };
    if handle <= 0 {
        return -5;
    }
    match rt.handles.get_mut(&handle) {
        None => -5,
        Some(HandleEntry::File(data)) => match data.file.seek(position) {
            Ok(new_pos) => i64::try_from(new_pos).unwrap_or(i64::MAX),
            Err(err) => match err.kind() {
                io::ErrorKind::InvalidInput => -4,
                _ => map_io(&err),
            },
        },
        Some(_) => -6,
    }
}

/// `themis_rt_fs_stat`: selectors closed 1 kind, 2 size, 3 mtime ns, 4 mode,
/// 5 name length (directory-entry token only). Selector 5 on a file handle or
/// an unknown selector maps to `-4` (FS-04 closest code).
pub fn fs_stat(cap: i64, handle: i64, selector: i64) -> i64 {
    let rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, 0, false) {
        return -3;
    }
    if !(1..=5).contains(&selector) {
        return -4;
    }
    if handle <= 0 {
        return -5;
    }
    match rt.handles.get(&handle) {
        None => -5,
        Some(HandleEntry::File(data)) => {
            if selector == 5 {
                return -4;
            }
            match data.file.metadata() {
                Ok(meta) => scalar_from_metadata(&meta, selector),
                Err(err) => map_io(&err),
            }
        }
        Some(HandleEntry::DirEntry(entry)) => match selector {
            1 => entry.kind,
            2 => entry.size,
            3 => entry.mtime_ns,
            4 => entry.mode,
            5 => entry.name_len,
            _ => -4,
        },
        Some(_) => -6,
    }
}

/// `themis_rt_fs_close`: closes a file handle, directory handle or entry
/// token. Any live `filesystem` capability is accepted; second close or an
/// unknown/wrong-kind handle returns `-5` (FS-05).
pub fn fs_close(cap: i64, handle: i64) -> i64 {
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, 0, false) {
        return -3;
    }
    if matches!(
        rt.handles.get(&handle),
        Some(HandleEntry::File(_) | HandleEntry::Dir(_) | HandleEntry::DirEntry(_))
    ) {
        rt.handles.remove(&handle);
        0
    } else {
        -5
    }
}

/// `themis_rt_fs_dir_open`: requires class `filesystem` and the `read` right;
/// a file path returns `-6` (FS-06) and an absent path `-2`. Directory
/// entries are read eagerly (bounded by MAX_DIR_ENTRIES, exceeding it maps to
/// `-4`) so `dir_next` never fails mid-iteration.
pub fn fs_dir_open(cap: i64, path: &[u8]) -> i64 {
    crate::resources::cpu_check_cached();
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, RIGHTS_READ, false) {
        return -3;
    }
    if !valid_path(path) {
        return -1;
    }
    let os_path = OsStr::from_bytes(path);
    match fs::metadata(os_path) {
        Ok(meta) if !meta.is_dir() => return -6,
        Ok(_) => {}
        Err(err) => return map_io(&err),
    }
    let read_dir = match fs::read_dir(os_path) {
        Ok(iter) => iter,
        Err(err) => return map_io(&err),
    };
    let mut entries = Vec::new();
    for item in read_dir {
        if entries.len() >= MAX_DIR_ENTRIES {
            return -4;
        }
        let entry = match item {
            Ok(entry) => entry,
            Err(err) => return map_io(&err),
        };
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(err) => return map_io(&err),
        };
        let name_len = i64::try_from(entry.file_name().as_bytes().len()).unwrap_or(i64::MAX);
        entries.push(EntryData {
            kind: scalar_from_metadata(&meta, 1),
            size: scalar_from_metadata(&meta, 2),
            mtime_ns: scalar_from_metadata(&meta, 3),
            mode: scalar_from_metadata(&meta, 4),
            name_len,
            name: entry.file_name().as_bytes().to_vec(),
        });
    }
    let handle = rt.alloc_handle();
    rt.handles
        .insert(handle, HandleEntry::Dir(DirData { entries, cursor: 0 }));
    handle
}

/// `themis_rt_fs_dir_next`: requires `read` right and a live directory
/// handle; returns a directory-entry token > 0, 0 when exhausted.
pub fn fs_dir_next(cap: i64, handle: i64) -> i64 {
    crate::resources::cpu_check_cached();
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, RIGHTS_READ, false) {
        return -3;
    }
    if handle <= 0 {
        return -5;
    }
    let entry = match rt.handles.get_mut(&handle) {
        None => return -5,
        Some(HandleEntry::Dir(dir)) => {
            if dir.cursor >= dir.entries.len() {
                return 0;
            }
            let entry = dir.entries[dir.cursor].clone();
            dir.cursor += 1;
            entry
        }
        Some(_) => return -6,
    };
    let token = rt.alloc_handle();
    rt.handles.insert(token, HandleEntry::DirEntry(entry));
    token
}

/// `themis_rt_fs_dir_create`: requires `write` right; one directory, not
/// recursive; an existing path maps to `-4` (FS-04 closest code).
pub fn fs_dir_create(cap: i64, path: &[u8]) -> i64 {
    crate::resources::cpu_check_cached();
    let rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, RIGHTS_WRITE, false) {
        return -3;
    }
    if !valid_path(path) {
        return -1;
    }
    match fs::create_dir(OsStr::from_bytes(path)) {
        Ok(()) => 0,
        Err(err) => map_io(&err),
    }
}

/// `themis_rt_fs_dir_remove`: requires `write` right; mode closed 0 remove an
/// empty directory, 1 remove a file; kind mismatch `-6`, non-empty directory
/// `-4`, absent `-2`; an unknown mode maps to `-4`.
pub fn fs_dir_remove(cap: i64, path: &[u8], mode: i64) -> i64 {
    crate::resources::cpu_check_cached();
    let rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, RIGHTS_WRITE, false) {
        return -3;
    }
    if !valid_path(path) {
        return -1;
    }
    if mode != 0 && mode != 1 {
        return -4;
    }
    let os_path = OsStr::from_bytes(path);
    let meta = match fs::symlink_metadata(os_path) {
        Ok(meta) => meta,
        Err(err) => return map_io(&err),
    };
    if mode == 0 && !meta.is_dir() {
        return -6;
    }
    if mode == 1 && meta.is_dir() {
        return -6;
    }
    let result = if mode == 0 {
        fs::remove_dir(os_path)
    } else {
        fs::remove_file(os_path)
    };
    match result {
        Ok(()) => 0,
        Err(err) => map_io(&err),
    }
}

/// `themis_rt_process_init`: captures `argc` C strings from `argv` (C
/// `char **` pointer value as integer) and the environment snapshot.
/// Returns 1 for negative argc, argc > 0 with a null argv, argc above the
/// 4096 argument bound, or an argument without a NUL terminator within the
/// 1 MiB cap; 0 on success. A later call replaces the snapshot.
pub fn process_init(argc: i64, argv: i64) -> i32 {
    if argc < 0 {
        return 1;
    }
    if argc > 0 && argv <= 0 {
        return 1;
    }
    let argc_usize = match usize::try_from(argc) {
        Ok(count) if count <= MAX_ARGS => count,
        _ => return 1,
    };
    // Bounded argc (<= MAX_ARGS) and per-argument NUL scan (<= MAX_ARG_BYTES)
    // are followed by fallible growth, so a host allocation failure returns 1
    // instead of aborting the process.
    let mut args: Vec<Vec<u8>> = Vec::new();
    if args.try_reserve_exact(argc_usize).is_err() {
        return 1;
    }
    if argc_usize > 0 {
        let table = argv as usize as *const *const u8;
        for index in 0..argc_usize {
            // SAFETY: argv is a caller-supplied C char** array of argc entries.
            let ptr = unsafe { *table.add(index) };
            if ptr.is_null() {
                args.push(Vec::new());
                continue;
            }
            let mut len = 0usize;
            // SAFETY: bounded scan of the NUL-terminated C string.
            unsafe {
                while len < MAX_ARG_BYTES && *ptr.add(len) != 0 {
                    len += 1;
                }
                if len >= MAX_ARG_BYTES && *ptr.add(len) != 0 {
                    return 1;
                }
                let bytes = std::slice::from_raw_parts(ptr, len);
                let mut value = Vec::new();
                if value.try_reserve_exact(bytes.len()).is_err() {
                    return 1;
                }
                value.extend_from_slice(bytes);
                args.push(value);
            }
        }
    }
    let args = crate::scheduler::record_argv_flags(&args);
    let mut env: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (name, value) in std::env::vars_os() {
        if env.try_reserve(1).is_err() {
            return 1;
        }
        let name_bytes = name.as_os_str().as_bytes();
        let value_bytes = value.as_os_str().as_bytes();
        let mut name_copy = Vec::new();
        if name_copy.try_reserve_exact(name_bytes.len()).is_err() {
            return 1;
        }
        name_copy.extend_from_slice(name_bytes);
        let mut value_copy = Vec::new();
        if value_copy.try_reserve_exact(value_bytes.len()).is_err() {
            return 1;
        }
        value_copy.extend_from_slice(value_bytes);
        env.push((name_copy, value_copy));
    }
    let mut rt = state();
    rt.process = Some(ProcessSnapshot { args, env });
    rt.terminate_requested = false;
    0
}

/// `themis_rt_process_arg_count`: requires a live `process_control` root
/// grant with the audit marker; returns the captured argument count.
pub fn process_arg_count(cap: i64) -> i64 {
    let rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_PROCESS_CONTROL, 0, true) {
        return -4;
    }
    match &rt.process {
        Some(snapshot) => i64::try_from(snapshot.args.len()).unwrap_or(i64::MAX),
        None => 0,
    }
}

/// `themis_rt_process_args`: length of argument `index`; whole-value copy
/// only; out-of-range index `-2` (or when no snapshot exists).
pub fn process_args(cap: i64, index: i64, out_ptr: i64, out_cap: i64) -> i64 {
    let rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_PROCESS_CONTROL, 0, true) {
        return -4;
    }
    let snapshot = match &rt.process {
        Some(snapshot) => snapshot,
        None => return -2,
    };
    if index < 0 || (index as usize) >= snapshot.args.len() {
        return -2;
    }
    copy_out_bytes(&snapshot.args[index as usize], out_ptr, out_cap)
}

/// `themis_rt_process_env`: value byte length of `name`; absent `-1`,
/// invalid name (empty, contains `=`, contains NUL) `-3`.
pub fn process_env(cap: i64, name: &[u8], out_ptr: i64, out_cap: i64) -> i64 {
    let rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_PROCESS_CONTROL, 0, true) {
        return -4;
    }
    if name.is_empty() || name.contains(&b'=') || name.contains(&0) {
        return -3;
    }
    let snapshot = match &rt.process {
        Some(snapshot) => snapshot,
        None => return -1,
    };
    match snapshot.env.iter().find(|(key, _)| key.as_slice() == name) {
        Some((_, value)) => copy_out_bytes(value, out_ptr, out_cap),
        None => -1,
    }
}

/// `themis_rt_process_identity`: selector closed 1 pid, 2 ppid, 3 uid, 4 euid.
pub fn process_identity(cap: i64, selector: i64) -> i64 {
    let rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_PROCESS_CONTROL, 0, true) {
        return -4;
    }
    match selector {
        1 => i64::from(std::process::id()),
        // SAFETY: getppid/getuid/geteuid take no arguments and never fail on
        // macOS POSIX; they are declared in the system libSystem.
        2 => {
            let ppid = unsafe { getppid() };
            if ppid < 0 {
                -4
            } else {
                i64::from(ppid)
            }
        }
        3 => i64::from(unsafe { getuid() }),
        4 => i64::from(unsafe { geteuid() }),
        _ => -4,
    }
}

/// `themis_rt_process_terminate`: V1 scope only. Requires a live
/// `process_control` root grant with the audit marker; `signal` closed {15};
/// `target == 0` records a self request without sending a signal. Returns 0
/// success, 1 capability refused/missing audit, 2 signal outside the set,
/// 3 target refused.
pub fn process_terminate(cap: i64, target: i64, signal: i64) -> i32 {
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_PROCESS_CONTROL, 0, true) {
        return 1;
    }
    if signal != 15 {
        return 2;
    }
    if target != 0 {
        return 3;
    }
    rt.terminate_requested = true;
    drop(rt);
    // Real self-signal delivery (WP-29 closure): deliver SIGTERM to the
    // calling process. Under the default disposition the process terminates
    // with SIGTERM (shell status 143); a caller with a SIGTERM handler
    // observes the delivery and this call returns 0.
    // SAFETY: getpid/kill are libSystem calls; signal 15 is SIGTERM.
    if unsafe { kill(getpid(), 15) } == 0 {
        0
    } else {
        4
    }
}

/// `themis_rt_random`: source 0 = platform OS entropy (`/dev/urandom`); any
/// other source `-1` (CRY-04); `len <= 0` or `ptr == 0` with `len > 0` `-2`
/// (CRY-03); returns `len` filled bytes on success, `-1` on host failure.
pub fn random_fill(source: i64, ptr: i64, len: i64) -> i64 {
    if source != 0 {
        return -1;
    }
    if len <= 0 || ptr <= 0 {
        return -2;
    }
    let len_usize = match usize::try_from(len) {
        Ok(n) => n,
        Err(_) => return -2,
    };
    let mut file = match File::open("/dev/urandom") {
        Ok(file) => file,
        Err(_) => return -1,
    };
    // SAFETY: the caller supplies a writable buffer of len bytes.
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as usize as *mut u8, len_usize) };
    match file.read_exact(slice) {
        Ok(()) => len,
        Err(_) => -1,
    }
}

// --- WP-24 network host runtime (ABI 0.4.0 section 3.4) --------------------

const MAX_TIMEOUT_MS: i64 = 86_400_000;

/// Absolute deadline for a positive `timeout_ms`, clamped to one day.
fn deadline_from(timeout_ms: i64) -> Instant {
    let clamped = timeout_ms.clamp(1, MAX_TIMEOUT_MS);
    let now = Instant::now();
    now.checked_add(Duration::from_millis(clamped as u64))
        .unwrap_or_else(|| now + Duration::from_millis(MAX_TIMEOUT_MS as u64))
}

fn remaining(deadline: Instant) -> Option<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
}

fn net_cap_ok(cap: i64, mask: i64) -> bool {
    let rt = state();
    cap_ok(&rt, cap, CAP_CLASS_NETWORK, mask, false)
}

/// Strict dotted-quad IPv4 literal: four decimal octets 0..=255, no leading
/// zeros (except "0" itself), ASCII digits only.
fn parse_ipv4_literal(host: &[u8]) -> Option<Ipv4Addr> {
    let mut parts = host.split(|&b| b == b'.');
    let mut octets = [0u8; 4];
    for octet in octets.iter_mut() {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 3 {
            return None;
        }
        if part.len() > 1 && part[0] == b'0' {
            return None;
        }
        let mut value: u16 = 0;
        for &byte in part {
            if !byte.is_ascii_digit() {
                return None;
            }
            value = value * 10 + u16::from(byte - b'0');
        }
        if value > 255 {
            return None;
        }
        *octet = value as u8;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(Ipv4Addr::new(octets[0], octets[1], octets[2], octets[3]))
}

fn valid_server_name(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > 253 {
        return false;
    }
    for label in name.split(|&b| b == b'.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        if label[0] == b'-' || label[label.len() - 1] == b'-' {
            return false;
        }
        if !label
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return false;
        }
    }
    true
}

fn valid_resolve_name(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > 253 {
        return false;
    }
    name.iter()
        .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b':'))
}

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

fn valid_anchors(anchors: &[u8]) -> bool {
    const BEGIN: &[u8] = b"-----BEGIN CERTIFICATE-----";
    const END: &[u8] = b"-----END CERTIFICATE-----";
    match find_subslice(anchors, BEGIN) {
        Some(start) => find_subslice(&anchors[start + BEGIN.len()..], END).is_some(),
        None => false,
    }
}

fn clone_tcp_listener(handle: i64) -> Option<TcpListener> {
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Net(NetData::TcpListener { listener, .. })) => listener.try_clone().ok(),
        _ => None,
    }
}

fn clone_tcp_stream(handle: i64) -> Option<TcpStream> {
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Net(NetData::TcpStream { stream })) => stream.try_clone().ok(),
        _ => None,
    }
}

fn clone_udp_socket(handle: i64) -> Option<UdpSocket> {
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Net(NetData::UdpSocket { socket })) => socket.try_clone().ok(),
        _ => None,
    }
}

/// A live TCP or TLS connection: raw `TcpStream` or a shared TLS session. The
/// session `Arc`/`Mutex` lets a blocking TLS call run without holding the
/// runtime table lock.
enum Conn {
    Tcp(TcpStream),
    Tls(Arc<Mutex<crate::tls::TlsSession>>),
}

fn clone_conn(handle: i64) -> Option<Conn> {
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Net(NetData::TcpStream { stream })) => {
            stream.try_clone().ok().map(Conn::Tcp)
        }
        Some(HandleEntry::Net(NetData::TlsStream { session })) => {
            Some(Conn::Tls(Arc::clone(session)))
        }
        _ => None,
    }
}

/// Writes all of `data` to a TCP or TLS connection; returns the byte count
/// written or a negative NET ordinal (`-1` closed/broken, `-3` timeout, `-4`
/// cancelled).
fn conn_write_all(conn: &mut Conn, data: &[u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
    match conn {
        Conn::Tcp(stream) => {
            if data.is_empty() {
                return 0;
            }
            let deadline = deadline_from(timeout_ms);
            let mut total = 0usize;
            loop {
                if task_checkpoint(cancel_scope) == 1 {
                    return -4;
                }
                let rem = match remaining(deadline) {
                    Some(rem) => rem,
                    None => return if total > 0 { total as i64 } else { -3 },
                };
                if stream.set_write_timeout(Some(rem)).is_err() {
                    return if total > 0 { total as i64 } else { -1 };
                }
                match stream.write(&data[total..]) {
                    Ok(0) => return if total > 0 { total as i64 } else { -1 },
                    Ok(n) => {
                        total += n;
                        if total >= data.len() {
                            return total as i64;
                        }
                    }
                    Err(err) => match err.kind() {
                        io::ErrorKind::Interrupted => continue,
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
                            if task_checkpoint(cancel_scope) == 1 {
                                return -4;
                            }
                            if Instant::now() >= deadline {
                                return if total > 0 { total as i64 } else { -3 };
                            }
                        }
                        io::ErrorKind::BrokenPipe
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::NotConnected
                        | io::ErrorKind::ConnectionAborted => {
                            return if total > 0 { total as i64 } else { -1 };
                        }
                        _ => return -1,
                    },
                }
            }
        }
        Conn::Tls(session) => {
            let mut guard = session.lock().unwrap_or_else(|e| e.into_inner());
            guard.write_all(data, timeout_ms, cancel_scope)
        }
    }
}

/// Reads up to `buf.len()` bytes from a TCP or TLS connection into `buf`;
/// returns the byte count (`0` = EOF) or a negative NET ordinal.
fn conn_read(conn: &mut Conn, buf: &mut [u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
    match conn {
        Conn::Tcp(stream) => {
            let deadline = deadline_from(timeout_ms);
            loop {
                if task_checkpoint(cancel_scope) == 1 {
                    return -4;
                }
                let rem = match remaining(deadline) {
                    Some(rem) => rem,
                    None => return -3,
                };
                if stream.set_read_timeout(Some(rem)).is_err() {
                    return -1;
                }
                match stream.read(buf) {
                    Ok(n) => return i64::try_from(n).unwrap_or(-1),
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                    Err(err)
                        if matches!(
                            err.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) =>
                    {
                        if task_checkpoint(cancel_scope) == 1 {
                            return -4;
                        }
                        if Instant::now() >= deadline {
                            return -3;
                        }
                    }
                    Err(_) => return -1,
                }
            }
        }
        Conn::Tls(session) => {
            let mut guard = session.lock().unwrap_or_else(|e| e.into_inner());
            guard.read(buf, timeout_ms, cancel_scope)
        }
    }
}

fn insert_net(data: NetData) -> i64 {
    let mut rt = state();
    let handle = rt.alloc_handle();
    rt.handles.insert(handle, HandleEntry::Net(data));
    handle
}

fn insert_net_bounded(data: NetData) -> Option<i64> {
    let mut rt = state();
    let handle = rt.alloc_handle();
    if handle <= 0 || handle >= (1i64 << 32) {
        return None;
    }
    rt.handles.insert(handle, HandleEntry::Net(data));
    Some(handle)
}

pub fn net_bind(cap: i64, host: &[u8], port: i64, transport: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if transport != 1 && transport != 2 {
        return -10;
    }
    let ip = match parse_ipv4_literal(host) {
        Some(ip) => ip,
        None => return -5,
    };
    if !(0..=65535).contains(&port) {
        return -5;
    }
    let addr = SocketAddr::new(IpAddr::V4(ip), port as u16);
    match transport {
        1 => match TcpListener::bind(addr) {
            Ok(listener) => {
                let bound = match listener.local_addr() {
                    Ok(local) => local.port(),
                    Err(_) => return -2,
                };
                if bound == 0 {
                    return -2;
                }
                match insert_net_bounded(NetData::TcpListener {
                    listener,
                    port: bound,
                }) {
                    Some(handle) => (i64::from(bound) << 32) | handle,
                    None => -2,
                }
            }
            Err(_) => -2,
        },
        _ => match UdpSocket::bind(addr) {
            Ok(socket) => {
                let bound = match socket.local_addr() {
                    Ok(local) => local.port(),
                    Err(_) => return -2,
                };
                if bound == 0 {
                    return -2;
                }
                match insert_net_bounded(NetData::UdpSocket { socket }) {
                    Some(handle) => (i64::from(bound) << 32) | handle,
                    None => -2,
                }
            }
            Err(_) => -2,
        },
    }
}

pub fn net_listen(cap: i64, handle: i64, backlog: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if !(1..=128).contains(&backlog) {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let listener = match clone_tcp_listener(handle) {
        Some(listener) => listener,
        None => return -1,
    };
    // SAFETY: libSystem listen takes a valid fd and bounded backlog.
    let result = unsafe { listen(listener.as_raw_fd(), backlog as i32) };
    if result == 0 {
        0
    } else {
        -1
    }
}

pub fn net_accept(cap: i64, listener: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let listener = match clone_tcp_listener(listener) {
        Some(listener) => listener,
        None => return -1,
    };
    let deadline = deadline_from(timeout_ms);
    match accept_one(&listener, deadline, cancel_scope) {
        Ok(stream) => insert_net(NetData::TcpStream { stream }),
        Err(code) => code,
    }
}

/// Waits for one incoming connection until `deadline`, observing cancellation
/// checks. Returns the accepted stream in blocking mode or a NET ordinal.
fn accept_one(
    listener: &TcpListener,
    deadline: Instant,
    cancel_scope: i64,
) -> Result<TcpStream, i64> {
    if listener.set_nonblocking(true).is_err() {
        return Err(-1);
    }
    // Wait for readiness with poll(2) instead of a fixed 2 ms sleep loop. The
    // sleep loop added up to 2 ms latency to every connection-establishment
    // request/response workload (accept + immediate reply); poll returns as
    // soon as the listener is readable. The wait is sliced at 2 ms so
    // cancellation and the absolute deadline keep their previous
    // responsiveness (a timed-out poll re-checks both before returning).
    let fd = listener.as_raw_fd();
    loop {
        if task_checkpoint(cancel_scope) == 1 {
            return Err(-4);
        }
        let rem = match remaining(deadline) {
            Some(rem) => rem,
            None => return Err(-3),
        };
        let mut pfd = PollFd {
            fd,
            events: POLLIN,
            revents: 0,
        };
        let slice_ms = rem.as_millis().min(2) as i32;
        let rc = unsafe { poll(&mut pfd, 1, slice_ms.max(1)) };
        if rc < 0 {
            if io::Error::last_os_error().raw_os_error().unwrap_or(0) == EINTR {
                continue;
            }
            return Err(-1);
        }
        if rc == 0 {
            // Slice elapsed: re-check cancellation and deadline.
            if task_checkpoint(cancel_scope) == 1 {
                return Err(-4);
            }
            if remaining(deadline).is_none() {
                return Err(-3);
            }
            continue;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                // Request/response workloads write small records alternately in
                // both directions; disabling Nagle avoids the extra delayed-ACK
                // latency on loopback. Bulk writers are unaffected.
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => continue,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(-1),
        }
    }
}

pub fn net_connect(cap: i64, host: &[u8], port: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    let ip = match parse_ipv4_literal(host) {
        Some(ip) => ip,
        None => return -5,
    };
    if !(1..=65535).contains(&port) {
        return -5;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let addr = SocketAddr::new(IpAddr::V4(ip), port as u16);
    let deadline = deadline_from(timeout_ms);
    let dur = remaining(deadline).unwrap_or(Duration::from_millis(1));
    match TcpStream::connect_timeout(&addr, dur) {
        Ok(stream) => {
            let _ = stream.set_nodelay(true);
            insert_net(NetData::TcpStream { stream })
        }
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            -3
        }
        Err(_) => -1,
    }
}

pub fn net_send(cap: i64, handle: i64, data: &[u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_WRITE) {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let mut conn = match clone_conn(handle) {
        Some(conn) => conn,
        None => return -1,
    };
    conn_write_all(&mut conn, data, timeout_ms, cancel_scope)
}

pub fn net_recv(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_READ) {
        return -10;
    }
    if !(1..=65536).contains(&max_len) {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let mut conn = match clone_conn(handle) {
        Some(conn) => conn,
        None => return -1,
    };
    let ptr = rt_alloc_checked(heap, max_len, 1);
    if ptr <= 0 {
        return HOST_E_RESOURCE;
    }
    let len = max_len as usize;
    // SAFETY: rt_alloc_checked returned a writable buffer of max_len bytes.
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as usize as *mut u8, len) };
    let result = conn_read(&mut conn, slice, timeout_ms, cancel_scope);
    rt_free(heap, ptr, max_len, 1);
    result
}

/// `themis_rt_net_recv_into` (ABI 0.6.0): reads up to `buf_len` bytes from a
/// live TCP or TLS connection directly into the caller-owned module buffer
/// `(buf_ptr, buf_len)`; returns the byte count (`0` = EOF) or a NET ordinal.
/// No host allocation, no host-buffer handle and no host-to-module copy.
pub fn net_recv_into(
    cap: i64,
    handle: i64,
    buf_ptr: i64,
    buf_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_READ) {
        return -10;
    }
    if !(1..=1_048_576).contains(&buf_len) || buf_ptr <= 0 {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let mut conn = match clone_conn(handle) {
        Some(conn) => conn,
        None => return -1,
    };
    let len = buf_len as usize;
    // SAFETY: the caller supplies a writable buffer of buf_len bytes per the
    // host-call contract; buf_ptr <= 0 and out-of-range lengths are rejected.
    let slice = unsafe { std::slice::from_raw_parts_mut(buf_ptr as usize as *mut u8, len) };
    conn_read(&mut conn, slice, timeout_ms, cancel_scope)
}

/// `themis_rt_net_recv_bytes` (ABI 0.5.0): reads up to `max_len` bytes from a
/// live connection (raw TCP or TLS) into a host buffer allocated from the
/// explicit allocator handle `heap` and returns the host-buffer handle. Its
/// length is the byte count read (`0` = orderly EOF).
pub fn net_recv_bytes(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_READ) {
        return -10;
    }
    if !(1..=65536).contains(&max_len) {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let mut conn = match clone_conn(handle) {
        Some(conn) => conn,
        None => return -1,
    };
    let ptr = rt_alloc_checked(heap, max_len, 1);
    if ptr <= 0 {
        return HOST_E_RESOURCE;
    }
    let len = max_len as usize;
    // SAFETY: rt_alloc_checked returned a writable buffer of max_len bytes.
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as usize as *mut u8, len) };
    let read = conn_read(&mut conn, slice, timeout_ms, cancel_scope);
    if read < 0 {
        rt_free(heap, ptr, max_len, 1);
        return read;
    }
    match insert_host_buf(heap, ptr, read, max_len) {
        Some(buf_handle) => buf_handle,
        None => {
            rt_free(heap, ptr, max_len, 1);
            -10
        }
    }
}

pub fn net_close(cap: i64, handle: i64) -> i64 {
    let removed = {
        let mut rt = state();
        if !cap_ok(&rt, cap, CAP_CLASS_NETWORK, 0, false) {
            return -10;
        }
        if matches!(rt.handles.get(&handle), Some(HandleEntry::Net(_))) {
            rt.handles.remove(&handle)
        } else {
            None
        }
    };
    if removed.is_some() {
        0
    } else {
        -1
    }
}

pub fn net_udp_send(
    cap: i64,
    handle: i64,
    host: &[u8],
    port: i64,
    payload: &[u8],
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_WRITE) {
        return -10;
    }
    let ip = match parse_ipv4_literal(host) {
        Some(ip) => ip,
        None => return -5,
    };
    if !(1..=65535).contains(&port) {
        return -5;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let socket = match clone_udp_socket(handle) {
        Some(socket) => socket,
        None => return -1,
    };
    let addr = SocketAddr::new(IpAddr::V4(ip), port as u16);
    let deadline = deadline_from(timeout_ms);
    let rem = match remaining(deadline) {
        Some(rem) => rem,
        None => return -3,
    };
    if socket.set_write_timeout(Some(rem)).is_err() {
        return -1;
    }
    match socket.send_to(payload, addr) {
        Ok(n) => i64::try_from(n).unwrap_or(-1),
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            -3
        }
        Err(_) => -1,
    }
}

pub fn net_udp_recv(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_READ) {
        return -10;
    }
    if !(1..=65536).contains(&max_len) {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let socket = match clone_udp_socket(handle) {
        Some(socket) => socket,
        None => return -1,
    };
    let ptr = rt_alloc_checked(heap, max_len, 1);
    if ptr <= 0 {
        return HOST_E_RESOURCE;
    }
    let len = max_len as usize;
    // SAFETY: rt_alloc_checked returned a writable buffer of max_len bytes.
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as usize as *mut u8, len) };
    let result = udp_recv_into(&socket, slice, timeout_ms, cancel_scope);
    rt_free(heap, ptr, max_len, 1);
    result
}

/// Reads one datagram into `buf`, honouring the declared timeout/cancel
/// checkpoints; returns the byte count or a NET ordinal.
fn udp_recv_into(socket: &UdpSocket, buf: &mut [u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
    let deadline = deadline_from(timeout_ms);
    loop {
        if task_checkpoint(cancel_scope) == 1 {
            return -4;
        }
        let rem = match remaining(deadline) {
            Some(rem) => rem,
            None => return -3,
        };
        if socket.set_read_timeout(Some(rem)).is_err() {
            return -1;
        }
        match socket.recv_from(buf) {
            Ok((n, _)) => return i64::try_from(n).unwrap_or(-1),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                if task_checkpoint(cancel_scope) == 1 {
                    return -4;
                }
                if Instant::now() >= deadline {
                    return -3;
                }
            }
            Err(_) => return -1,
        }
    }
}

/// `themis_rt_net_udp_recv_into` (ABI 0.6.0): receives one datagram up to
/// `buf_len` bytes directly into the caller-owned buffer; returns the datagram
/// byte count or a NET ordinal. No host allocation or host-buffer handle.
pub fn net_udp_recv_into(
    cap: i64,
    handle: i64,
    buf_ptr: i64,
    buf_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_READ) {
        return -10;
    }
    if !(1..=1_048_576).contains(&buf_len) || buf_ptr <= 0 {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let socket = match clone_udp_socket(handle) {
        Some(socket) => socket,
        None => return -1,
    };
    let len = buf_len as usize;
    // SAFETY: the caller supplies a writable buffer of buf_len bytes per the
    // host-call contract; buf_ptr <= 0 and out-of-range lengths are rejected.
    let slice = unsafe { std::slice::from_raw_parts_mut(buf_ptr as usize as *mut u8, len) };
    udp_recv_into(&socket, slice, timeout_ms, cancel_scope)
}

/// `themis_rt_net_udp_recv_bytes` (ABI 0.5.0): receives one datagram into a
/// host buffer allocated from the explicit allocator handle `heap` and returns
/// the host-buffer handle whose length is the datagram byte count.
pub fn net_udp_recv_bytes(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_READ) {
        return -10;
    }
    if !(1..=65536).contains(&max_len) {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let socket = match clone_udp_socket(handle) {
        Some(socket) => socket,
        None => return -1,
    };
    let ptr = rt_alloc_checked(heap, max_len, 1);
    if ptr <= 0 {
        return HOST_E_RESOURCE;
    }
    let len = max_len as usize;
    // SAFETY: rt_alloc_checked returned a writable buffer of max_len bytes.
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as usize as *mut u8, len) };
    let read = udp_recv_into(&socket, slice, timeout_ms, cancel_scope);
    if read < 0 {
        rt_free(heap, ptr, max_len, 1);
        return read;
    }
    match insert_host_buf(heap, ptr, read, max_len) {
        Some(buf_handle) => buf_handle,
        None => {
            rt_free(heap, ptr, max_len, 1);
            -10
        }
    }
}

pub fn tls_handshake(
    cap: i64,
    conn: i64,
    server_name: &[u8],
    anchors: &[u8],
    verify_mode: i64,
    opt_in: i64,
    entropy_source: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if verify_mode != 1 && verify_mode != 2 {
        return -10;
    }
    if verify_mode == 2 && opt_in != 1 {
        return -10;
    }
    if entropy_source != 0 {
        return -10;
    }
    if !valid_server_name(server_name) {
        return -5;
    }
    if verify_mode == 1 && !valid_anchors(anchors) {
        return -9;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let stream = match clone_tcp_stream(conn) {
        Some(stream) => stream,
        None => return -1,
    };
    // Real TLS provider (ABI 0.5.0): SecureTransport handshake with
    // certificate verification by default against the explicit anchors.
    let session = match crate::tls::TlsSession::client(
        stream,
        server_name,
        anchors,
        verify_mode == 1,
        timeout_ms,
        cancel_scope,
    ) {
        Ok(session) => session,
        Err(code) => return code,
    };
    match insert_net_bounded(NetData::TlsStream {
        session: Arc::new(Mutex::new(session)),
    }) {
        Some(handle) => handle,
        None => -10,
    }
}

/// `themis_rt_tls_accept` (ABI 0.5.0): accepts one raw TCP connection from a
/// listening handle and completes a server-side TLS handshake with the PEM
/// certificate chain `cert` and PEM private key `key`. Returns a TLS
/// connection handle usable by `net_send`/`net_recv`/`net_close`.
pub fn tls_accept(
    cap: i64,
    listener: i64,
    cert: &[u8],
    key: &[u8],
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if !valid_anchors(cert)
        || find_subslice(key, b"PRIVATE KEY-----").is_none()
        || find_subslice(key, b"-----BEGIN ").is_none()
    {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let listener = match clone_tcp_listener(listener) {
        Some(listener) => listener,
        None => return -1,
    };
    let deadline = deadline_from(timeout_ms);
    let stream = match accept_one(&listener, deadline, cancel_scope) {
        Ok(stream) => stream,
        Err(code) => return code,
    };
    let remaining_ms = match remaining(deadline) {
        Some(rem) => (rem.as_millis().max(1)) as i64,
        None => return -3,
    };
    let session =
        match crate::tls::TlsSession::server(stream, cert, key, remaining_ms, cancel_scope) {
            Ok(session) => session,
            Err(code) => return code,
        };
    match insert_net_bounded(NetData::TlsStream {
        session: Arc::new(Mutex::new(session)),
    }) {
        Some(handle) => handle,
        None => -10,
    }
}

/// `themis_rt_tls_loopback` (ABI 0.5.0): runs a client handshake against an
/// in-process server handshake over a fresh loopback TCP pair and returns the
/// packed `(server_handle << 32) | client_handle` pair of TLS connection
/// handles, or a negative NET ordinal.
pub fn tls_loopback(
    cap: i64,
    cert: &[u8],
    key: &[u8],
    server_name: &[u8],
    anchors: &[u8],
    verify_mode: i64,
    opt_in: i64,
    entropy_source: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if verify_mode != 1 && verify_mode != 2 {
        return -10;
    }
    if verify_mode == 2 && opt_in != 1 {
        return -10;
    }
    if entropy_source != 0 {
        return -10;
    }
    if !valid_server_name(server_name) {
        return -5;
    }
    if verify_mode == 1 && !valid_anchors(anchors) {
        return -9;
    }
    if !valid_anchors(cert)
        || find_subslice(key, b"PRIVATE KEY-----").is_none()
        || find_subslice(key, b"-----BEGIN ").is_none()
    {
        return -10;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let (server_session, client_session) = match crate::tls::loopback_pair(
        cert,
        key,
        server_name,
        verify_mode == 1,
        anchors,
        timeout_ms,
        cancel_scope,
    ) {
        Ok(pair) => pair,
        Err(code) => return code,
    };
    let server_handle = match insert_net_bounded(NetData::TlsStream {
        session: Arc::new(Mutex::new(server_session)),
    }) {
        Some(handle) => handle,
        None => return -10,
    };
    let client_handle = match insert_net_bounded(NetData::TlsStream {
        session: Arc::new(Mutex::new(client_session)),
    }) {
        Some(handle) => handle,
        None => {
            let _ = net_close(cap, server_handle);
            return -10;
        }
    };
    (server_handle << 32) | client_handle
}

/// `themis_rt_fs_read_bytes` (ABI 0.5.0): reads up to `max_len` (closed
/// `1..65536`) bytes from a live file handle into a host buffer allocated from
/// the default heap and returns the host-buffer handle; its length is the byte
/// count (`0` at EOF).
pub fn fs_read_bytes(cap: i64, handle: i64, heap: i64, max_len: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !cap_ok(&state(), cap, CAP_CLASS_FILESYSTEM, RIGHTS_READ, false) {
        return -3;
    }
    if !(1..=65536).contains(&max_len) {
        return -4;
    }
    if handle <= 0 {
        return -5;
    }
    let mut file = {
        let rt = state();
        match rt.handles.get(&handle) {
            Some(HandleEntry::File(data)) => match data.file.try_clone() {
                Ok(file) => file,
                Err(_) => return -5,
            },
            Some(_) => return -6,
            None => return -5,
        }
    };
    let ptr = rt_alloc_checked(heap, max_len, 1);
    if ptr <= 0 {
        return HOST_E_RESOURCE;
    }
    let len = max_len as usize;
    // SAFETY: rt_alloc_checked returned a writable buffer of max_len bytes.
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as usize as *mut u8, len) };
    let read = match file.read(slice) {
        Ok(n) => i64::try_from(n).unwrap_or(-4),
        Err(err) => {
            rt_free(heap, ptr, max_len, 1);
            return map_io(&err);
        }
    };
    match insert_host_buf(heap, ptr, read, max_len) {
        Some(buf_handle) => buf_handle,
        None => {
            rt_free(heap, ptr, max_len, 1);
            -4
        }
    }
}

/// `themis_rt_fs_dir_name_bytes` (ABI 0.5.0): copies the directory-entry
/// name bytes of a live token into a host buffer allocated from the explicit
/// allocator handle `heap` and returns the host-buffer handle.
pub fn fs_dir_name_bytes(cap: i64, token: i64, heap: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !cap_ok(&state(), cap, CAP_CLASS_FILESYSTEM, RIGHTS_READ, false) {
        return -3;
    }
    if token <= 0 {
        return -5;
    }
    let name = {
        let rt = state();
        match rt.handles.get(&token) {
            Some(HandleEntry::DirEntry(entry)) => entry.name.clone(),
            Some(_) => return -6,
            None => return -5,
        }
    };
    let cap_len = name.len().max(1) as i64;
    let ptr = rt_alloc_checked(heap, cap_len, 1);
    if ptr <= 0 {
        return HOST_E_RESOURCE;
    }
    // SAFETY: ptr is a writable allocation of cap_len bytes and
    // name.len() <= cap_len.
    unsafe {
        std::ptr::copy_nonoverlapping(name.as_ptr(), ptr as usize as *mut u8, name.len());
    }
    match insert_host_buf(heap, ptr, name.len() as i64, cap_len) {
        Some(buf_handle) => buf_handle,
        None => {
            rt_free(heap, ptr, cap_len, 1);
            -4
        }
    }
}

/// `themis_rt_fs_dir_name_into` (ABI 0.6.0): copies the directory-entry name
/// bytes directly into the caller-owned buffer `(buf_ptr, buf_len)`; returns
/// the byte length, or `-4` when the name does not fit (nothing written).
/// No host allocation and no host-buffer handle.
pub fn fs_dir_name_into(cap: i64, token: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !cap_ok(&state(), cap, CAP_CLASS_FILESYSTEM, RIGHTS_READ, false) {
        return -3;
    }
    if token <= 0 {
        return -5;
    }
    if buf_len <= 0 || buf_ptr <= 0 {
        return -4;
    }
    let rt = state();
    match rt.handles.get(&token) {
        None => -5,
        Some(HandleEntry::DirEntry(entry)) => {
            if entry.name.len() as i64 > buf_len {
                return -4;
            }
            // SAFETY: the caller supplies a writable buffer of buf_len bytes
            // per the host-call contract and the name fits inside it.
            if !entry.name.is_empty() {
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        entry.name.as_ptr(),
                        buf_ptr as usize as *mut u8,
                        entry.name.len(),
                    );
                }
            }
            entry.name.len() as i64
        }
        Some(_) => -6,
    }
}

/// Resolves `name` under `family` (0 default IPv4+IPv6, 1 IPv4 only, 2 IPv6
/// only) into a bounded list of at most eight addresses, waiting until
/// `timeout_ms` and observing the cancel token. Returns the address list or a
/// NET ordinal.
fn resolve_addrs(
    name: &[u8],
    family: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> Result<Vec<SocketAddr>, i64> {
    if let Some(ip) = parse_ipv4_literal(name) {
        return if family == 2 {
            Err(-6)
        } else {
            Ok(vec![SocketAddr::new(IpAddr::V4(ip), 80)])
        };
    }
    if name.contains(&b':') {
        if let Ok(text) = std::str::from_utf8(name) {
            if let Ok(ip) = text.parse::<Ipv6Addr>() {
                return if family == 1 {
                    Err(-6)
                } else {
                    Ok(vec![SocketAddr::new(IpAddr::V6(ip), 80)])
                };
            }
        }
    }
    let owned = name.to_vec();
    let (tx, rx) = mpsc::channel();
    // The helper thread is detached and cannot be killed; the caller wait is
    // bounded by the deadline only (design note 7.2).
    std::thread::spawn(move || {
        let result = (|| -> Result<Vec<SocketAddr>, ()> {
            let text = std::str::from_utf8(&owned).map_err(|_| ())?;
            let addrs = (text, 80u16).to_socket_addrs().map_err(|_| ())?;
            let mut out: Vec<SocketAddr> = addrs
                .filter(|addr| match family {
                    0 => true,
                    1 => addr.is_ipv4(),
                    2 => addr.is_ipv6(),
                    _ => false,
                })
                .collect();
            out.truncate(8);
            Ok(out)
        })();
        let _ = tx.send(result);
    });
    let deadline = deadline_from(timeout_ms);
    loop {
        if task_checkpoint(cancel_scope) == 1 {
            return Err(-4);
        }
        let rem = match remaining(deadline) {
            Some(rem) => rem,
            None => return Err(-3),
        };
        let wait = rem.min(Duration::from_millis(10));
        match rx.recv_timeout(wait) {
            Ok(Ok(addrs)) => {
                return if addrs.is_empty() { Err(-6) } else { Ok(addrs) };
            }
            Ok(Err(_)) => return Err(-6),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(-6),
        }
    }
}

pub fn net_resolve(cap: i64, name: &[u8], family: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if !(0..=2).contains(&family) {
        return -10;
    }
    if !valid_resolve_name(name) {
        return -5;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    match resolve_addrs(name, family, timeout_ms, cancel_scope) {
        Ok(addrs) => addrs.len() as i64,
        Err(code) => code,
    }
}

/// `themis_rt_net_resolve_addr` (ABI 0.5.0): resolves `name` under `family`
/// and returns a host buffer holding the formatted address text of the 0-based
/// element `index` (IPv4 dotted quad or canonical compressed IPv6). A negative
/// index is `-5`; an index at or above the resolved count is `-6`.
pub fn net_resolve_addr(
    cap: i64,
    name: &[u8],
    family: i64,
    index: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if !(0..=2).contains(&family) {
        return -10;
    }
    if !valid_resolve_name(name) || index < 0 {
        return -5;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    let addrs = match resolve_addrs(name, family, timeout_ms, cancel_scope) {
        Ok(addrs) => addrs,
        Err(code) => return code,
    };
    let addr = match addrs.get(index as usize) {
        Some(addr) => *addr,
        None => return -6,
    };
    let text = addr.ip().to_string();
    let bytes = text.as_bytes();
    let cap = bytes.len().max(1) as i64;
    let ptr = rt_alloc_checked(0, cap, 1);
    if ptr <= 0 {
        return HOST_E_RESOURCE;
    }
    // SAFETY: ptr is a writable allocation of cap bytes and bytes.len() <= cap.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as usize as *mut u8, bytes.len());
    }
    match insert_host_buf(0, ptr, bytes.len() as i64, cap) {
        Some(buf_handle) => buf_handle,
        None => {
            rt_free(0, ptr, cap, 1);
            -10
        }
    }
}

/// `themis_rt_net_resolve_addr_into` (ABI 0.6.0): resolves `name` under the
/// closed family set and formats the 0-based element `index` directly into the
/// caller-owned buffer; returns the formatted length or a NET ordinal. `-10`
/// when the buffer is smaller than the formatted text (nothing written), family
/// outside 0..2, bad capability or bad parameter. No host allocation and no
/// host-buffer handle; the address is formatted into a fixed stack buffer.
pub fn net_resolve_addr_into(
    cap: i64,
    name: &[u8],
    family: i64,
    index: i64,
    timeout_ms: i64,
    cancel_scope: i64,
    buf_ptr: i64,
    buf_len: i64,
) -> i64 {
    crate::resources::cpu_check_cached();
    if !net_cap_ok(cap, RIGHTS_CALL) {
        return -10;
    }
    if !(0..=2).contains(&family) {
        return -10;
    }
    if !valid_resolve_name(name) || index < 0 {
        return -5;
    }
    if task_checkpoint(cancel_scope) == 1 {
        return -4;
    }
    if timeout_ms <= 0 {
        return -3;
    }
    if buf_len <= 0 || buf_ptr <= 0 {
        return -10;
    }
    let addrs = match resolve_addrs(name, family, timeout_ms, cancel_scope) {
        Ok(addrs) => addrs,
        Err(code) => return code,
    };
    let addr = match addrs.get(index as usize) {
        Some(addr) => *addr,
        None => return -6,
    };
    struct AddrBuf {
        bytes: [u8; 64],
        len: usize,
    }
    impl std::fmt::Write for AddrBuf {
        fn write_str(&mut self, text: &str) -> std::fmt::Result {
            let raw = text.as_bytes();
            if self.len + raw.len() > self.bytes.len() {
                return Err(std::fmt::Error);
            }
            self.bytes[self.len..self.len + raw.len()].copy_from_slice(raw);
            self.len += raw.len();
            Ok(())
        }
    }
    let mut formatted = AddrBuf {
        bytes: [0u8; 64],
        len: 0,
    };
    if std::fmt::write(&mut formatted, format_args!("{}", addr.ip())).is_err() {
        return -10;
    }
    if formatted.len as i64 > buf_len {
        return -10;
    }
    // SAFETY: the caller supplies a writable buffer of buf_len bytes per the
    // host-call contract and the formatted text fits inside it.
    unsafe {
        std::ptr::copy_nonoverlapping(
            formatted.bytes.as_ptr(),
            buf_ptr as usize as *mut u8,
            formatted.len,
        );
    }
    formatted.len as i64
}

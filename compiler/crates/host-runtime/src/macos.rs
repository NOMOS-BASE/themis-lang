//! macOS `std` implementations for the WP-23 host runtime symbols.
//!
//! Compiled only under `#[cfg(all(target_arch = "aarch64", target_os = "macos"))]`.
//! Uses `std` only plus local `extern "C"` declarations for process identity
//! (`getppid`, `getuid`, `geteuid`) which resolve through the system libSystem
//! that Rust `std` already links; the crate stays zero-dependency.

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;

use crate::{
    cap_ok, copy_out_bytes, state, DirData, EntryData, FileData, HandleEntry, ProcessSnapshot,
    CAP_CLASS_FILESYSTEM, CAP_CLASS_PROCESS_CONTROL, RIGHTS_READ, RIGHTS_WRITE,
};

/// Fixed bounds for the process snapshot and eager directory reads.
const MAX_ARGS: usize = 4096;
const MAX_ARG_BYTES: usize = 1 << 20;
const MAX_DIR_ENTRIES: usize = 65_536;

extern "C" {
    fn getppid() -> i32;
    fn getuid() -> u32;
    fn geteuid() -> u32;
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
pub fn fs_read(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    let mut rt = state();
    if !cap_ok(&rt, cap, CAP_CLASS_FILESYSTEM, RIGHTS_READ, false) {
        return -3;
    }
    if buf_len < 0 || (buf_len > 0 && buf_ptr <= 0) {
        return -4;
    }
    if handle <= 0 {
        return -5;
    }
    match rt.handles.get_mut(&handle) {
        None => -5,
        Some(HandleEntry::File(data)) => {
            if buf_len == 0 {
                return 0;
            }
            let len = buf_len as usize;
            // SAFETY: the caller supplies a valid buffer of at least buf_len
            // bytes per the host-call contract; negative lengths and null
            // pointers are rejected above.
            let slice = unsafe { std::slice::from_raw_parts_mut(buf_ptr as usize as *mut u8, len) };
            match data.file.read(slice) {
                Ok(n) => i64::try_from(n).unwrap_or(-4),
                Err(err) => map_io(&err),
            }
        }
        Some(_) => -6,
    }
}

/// `themis_rt_fs_write`: requires the `write` right and a live file handle.
pub fn fs_write(cap: i64, handle: i64, buf: &[u8]) -> i64 {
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
    let mut args: Vec<Vec<u8>> = Vec::with_capacity(argc_usize);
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
                args.push(std::slice::from_raw_parts(ptr, len).to_vec());
            }
        }
    }
    let env: Vec<(Vec<u8>, Vec<u8>)> = std::env::vars_os()
        .map(|(name, value)| {
            (
                name.as_os_str().as_bytes().to_vec(),
                value.as_os_str().as_bytes().to_vec(),
            )
        })
        .collect();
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
    0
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

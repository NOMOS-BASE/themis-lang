//! Themis host runtime ABI (THEMIS-ABI-001 0.5.0 section 3.4).
//!
//! Exposes the 61 published C symbols expected by compiled Themis modules plus
//! three bootstrap-private output sink symbols (`themis_rt_output_open_path`,
//! `themis_rt_output_append`, `themis_rt_output_close`) bound only to
//! `selfhost.compiler`. Each
//! `#[no_mangle] pub extern "C" fn` is a thin wrapper over a public Rust API
//! function so the same semantics can be exercised without FFI.
//!
//! The eighteen WP-23 symbols (fs 6, dir 4, process 6, random 1,
//! capability_grant 1) have macOS `std` implementations behind
//! `#[cfg(all(target_arch = "aarch64", target_os = "macos"))]` and portable
//! refusal stubs on every other target so the ubuntu CI still builds and
//! tests. The eleven WP-24 network symbols (net 9, tls_handshake 1,
//! net_resolve 1) follow the same macOS cfg with portable stubs (`-10`, and
//! `-8` for `tls_handshake`). The 0.5.0 symbols add host-buffer handles
//! (`buf_len`/`buf_copy`/`buf_release`, portable across targets), receive-byte
//! producers (`net_recv_bytes`, `net_udp_recv_bytes`, `fs_read_bytes`,
//! `fs_dir_name_bytes`), `tls_accept`, `tls_loopback`, `net_resolve_addr` and
//! `task_set_deadline`; the macOS TLS provider is
//! Security.framework SecureTransport with certificate verification by
//! default (see `tls.rs`). The 0.5.0 capability closure adds
//! `capability_derive` (narrow a live attenuable capability handle to a rights
//! subset), `capability_revoke` (mark a capability handle dead) and
//! `capability_class` (closed class-tag query of a live capability). The
//! runtime still makes no partial copies into caller buffers.

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
mod macos;
/// Runtime resource manager (memory quota, explicit checked allocation and
/// implicit fail-fast). See docs/design/runtime-resource-manager.md.
pub mod resources;
mod scheduler;
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
mod tls;

pub use scheduler::{
    default_queue_capacity, parse_size_bytes, scheduler_configure, scheduler_is_initialized,
    scheduler_stats, scheduler_worker_reports, workers_for_cpus, AffinityMode, AffinityStatus,
    ConfigSource, PriorityStatus, SchedulerConfig, SchedulerConfigError, SchedulerStats,
    WorkerPriority, WorkerReport, FIXED_THREADS, MAX_LIVE_TASKS, MAX_QUEUE_CAPACITY,
    MAX_THREADS_LIMIT, MAX_WORKERS, MIN_THREADS, MIN_WORKERS,
};

use std::alloc::{alloc as raw_alloc, dealloc as raw_dealloc, Layout};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Capability class identifiers provisioned from `entry_grants`.
const CAP_CLASS_FILESYSTEM: &[u8] = b"filesystem";
const CAP_CLASS_NETWORK: &[u8] = b"network";
const CAP_CLASS_PROCESS_CONTROL: &[u8] = b"process_control";

/// Capability rights mask bits (ABI 3.5).
const RIGHTS_READ: i64 = 1;
const RIGHTS_WRITE: i64 = 2;
const RIGHTS_CALL: i64 = 4;
const RIGHTS_ATTENUATE: i64 = 8;

/// Single global runtime state. One mutex guards all mutable tables; the lock
/// is always released before any I/O so runtime calls cannot deadlock.
static STATE: OnceLock<Mutex<Runtime>> = OnceLock::new();

// Bootstrap self-host allocation telemetry (enabled by the launcher when
// THEMIS_SELFHOST_ALLOC_STATS=1). These counters are diagnostic only.
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static ALLOC_LE64: AtomicU64 = AtomicU64::new(0);
static ALLOC_LE256: AtomicU64 = AtomicU64::new(0);
static ALLOC_LE1K: AtomicU64 = AtomicU64::new(0);
static ALLOC_LE4K: AtomicU64 = AtomicU64::new(0);
static ALLOC_LE64K: AtomicU64 = AtomicU64::new(0);
static ALLOC_BIG: AtomicU64 = AtomicU64::new(0);
static COUNT_LE64: AtomicU64 = AtomicU64::new(0);
static COUNT_LE256: AtomicU64 = AtomicU64::new(0);
static COUNT_LE1K: AtomicU64 = AtomicU64::new(0);
static COUNT_LE4K: AtomicU64 = AtomicU64::new(0);
static COUNT_LE64K: AtomicU64 = AtomicU64::new(0);
static COUNT_BIG: AtomicU64 = AtomicU64::new(0);
static ALLOC_REPORTED: AtomicBool = AtomicBool::new(false);

fn record_alloc(size: usize) {
    let bytes = size as u64;
    ALLOC_BYTES.fetch_add(bytes, Ordering::Relaxed);
    ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
    let (counter, count) = if size <= 64 {
        (&ALLOC_LE64, &COUNT_LE64)
    } else if size <= 256 {
        (&ALLOC_LE256, &COUNT_LE256)
    } else if size <= 1024 {
        (&ALLOC_LE1K, &COUNT_LE1K)
    } else if size <= 4096 {
        (&ALLOC_LE4K, &COUNT_LE4K)
    } else if size <= 65536 {
        (&ALLOC_LE64K, &COUNT_LE64K)
    } else {
        (&ALLOC_BIG, &COUNT_BIG)
    };
    counter.fetch_add(bytes, Ordering::Relaxed);
    count.fetch_add(1, Ordering::Relaxed);
}

fn maybe_report_alloc_stats() {
    let env = std::env::var("THEMIS_SELFHOST_ALLOC_STATS").unwrap_or_default();
    if env.is_empty() || env == "0" {
        return;
    }
    if ALLOC_REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    eprintln!(
        "selfhost-runtime: alloc_bytes={} alloc_count={} buckets_le64={}/{} le256={}/{} le1k={}/{} le4k={}/{} le64k={}/{} big={}/{}",
        ALLOC_BYTES.load(Ordering::Relaxed),
        ALLOC_COUNT.load(Ordering::Relaxed),
        ALLOC_LE64.load(Ordering::Relaxed),
        COUNT_LE64.load(Ordering::Relaxed),
        ALLOC_LE256.load(Ordering::Relaxed),
        COUNT_LE256.load(Ordering::Relaxed),
        ALLOC_LE1K.load(Ordering::Relaxed),
        COUNT_LE1K.load(Ordering::Relaxed),
        ALLOC_LE4K.load(Ordering::Relaxed),
        COUNT_LE4K.load(Ordering::Relaxed),
        ALLOC_LE64K.load(Ordering::Relaxed),
        COUNT_LE64K.load(Ordering::Relaxed),
        ALLOC_BIG.load(Ordering::Relaxed),
        COUNT_BIG.load(Ordering::Relaxed),
    );
}

/// Per-process monotonic clock baseline.
static MONO: OnceLock<Instant> = OnceLock::new();

struct Runtime {
    next_handle: i64,
    handles: HashMap<i64, HandleEntry>,
    scopes: HashMap<i64, ScopeData>,
    modules: HashMap<Vec<u8>, Vec<u8>>,
    current_meta: Option<Vec<u8>>,
    grants: Vec<GrantEntry>,
    process: Option<ProcessSnapshot>,
    terminate_requested: bool,
}

enum HandleEntry {
    Arena(ArenaData),
    Capability(CapabilityData),
    Task(TaskData),
    #[allow(dead_code)]
    File(FileData),
    #[allow(dead_code)]
    Dir(DirData),
    #[allow(dead_code)]
    DirEntry(EntryData),
    #[allow(dead_code)]
    Net(NetData),
    #[allow(dead_code)]
    HostBuf(HostBufData),
    /// File-backed buffered output sink for the self-hosted compiler emitter.
    /// Opened and closed by the bootstrap launcher; only the `selfhost.compiler`
    /// module is bound to the three output sink symbols.
    Output(OutputSink),
}

#[allow(dead_code)]
enum NetData {
    TcpListener {
        listener: std::net::TcpListener,
        port: u16,
    },
    TcpStream {
        stream: std::net::TcpStream,
    },
    UdpSocket {
        socket: std::net::UdpSocket,
    },
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    TlsStream {
        session: Arc<Mutex<crate::tls::TlsSession>>,
    },
}

/// A host-owned byte buffer addressed by a positive handle (ABI 0.5.0
/// host-buffer convention). `ptr` is an allocation from the allocator handle
/// `heap` of `cap` bytes carrying `len` live bytes (`0 <= len <= cap`).
struct HostBufData {
    ptr: i64,
    len: i64,
    cap: i64,
    heap: i64,
}

/// A file-backed buffered output sink. The writer is behind its own mutex so
/// appends never hold the global runtime lock while writing to disk.
struct OutputSink {
    writer: Arc<Mutex<BufWriter<File>>>,
}

const OUTPUT_SINK_BUFFER_BYTES: usize = 64 * 1024;

struct CapabilityData {
    rights: i64,
    class: Vec<u8>,
    audit: bool,
}

/// One root grant provisioned from the metadata `entry_grants` record.
/// `class`, `audit` and `rights` are stored with the grant record per ABI
/// 3.5 even though the lookup only keys on the symbol/boundary pair today.
#[allow(dead_code)]
struct GrantEntry {
    capability_symbol_id: Vec<u8>,
    boundary: Vec<u8>,
    class: Vec<u8>,
    audit: bool,
    rights: i64,
    handle: i64,
}

/// Argument and environment snapshot captured by `_themis_rt_process_init`.
#[allow(dead_code)]
struct ProcessSnapshot {
    args: Vec<Vec<u8>>,
    env: Vec<(Vec<u8>, Vec<u8>)>,
}

#[allow(dead_code)]
struct FileData {
    file: std::fs::File,
}

#[allow(dead_code)]
struct DirData {
    entries: Vec<EntryData>,
    cursor: usize,
}

#[allow(dead_code)]
#[derive(Clone)]
struct EntryData {
    kind: i64,
    size: i64,
    mtime_ns: i64,
    mode: i64,
    name_len: i64,
    name: Vec<u8>,
}

struct ArenaData {
    allocations: Vec<(usize, Layout)>,
}

struct TaskData {
    completion: Arc<TaskCompletion>,
}

/// Completion cell shared with a queued or running child job. The worker or
/// helping joiner that executes the body records its status once and wakes
/// every joiner; later joins read the recorded status without touching a
/// scheduler deque.
struct TaskCompletion {
    status: Mutex<Option<i64>>,
    ready: Condvar,
}

impl TaskCompletion {
    fn new() -> Self {
        TaskCompletion {
            status: Mutex::new(None),
            ready: Condvar::new(),
        }
    }

    /// Records the child status if no status has been recorded yet.
    fn finish(&self, status: i64) {
        let mut guard = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(status);
        }
        self.ready.notify_all();
    }

    /// Blocks until the child status is available.
    fn wait(&self) -> i64 {
        let mut guard = self.status.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(status) = *guard {
                return status;
            }
            guard = self.ready.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Non-blocking status query used by the scheduler's join helper loop.
    fn try_status(&self) -> Option<i64> {
        *self.status.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Default)]
struct ScopeData {
    cancelled: bool,
    /// Absolute monotonic deadline in nanoseconds, when the scope declares one.
    deadline_ns: Option<i64>,
    tasks: Vec<i64>,
}

/// Child entry point convention for `themis_rt_task_spawn`: a C-ABI function
/// taking the opaque `env_ptr` and returning the child status (0 success,
/// nonzero failure). The body runs on a pool worker or on a helping joiner
/// thread; `spawn` itself never executes it inline. The `C-unwind` entry ABI
/// is call-compatible with C/LLVM-generated Themis functions and lets a Rust
/// child panic be caught and reported as a failure status instead of aborting
/// the process.
pub(crate) type TaskEntry = unsafe extern "C-unwind" fn(i64) -> i64;

/// `themis_rt_task_join` status for an invalid or unknown handle.
const TASK_STATUS_INVALID: i64 = -1;

impl Runtime {
    fn new() -> Self {
        Runtime {
            next_handle: 1,
            handles: HashMap::new(),
            scopes: HashMap::new(),
            modules: HashMap::new(),
            current_meta: None,
            grants: Vec::new(),
            process: None,
            terminate_requested: false,
        }
    }

    fn alloc_handle(&mut self) -> i64 {
        // Runtime handle-table growth is a known runtime allocation: reserve
        // fallibly and fail fast cleanly (exit 70) rather than aborting on an
        // allocator failure. The small table itself is covered by the
        // overhead reserve; this is a safety net for extreme exhaustion.
        if self.handles.try_reserve(1).is_err() {
            resources::fail_fast_invalid("runtime handle table allocation failed");
        }
        let handle = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        handle
    }
}

fn state() -> MutexGuard<'static, Runtime> {
    let mutex = STATE.get_or_init(|| Mutex::new(Runtime::new()));
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Builds a byte slice from a raw pointer/length pair only when both are valid.
/// Returns `None` for negative lengths or null pointers with a non-zero length.
/// A zero length always yields an empty slice.
fn bytes_from_raw<'a>(ptr: i64, len: i64) -> Option<&'a [u8]> {
    if len < 0 {
        return None;
    }
    if len == 0 {
        return Some(&[]);
    }
    if ptr <= 0 {
        return None;
    }
    let len = usize::try_from(len).ok()?;
    Some(unsafe { std::slice::from_raw_parts(ptr as usize as *const u8, len) })
}

/// Validates an allocator alignment: power of two in 1..=8.
fn valid_align(align: i64) -> Option<usize> {
    if !(1..=8).contains(&align) || (align & (align - 1)) != 0 {
        return None;
    }
    Some(align as usize)
}

fn dealloc_arena(data: ArenaData) {
    for (ptr, layout) in data.allocations {
        unsafe { raw_dealloc(ptr as *mut u8, layout) };
    }
}

/// Drops every host-buffer handle backed by an allocation from `arena`.
/// `arena_destroy` and `finish_runtime` call this before the arena blocks are
/// freed (or with the arena cleanup) so a stale handle can never read freed
/// memory; `buf_len`/`buf_copy`/`buf_release` then return `-1` for it.
fn remove_host_bufs_for_heap(rt: &mut Runtime, arena: i64) -> usize {
    let handles: Vec<i64> = rt
        .handles
        .iter()
        .filter_map(|(handle, entry)| match entry {
            HandleEntry::HostBuf(data) if data.heap == arena => Some(*handle),
            _ => None,
        })
        .collect();
    for handle in &handles {
        rt.handles.remove(handle);
    }
    handles.len()
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.len() >= needle.len()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

/// Registers module metadata under `module_key`, returning `true` if the key
/// was new and `false` if it overwrote an existing entry.
pub fn register_module_meta(module_key: &[u8], meta: &[u8]) -> bool {
    let key = module_key.to_vec();
    let mut rt = state();
    let is_new = !rt.modules.contains_key(&key);
    rt.modules.insert(key, meta.to_vec());
    is_new
}

/// Looks up module metadata by key, returning an owned copy.
pub fn module_meta_lookup(module_key: &[u8]) -> Option<Vec<u8>> {
    let rt = state();
    rt.modules.get(module_key).cloned()
}

/// Clears the module metadata registry and the current module record for tests.
pub fn clear_module_registry_for_test() {
    let mut rt = state();
    rt.modules.clear();
    rt.current_meta = None;
}

/// `themis_rt_init`: registers the module's own `themis.module_meta.v1` bytes
/// as key and value in the module registry and records them as the current
/// module record used by `themis_rt_module_meta_self`/`_value`. Empty metadata
/// is a no-op success. Always returns 0; the extern wrapper rejects null
/// pointers with a positive length and negative lengths with 1.
pub fn init_runtime(meta: &[u8]) -> i32 {
    // The resource policy is read before any runtime allocation: an invalid
    // contract or a budget below the minimum terminates here with exit 2/70.
    resources::init();
    if !meta.is_empty() {
        let mut rt = state();
        let bytes = meta.to_vec();
        rt.modules.insert(bytes.clone(), bytes.clone());
        rt.current_meta = Some(bytes.clone());
        provision_entry_grants(&mut rt, &bytes);
    }
    0
}

/// Provisions root capability handles from the metadata `entry_grants` array.
///
/// Handles are allocated from the runtime handle table in record order, so
/// numbering is deterministic for a given process. The record is closed
/// `{capability_symbol_id, boundary, class, audit}`; entries that are not
/// objects or miss a string field are skipped. Known classes: `filesystem`
/// (attenuable, default rights read|write = 3), `network` (attenuable, default
/// rights read|write|call = 7) and `process_control` (non-attenuable root
/// grant, default rights 15, `audit` MUST be true or the grant is refused).
/// Unknown classes are not provisioned. A malformed record is a no-op and
/// never panics. Any previous grants and their capability handles are dropped
/// before the new record is read.
fn provision_entry_grants(rt: &mut Runtime, meta: &[u8]) {
    let previous: Vec<i64> = rt.grants.iter().map(|grant| grant.handle).collect();
    for handle in previous {
        rt.handles.remove(&handle);
    }
    rt.grants.clear();

    let record = match parse_meta_record(meta) {
        Some(record) => record,
        None => return,
    };
    let items = match object_get(&record, "entry_grants") {
        Some(JsonValue::Array(items)) => items,
        _ => return,
    };
    for item in items {
        let entries = match item {
            JsonValue::Object(entries) => entries,
            _ => continue,
        };
        let capability_symbol_id = match object_get(entries, "capability_symbol_id") {
            Some(JsonValue::String(bytes)) if !bytes.is_empty() => bytes.clone(),
            _ => continue,
        };
        let boundary = match object_get(entries, "boundary") {
            Some(JsonValue::String(bytes)) if !bytes.is_empty() => bytes.clone(),
            _ => continue,
        };
        let class = match object_get(entries, "class") {
            Some(JsonValue::String(bytes)) => bytes.clone(),
            _ => continue,
        };
        let audit = match object_get(entries, "audit") {
            Some(JsonValue::Bool(value)) => *value,
            _ => continue,
        };
        let (rights, non_attenuable) = match class.as_slice() {
            CAP_CLASS_FILESYSTEM => (RIGHTS_READ | RIGHTS_WRITE, false),
            CAP_CLASS_NETWORK => (RIGHTS_READ | RIGHTS_WRITE | RIGHTS_CALL, false),
            CAP_CLASS_PROCESS_CONTROL => (
                RIGHTS_READ | RIGHTS_WRITE | RIGHTS_CALL | RIGHTS_ATTENUATE,
                true,
            ),
            _ => continue,
        };
        if non_attenuable && !audit {
            continue;
        }
        let handle = rt.alloc_handle();
        rt.handles.insert(
            handle,
            HandleEntry::Capability(CapabilityData {
                rights,
                class: class.clone(),
                audit,
            }),
        );
        rt.grants.push(GrantEntry {
            capability_symbol_id,
            boundary,
            class,
            audit,
            rights,
            handle,
        });
    }
}

/// True when `cap` is a live capability of `class` carrying every bit of
/// `mask`, and (when `need_audit`) with the audit marker set.
#[allow(dead_code)]
fn cap_ok(rt: &Runtime, cap: i64, class: &[u8], mask: i64, need_audit: bool) -> bool {
    if mask < 0 {
        return false;
    }
    match rt.handles.get(&cap) {
        Some(HandleEntry::Capability(data)) => {
            data.class == class && (data.rights & mask) == mask && (!need_audit || data.audit)
        }
        _ => false,
    }
}

/// Returns the byte length of `bytes` and copies the whole value into
/// `(out_ptr, out_cap)` only when `out_ptr > 0` and `out_cap` fits the value.
/// No partial copies are made; an unsuitable buffer still returns the length.
#[allow(dead_code)]
fn copy_out_bytes(bytes: &[u8], out_ptr: i64, out_cap: i64) -> i64 {
    let len = match i64::try_from(bytes.len()) {
        Ok(len) => len,
        Err(_) => return 0,
    };
    if out_ptr > 0 && out_cap >= len && !bytes.is_empty() {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_ptr as usize as *mut u8, bytes.len());
        }
    }
    len
}

/// `themis_rt_fini`: releases every arena allocation and host-buffer
/// allocation, drops arena and host-buffer entries, closes and drops
/// generation-scoped file/directory/directory-entry/network handles, flushes
/// stdout/stderr, and returns `status & 0xFF`. Capabilities, tasks and module
/// metadata are preserved. Idempotent.
/// Opens a file-backed buffered output sink at `path`, truncating any existing
/// file. Returns a positive handle, or -1 when the path is empty/invalid or the
/// file cannot be created. The bootstrap launcher owns the path and lifecycle;
/// only the `selfhost.compiler` module is bound to the append primitive.
pub fn output_open_path(path: &[u8]) -> i64 {
    if path.is_empty() || path.contains(&0) {
        return -1;
    }
    let path = Path::new(OsStr::from_bytes(path));
    // Charge the fixed sink capacity before creating/truncating the file so a
    // refused open cannot destroy an existing output file.
    if !resources::try_charge(OUTPUT_SINK_BUFFER_BYTES as u64, true) {
        return -1;
    }
    let file = match OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
    {
        Ok(file) => file,
        Err(_) => {
            resources::release(OUTPUT_SINK_BUFFER_BYTES as u64);
            return -1;
        }
    };
    let sink = OutputSink {
        writer: Arc::new(Mutex::new(BufWriter::with_capacity(
            OUTPUT_SINK_BUFFER_BYTES,
            file,
        ))),
    };
    let mut rt = state();
    let handle = rt.alloc_handle();
    rt.handles.insert(handle, HandleEntry::Output(sink));
    handle
}

/// Appends `bytes` to the live output sink `handle`. Returns 0 on success and 1
/// for an unknown handle, a non-output handle, invalid bytes, or write failure.
pub fn output_append(handle: i64, bytes: &[u8]) -> i32 {
    resources::cpu_check_cached();
    let writer = {
        let rt = state();
        match rt.handles.get(&handle) {
            Some(HandleEntry::Output(sink)) => sink.writer.clone(),
            _ => return 1,
        }
    };
    let mut writer = match writer.lock() {
        Ok(guard) => guard,
        Err(_) => return 1,
    };
    match writer.write_all(bytes) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// Flushes and closes the output sink `handle`, removing it from the handle
/// table. Returns 0 on success and 1 for an unknown/non-output handle or a
/// flush failure.
pub fn output_close(handle: i64) -> i32 {
    maybe_report_alloc_stats();
    let sink = {
        let mut rt = state();
        match rt.handles.remove(&handle) {
            Some(HandleEntry::Output(sink)) => sink,
            Some(other) => {
                rt.handles.insert(handle, other);
                return 1;
            }
            None => return 1,
        }
    };
    resources::release(OUTPUT_SINK_BUFFER_BYTES as u64);
    let mut writer = match sink.writer.lock() {
        Ok(guard) => guard,
        Err(_) => return 1,
    };
    match writer.flush() {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// `themis_rt_output_open_path` (bootstrap self-host output sink): opens a
/// buffered file sink for `path` (`Text` convention: ptr, len).
#[no_mangle]
pub extern "C" fn themis_rt_output_open_path(ptr: i64, len: i64) -> i64 {
    match bytes_from_raw(ptr, len) {
        Some(bytes) => output_open_path(bytes),
        None => -1,
    }
}

/// `themis_rt_output_append` (bootstrap self-host output sink): appends `data`
/// (`Text` convention: ptr, len) to `handle`; returns 0 on success, 1 on error.
#[no_mangle]
pub extern "C" fn themis_rt_output_append(handle: i64, ptr: i64, len: i64) -> i32 {
    match bytes_from_raw(ptr, len) {
        Some(bytes) => output_append(handle, bytes),
        None => 1,
    }
}

/// `themis_rt_output_close` (bootstrap self-host output sink): flushes and
/// closes `handle`; returns 0 on success, 1 on error.
#[no_mangle]
pub extern "C" fn themis_rt_output_close(handle: i64) -> i32 {
    output_close(handle)
}

pub fn finish_runtime(status: i64) -> i32 {
    let mut released_buffers: Vec<HostBufData> = Vec::new();
    let mut output_sinks: Vec<OutputSink> = Vec::new();
    {
        let mut rt = state();
        let release_handles: Vec<i64> = rt
            .handles
            .iter()
            .filter_map(|(h, e)| match e {
                HandleEntry::Arena(_) => Some(*h),
                HandleEntry::File(_) => Some(*h),
                HandleEntry::Dir(_) => Some(*h),
                HandleEntry::DirEntry(_) => Some(*h),
                HandleEntry::Net(_) => Some(*h),
                HandleEntry::HostBuf(_) => Some(*h),
                HandleEntry::Output(_) => Some(*h),
                _ => None,
            })
            .collect();
        for handle in release_handles {
            match rt.handles.remove(&handle) {
                Some(HandleEntry::Arena(data)) => {
                    dealloc_arena(data);
                    resources::release_allocator(handle);
                }
                Some(HandleEntry::HostBuf(data)) => {
                    // Arena-owned host buffers are freed and credited by the
                    // arena cleanup in this same pass; only default-heap
                    // buffers are released per handle here.
                    if data.heap == 0 {
                        released_buffers.push(data);
                    }
                }
                Some(HandleEntry::Output(data)) => {
                    resources::release(OUTPUT_SINK_BUFFER_BYTES as u64);
                    output_sinks.push(data);
                }
                Some(HandleEntry::File(_))
                | Some(HandleEntry::Dir(_))
                | Some(HandleEntry::DirEntry(_))
                | Some(HandleEntry::Net(_)) => {
                    // Dropping the entry closes the underlying file
                    // descriptor or socket; directory data is in-memory only.
                }
                _ => {}
            }
        }
    }
    for data in released_buffers {
        rt_free(data.heap, data.ptr, data.cap, 1);
    }
    for sink in output_sinks {
        if let Ok(mut writer) = sink.writer.lock() {
            let _ = writer.flush();
        }
    }
    crate::scheduler::log_summary_if_enabled();
    if std::env::var("THEMIS_RT_STATS")
        .map(|value| value == "1")
        .unwrap_or(false)
    {
        let stats = host_buffer_stats();
        eprintln!(
            "themis-rt-stats: host_buf_allocations={} buf_copy_calls={} buf_copy_bytes={} direct_read_calls={} direct_read_bytes={}",
            stats.host_buf_allocations,
            stats.buf_copy_calls,
            stats.buf_copy_bytes,
            stats.direct_read_calls,
            stats.direct_read_bytes
        );
    }
    let _ = io::stdout().flush();
    let _ = io::stderr().flush();
    (status & 0xFF) as i32
}

/// `themis_rt_alloc`: the **implicit/generated** allocation path (ABI 0.6.0).
/// Allocates from the default heap (`allocator == 0`) or a live arena handle.
/// Returns a valid pointer or performs the implicit fail-fast: a clean
/// `themis-runtime: RES-E-MEMORY-QUOTA: ...` (or `RES-E-ALLOCATION-FAILED`)
/// diagnostic and exit 70. Generated code never receives 0. Explicit callers
/// use [`rt_alloc_checked`].
pub fn rt_alloc(allocator: i64, size: i64, align: i64) -> i64 {
    resources::cpu_check_cached();
    let align = match valid_align(align) {
        Some(a) => a,
        None => {
            resources::fail_fast_invalid("unsupported alignment (power of two in 1..=8 required)")
        }
    };
    if size <= 0 {
        resources::fail_fast_invalid("non-positive allocation size");
    }
    let size_usize = match usize::try_from(size) {
        Ok(s) => s,
        Err(_) => resources::fail_fast_invalid("allocation size does not fit usize"),
    };
    let layout = match Layout::from_size_align(size_usize, align) {
        Ok(l) => l,
        Err(_) => resources::fail_fast_invalid("allocation layout is invalid"),
    };
    let charge = size_usize as u64;
    if allocator == 0 {
        if !resources::try_charge(charge, false) {
            let snap = resources::snapshot();
            resources::fail_fast_memory(
                charge,
                snap.accounted_bytes,
                snap.capacity_bytes,
                snap.limit_bytes,
            );
        }
        let ptr = unsafe { raw_alloc(layout) };
        if ptr.is_null() {
            resources::release(charge);
            resources::fail_fast_invalid("OS allocation failed after the budget check");
        }
        resources::record(ptr as usize, size_usize, align, 0);
        record_alloc(size_usize);
        return ptr as usize as i64;
    }
    // Arena allocations are made under the runtime lock, as before, so an
    // arena cannot be destroyed between the liveness check and the allocation.
    let mut rt = state();
    let pointer = match rt.handles.get_mut(&allocator) {
        Some(HandleEntry::Arena(data)) => {
            if !resources::try_charge(charge, false) {
                // Process exit path; the diagnostic path takes no runtime lock.
                let snap = resources::snapshot();
                resources::fail_fast_memory(
                    charge,
                    snap.accounted_bytes,
                    snap.capacity_bytes,
                    snap.limit_bytes,
                );
            }
            let ptr = unsafe { raw_alloc(layout) };
            if ptr.is_null() {
                resources::release(charge);
                resources::fail_fast_invalid("OS allocation failed after the budget check");
            }
            data.allocations.push((ptr as usize, layout));
            // Record before releasing the handle lock so a concurrent
            // arena_destroy cannot credit the arena between push and record.
            resources::record(ptr as usize, size_usize, align, allocator);
            record_alloc(size_usize);
            ptr as usize as i64
        }
        _ => {
            drop(rt);
            resources::fail_fast_invalid("unknown or dead allocator handle");
        }
    };
    drop(rt);
    pointer
}

/// `themis_rt_alloc_checked`: the **explicit** allocation path (ABI 0.6.0).
/// Returns a positive pointer on success, or a negative closed status:
/// `-1` invalid arguments (non-positive size, unsupported alignment/layout),
/// `-2` quota refused or OS allocation failed, `-3` unknown or dead allocator
/// handle. `0` is never returned and the call never terminates the process.
pub fn rt_alloc_checked(allocator: i64, size: i64, align: i64) -> i64 {
    resources::cpu_check_cached();
    let align = match valid_align(align) {
        Some(a) => a,
        None => return resources::ALLOC_STATUS_INVALID,
    };
    if size <= 0 {
        return resources::ALLOC_STATUS_INVALID;
    }
    let size_usize = match usize::try_from(size) {
        Ok(s) => s,
        Err(_) => return resources::ALLOC_STATUS_INVALID,
    };
    let layout = match Layout::from_size_align(size_usize, align) {
        Ok(l) => l,
        Err(_) => return resources::ALLOC_STATUS_INVALID,
    };
    let charge = size_usize as u64;
    if allocator == 0 {
        if !resources::try_charge(charge, true) {
            return resources::ALLOC_STATUS_EXHAUSTED;
        }
        let ptr = unsafe { raw_alloc(layout) };
        if ptr.is_null() {
            resources::release(charge);
            return resources::ALLOC_STATUS_EXHAUSTED;
        }
        resources::record(ptr as usize, size_usize, align, 0);
        record_alloc(size_usize);
        return ptr as usize as i64;
    }
    let mut rt = state();
    let pointer = match rt.handles.get_mut(&allocator) {
        Some(HandleEntry::Arena(data)) => {
            if !resources::try_charge(charge, true) {
                return resources::ALLOC_STATUS_EXHAUSTED;
            }
            let ptr = unsafe { raw_alloc(layout) };
            if ptr.is_null() {
                resources::release(charge);
                return resources::ALLOC_STATUS_EXHAUSTED;
            }
            data.allocations.push((ptr as usize, layout));
            // Ledger the block while the handle lock is held so arena_destroy
            // cannot miss it and credit the arena without this allocation.
            resources::record(ptr as usize, size_usize, align, allocator);
            record_alloc(size_usize);
            ptr as usize as i64
        }
        _ => return resources::ALLOC_STATUS_DEAD_ALLOCATOR,
    };
    drop(rt);
    pointer
}

/// `themis_rt_free`: frees default-heap memory when `allocator == 0`. Arena
/// allocations are released wholesale at arena destroy, so this is a no-op for
/// arena and unknown handles. Invalid pointer, size or alignment is a no-op.
/// The recorded ledger entry supplies the exact size/alignment and credits the
/// quota; the caller's size/alignment arguments are accepted for ABI
/// compatibility.
pub fn rt_free(allocator: i64, ptr: i64, _size: i64, _align: i64) {
    if ptr == 0 || allocator != 0 {
        return;
    }
    let Some(record) = resources::take(ptr as usize) else {
        return;
    };
    if record.allocator != 0 {
        // A default-heap free never releases an arena-owned block: put the
        // entry back for arena destroy and leave the block alone.
        resources::record(ptr as usize, record.size, record.align, record.allocator);
        return;
    }
    let layout = match Layout::from_size_align(record.size, record.align) {
        Ok(layout) => layout,
        Err(_) => return,
    };
    unsafe { raw_dealloc(ptr as usize as *mut u8, layout) };
    resources::release(record.size as u64);
}

/// `themis_rt_arena_create`: creates an arena handle for scope 1 (region) or
/// 2 (generation). Any other scope returns 0. `size_hint` is ignored.
pub fn arena_create(scope: i64, size_hint: i64) -> i64 {
    let _ = size_hint;
    match scope {
        1 | 2 => {}
        _ => return 0,
    }
    let mut rt = state();
    let handle = rt.alloc_handle();
    rt.handles.insert(
        handle,
        HandleEntry::Arena(ArenaData {
            allocations: Vec::new(),
        }),
    );
    handle
}

/// `themis_rt_arena_destroy`: invalidates every host-buffer handle whose
/// allocation belongs to the arena, deallocates every allocation recorded in
/// the live arena and removes it. Non-arena or unknown handles are a safe
/// no-op. A host buffer still live at destroy becomes unknown (`-1` for
/// `buf_len`/`buf_copy`/`buf_release`) and is never read after its block is
/// freed.
pub fn arena_destroy(handle: i64) {
    let mut rt = state();
    if !matches!(rt.handles.get(&handle), Some(HandleEntry::Arena(_))) {
        return;
    }
    if let Some(HandleEntry::Arena(data)) = rt.handles.remove(&handle) {
        // Invalidate every host-buffer handle backed by this arena before
        // freeing the arena blocks, so a later buf_len/buf_copy/buf_release
        // cannot touch freed memory.
        let _ = remove_host_bufs_for_heap(&mut rt, handle);
        dealloc_arena(data);
        resources::release_allocator(handle);
    }
}

/// Registers a capability handle with the given rights bitmask. Generic
/// capabilities registered through this API carry class `filesystem` (the
/// default attenuable class); provisioned grants use `init_runtime`.
pub fn register_capability(rights: i64) -> i64 {
    register_capability_with_class(rights, CAP_CLASS_FILESYSTEM, false)
}

/// Registers a capability handle with an explicit class and audit marker.
pub fn register_capability_with_class(rights: i64, class: &[u8], audit: bool) -> i64 {
    let mut rt = state();
    let handle = rt.alloc_handle();
    rt.handles.insert(
        handle,
        HandleEntry::Capability(CapabilityData {
            rights,
            class: class.to_vec(),
            audit,
        }),
    );
    handle
}

/// Releases a capability handle, returning `true` if it existed and removed.
pub fn release_capability(handle: i64) -> bool {
    let mut rt = state();
    if matches!(rt.handles.get(&handle), Some(HandleEntry::Capability(_))) {
        rt.handles.remove(&handle);
        true
    } else {
        false
    }
}

/// `themis_rt_capability_check`: returns 1 iff `handle` is a live capability
/// whose rights contain all bits of `rights_mask` (and `rights_mask >= 0`).
pub fn capability_check(handle: i64, rights_mask: i64) -> i32 {
    if rights_mask < 0 {
        return 0;
    }
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Capability(data)) if (data.rights & rights_mask) == rights_mask => 1,
        _ => 0,
    }
}

/// `themis_rt_capability_class`: closed class tag of a live capability handle,
/// or -1 when the handle is not a live capability. The tag set matches the
/// closed policy class tags of `std.agent.tool`/`std.agent.policy`: 0 generic
/// default (any class outside the named set), 1 filesystem, 2 network,
/// 3 process_control, 4 ffi, 5 device.
pub fn capability_class(handle: i64) -> i64 {
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Capability(data)) => match data.class.as_slice() {
            CAP_CLASS_FILESYSTEM => 1,
            CAP_CLASS_NETWORK => 2,
            CAP_CLASS_PROCESS_CONTROL => 3,
            b"ffi" => 4,
            b"device" => 5,
            _ => 0,
        },
        _ => -1,
    }
}

/// `themis_rt_capability_derive`: narrow a live capability handle to the
/// requested rights mask. Returns a fresh positive handle of the same class
/// and audit marker, or 0 when the parent is not a live capability, the
/// requested mask is empty or carries bits outside the closed rights set
/// (read 1, write 2, call 4, attenuate 8), the parent class is non-attenuable
/// (`process_control`, `ffi`, `device`), or the parent does not hold every
/// requested right (widening is refused; fail closed). The parent handle stays
/// live (the source linear rule consumes the parent binding).
pub fn capability_derive(parent: i64, rights_mask: i64) -> i64 {
    const ALL_RIGHTS: i64 = RIGHTS_READ | RIGHTS_WRITE | RIGHTS_CALL | RIGHTS_ATTENUATE;
    if rights_mask <= 0 || (rights_mask & !ALL_RIGHTS) != 0 {
        return 0;
    }
    let mut rt = state();
    let (class, audit, parent_rights) = match rt.handles.get(&parent) {
        Some(HandleEntry::Capability(data)) => {
            let class = data.class.as_slice();
            if class == CAP_CLASS_PROCESS_CONTROL || class == b"ffi" || class == b"device" {
                return 0;
            }
            (data.class.clone(), data.audit, data.rights)
        }
        _ => return 0,
    };
    if parent_rights < 0 || (parent_rights & rights_mask) != rights_mask {
        return 0;
    }
    let handle = rt.alloc_handle();
    rt.handles.insert(
        handle,
        HandleEntry::Capability(CapabilityData {
            rights: rights_mask,
            class,
            audit,
        }),
    );
    handle
}

/// `themis_rt_capability_revoke`: marks a live capability handle dead by
/// removing it from the host handle table. Returns 0 when the handle was a
/// live capability and is now revoked, and 1 when it is 0, unknown or not a
/// capability. A revoked handle fails `capability_check`, `capability_class`
/// (-1), every capability-gated host operation and `capability_grant` lookup
/// for a root grant.
pub fn capability_revoke(handle: i64) -> i32 {
    let mut rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Capability(_)) => {
            rt.handles.remove(&handle);
            0
        }
        _ => 1,
    }
}

/// `themis_rt_capability_grant`: returns the provisioned handle for the exact
/// `(capability_symbol_id, boundary)` pair from the metadata `entry_grants`
/// record, or 0 when not provisioned. Non-macOS stub returns 0.
pub fn capability_grant(capability_symbol_id: &[u8], boundary: &[u8]) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        let rt = state();
        match rt.grants.iter().find(|grant| {
            grant.capability_symbol_id == capability_symbol_id && grant.boundary == boundary
        }) {
            Some(grant) if rt.handles.contains_key(&grant.handle) => grant.handle,
            _ => 0,
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (capability_symbol_id, boundary);
        0
    }
}

/// Formats the panic record line: `themis-runtime-check: <record>\n`.
pub fn panic_line(record: &[u8]) -> Vec<u8> {
    let mut line = Vec::with_capacity(b"themis-runtime-check: ".len() + record.len() + 1);
    line.extend_from_slice(b"themis-runtime-check: ");
    line.extend_from_slice(record);
    line.push(b'\n');
    line
}

/// Returns true when the record requests trap failure behavior
/// (`failure_behavior=trap;`).
pub fn panic_is_trap(record: &[u8]) -> bool {
    contains_subslice(record, b"failure_behavior=trap;")
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn abort_with_trap() -> ! {
    unsafe {
        std::arch::asm!("brk #0");
    }
    std::process::abort()
}

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
fn abort_with_trap() -> ! {
    std::process::abort()
}

/// Writes the panic line to stderr, flushes, and terminates the process. On
/// aarch64 macOS records requesting trap behavior execute `brk #0` before the
/// abort fallback; this keeps ABI trap semantics until the wiring card replaces
/// the C stub in themis-llvm.
pub fn runtime_panic(record: &[u8]) -> ! {
    let line = panic_line(record);
    {
        let mut err = io::stderr().lock();
        let _ = err.write_all(&line);
        let _ = err.flush();
    }
    if panic_is_trap(record) {
        abort_with_trap()
    } else {
        std::process::abort()
    }
}

/// `themis_rt_clock_monotonic`: nanoseconds since the process baseline,
/// saturated to `i64::MAX`. Nondecreasing across calls.
pub fn clock_monotonic() -> i64 {
    let start = MONO.get_or_init(Instant::now);
    let nanos = start.elapsed().as_nanos();
    nanos.min(i64::MAX as u128) as i64
}

/// `themis_rt_clock_wall`: nanoseconds since the Unix epoch, saturated to
/// `i64::MAX`. Returns 0 if the system clock is before the epoch.
pub fn clock_wall() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_nanos().min(i64::MAX as u128) as i64,
        Err(_) => 0,
    }
}

/// Writes one log record (`payload` followed by `\n`) to any writer.
pub fn write_log_line<W: Write>(w: &mut W, payload: &[u8]) -> io::Result<()> {
    w.write_all(payload)?;
    w.write_all(b"\n")?;
    Ok(())
}

/// Writes a log record to stderr. `sink` must be 0 (the only registered sink);
/// `severity` is accepted for any value and not interpreted in this card.
/// Returns 0 on success and 1 for an unsupported sink.
pub fn log_write_record(sink: i64, severity: i64, payload: &[u8]) -> i32 {
    let _ = severity;
    if sink != 0 {
        return 1;
    }
    let mut err = io::stderr().lock();
    let _ = write_log_line(&mut err, payload);
    let _ = err.flush();
    0
}

/// `themis_rt_task_spawn`: submits one child task body to the bounded worker
/// pool under a positive task scope, auto-creating the scope. `fn_ptr` is a
/// C-ABI code pointer with signature `(env_ptr: i64) -> i64` (the child
/// returns 0 on success and a nonzero failure status); `env_ptr` is passed to
/// the body unchanged. Returns the positive task handle immediately, or 0 on
/// refusal: non-positive scope, already-cancelled scope, non-positive
/// `fn_ptr` (ABI UB-10; valid code addresses are positive), a full queue or
/// memory admission budget, or a pool with no started worker. The child body
/// runs on a pool worker or on a joining thread that helps while waiting; it
/// is not executed inline by `task_spawn`. Cancellation is cooperative
/// through `task_checkpoint` and does not preempt a running or queued child.
pub fn task_spawn(scope: i64, fn_ptr: i64, env_ptr: i64) -> i64 {
    if scope <= 0 || fn_ptr <= 0 {
        return 0;
    }
    resources::cpu_checkpoint();
    let mut rt = state();
    if rt.scopes.get(&scope).is_some_and(|s| s.cancelled) {
        return 0;
    }
    let handle = rt.alloc_handle();
    let completion = Arc::new(TaskCompletion::new());
    // The ABI fixes `fn` as an 8-byte code pointer; `fn_ptr` is nonzero here.
    let entry: TaskEntry = unsafe { std::mem::transmute(fn_ptr as usize as *const ()) };
    if scheduler::submit(handle, entry, env_ptr, Arc::clone(&completion)).is_err() {
        return 0;
    }
    let scope_data = rt.scopes.entry(scope).or_default();
    scope_data.tasks.push(handle);
    rt.handles
        .insert(handle, HandleEntry::Task(TaskData { completion }));
    handle
}

/// `themis_rt_task_join`: waits for a child task to finish and returns its
/// status. Status convention: 0 success; a nonzero child status is propagated
/// unchanged; -1 for an invalid or unknown handle; -2 when the child body
/// panicked. Idempotent and safe for concurrent joiners: the status lives in
/// the shared completion cell, and a joining worker or helper executes queued
/// jobs (target-first) while it waits so nested spawn/join cannot exhaust the
/// pool. The runtime `STATE` lock is never held while waiting.
pub fn task_join(handle: i64) -> i64 {
    let completion = {
        let rt = state();
        match rt.handles.get(&handle) {
            Some(HandleEntry::Task(task)) => Arc::clone(&task.completion),
            _ => return TASK_STATUS_INVALID,
        }
    };
    resources::cpu_checkpoint();
    scheduler::join(handle, &completion)
}

/// `themis_rt_task_cancel`: cancels a positive task scope, auto-creating it.
/// Returns 0 on success and 1 for a non-positive scope. Idempotent.
pub fn task_cancel(scope: i64) -> i32 {
    if scope <= 0 {
        return 1;
    }
    resources::cpu_checkpoint();
    let mut rt = state();
    let scope_data = rt.scopes.entry(scope).or_default();
    scope_data.cancelled = true;
    0
}

/// `themis_rt_task_set_deadline`: sets the absolute monotonic deadline (in
/// nanoseconds, the same basis as `themis_rt_clock_monotonic`) of a positive
/// task scope, auto-creating the scope like [`task_cancel`]. Returns 0 on
/// success, 1 for a non-positive scope or a negative deadline. Replaces any
/// earlier deadline of the scope.
pub fn task_set_deadline(scope: i64, deadline_ns: i64) -> i32 {
    if scope <= 0 || deadline_ns < 0 {
        return 1;
    }
    resources::cpu_checkpoint();
    let mut rt = state();
    let scope_data = rt.scopes.entry(scope).or_default();
    scope_data.deadline_ns = Some(deadline_ns);
    0
}

/// `themis_rt_task_checkpoint`: cancellation and deadline checkpoint for a
/// positive scope. Returns 1 when the scope's cancel token is cancelled
/// (cancellation takes precedence over the deadline), 2 when a deadline was
/// set and the monotonic clock has reached or passed it, and 0 otherwise.
/// Non-positive and unknown scopes return 0.
pub fn task_checkpoint(scope: i64) -> i32 {
    if scope <= 0 {
        return 0;
    }
    resources::cpu_checkpoint();
    let now = clock_monotonic();
    let rt = state();
    match rt.scopes.get(&scope) {
        Some(s) if s.cancelled => 1,
        Some(s) => match s.deadline_ns {
            Some(deadline_ns) if now >= deadline_ns => 2,
            _ => 0,
        },
        None => 0,
    }
}

/// FNV-1a-64 hash of `bytes` (offset basis `0xcbf29ce484222325`, prime
/// `0x100000001b3`).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Minimal zero-dependency JSON value used by the module metadata field reader.
/// Only the record keys the runtime needs are interpreted; everything else is
/// parsed and skipped so nested duplicate key names cannot spoof top-level ones.
enum JsonValue {
    Null,
    Bool(bool),
    Number,
    String(Vec<u8>),
    Array(Vec<JsonValue>),
    Object(Vec<(Vec<u8>, JsonValue)>),
}

const MAX_JSON_DEPTH: usize = 64;

struct JsonReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonReader<'a> {
    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn expect_byte(&mut self, byte: u8) -> Option<()> {
        if self.bytes.get(self.pos) == Some(&byte) {
            self.pos += 1;
            Some(())
        } else {
            None
        }
    }

    fn parse_literal(&mut self, word: &[u8]) -> Option<()> {
        if self.bytes.get(self.pos..self.pos + word.len())? == word {
            self.pos += word.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let mut value: u16 = 0;
        for offset in 0..4 {
            let byte = self.bytes[self.pos + offset];
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return None,
            };
            value = (value << 4) | u16::from(digit);
        }
        self.pos += 4;
        Some(value)
    }

    fn parse_string(&mut self) -> Option<Vec<u8>> {
        self.expect_byte(b'"')?;
        let mut out = Vec::new();
        loop {
            let byte = *self.bytes.get(self.pos)?;
            self.pos += 1;
            match byte {
                b'"' => return Some(out),
                b'\\' => {
                    let escape = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match escape {
                        b'"' | b'\\' | b'/' => out.push(escape),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let high = self.parse_hex4()?;
                            let scalar = if (0xD800..=0xDBFF).contains(&high) {
                                if *self.bytes.get(self.pos)? != b'\\' {
                                    return None;
                                }
                                self.pos += 1;
                                if *self.bytes.get(self.pos)? != b'u' {
                                    return None;
                                }
                                self.pos += 1;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return None;
                                }
                                0x10000
                                    + (((u32::from(high) - 0xD800) << 10)
                                        | (u32::from(low) - 0xDC00))
                            } else if (0xDC00..=0xDFFF).contains(&high) {
                                return None;
                            } else {
                                u32::from(high)
                            };
                            let ch = char::from_u32(scalar)?;
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return None,
                    }
                }
                b if b < 0x20 => return None,
                b => out.push(b),
            }
        }
    }

    fn skip_number(&mut self) -> Option<()> {
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        let int_start = self.pos;
        while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == int_start {
            return None;
        }
        if self.bytes[int_start] == b'0' && self.pos - int_start > 1 {
            return None;
        }
        if self.bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return None;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return None;
            }
        }
        Some(())
    }

    fn parse_array(&mut self, depth: usize) -> Option<JsonValue> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth + 1)?);
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(JsonValue::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<JsonValue> {
        self.expect_byte(b'{')?;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            let value = self.parse_value(depth + 1)?;
            entries.push((key, value));
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(JsonValue::Object(entries));
                }
                _ => return None,
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<JsonValue> {
        if depth > MAX_JSON_DEPTH {
            return None;
        }
        self.skip_ws();
        match *self.bytes.get(self.pos)? {
            b'n' => {
                self.parse_literal(b"null")?;
                Some(JsonValue::Null)
            }
            b't' => {
                self.parse_literal(b"true")?;
                Some(JsonValue::Bool(true))
            }
            b'f' => {
                self.parse_literal(b"false")?;
                Some(JsonValue::Bool(false))
            }
            b'"' => Some(JsonValue::String(self.parse_string()?)),
            b'[' => self.parse_array(depth),
            b'{' => self.parse_object(depth),
            b'-' | b'0'..=b'9' => {
                self.skip_number()?;
                Some(JsonValue::Number)
            }
            _ => None,
        }
    }
}

fn parse_meta_record(meta: &[u8]) -> Option<Vec<(Vec<u8>, JsonValue)>> {
    let mut reader = JsonReader {
        bytes: meta,
        pos: 0,
    };
    let value = reader.parse_value(0)?;
    reader.skip_ws();
    if reader.pos != meta.len() {
        return None;
    }
    match value {
        JsonValue::Object(entries) => Some(entries),
        _ => None,
    }
}

fn object_get<'a>(entries: &'a [(Vec<u8>, JsonValue)], key: &str) -> Option<&'a JsonValue> {
    entries
        .iter()
        .find(|(name, _)| name.as_slice() == key.as_bytes())
        .map(|(_, value)| value)
}

fn meta_string_hash(record: &[(Vec<u8>, JsonValue)], key: &str) -> i64 {
    match object_get(record, key) {
        Some(JsonValue::String(bytes)) => fnv1a64(bytes) as i64,
        _ => -1,
    }
}

fn meta_export_count(record: &[(Vec<u8>, JsonValue)]) -> i64 {
    let export_table = match object_get(record, "export_table") {
        Some(JsonValue::Object(entries)) => entries,
        _ => return -1,
    };
    match object_get(export_table, "exports") {
        Some(JsonValue::Array(items)) => i64::try_from(items.len()).unwrap_or(-1),
        _ => -1,
    }
}

/// `themis_rt_module_meta_self`: copies the `themis.module_meta.v1` bytes
/// registered by the most recent `themis_rt_init` call into `out_ptr`. Copies
/// only when the whole record fits in `out_cap`; returns the byte length, or 0
/// when no module is registered, `out_ptr` is 0, or `out_cap` is too small.
/// Intentionally skipped in this card: no validation of the registered bytes
/// (init may register any non-empty record) and no partial copies.
pub fn module_meta_self(out_ptr: i64, out_cap: i64) -> i64 {
    let meta = {
        let rt = state();
        match &rt.current_meta {
            Some(meta) => meta.clone(),
            None => return 0,
        }
    };
    let meta_len = match i64::try_from(meta.len()) {
        Ok(len) => len,
        Err(_) => return 0,
    };
    if out_ptr <= 0 || out_cap < meta_len {
        return 0;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(meta.as_ptr(), out_ptr as usize as *mut u8, meta.len());
    }
    meta_len
}

/// `themis_rt_module_meta_value`: scalar field accessor of the registered
/// module's metadata record: 1 = FNV-1a-64 of the UTF-8 `module_id`, 2 = FNV-1a-64
/// of the UTF-8 `generation_id`, 3 = `export_table.exports` length, 4 = metadata
/// record byte length; -1 for an unknown field, when no module is registered,
/// or when the record does not carry the requested field. Malformed metadata
/// never panics: a non-object or truncated record yields -1.
pub fn module_meta_value(field: i64) -> i64 {
    let meta = {
        let rt = state();
        match &rt.current_meta {
            Some(meta) => meta.clone(),
            None => return -1,
        }
    };
    match field {
        1 | 2 | 3 => match parse_meta_record(&meta) {
            Some(record) => match field {
                1 => meta_string_hash(&record, "module_id"),
                2 => meta_string_hash(&record, "generation_id"),
                _ => meta_export_count(&record),
            },
            None => -1,
        },
        4 => i64::try_from(meta.len()).unwrap_or(-1),
        _ => -1,
    }
}

/// `themis_rt_init` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_init(meta_ptr: i64, meta_len: i64) -> i32 {
    if meta_len < 0 {
        return 1;
    }
    if meta_len == 0 {
        return init_runtime(&[]);
    }
    match bytes_from_raw(meta_ptr, meta_len) {
        Some(bytes) => init_runtime(bytes),
        None => 1,
    }
}

/// `themis_rt_fini` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fini(status: i64) -> i32 {
    finish_runtime(status)
}

/// `themis_rt_alloc` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_alloc(allocator: i64, size: i64, align: i64) -> i64 {
    rt_alloc(allocator, size, align)
}

/// `themis_rt_alloc_checked` wrapper (ABI 0.6.0 explicit checked allocation).
#[no_mangle]
pub extern "C" fn themis_rt_alloc_checked(allocator: i64, size: i64, align: i64) -> i64 {
    rt_alloc_checked(allocator, size, align)
}

/// `themis_rt_free` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_free(allocator: i64, ptr: i64, size: i64, align: i64) {
    rt_free(allocator, ptr, size, align)
}

/// `themis_rt_arena_create` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_arena_create(scope: i64, size_hint: i64) -> i64 {
    arena_create(scope, size_hint)
}

/// `themis_rt_arena_destroy` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_arena_destroy(handle: i64) {
    arena_destroy(handle)
}

/// `themis_rt_capability_check` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_capability_check(handle: i64, rights_mask: i64) -> i32 {
    capability_check(handle, rights_mask)
}

/// `themis_rt_capability_class` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_capability_class(handle: i64) -> i64 {
    capability_class(handle)
}

/// `themis_rt_capability_derive` wrapper (TIR `capability_derive`).
#[no_mangle]
pub extern "C" fn themis_rt_capability_derive(parent: i64, rights_mask: i64) -> i64 {
    capability_derive(parent, rights_mask)
}

/// `themis_rt_capability_revoke` wrapper (TIR `capability_revoke`).
#[no_mangle]
pub extern "C" fn themis_rt_capability_revoke(handle: i64) -> i32 {
    capability_revoke(handle)
}

/// `themis_rt_panic` wrapper (aborts; never returns).
#[no_mangle]
pub extern "C" fn themis_rt_panic(record_ptr: i64, record_len: i64) {
    let record: &[u8] = if record_ptr != 0 && record_len > 0 {
        match bytes_from_raw(record_ptr, record_len) {
            Some(bytes) => bytes,
            None => &[],
        }
    } else {
        &[]
    };
    runtime_panic(record)
}

/// `themis_rt_clock_monotonic` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_clock_monotonic() -> i64 {
    clock_monotonic()
}

/// `themis_rt_clock_wall` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_clock_wall() -> i64 {
    clock_wall()
}

/// `themis_rt_log_write` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_log_write(sink: i64, severity: i64, ptr: i64, len: i64) -> i32 {
    if sink != 0 {
        return 1;
    }
    let payload = match bytes_from_raw(ptr, len) {
        Some(bytes) => bytes,
        None => return 1,
    };
    log_write_record(sink, severity, payload)
}

/// `themis_rt_task_spawn` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_task_spawn(scope: i64, fn_ptr: i64, env_ptr: i64) -> i64 {
    task_spawn(scope, fn_ptr, env_ptr)
}

/// `themis_rt_task_join` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_task_join(handle: i64) -> i64 {
    task_join(handle)
}

/// `themis_rt_task_cancel` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_task_cancel(scope: i64) -> i32 {
    task_cancel(scope)
}

/// `themis_rt_task_checkpoint` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_task_checkpoint(scope: i64) -> i32 {
    task_checkpoint(scope)
}

/// `themis_rt_task_set_deadline` wrapper (ABI 0.5.0 task deadline setter).
#[no_mangle]
pub extern "C" fn themis_rt_task_set_deadline(scope: i64, deadline_ns: i64) -> i32 {
    task_set_deadline(scope, deadline_ns)
}

/// `themis_rt_module_meta` wrapper. Copies metadata into `out_ptr` only when
/// the whole value fits in `out_cap`; no partial copies are made. Returns the
/// metadata length or 0 when unknown or when the output buffer is unsuitable.
#[no_mangle]
pub extern "C" fn themis_rt_module_meta(
    module_ptr: i64,
    module_len: i64,
    out_ptr: i64,
    out_cap: i64,
) -> i64 {
    if module_len <= 0 || module_ptr == 0 {
        return 0;
    }
    let key = match bytes_from_raw(module_ptr, module_len) {
        Some(bytes) => bytes,
        None => return 0,
    };
    let meta = match module_meta_lookup(key) {
        Some(meta) => meta,
        None => return 0,
    };
    let meta_len = match i64::try_from(meta.len()) {
        Ok(len) => len,
        Err(_) => return 0,
    };
    if out_ptr == 0 || out_cap < meta_len {
        return 0;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(meta.as_ptr(), out_ptr as usize as *mut u8, meta.len());
    }
    meta_len
}

/// `themis_rt_module_meta_self` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_module_meta_self(out_ptr: i64, out_cap: i64) -> i64 {
    module_meta_self(out_ptr, out_cap)
}

/// `themis_rt_module_meta_value` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_module_meta_value(field: i64) -> i64 {
    module_meta_value(field)
}

// --- WP-23 symbols (ABI 0.3.0 section 3.4) ---------------------------------
//
// Every public Rust API function below dispatches to the macOS `std`
// implementation inside `mod macos` and falls back to the portable refusal
// stubs on other targets so the ubuntu CI still builds and tests.

/// `themis_rt_fs_open`. On non-macOS targets returns `-4`.
pub fn fs_open(cap: i64, path: &[u8], flags: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_open(cap, path, flags)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, path, flags);
        -4
    }
}

/// `themis_rt_fs_read`: direct-into file read with a closed
/// `1..=1_048_576` byte capacity bound; zero, negative or larger lengths and a
/// non-positive buffer pointer are rejected with `-4` before any read (no
/// partial read). On non-macOS targets returns `-4`.
pub fn fs_read(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    let result = {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            macos::fs_read(cap, handle, buf_ptr, buf_len)
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            let _ = (cap, handle, buf_ptr, buf_len);
            -4
        }
    };
    record_direct_read(result);
    result
}

/// `themis_rt_fs_write`. On non-macOS targets returns `-4`.
pub fn fs_write(cap: i64, handle: i64, buf: &[u8]) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_write(cap, handle, buf)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, buf);
        -4
    }
}

/// `themis_rt_fs_seek`. On non-macOS targets returns `-4`.
pub fn fs_seek(cap: i64, handle: i64, offset: i64, whence: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_seek(cap, handle, offset, whence)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, offset, whence);
        -4
    }
}

/// `themis_rt_fs_stat`. On non-macOS targets returns `-4`.
pub fn fs_stat(cap: i64, handle: i64, selector: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_stat(cap, handle, selector)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, selector);
        -4
    }
}

/// `themis_rt_fs_close`. On non-macOS targets returns `-4`.
pub fn fs_close(cap: i64, handle: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_close(cap, handle)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle);
        -4
    }
}

/// `themis_rt_fs_dir_open`. On non-macOS targets returns `-4`.
pub fn fs_dir_open(cap: i64, path: &[u8]) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_dir_open(cap, path)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, path);
        -4
    }
}

/// `themis_rt_fs_dir_next`. On non-macOS targets returns `-4`.
pub fn fs_dir_next(cap: i64, handle: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_dir_next(cap, handle)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle);
        -4
    }
}

/// `themis_rt_fs_dir_create`. On non-macOS targets returns `-4`.
pub fn fs_dir_create(cap: i64, path: &[u8]) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_dir_create(cap, path)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, path);
        -4
    }
}

/// `themis_rt_fs_dir_remove`. On non-macOS targets returns `-4`.
pub fn fs_dir_remove(cap: i64, path: &[u8], mode: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_dir_remove(cap, path, mode)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, path, mode);
        -4
    }
}

/// `themis_rt_process_init`. Non-macOS stub accepts and stores nothing and
/// returns 0.
pub fn process_init(argc: i64, argv: i64) -> i32 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::process_init(argc, argv)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (argc, argv);
        // Targets without the macOS process snapshot still recognize the
        // runtime flags so `--themis-runtime-*` configuration behaves alike.
        let args: Vec<Vec<u8>> = std::env::args_os()
            .map(|arg| arg.as_bytes().to_vec())
            .collect();
        let _ = scheduler::record_argv_flags(&args);
        0
    }
}

/// `themis_rt_process_arg_count`. On non-macOS targets returns `-4`.
pub fn process_arg_count(cap: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::process_arg_count(cap)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = cap;
        -4
    }
}

/// `themis_rt_process_args`. On non-macOS targets returns `-4`.
pub fn process_args(cap: i64, index: i64, out_ptr: i64, out_cap: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::process_args(cap, index, out_ptr, out_cap)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, index, out_ptr, out_cap);
        -4
    }
}

/// `themis_rt_process_env`. On non-macOS targets returns `-4`.
pub fn process_env(cap: i64, name: &[u8], out_ptr: i64, out_cap: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::process_env(cap, name, out_ptr, out_cap)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, name, out_ptr, out_cap);
        -4
    }
}

/// `themis_rt_process_identity`. On non-macOS targets returns `-4`.
pub fn process_identity(cap: i64, selector: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::process_identity(cap, selector)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, selector);
        -4
    }
}

/// `themis_rt_process_terminate`. On macOS records the self termination
/// request and delivers `SIGTERM` to the calling process; on non-macOS targets
/// returns `-4`.
pub fn process_terminate(cap: i64, target: i64, signal: i64) -> i32 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::process_terminate(cap, target, signal)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, target, signal);
        -4
    }
}

/// `themis_rt_random`. On non-macOS targets returns `-1` (CRY-04).
pub fn random_fill(source: i64, ptr: i64, len: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::random_fill(source, ptr, len)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (source, ptr, len);
        -1
    }
}

/// True when a self termination request has been recorded since the last
/// `process_init`. The macOS host also delivers `SIGTERM` to the calling
/// process when the request is accepted.
pub fn termination_requested() -> bool {
    state().terminate_requested
}

/// `themis_rt_fs_open` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_open(cap: i64, path_ptr: i64, path_len: i64, flags: i64) -> i64 {
    match bytes_from_raw(path_ptr, path_len) {
        Some(path) => fs_open(cap, path, flags),
        None => -1,
    }
}

/// `themis_rt_fs_read` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_read(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    fs_read(cap, handle, buf_ptr, buf_len)
}

/// `themis_rt_fs_write` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_write(cap: i64, handle: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    match bytes_from_raw(buf_ptr, buf_len) {
        Some(buf) => fs_write(cap, handle, buf),
        None => -4,
    }
}

/// `themis_rt_fs_seek` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_seek(cap: i64, handle: i64, offset: i64, whence: i64) -> i64 {
    fs_seek(cap, handle, offset, whence)
}

/// `themis_rt_fs_stat` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_stat(cap: i64, handle: i64, selector: i64) -> i64 {
    fs_stat(cap, handle, selector)
}

/// `themis_rt_fs_close` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_close(cap: i64, handle: i64) -> i64 {
    fs_close(cap, handle)
}

/// `themis_rt_fs_dir_open` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_dir_open(cap: i64, path_ptr: i64, path_len: i64) -> i64 {
    match bytes_from_raw(path_ptr, path_len) {
        Some(path) => fs_dir_open(cap, path),
        None => -1,
    }
}

/// `themis_rt_fs_dir_next` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_dir_next(cap: i64, handle: i64) -> i64 {
    fs_dir_next(cap, handle)
}

/// `themis_rt_fs_dir_create` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_dir_create(cap: i64, path_ptr: i64, path_len: i64) -> i64 {
    match bytes_from_raw(path_ptr, path_len) {
        Some(path) => fs_dir_create(cap, path),
        None => -1,
    }
}

/// `themis_rt_fs_dir_remove` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_dir_remove(
    cap: i64,
    path_ptr: i64,
    path_len: i64,
    mode: i64,
) -> i64 {
    match bytes_from_raw(path_ptr, path_len) {
        Some(path) => fs_dir_remove(cap, path, mode),
        None => -1,
    }
}

/// `themis_rt_process_init` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_process_init(argc: i64, argv: i64) -> i32 {
    process_init(argc, argv)
}

/// `themis_rt_process_arg_count` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_process_arg_count(cap: i64) -> i64 {
    process_arg_count(cap)
}

/// `themis_rt_process_args` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_process_args(cap: i64, index: i64, out_ptr: i64, out_cap: i64) -> i64 {
    process_args(cap, index, out_ptr, out_cap)
}

/// `themis_rt_process_env` wrapper. A raw name that cannot be read as bytes is
/// an invalid name (`-3`, OS-03).
#[no_mangle]
pub extern "C" fn themis_rt_process_env(
    cap: i64,
    name_ptr: i64,
    name_len: i64,
    out_ptr: i64,
    out_cap: i64,
) -> i64 {
    match bytes_from_raw(name_ptr, name_len) {
        Some(name) => process_env(cap, name, out_ptr, out_cap),
        None => -3,
    }
}

/// `themis_rt_process_identity` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_process_identity(cap: i64, selector: i64) -> i64 {
    process_identity(cap, selector)
}

/// `themis_rt_process_terminate` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_process_terminate(cap: i64, target: i64, signal: i64) -> i32 {
    process_terminate(cap, target, signal)
}

/// `themis_rt_random` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_random(source: i64, ptr: i64, len: i64) -> i64 {
    random_fill(source, ptr, len)
}

/// `themis_rt_capability_grant` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_capability_grant(
    symbol_ptr: i64,
    symbol_len: i64,
    boundary_ptr: i64,
    boundary_len: i64,
) -> i64 {
    let symbol = match bytes_from_raw(symbol_ptr, symbol_len) {
        Some(bytes) => bytes,
        None => return 0,
    };
    let boundary = match bytes_from_raw(boundary_ptr, boundary_len) {
        Some(bytes) => bytes,
        None => return 0,
    };
    capability_grant(symbol, boundary)
}

// --- WP-24 symbols (ABI 0.4.0 section 3.4) ---------------------------------
//
// Every public Rust API function below dispatches to the macOS `std`
// implementation inside `mod macos` and falls back to portable refusal stubs
// on other targets so the ubuntu CI still builds and tests.

/// `themis_rt_net_bind`. On non-macOS targets returns `-10`.
pub fn net_bind(cap: i64, host: &[u8], port: i64, transport: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_bind(cap, host, port, transport)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, host, port, transport);
        -10
    }
}

/// `themis_rt_net_listen`. On non-macOS targets returns `-10`.
pub fn net_listen(cap: i64, handle: i64, backlog: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_listen(cap, handle, backlog, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, backlog, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_accept`. On non-macOS targets returns `-10`.
pub fn net_accept(cap: i64, listener: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_accept(cap, listener, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, listener, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_connect`. On non-macOS targets returns `-10`.
pub fn net_connect(cap: i64, host: &[u8], port: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_connect(cap, host, port, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, host, port, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_send`. On non-macOS targets returns `-10`.
pub fn net_send(cap: i64, handle: i64, data: &[u8], timeout_ms: i64, cancel_scope: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_send(cap, handle, data, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, data, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_recv`. On non-macOS targets returns `-10`.
pub fn net_recv(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_recv(cap, handle, heap, max_len, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, heap, max_len, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_recv_into` (ABI 0.6.0): reads up to `buf_len` bytes from a
/// live TCP or TLS connection directly into the caller-owned buffer.
pub fn net_recv_into(
    cap: i64,
    handle: i64,
    buf_ptr: i64,
    buf_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    let result = {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            macos::net_recv_into(cap, handle, buf_ptr, buf_len, timeout_ms, cancel_scope)
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            let _ = (cap, handle, buf_ptr, buf_len, timeout_ms, cancel_scope);
            -10
        }
    };
    record_direct_read(result);
    result
}

/// `themis_rt_net_udp_recv_into` (ABI 0.6.0): receives one datagram directly
/// into the caller-owned buffer.
pub fn net_udp_recv_into(
    cap: i64,
    handle: i64,
    buf_ptr: i64,
    buf_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    let result = {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            macos::net_udp_recv_into(cap, handle, buf_ptr, buf_len, timeout_ms, cancel_scope)
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            let _ = (cap, handle, buf_ptr, buf_len, timeout_ms, cancel_scope);
            -10
        }
    };
    record_direct_read(result);
    result
}

/// `themis_rt_net_close`. On non-macOS targets returns `-10`.
pub fn net_close(cap: i64, handle: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_close(cap, handle)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle);
        -10
    }
}

/// `themis_rt_net_udp_send`. On non-macOS targets returns `-10`.
pub fn net_udp_send(
    cap: i64,
    handle: i64,
    host: &[u8],
    port: i64,
    payload: &[u8],
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_udp_send(cap, handle, host, port, payload, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, host, port, payload, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_udp_recv`. On non-macOS targets returns `-10`.
pub fn net_udp_recv(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_udp_recv(cap, handle, heap, max_len, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, heap, max_len, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_tls_handshake`. On non-macOS targets returns `-8`.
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
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::tls_handshake(
            cap,
            conn,
            server_name,
            anchors,
            verify_mode,
            opt_in,
            entropy_source,
            timeout_ms,
            cancel_scope,
        )
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (
            cap,
            conn,
            server_name,
            anchors,
            verify_mode,
            opt_in,
            entropy_source,
            timeout_ms,
            cancel_scope,
        );
        -8
    }
}

/// `themis_rt_net_resolve`. On non-macOS targets returns `-10`.
pub fn net_resolve(cap: i64, name: &[u8], family: i64, timeout_ms: i64, cancel_scope: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_resolve(cap, name, family, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, name, family, timeout_ms, cancel_scope);
        -10
    }
}

// --- 0.5.0 host-buffer convention and new network symbols ------------------
//
// A host buffer is a host-owned byte buffer addressed by a positive handle
// `< 2^32` in the host runtime handle table (`0` is never valid). Producers
// allocate the bytes from the explicit allocator handle they are given (or
// the default heap `0`) and return the handle; the module observes the bytes
// with `_themis_rt_buf_len`, copies them into a module-provided buffer with
// `_themis_rt_buf_copy` and releases the buffer with `_themis_rt_buf_release`.
// The accessors are portable (no platform dependency).

/// Diagnostic counters for the zero-copy proof (Rust API only, not part of the
/// published C ABI). The direct-into functions increment the direct counters;
/// the host-buffer producers and `buf_copy` increment the copy counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostBufferStats {
    pub host_buf_allocations: u64,
    pub buf_copy_calls: u64,
    pub buf_copy_bytes: u64,
    pub direct_read_calls: u64,
    pub direct_read_bytes: u64,
}

static HOST_BUF_ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static BUF_COPY_CALLS: AtomicU64 = AtomicU64::new(0);
static BUF_COPY_BYTES: AtomicU64 = AtomicU64::new(0);
static DIRECT_READ_CALLS: AtomicU64 = AtomicU64::new(0);
static DIRECT_READ_BYTES: AtomicU64 = AtomicU64::new(0);

/// Snapshot of the host-buffer/direct-read counters.
pub fn host_buffer_stats() -> HostBufferStats {
    HostBufferStats {
        host_buf_allocations: HOST_BUF_ALLOCATIONS.load(Ordering::Relaxed),
        buf_copy_calls: BUF_COPY_CALLS.load(Ordering::Relaxed),
        buf_copy_bytes: BUF_COPY_BYTES.load(Ordering::Relaxed),
        direct_read_calls: DIRECT_READ_CALLS.load(Ordering::Relaxed),
        direct_read_bytes: DIRECT_READ_BYTES.load(Ordering::Relaxed),
    }
}

/// Reset the host-buffer/direct-read counters (tests only).
pub fn reset_host_buffer_stats() {
    HOST_BUF_ALLOCATIONS.store(0, Ordering::Relaxed);
    BUF_COPY_CALLS.store(0, Ordering::Relaxed);
    BUF_COPY_BYTES.store(0, Ordering::Relaxed);
    DIRECT_READ_CALLS.store(0, Ordering::Relaxed);
    DIRECT_READ_BYTES.store(0, Ordering::Relaxed);
}

pub(crate) fn record_direct_read(result: i64) {
    DIRECT_READ_CALLS.fetch_add(1, Ordering::Relaxed);
    if result > 0 {
        DIRECT_READ_BYTES.fetch_add(result as u64, Ordering::Relaxed);
    }
}

/// Inserts a host-buffer entry for a live allocation `(ptr, cap)` carrying
/// `len` bytes owned by allocator `heap`. Returns the positive handle or
/// `None` when the handle table is exhausted.
#[allow(dead_code)]
pub(crate) fn insert_host_buf(heap: i64, ptr: i64, len: i64, cap: i64) -> Option<i64> {
    let mut rt = state();
    let handle = rt.alloc_handle();
    if handle <= 0 || handle >= (1i64 << 32) {
        return None;
    }
    rt.handles.insert(
        handle,
        HandleEntry::HostBuf(HostBufData {
            ptr,
            len,
            cap,
            heap,
        }),
    );
    HOST_BUF_ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    Some(handle)
}

/// `themis_rt_buf_len`: byte length of a live host buffer `>= 0`, or `-1` for
/// an unknown or released handle.
pub fn buf_len(handle: i64) -> i64 {
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::HostBuf(data)) => data.len,
        _ => -1,
    }
}

/// `themis_rt_buf_copy`: copies the whole buffer into the module-provided
/// buffer `(out_ptr, out_cap)` only when `out_ptr > 0` and the whole value fits
/// (`out_cap >= len`); no partial copy is made. Returns the full byte length
/// (a length query when `out_ptr == 0` or the buffer is too small), or `-1`
/// for an unknown or released handle.
pub fn buf_copy(handle: i64, out_ptr: i64, out_cap: i64) -> i64 {
    BUF_COPY_CALLS.fetch_add(1, Ordering::Relaxed);
    let rt = state();
    let data = match rt.handles.get(&handle) {
        Some(HandleEntry::HostBuf(data)) => data,
        _ => return -1,
    };
    if data.len < 0 || data.len > data.cap || (data.len > 0 && data.ptr <= 0) {
        return -1;
    }
    let len = data.len as usize;
    if out_ptr > 0 && out_cap >= data.len && len > 0 {
        // SAFETY: `data.ptr` is a live allocation of `data.len` bytes owned by
        // the runtime and the caller supplies a writable buffer of at least
        // `data.len` bytes per the host-call contract.
        unsafe {
            std::ptr::copy_nonoverlapping(
                data.ptr as usize as *const u8,
                out_ptr as usize as *mut u8,
                len,
            );
        }
        BUF_COPY_BYTES.fetch_add(data.len as u64, Ordering::Relaxed);
    }
    data.len
}

/// `themis_rt_buf_release`: releases a live host buffer and its allocation;
/// returns `0` on success and `-1` for an unknown or already-released handle.
pub fn buf_release(handle: i64) -> i64 {
    let data = {
        let mut rt = state();
        match rt.handles.get(&handle) {
            Some(HandleEntry::HostBuf(_)) => match rt.handles.remove(&handle) {
                Some(HandleEntry::HostBuf(data)) => Some(data),
                _ => None,
            },
            _ => None,
        }
    };
    match data {
        Some(data) => {
            rt_free(data.heap, data.ptr, data.cap, 1);
            0
        }
        None => -1,
    }
}

/// `themis_rt_net_recv_bytes`: reads up to `max_len` (closed `1..65536`)
/// bytes from a live connection handle into a host buffer allocated from the
/// explicit allocator handle `heap` and returns the host-buffer handle. Its
/// `_themis_rt_buf_len` is the byte count read (`0` = orderly EOF). Failures
/// are the NET ordinals `-1`, `-3`, `-4`, `-10`. On non-macOS targets `-10`.
pub fn net_recv_bytes(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_recv_bytes(cap, handle, heap, max_len, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, heap, max_len, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_udp_recv_bytes`: same contract as `net_recv_bytes` for a
/// bound UDP socket handle (one datagram). On non-macOS targets `-10`.
pub fn net_udp_recv_bytes(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_udp_recv_bytes(cap, handle, heap, max_len, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, heap, max_len, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_tls_accept`: accepts one raw TCP connection from a listening
/// handle and completes a server-side TLS handshake with the PEM certificate
/// `cert` and PEM private key `key`; returns a TLS connection handle usable by
/// `net_send`/`net_recv`/`net_close`, or a negative NET ordinal. On non-macOS
/// targets `-10`.
pub fn tls_accept(
    cap: i64,
    listener: i64,
    cert: &[u8],
    key: &[u8],
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::tls_accept(cap, listener, cert, key, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, listener, cert, key, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_tls_loopback`: runs a client TLS handshake against an in-process
/// server TLS handshake over a fresh loopback TCP pair with the PEM
/// certificate chain `cert` and PEM private key `key`; returns the packed
/// `(server_handle << 32) | client_handle` pair of TLS connection handles, or
/// a negative NET ordinal (`-10` unsupported parameter or malformed identity,
/// `-5` invalid server name, `-9` trust anchors, `-7` verification failure,
/// `-8` other handshake failure, `-3` timeout, `-4` cancelled). On non-macOS
/// targets `-10`.
#[allow(clippy::too_many_arguments)]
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
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::tls_loopback(
            cap,
            cert,
            key,
            server_name,
            anchors,
            verify_mode,
            opt_in,
            entropy_source,
            timeout_ms,
            cancel_scope,
        )
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (
            cap,
            cert,
            key,
            server_name,
            anchors,
            verify_mode,
            opt_in,
            entropy_source,
            timeout_ms,
            cancel_scope,
        );
        -10
    }
}

/// `themis_rt_net_resolve_addr`: resolves `name` under `family` (closed 0/1/2)
/// and returns a host buffer holding the formatted address text of the
/// 0-based element `index` (IPv4 dotted quad or canonical compressed IPv6).
/// A negative index is `-5`; an index at or above the resolved count is `-6`;
/// no address is `-6`; timeout `-3`; cancelled `-4`; refused `-10`. On
/// non-macOS targets `-10`.
pub fn net_resolve_addr(
    cap: i64,
    name: &[u8],
    family: i64,
    index: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::net_resolve_addr(cap, name, family, index, timeout_ms, cancel_scope)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, name, family, index, timeout_ms, cancel_scope);
        -10
    }
}

/// `themis_rt_net_resolve_addr_into` (ABI 0.6.0): formats the resolved address
/// text directly into the caller-owned buffer `(buf_ptr, buf_len)`.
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
    let result = {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            macos::net_resolve_addr_into(
                cap,
                name,
                family,
                index,
                timeout_ms,
                cancel_scope,
                buf_ptr,
                buf_len,
            )
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            let _ = (
                cap,
                name,
                family,
                index,
                timeout_ms,
                cancel_scope,
                buf_ptr,
                buf_len,
            );
            -10
        }
    };
    record_direct_read(result);
    result
}

/// `themis_rt_fs_read_bytes`: requires the `read` right and a live file
/// handle; reads up to `max_len` (closed `1..65536`) bytes into a host buffer
/// allocated from the explicit allocator handle `heap` (0 = default heap) and
/// returns the host-buffer handle (`0` live length at EOF), or a negative FS
/// ordinal (`-3`, `-4`, `-5`, `-6`). On non-macOS targets `-4`.
pub fn fs_read_bytes(cap: i64, handle: i64, heap: i64, max_len: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_read_bytes(cap, handle, heap, max_len)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, handle, heap, max_len);
        -4
    }
}

/// `themis_rt_fs_dir_name_bytes`: requires the `read` right and a live
/// directory-entry token; returns a host buffer (allocated from the explicit
/// allocator handle `heap`, 0 = default heap) holding the entry name bytes,
/// or a negative FS ordinal (`-3`, `-4`, `-5`, `-6`). On non-macOS targets
/// `-4`.
pub fn fs_dir_name_bytes(cap: i64, token: i64, heap: i64) -> i64 {
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        macos::fs_dir_name_bytes(cap, token, heap)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = (cap, token, heap);
        -4
    }
}

/// `themis_rt_fs_dir_name_into` (ABI 0.6.0): copies the directory-entry name
/// directly into the caller-owned buffer `(buf_ptr, buf_len)`.
pub fn fs_dir_name_into(cap: i64, token: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    let result = {
        #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
        {
            macos::fs_dir_name_into(cap, token, buf_ptr, buf_len)
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        {
            let _ = (cap, token, buf_ptr, buf_len);
            -4
        }
    };
    record_direct_read(result);
    result
}

/// `themis_rt_net_bind` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_bind(
    cap: i64,
    host_ptr: i64,
    host_len: i64,
    port: i64,
    transport: i64,
) -> i64 {
    match bytes_from_raw(host_ptr, host_len) {
        Some(host) => net_bind(cap, host, port, transport),
        None => -5,
    }
}

/// `themis_rt_net_listen` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_listen(
    cap: i64,
    handle: i64,
    backlog: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_listen(cap, handle, backlog, timeout_ms, cancel_scope)
}

/// `themis_rt_net_accept` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_accept(
    cap: i64,
    listener: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_accept(cap, listener, timeout_ms, cancel_scope)
}

/// `themis_rt_net_connect` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_connect(
    cap: i64,
    host_ptr: i64,
    host_len: i64,
    port: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    match bytes_from_raw(host_ptr, host_len) {
        Some(host) => net_connect(cap, host, port, timeout_ms, cancel_scope),
        None => -5,
    }
}

/// `themis_rt_net_send` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_send(
    cap: i64,
    handle: i64,
    data_ptr: i64,
    data_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    match bytes_from_raw(data_ptr, data_len) {
        Some(data) => net_send(cap, handle, data, timeout_ms, cancel_scope),
        None => -5,
    }
}

/// `themis_rt_net_recv` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_recv(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_recv(cap, handle, heap, max_len, timeout_ms, cancel_scope)
}

/// `themis_rt_net_recv_into` wrapper (ABI 0.6.0 direct-into zero-copy read).
#[no_mangle]
pub extern "C" fn themis_rt_net_recv_into(
    cap: i64,
    handle: i64,
    buf_ptr: i64,
    buf_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_recv_into(cap, handle, buf_ptr, buf_len, timeout_ms, cancel_scope)
}

/// `themis_rt_net_close` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_close(cap: i64, handle: i64) -> i64 {
    net_close(cap, handle)
}

/// `themis_rt_net_udp_send` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_udp_send(
    cap: i64,
    handle: i64,
    host_ptr: i64,
    host_len: i64,
    port: i64,
    payload_ptr: i64,
    payload_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    let host = match bytes_from_raw(host_ptr, host_len) {
        Some(host) => host,
        None => return -5,
    };
    let payload = match bytes_from_raw(payload_ptr, payload_len) {
        Some(payload) => payload,
        None => return -5,
    };
    net_udp_send(cap, handle, host, port, payload, timeout_ms, cancel_scope)
}

/// `themis_rt_net_udp_recv` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_udp_recv(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_udp_recv(cap, handle, heap, max_len, timeout_ms, cancel_scope)
}

/// `themis_rt_net_udp_recv_into` wrapper (ABI 0.6.0 direct-into zero-copy read).
#[no_mangle]
pub extern "C" fn themis_rt_net_udp_recv_into(
    cap: i64,
    handle: i64,
    buf_ptr: i64,
    buf_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_udp_recv_into(cap, handle, buf_ptr, buf_len, timeout_ms, cancel_scope)
}

/// `themis_rt_tls_handshake` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_tls_handshake(
    cap: i64,
    conn: i64,
    server_name_ptr: i64,
    server_name_len: i64,
    anchors_ptr: i64,
    anchors_len: i64,
    verify_mode: i64,
    opt_in: i64,
    entropy_source: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    let server_name = match bytes_from_raw(server_name_ptr, server_name_len) {
        Some(name) => name,
        None => return -5,
    };
    let anchors = match bytes_from_raw(anchors_ptr, anchors_len) {
        Some(anchors) => anchors,
        None => return -5,
    };
    tls_handshake(
        cap,
        conn,
        server_name,
        anchors,
        verify_mode,
        opt_in,
        entropy_source,
        timeout_ms,
        cancel_scope,
    )
}

/// `themis_rt_net_resolve` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_resolve(
    cap: i64,
    name_ptr: i64,
    name_len: i64,
    family: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    match bytes_from_raw(name_ptr, name_len) {
        Some(name) => net_resolve(cap, name, family, timeout_ms, cancel_scope),
        None => -5,
    }
}

/// `themis_rt_net_recv_bytes` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_recv_bytes(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_recv_bytes(cap, handle, heap, max_len, timeout_ms, cancel_scope)
}

/// `themis_rt_net_udp_recv_bytes` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_udp_recv_bytes(
    cap: i64,
    handle: i64,
    heap: i64,
    max_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    net_udp_recv_bytes(cap, handle, heap, max_len, timeout_ms, cancel_scope)
}

/// `themis_rt_tls_accept` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_tls_accept(
    cap: i64,
    listener: i64,
    cert_ptr: i64,
    cert_len: i64,
    key_ptr: i64,
    key_len: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    let cert = match bytes_from_raw(cert_ptr, cert_len) {
        Some(cert) => cert,
        None => return -10,
    };
    let key = match bytes_from_raw(key_ptr, key_len) {
        Some(key) => key,
        None => return -10,
    };
    tls_accept(cap, listener, cert, key, timeout_ms, cancel_scope)
}

/// `themis_rt_tls_loopback` wrapper.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn themis_rt_tls_loopback(
    cap: i64,
    cert_ptr: i64,
    cert_len: i64,
    key_ptr: i64,
    key_len: i64,
    server_name_ptr: i64,
    server_name_len: i64,
    anchors_ptr: i64,
    anchors_len: i64,
    verify_mode: i64,
    opt_in: i64,
    entropy_source: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    let cert = match bytes_from_raw(cert_ptr, cert_len) {
        Some(cert) => cert,
        None => return -10,
    };
    let key = match bytes_from_raw(key_ptr, key_len) {
        Some(key) => key,
        None => return -10,
    };
    let server_name = match bytes_from_raw(server_name_ptr, server_name_len) {
        Some(name) => name,
        None => return -5,
    };
    let anchors = match bytes_from_raw(anchors_ptr, anchors_len) {
        Some(anchors) => anchors,
        None => return -9,
    };
    tls_loopback(
        cap,
        cert,
        key,
        server_name,
        anchors,
        verify_mode,
        opt_in,
        entropy_source,
        timeout_ms,
        cancel_scope,
    )
}

/// `themis_rt_net_resolve_addr` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_net_resolve_addr(
    cap: i64,
    name_ptr: i64,
    name_len: i64,
    family: i64,
    index: i64,
    timeout_ms: i64,
    cancel_scope: i64,
) -> i64 {
    match bytes_from_raw(name_ptr, name_len) {
        Some(name) => net_resolve_addr(cap, name, family, index, timeout_ms, cancel_scope),
        None => -5,
    }
}

/// `themis_rt_net_resolve_addr_into` wrapper (ABI 0.6.0 direct-into zero-copy
/// address formatting).
#[no_mangle]
pub extern "C" fn themis_rt_net_resolve_addr_into(
    cap: i64,
    name_ptr: i64,
    name_len: i64,
    family: i64,
    index: i64,
    timeout_ms: i64,
    cancel_scope: i64,
    buf_ptr: i64,
    buf_len: i64,
) -> i64 {
    match bytes_from_raw(name_ptr, name_len) {
        Some(name) => net_resolve_addr_into(
            cap,
            name,
            family,
            index,
            timeout_ms,
            cancel_scope,
            buf_ptr,
            buf_len,
        ),
        None => -5,
    }
}

/// `themis_rt_fs_read_bytes` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_read_bytes(cap: i64, handle: i64, heap: i64, max_len: i64) -> i64 {
    fs_read_bytes(cap, handle, heap, max_len)
}

/// `themis_rt_fs_dir_name_bytes` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_fs_dir_name_bytes(cap: i64, token: i64, heap: i64) -> i64 {
    fs_dir_name_bytes(cap, token, heap)
}

/// `themis_rt_fs_dir_name_into` wrapper (ABI 0.6.0 direct-into zero-copy name
/// read).
#[no_mangle]
pub extern "C" fn themis_rt_fs_dir_name_into(
    cap: i64,
    token: i64,
    buf_ptr: i64,
    buf_len: i64,
) -> i64 {
    fs_dir_name_into(cap, token, buf_ptr, buf_len)
}

/// `themis_rt_buf_len` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_buf_len(handle: i64) -> i64 {
    buf_len(handle)
}

/// `themis_rt_buf_copy` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_buf_copy(handle: i64, buf_ptr: i64, buf_len: i64) -> i64 {
    buf_copy(handle, buf_ptr, buf_len)
}

/// `themis_rt_buf_release` wrapper.
#[no_mangle]
pub extern "C" fn themis_rt_buf_release(handle: i64) -> i64 {
    buf_release(handle)
}

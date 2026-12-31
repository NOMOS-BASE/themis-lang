//! Themis host runtime ABI (THEMIS-ABI-001 0.1.0 section 3.4).
//!
//! Exposes the 16 C symbols expected by compiled Themis modules. Each
//! `#[no_mangle] pub extern "C" fn` is a thin wrapper over a public Rust API
//! function so the same semantics can be exercised without FFI.

use std::alloc::{alloc as raw_alloc, dealloc as raw_dealloc, Layout};
use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Single global runtime state. One mutex guards all mutable tables; the lock
/// is always released before any I/O so runtime calls cannot deadlock.
static STATE: OnceLock<Mutex<Runtime>> = OnceLock::new();

/// Per-process monotonic clock baseline.
static MONO: OnceLock<Instant> = OnceLock::new();

struct Runtime {
    next_handle: i64,
    handles: HashMap<i64, HandleEntry>,
    scopes: HashMap<i64, ScopeData>,
    modules: HashMap<Vec<u8>, Vec<u8>>,
}

enum HandleEntry {
    Arena(ArenaData),
    Capability(i64),
    Task(TaskData),
}

struct ArenaData {
    allocations: Vec<(usize, Layout)>,
}

struct TaskData {
    scope: i64,
    status: i64,
    joined: bool,
}

#[derive(Default)]
struct ScopeData {
    cancelled: bool,
    tasks: Vec<i64>,
}

impl Runtime {
    fn new() -> Self {
        Runtime {
            next_handle: 1,
            handles: HashMap::new(),
            scopes: HashMap::new(),
            modules: HashMap::new(),
        }
    }

    fn alloc_handle(&mut self) -> i64 {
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

/// Clears the module metadata registry for tests.
pub fn clear_module_registry_for_test() {
    let mut rt = state();
    rt.modules.clear();
}

/// `_themis_rt_init`: registers the module's own `themis.module_meta.v1` bytes
/// as key and value in the module registry. Empty metadata is a no-op success.
/// Always returns 0; the extern wrapper rejects null pointers with a positive
/// length and negative lengths with 1.
pub fn init_runtime(meta: &[u8]) -> i32 {
    if !meta.is_empty() {
        let mut rt = state();
        let bytes = meta.to_vec();
        rt.modules.insert(bytes.clone(), bytes);
    }
    0
}

/// `_themis_rt_fini`: releases every arena allocation and drops arena entries,
/// flushes stdout/stderr, and returns `status & 0xFF`. Capabilities, tasks and
/// module metadata are preserved. Idempotent.
pub fn finish_runtime(status: i64) -> i32 {
    {
        let mut rt = state();
        let arena_handles: Vec<i64> = rt
            .handles
            .iter()
            .filter_map(|(h, e)| match e {
                HandleEntry::Arena(_) => Some(*h),
                _ => None,
            })
            .collect();
        for handle in arena_handles {
            if let Some(HandleEntry::Arena(data)) = rt.handles.remove(&handle) {
                dealloc_arena(data);
            }
        }
    }
    let _ = io::stdout().flush();
    let _ = io::stderr().flush();
    (status & 0xFF) as i32
}

/// `_themis_rt_alloc`: allocates from the default heap (`allocator == 0`) or a
/// live arena handle. Returns 0 for invalid size/alignment, unknown allocator,
/// or allocation failure. Size must be > 0 and align a power of two in 1..=8.
pub fn rt_alloc(allocator: i64, size: i64, align: i64) -> i64 {
    let align = match valid_align(align) {
        Some(a) => a,
        None => return 0,
    };
    if size <= 0 {
        return 0;
    }
    let size = match usize::try_from(size) {
        Ok(s) => s,
        Err(_) => return 0,
    };
    let layout = match Layout::from_size_align(size, align) {
        Ok(l) => l,
        Err(_) => return 0,
    };
    if allocator == 0 {
        let ptr = unsafe { raw_alloc(layout) };
        if ptr.is_null() {
            0
        } else {
            ptr as usize as i64
        }
    } else {
        let mut rt = state();
        match rt.handles.get_mut(&allocator) {
            Some(HandleEntry::Arena(data)) => {
                let ptr = unsafe { raw_alloc(layout) };
                if ptr.is_null() {
                    return 0;
                }
                data.allocations.push((ptr as usize, layout));
                ptr as usize as i64
            }
            _ => 0,
        }
    }
}

/// `_themis_rt_free`: frees default-heap memory when `allocator == 0`. Arena
/// allocations are released wholesale at arena destroy, so this is a no-op for
/// arena and unknown handles. Invalid pointer, size or alignment is a no-op.
pub fn rt_free(allocator: i64, ptr: i64, size: i64, align: i64) {
    if ptr == 0 {
        return;
    }
    let align = match valid_align(align) {
        Some(a) => a,
        None => return,
    };
    if size <= 0 {
        return;
    }
    let size = match usize::try_from(size) {
        Ok(s) => s,
        Err(_) => return,
    };
    let layout = match Layout::from_size_align(size, align) {
        Ok(l) => l,
        Err(_) => return,
    };
    if allocator == 0 {
        unsafe { raw_dealloc(ptr as usize as *mut u8, layout) };
    }
}

/// `_themis_rt_arena_create`: creates an arena handle for scope 1 (region) or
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

/// `_themis_rt_arena_destroy`: deallocates every allocation recorded in a live
/// arena and removes it. Non-arena or unknown handles are a safe no-op.
pub fn arena_destroy(handle: i64) {
    let mut rt = state();
    if !matches!(rt.handles.get(&handle), Some(HandleEntry::Arena(_))) {
        return;
    }
    if let Some(HandleEntry::Arena(data)) = rt.handles.remove(&handle) {
        dealloc_arena(data);
    }
}

/// Registers a capability handle with the given rights bitmask.
pub fn register_capability(rights: i64) -> i64 {
    let mut rt = state();
    let handle = rt.alloc_handle();
    rt.handles.insert(handle, HandleEntry::Capability(rights));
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

/// `_themis_rt_capability_check`: returns 1 iff `handle` is a live capability
/// whose rights contain all bits of `rights_mask` (and `rights_mask >= 0`).
pub fn capability_check(handle: i64, rights_mask: i64) -> i32 {
    if rights_mask < 0 {
        return 0;
    }
    let rt = state();
    match rt.handles.get(&handle) {
        Some(HandleEntry::Capability(rights)) if (*rights & rights_mask) == rights_mask => 1,
        _ => 0,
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

/// `_themis_rt_clock_monotonic`: nanoseconds since the process baseline,
/// saturated to `i64::MAX`. Nondecreasing across calls.
pub fn clock_monotonic() -> i64 {
    let start = MONO.get_or_init(Instant::now);
    let nanos = start.elapsed().as_nanos();
    nanos.min(i64::MAX as u128) as i64
}

/// `_themis_rt_clock_wall`: nanoseconds since the Unix epoch, saturated to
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

/// `_themis_rt_task_spawn`: registers a child task handle under a positive
/// task scope, auto-creating the scope. Refuses (returns 0) for non-positive
/// scopes or cancelled scopes. No thread is created in this card; `fn_ptr` and
/// `env_ptr` are stored by the ABI but execution belongs to the wiring card.
pub fn task_spawn(scope: i64, fn_ptr: i64, env_ptr: i64) -> i64 {
    let _ = (fn_ptr, env_ptr);
    if scope <= 0 {
        return 0;
    }
    let mut rt = state();
    if rt.scopes.get(&scope).is_some_and(|s| s.cancelled) {
        return 0;
    }
    let handle = rt.alloc_handle();
    let scope_data = rt.scopes.entry(scope).or_default();
    scope_data.tasks.push(handle);
    rt.handles.insert(
        handle,
        HandleEntry::Task(TaskData {
            scope,
            status: 0,
            joined: false,
        }),
    );
    handle
}

/// `_themis_rt_task_join`: marks a live task handle joined and returns its
/// status. Status convention: 0 success, -1 invalid handle. Idempotent.
pub fn task_join(handle: i64) -> i64 {
    let mut rt = state();
    match rt.handles.get_mut(&handle) {
        Some(HandleEntry::Task(task)) => {
            let _ = task.scope;
            task.joined = true;
            task.status
        }
        _ => -1,
    }
}

/// `_themis_rt_task_cancel`: cancels a positive task scope, auto-creating it.
/// Returns 0 on success and 1 for a non-positive scope. Idempotent.
pub fn task_cancel(scope: i64) -> i32 {
    if scope <= 0 {
        return 1;
    }
    let mut rt = state();
    let scope_data = rt.scopes.entry(scope).or_default();
    scope_data.cancelled = true;
    0
}

/// `_themis_rt_task_checkpoint`: returns 1 if the positive scope is cancelled
/// and 0 otherwise (also 0 for non-positive scopes). Deadline return value 2
/// is not implemented in this card because no deadline setter exists; only 0
/// and 1 are ever returned.
pub fn task_checkpoint(scope: i64) -> i32 {
    if scope <= 0 {
        return 0;
    }
    let rt = state();
    match rt.scopes.get(&scope) {
        Some(s) if s.cancelled => 1,
        _ => 0,
    }
}

/// `_themis_rt_init` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_init(meta_ptr: i64, meta_len: i64) -> i32 {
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

/// `_themis_rt_fini` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_fini(status: i64) -> i32 {
    finish_runtime(status)
}

/// `_themis_rt_alloc` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_alloc(allocator: i64, size: i64, align: i64) -> i64 {
    rt_alloc(allocator, size, align)
}

/// `_themis_rt_free` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_free(allocator: i64, ptr: i64, size: i64, align: i64) {
    rt_free(allocator, ptr, size, align)
}

/// `_themis_rt_arena_create` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_arena_create(scope: i64, size_hint: i64) -> i64 {
    arena_create(scope, size_hint)
}

/// `_themis_rt_arena_destroy` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_arena_destroy(handle: i64) {
    arena_destroy(handle)
}

/// `_themis_rt_capability_check` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_capability_check(handle: i64, rights_mask: i64) -> i32 {
    capability_check(handle, rights_mask)
}

/// `_themis_rt_panic` wrapper (aborts; never returns).
#[no_mangle]
pub extern "C" fn _themis_rt_panic(record_ptr: i64, record_len: i64) {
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

/// `_themis_rt_clock_monotonic` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_clock_monotonic() -> i64 {
    clock_monotonic()
}

/// `_themis_rt_clock_wall` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_clock_wall() -> i64 {
    clock_wall()
}

/// `_themis_rt_log_write` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_log_write(sink: i64, severity: i64, ptr: i64, len: i64) -> i32 {
    if sink != 0 {
        return 1;
    }
    let payload = match bytes_from_raw(ptr, len) {
        Some(bytes) => bytes,
        None => return 1,
    };
    log_write_record(sink, severity, payload)
}

/// `_themis_rt_task_spawn` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_task_spawn(scope: i64, fn_ptr: i64, env_ptr: i64) -> i64 {
    task_spawn(scope, fn_ptr, env_ptr)
}

/// `_themis_rt_task_join` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_task_join(handle: i64) -> i64 {
    task_join(handle)
}

/// `_themis_rt_task_cancel` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_task_cancel(scope: i64) -> i32 {
    task_cancel(scope)
}

/// `_themis_rt_task_checkpoint` wrapper.
#[no_mangle]
pub extern "C" fn _themis_rt_task_checkpoint(scope: i64) -> i32 {
    task_checkpoint(scope)
}

/// `_themis_rt_module_meta` wrapper. Copies metadata into `out_ptr` only when
/// the whole value fits in `out_cap`; no partial copies are made. Returns the
/// metadata length or 0 when unknown or when the output buffer is unsuitable.
#[no_mangle]
pub extern "C" fn _themis_rt_module_meta(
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

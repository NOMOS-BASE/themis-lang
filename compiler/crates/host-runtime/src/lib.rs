//! Themis host runtime ABI (THEMIS-ABI-001 0.2.0 section 3.4).
//!
//! Exposes the 18 C symbols expected by compiled Themis modules. Each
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
    current_meta: Option<Vec<u8>>,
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
            current_meta: None,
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
    if !meta.is_empty() {
        let mut rt = state();
        let bytes = meta.to_vec();
        rt.modules.insert(bytes.clone(), bytes.clone());
        rt.current_meta = Some(bytes);
    }
    0
}

/// `themis_rt_fini`: releases every arena allocation and drops arena entries,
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

/// `themis_rt_alloc`: allocates from the default heap (`allocator == 0`) or a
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

/// `themis_rt_free`: frees default-heap memory when `allocator == 0`. Arena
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

/// `themis_rt_arena_destroy`: deallocates every allocation recorded in a live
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

/// `themis_rt_capability_check`: returns 1 iff `handle` is a live capability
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

/// `themis_rt_task_spawn`: registers a child task handle under a positive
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

/// `themis_rt_task_join`: marks a live task handle joined and returns its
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

/// `themis_rt_task_cancel`: cancels a positive task scope, auto-creating it.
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

/// `themis_rt_task_checkpoint`: returns 1 if the positive scope is cancelled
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
    Bool,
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
                Some(JsonValue::Bool)
            }
            b'f' => {
                self.parse_literal(b"false")?;
                Some(JsonValue::Bool)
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

// SPDX-License-Identifier: Apache-2.0

//! Runtime resource manager for executed Themis programs (R1 memory quota and
//! R2 CPU budget/rate plus task/thread configuration for the scheduler).
//!
//! Reads the `THEMIS_RESOURCE_*` contract written by `themis-run`, or computes
//! the same default policy from a small local probe when the executable is
//! launched directly. Accounts accounted allocations against
//! `limit_bytes - overhead_reserve`; explicit callers receive negative statuses
//! and generated/implicit allocations fail fast with a diagnostic and exit 70.
//!
//! See `docs/design/runtime-resource-manager.md`.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// Runtime exit status for implicit memory-quota fail-fast.
pub const EXIT_MEMORY_QUOTA: i32 = 70;
/// Runtime exit status for CPU-budget fail-fast.
pub const EXIT_CPU_BUDGET: i32 = 71;
/// Negative statuses of `themis_rt_alloc_checked`.
pub const ALLOC_STATUS_INVALID: i64 = -1;
pub const ALLOC_STATUS_EXHAUSTED: i64 = -2;
pub const ALLOC_STATUS_DEAD_ALLOCATOR: i64 = -3;
/// Host-buffer producer resource failure (ABI 0.6.0 `HOST-E-RESOURCE`).
pub const HOST_E_RESOURCE: i64 = -11;

pub const MIN_RUNTIME_MEMORY: u64 = 16 * 1024 * 1024;
pub const FALLBACK_MEMORY: u64 = 128 * 1024 * 1024;
const PERCENT: u64 = 85;
const MAX_JOBS: u32 = 256;
const MAX_TASKS: u32 = 4096;
const MAX_THREADS: u32 = 4096;
const FIXED_THREADS: u32 = 2;
const MAX_CPU_RATE: u32 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocRecord {
    pub size: usize,
    pub align: usize,
    pub allocator: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub limit_bytes: u64,
    pub reserve_bytes: u64,
    pub capacity_bytes: u64,
    pub jobs: u32,
    pub max_tasks: u32,
    pub max_threads: u32,
    pub cpu_budget_us: u64,
    pub cpu_rate_percent: u32,
    pub total_cores: u32,
    pub usable_cores: u32,
    pub detection: &'static str,
    pub policy: &'static str,
}

struct Budget {
    capacity: u64,
    accounted: u64,
    peak: u64,
    refusals_explicit: u64,
    refusals_implicit: u64,
    ledger: HashMap<usize, AllocRecord>,
    by_allocator: HashMap<i64, HashSet<usize>>,
}

impl Budget {
    fn new(capacity: u64) -> Budget {
        Budget {
            capacity,
            accounted: 0,
            peak: 0,
            refusals_explicit: 0,
            refusals_implicit: 0,
            ledger: HashMap::new(),
            by_allocator: HashMap::new(),
        }
    }

    fn try_charge(&mut self, size: u64, explicit: bool) -> bool {
        if size == 0 {
            return true;
        }
        if self.accounted.saturating_add(size) <= self.capacity {
            self.accounted += size;
            self.peak = self.peak.max(self.accounted);
            true
        } else {
            if explicit {
                self.refusals_explicit += 1;
            } else {
                self.refusals_implicit += 1;
            }
            false
        }
    }

    fn release(&mut self, size: u64) {
        self.accounted = self.accounted.saturating_sub(size);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub code: &'static str,
    pub message: String,
    pub exit_code: i32,
}

impl ConfigError {
    fn new(code: &'static str, message: impl Into<String>, exit_code: i32) -> ConfigError {
        ConfigError {
            code,
            message: message.into(),
            exit_code,
        }
    }
}

thread_local! {
    static WARNINGS: std::cell::RefCell<Vec<(&'static str, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn push_warning(code: &'static str, message: impl Into<String>) {
    WARNINGS.with(|warnings| warnings.borrow_mut().push((code, message.into())));
}

fn take_warnings() -> Vec<(&'static str, String)> {
    WARNINGS.with(|warnings| std::mem::take(&mut *warnings.borrow_mut()))
}

fn reserve_for(limit: u64) -> u64 {
    (limit / 10).clamp(2 * 1024 * 1024, 32 * 1024 * 1024)
}

fn env_value<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .rev()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

fn parse_decimal_u64(raw: &str) -> Option<u64> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

fn parse_u32(raw: &str) -> Option<u32> {
    parse_decimal_u64(raw).and_then(|value| u32::try_from(value).ok())
}

/// Parse the `THEMIS_RESOURCE_*` contract in the process environment.
///
/// `memory` is `(total_bytes, available_bytes)` and `cores` is `(total, usable)`
/// from the local probe; `None` selects the conservative fallback. The parser
/// is pure apart from the thread-local warning list so the unit tests can
/// cover every branch without mutating process environment variables.
fn config_from_pairs(
    pairs: &[(String, String)],
    memory: Option<(u64, u64)>,
    cores: Option<(u32, u32)>,
) -> Result<Config, ConfigError> {
    if memory.is_none() || cores.is_none() {
        push_warning(
            "RES-W-DETECTION-FALLBACK",
            format!(
                "hardware detection unavailable; using fallback memory {} bytes and 1 core",
                FALLBACK_MEMORY
            ),
        );
    }
    let (detected_total_memory, detected_available_memory) =
        memory.unwrap_or((FALLBACK_MEMORY, FALLBACK_MEMORY));
    let (detected_total_cores, detected_usable_cores) = cores.unwrap_or((1, 1));
    // Hard ceiling: never claim more than the machine reports available/total.
    let hard_ceiling = if memory.is_some() {
        detected_available_memory.min(detected_total_memory)
    } else {
        FALLBACK_MEMORY
    };
    // The wrapper writes a complete, already-validated and clamped contract and
    // always includes THEMIS_RESOURCE_POLICY. Its effective limit must be
    // honoured verbatim: detection samples can drift between the wrapper and
    // the child, and re-clamping an auto limit would emit a spurious
    // RES-W-MEMORY-CLAMPED warning. Direct env values without the contract's
    // POLICY marker are treated as user requests and clamped against H.
    let wrapper_contract = env_value(pairs, "THEMIS_RESOURCE_POLICY").is_some();

    let explicit_memory = match env_value(pairs, "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES") {
        Some(raw) => Some(parse_decimal_u64(raw).ok_or_else(|| {
            ConfigError::new(
                "RES-E-MEMORY-FORMAT",
                format!(
                    "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES must be a decimal byte count, got {:?}",
                    raw
                ),
                2,
            )
        })?),
        None => None,
    };
    let (limit_bytes, memory_explicit) = match explicit_memory {
        Some(requested) => {
            if requested < MIN_RUNTIME_MEMORY {
                return Err(ConfigError::new(
                    "RES-E-MEMORY-RANGE",
                    format!(
                        "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES must be at least {} bytes, got {}",
                        MIN_RUNTIME_MEMORY, requested
                    ),
                    2,
                ));
            }
            let limit = if wrapper_contract {
                requested
            } else {
                if requested > hard_ceiling {
                    push_warning(
                        "RES-W-MEMORY-CLAMPED",
                        format!(
                            "explicit memory limit {} exceeds the hard ceiling {}; clamping",
                            requested, hard_ceiling
                        ),
                    );
                }
                requested.min(hard_ceiling)
            };
            if limit < MIN_RUNTIME_MEMORY {
                return Err(ConfigError::new(
                    "RES-E-MEMORY-TOO-LOW",
                    format!(
                        "effective memory budget {} is below the {} byte minimum",
                        limit, MIN_RUNTIME_MEMORY
                    ),
                    EXIT_MEMORY_QUOTA,
                ));
            }
            (limit, true)
        }
        None => {
            let policy = memory
                .map(|(total, available)| available.min(total.saturating_mul(PERCENT) / 100))
                .unwrap_or(FALLBACK_MEMORY);
            if policy < MIN_RUNTIME_MEMORY {
                return Err(ConfigError::new(
                    "RES-E-MEMORY-TOO-LOW",
                    format!(
                        "automatic memory budget {} is below the {} byte minimum",
                        policy, MIN_RUNTIME_MEMORY
                    ),
                    EXIT_MEMORY_QUOTA,
                ));
            }
            (policy, false)
        }
    };
    let reserve_bytes = reserve_for(limit_bytes);
    let capacity_bytes = limit_bytes - reserve_bytes;

    let total_cores = match env_value(pairs, "THEMIS_RESOURCE_TOTAL_CORES") {
        Some(raw) => {
            let value = parse_u32(raw).ok_or_else(|| {
                ConfigError::new(
                    "RES-E-CORES-RANGE",
                    format!(
                        "THEMIS_RESOURCE_TOTAL_CORES must be an integer 1..=4096, got {:?}",
                        raw
                    ),
                    2,
                )
            })?;
            if value == 0 || value > 4096 {
                return Err(ConfigError::new(
                    "RES-E-CORES-RANGE",
                    format!(
                        "THEMIS_RESOURCE_TOTAL_CORES must be in 1..=4096, got {}",
                        value
                    ),
                    2,
                ));
            }
            value
        }
        None => detected_total_cores.max(1),
    };
    let usable_cores = match env_value(pairs, "THEMIS_RESOURCE_USABLE_CORES") {
        Some(raw) => {
            let value = parse_u32(raw).ok_or_else(|| {
                ConfigError::new(
                    "RES-E-CORES-RANGE",
                    format!(
                        "THEMIS_RESOURCE_USABLE_CORES must be an integer 1..={}, got {:?}",
                        total_cores, raw
                    ),
                    2,
                )
            })?;
            if value == 0 || value > total_cores {
                return Err(ConfigError::new(
                    "RES-E-CORES-RANGE",
                    format!(
                        "THEMIS_RESOURCE_USABLE_CORES must be in 1..={}, got {}",
                        total_cores, value
                    ),
                    2,
                ));
            }
            value
        }
        None => detected_usable_cores.max(1).min(total_cores),
    };

    let auto_jobs = {
        let core_policy = (PERCENT as u32).saturating_mul(total_cores) / 100;
        usable_cores.min(core_policy).clamp(1, MAX_JOBS)
    };
    let (jobs, jobs_explicit) = match env_value(pairs, "THEMIS_RESOURCE_JOBS") {
        Some(raw) => {
            let value = parse_u32(raw).ok_or_else(|| {
                ConfigError::new(
                    "RES-E-JOBS-RANGE",
                    format!(
                        "THEMIS_RESOURCE_JOBS must be an integer 1..={}, got {:?}",
                        MAX_JOBS, raw
                    ),
                    2,
                )
            })?;
            if value == 0 || value > MAX_JOBS {
                return Err(ConfigError::new(
                    "RES-E-JOBS-RANGE",
                    format!(
                        "THEMIS_RESOURCE_JOBS must be in 1..={}, got {}",
                        MAX_JOBS, value
                    ),
                    2,
                ));
            }
            (value, true)
        }
        None => (auto_jobs, false),
    };

    let auto_threads = jobs.saturating_add(FIXED_THREADS).min(MAX_THREADS);
    let (max_threads, threads_explicit) = match env_value(pairs, "THEMIS_RESOURCE_MAX_THREADS") {
        Some(raw) => {
            let value = parse_u32(raw).ok_or_else(|| {
                ConfigError::new(
                    "RES-E-THREADS-RANGE",
                    format!(
                        "THEMIS_RESOURCE_MAX_THREADS must be an integer 3..={}, got {:?}",
                        MAX_THREADS, raw
                    ),
                    2,
                )
            })?;
            if !(3..=MAX_THREADS).contains(&value) {
                return Err(ConfigError::new(
                    "RES-E-THREADS-RANGE",
                    format!(
                        "THEMIS_RESOURCE_MAX_THREADS must be in 3..={}, got {}",
                        MAX_THREADS, value
                    ),
                    2,
                ));
            }
            (value, true)
        }
        None => (auto_threads, false),
    };

    let auto_tasks = jobs
        .saturating_add(jobs.saturating_mul(4).max(64))
        .min(MAX_TASKS);
    let (max_tasks, tasks_explicit) = match env_value(pairs, "THEMIS_RESOURCE_MAX_TASKS") {
        Some(raw) => {
            let value = parse_u32(raw).ok_or_else(|| {
                ConfigError::new(
                    "RES-E-TASKS-RANGE",
                    format!(
                        "THEMIS_RESOURCE_MAX_TASKS must be an integer 1..={}, got {:?}",
                        MAX_TASKS, raw
                    ),
                    2,
                )
            })?;
            if value == 0 || value > MAX_TASKS {
                return Err(ConfigError::new(
                    "RES-E-TASKS-RANGE",
                    format!(
                        "THEMIS_RESOURCE_MAX_TASKS must be in 1..={}, got {}",
                        MAX_TASKS, value
                    ),
                    2,
                ));
            }
            (value, true)
        }
        None => (auto_tasks, false),
    };

    let (cpu_budget_us, budget_explicit) = match env_value(pairs, "THEMIS_RESOURCE_CPU_BUDGET_US") {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
                // `auto`, empty and absent all mean no absolute CPU cap.
                (0, false)
            } else {
                let value = parse_decimal_u64(trimmed).ok_or_else(|| {
                    ConfigError::new(
                        "RES-E-CPU-BUDGET-FORMAT",
                        format!(
                            "THEMIS_RESOURCE_CPU_BUDGET_US must be a positive decimal microsecond count or auto, got {:?}",
                            raw
                        ),
                        2,
                    )
                })?;
                if value == 0 {
                    return Err(ConfigError::new(
                        "RES-E-CPU-BUDGET-FORMAT",
                        "THEMIS_RESOURCE_CPU_BUDGET_US must be positive; omit it or use auto for no absolute CPU cap, got 0"
                            .to_string(),
                        2,
                    ));
                }
                (value, true)
            }
        }
        None => (0, false),
    };

    let auto_rate = 85u32;
    let (cpu_rate_percent, rate_explicit) =
        match env_value(pairs, "THEMIS_RESOURCE_CPU_RATE_PERCENT") {
            Some(raw) => {
                let value = parse_u32(raw).ok_or_else(|| {
                    ConfigError::new(
                        "RES-E-CPU-RATE-RANGE",
                        format!(
                            "THEMIS_RESOURCE_CPU_RATE_PERCENT must be an integer 1..={}, got {:?}",
                            MAX_CPU_RATE, raw
                        ),
                        2,
                    )
                })?;
                if value == 0 || value > MAX_CPU_RATE {
                    return Err(ConfigError::new(
                        "RES-E-CPU-RATE-RANGE",
                        format!(
                            "THEMIS_RESOURCE_CPU_RATE_PERCENT must be in 1..={}, got {}",
                            MAX_CPU_RATE, value
                        ),
                        2,
                    ));
                }
                (value, true)
            }
            None => (auto_rate, false),
        };

    let derived_policy = if memory_explicit
        || jobs_explicit
        || threads_explicit
        || tasks_explicit
        || budget_explicit
        || rate_explicit
    {
        "explicit"
    } else {
        "auto"
    };
    let policy = match env_value(pairs, "THEMIS_RESOURCE_POLICY") {
        Some("auto") => "auto",
        Some("explicit") => "explicit",
        Some(other) => {
            return Err(ConfigError::new(
                "RES-E-CONFIG",
                format!(
                    "THEMIS_RESOURCE_POLICY must be \"auto\" or \"explicit\", got {:?}",
                    other
                ),
                2,
            ));
        }
        None => derived_policy,
    };
    let detection = if memory.is_some() && cores.is_some() {
        "os"
    } else {
        "fallback"
    };

    Ok(Config {
        limit_bytes,
        reserve_bytes,
        capacity_bytes,
        jobs,
        max_tasks,
        max_threads,
        cpu_budget_us,
        cpu_rate_percent,
        total_cores,
        usable_cores,
        detection,
        policy,
    })
}

static CONFIG: OnceLock<Config> = OnceLock::new();
static TRACKER: OnceLock<Mutex<Budget>> = OnceLock::new();
static FAILING: AtomicBool = AtomicBool::new(false);

fn config_inner() -> &'static Config {
    CONFIG.get_or_init(|| {
        let pairs: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(key, value)| {
                let key = key.to_str()?.to_string();
                if !key.starts_with("THEMIS_RESOURCE_") {
                    return None;
                }
                Some((key, value.to_str()?.to_string()))
            })
            .collect();
        let memory = detect_memory();
        let cores = detect_cores();
        match config_from_pairs(&pairs, memory, cores) {
            Ok(config) => {
                for (code, message) in take_warnings() {
                    eprintln!("themis-runtime: {}: {}", code, message);
                }
                config
            }
            Err(error) => {
                eprintln!("themis-runtime: {}: {}", error.code, error.message);
                std::process::exit(error.exit_code);
            }
        }
    })
}

fn budget() -> MutexGuard<'static, Budget> {
    let config = config_inner();
    TRACKER
        .get_or_init(|| Mutex::new(Budget::new(config.capacity_bytes)))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Initialize the resource manager from the process environment (or the local
/// default policy). Called from `init_runtime` before any allocation.
pub fn init() {
    let config = config_inner();
    let cpu_budget_enabled = config.cpu_budget_us > 0;
    drop(budget());
    let _ = take_warnings();
    if cpu_budget_enabled {
        ensure_cpu_monitor();
    }
}

/// Effective configuration (memory limit, reserve, capacity and the other
/// contract knobs for scheduler/CPU consumers).
pub fn config() -> Config {
    config_inner().clone()
}

/// Charge `size` bytes before an allocation. Returns false on quota refusal.
pub fn try_charge(size: u64, explicit: bool) -> bool {
    budget().try_charge(size, explicit)
}

/// Credit `size` bytes after a free, arena destroy, host-buffer release or
/// output-sink close.
pub fn release(size: u64) {
    budget().release(size);
}

/// Record a successful allocation so the free path can credit the exact size.
pub fn record(ptr: usize, size: usize, align: usize, allocator: i64) {
    let mut guard = budget();
    if let Some(old) = guard.ledger.insert(
        ptr,
        AllocRecord {
            size,
            align,
            allocator,
        },
    ) {
        if let Some(set) = guard.by_allocator.get_mut(&old.allocator) {
            set.remove(&ptr);
        }
    }
    guard.by_allocator.entry(allocator).or_default().insert(ptr);
}

/// Remove a recorded allocation (default-heap free).
pub fn take(ptr: usize) -> Option<AllocRecord> {
    let mut guard = budget();
    let record = guard.ledger.remove(&ptr)?;
    let mut empty = false;
    if let Some(set) = guard.by_allocator.get_mut(&record.allocator) {
        set.remove(&ptr);
        empty = set.is_empty();
    }
    if empty {
        guard.by_allocator.remove(&record.allocator);
    }
    Some(record)
}

/// Remove and credit every ledger entry owned by `allocator` (arena destroy).
pub fn release_allocator(allocator: i64) {
    let mut guard = budget();
    let keys: HashSet<usize> = guard.by_allocator.remove(&allocator).unwrap_or_default();
    let mut total = 0u64;
    for ptr in keys {
        if let Some(record) = guard.ledger.remove(&ptr) {
            total = total.saturating_add(record.size as u64);
        }
    }
    guard.release(total);
}

/// Forget a recorded allocation without crediting (used only if an allocation
/// was never charged, which does not happen in R1).
pub fn forget(ptr: usize) -> Option<AllocRecord> {
    take(ptr)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub limit_bytes: u64,
    pub reserve_bytes: u64,
    pub capacity_bytes: u64,
    pub accounted_bytes: u64,
    pub peak_accounted_bytes: u64,
    pub refusals_explicit: u64,
    pub refusals_implicit: u64,
    pub live_allocations: usize,
}

/// Resource evidence for tests and the scheduler.
pub fn snapshot() -> Snapshot {
    let config = config_inner();
    let guard = budget();
    Snapshot {
        limit_bytes: config.limit_bytes,
        reserve_bytes: config.reserve_bytes,
        capacity_bytes: config.capacity_bytes,
        accounted_bytes: guard.accounted,
        peak_accounted_bytes: guard.peak,
        refusals_explicit: guard.refusals_explicit,
        refusals_implicit: guard.refusals_implicit,
        live_allocations: guard.ledger.len(),
    }
}

// ---------------------------------------------------------------------------
// Fail-fast paths
// ---------------------------------------------------------------------------

/// Implicit allocation quota exceeded: clean diagnostic and exit 70.
pub fn fail_fast_memory(requested: u64, used: u64, capacity: u64, limit: u64) -> ! {
    let _ = FAILING.swap(true, Ordering::SeqCst);
    let mut err = std::io::stderr().lock();
    let _ = std::io::Write::write_fmt(
        &mut err,
        format_args!(
            "themis-runtime: RES-E-MEMORY-QUOTA: implicit allocation of {} bytes refused: accounted {} of capacity {} (limit {} bytes)\n",
            requested, used, capacity, limit
        ),
    );
    let _ = std::io::Write::flush(&mut err);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::process::exit(EXIT_MEMORY_QUOTA);
}

/// Generated-code misuse on the implicit path (invalid size/alignment or an
/// unknown allocator): fail fast with a clean diagnostic and exit 70.
pub fn fail_fast_invalid(cause: &'static str) -> ! {
    let _ = FAILING.swap(true, Ordering::SeqCst);
    let mut err = std::io::stderr().lock();
    let _ = std::io::Write::write_fmt(
        &mut err,
        format_args!(
            "themis-runtime: RES-E-ALLOCATION-FAILED: implicit allocation failed: {}\n",
            cause
        ),
    );
    let _ = std::io::Write::flush(&mut err);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::process::exit(EXIT_MEMORY_QUOTA);
}

// ---------------------------------------------------------------------------
// Memory pressure and swap-growth checks (R3, best effort)
// ---------------------------------------------------------------------------

/// Emergency available-memory floor: `max(32 MiB, 5 percent of total)`.
pub fn emergency_memory_floor(total_bytes: u64) -> u64 {
    (total_bytes / 20).max(32 * 1024 * 1024)
}

/// Pure memory-pressure decision. `Some(reason)` when the process is near its
/// accounted capacity (>= 75 percent) and available physical memory is below
/// the emergency floor, or swap usage has grown by more than
/// `max(1 MiB, 1 percent of total)` since the baseline sample. `None` when
/// pressure is not near the budget or capacity is not enforced (0).
pub fn memory_pressure_reason(
    available_bytes: u64,
    total_bytes: u64,
    accounted_bytes: u64,
    capacity_bytes: u64,
    swap_used_bytes: Option<u64>,
    swap_baseline_bytes: Option<u64>,
) -> Option<&'static str> {
    if capacity_bytes == 0 || accounted_bytes < capacity_bytes.saturating_mul(3) / 4 {
        return None;
    }
    if available_bytes < emergency_memory_floor(total_bytes) {
        return Some("available memory below emergency floor");
    }
    if let (Some(used), Some(baseline)) = (swap_used_bytes, swap_baseline_bytes) {
        let growth_threshold = (total_bytes / 100).max(1024 * 1024);
        if used > baseline.saturating_add(growth_threshold) {
            return Some("swap usage growing while near memory budget");
        }
    }
    None
}

static PRESSURE_SAMPLE_BASE: OnceLock<Instant> = OnceLock::new();
static PRESSURE_LAST_SAMPLE_US: AtomicU64 = AtomicU64::new(u64::MAX);
static PRESSURE_SWAP_BASELINE: OnceLock<Mutex<Option<u64>>> = OnceLock::new();
static PRESSURE_ENABLED: OnceLock<bool> = OnceLock::new();
const PRESSURE_SAMPLE_INTERVAL_US: u64 = 250_000;

fn memory_pressure_enabled() -> bool {
    *PRESSURE_ENABLED
        .get_or_init(|| std::env::var_os("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES").is_some())
}

/// Sample available memory and swap usage at most every 250 ms from the task
/// CPU checkpoint path while an explicit memory budget is configured and the
/// process is near its accounted capacity. A breach fails fast with
/// `RES-E-MEMORY-QUOTA` and exit 70. Best effort: macOS swap is sampled
/// through `vm.swapusage`, Linux through `/proc/meminfo`; no sample is taken
/// on other platforms and allocation-only loops without task checkpoints are
/// covered by the wrapper watchdog instead.
pub fn maybe_check_memory_pressure() {
    if !memory_pressure_enabled() {
        return;
    }
    let base = PRESSURE_SAMPLE_BASE.get_or_init(Instant::now);
    let now_us = base.elapsed().as_micros().min(u64::MAX as u128) as u64;
    let last = PRESSURE_LAST_SAMPLE_US.load(Ordering::Relaxed);
    if last != u64::MAX && now_us.saturating_sub(last) < PRESSURE_SAMPLE_INTERVAL_US {
        return;
    }
    if PRESSURE_LAST_SAMPLE_US
        .compare_exchange(last, now_us, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let snap = snapshot();
    if snap.capacity_bytes == 0 || snap.accounted_bytes < snap.capacity_bytes.saturating_mul(3) / 4
    {
        return;
    }
    let Some((total, available)) = detect_memory() else {
        return;
    };
    let swap = swap_used_bytes();
    let baseline = if let Some(used) = swap {
        let slot = PRESSURE_SWAP_BASELINE.get_or_init(|| Mutex::new(None));
        let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_none() {
            *guard = Some(used);
        }
        *guard
    } else {
        None
    };
    if let Some(reason) = memory_pressure_reason(
        available,
        total,
        snap.accounted_bytes,
        snap.capacity_bytes,
        swap,
        baseline,
    ) {
        fail_fast_memory_pressure(reason, available, total, &snap);
    }
}

fn fail_fast_memory_pressure(
    reason: &'static str,
    available: u64,
    total: u64,
    snap: &Snapshot,
) -> ! {
    let _ = FAILING.swap(true, Ordering::SeqCst);
    let mut err = std::io::stderr().lock();
    let _ = std::io::Write::write_fmt(
        &mut err,
        format_args!(
            "themis-runtime: RES-E-MEMORY-QUOTA: memory pressure ({}): available {} bytes, total {} bytes, accounted {} of capacity {} (limit {} bytes)\n",
            reason,
            available,
            total,
            snap.accounted_bytes,
            snap.capacity_bytes,
            snap.limit_bytes
        ),
    );
    let _ = std::io::Write::flush(&mut err);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::process::exit(EXIT_MEMORY_QUOTA);
}

/// Swap used bytes where the platform exposes it without external commands.
#[cfg(target_os = "macos")]
fn swap_used_bytes() -> Option<u64> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};
    #[repr(C)]
    struct XswUsage {
        xsu_total: u64,
        xsu_avail: u64,
        xsu_used: u64,
        xsu_pagesize: u32,
        xsu_encrypted: i32,
    }
    extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> c_int;
    }
    let name = CString::new("vm.swapusage").ok()?;
    let mut usage: XswUsage = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<XswUsage>();
    let rc = unsafe {
        sysctlbyname(
            name.as_ptr(),
            &mut usage as *mut XswUsage as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc == 0 && len == std::mem::size_of::<XswUsage>() {
        Some(usage.xsu_used)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn swap_used_bytes() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = None;
    let mut free = None;
    for line in text.lines() {
        let (name, rest) = line.split_once(':')?;
        let value = rest.split_whitespace().next()?.parse::<u64>().ok()?;
        match name.trim() {
            "SwapTotal" => total = Some(value.saturating_mul(1024)),
            "SwapFree" => free = Some(value.saturating_mul(1024)),
            _ => {}
        }
    }
    Some(total?.saturating_sub(free.unwrap_or(0)))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn swap_used_bytes() -> Option<u64> {
    None
}

// ---------------------------------------------------------------------------
// CPU budget and cooperative CPU-rate ceiling (R2)
// ---------------------------------------------------------------------------

/// Cooperative CPU-time rate ceiling: `rate / 100 * C_total * elapsed`. The
/// scheduler and runtime checkpoints compare process CPU time against this
/// allowance and sleep in short bounded increments when ahead.
pub fn rate_allowance_us(rate_percent: u32, total_cores: u32, elapsed_wall_us: u64) -> u64 {
    let rate = rate_percent.min(100) as u128;
    let cores = total_cores.max(1) as u128;
    let allowed = rate * cores * elapsed_wall_us as u128 / 100;
    allowed.min(u64::MAX as u128) as u64
}

/// Length of one bounded rate-throttle sleep: enough wall time to earn back
/// the CPU-time deficit, clamped to 1..=5 ms per the design.
pub fn rate_sleep_step_us(deficit_cpu_us: u64, rate_percent: u32, total_cores: u32) -> u64 {
    let rate = rate_percent.max(1) as u128;
    let cores = total_cores.max(1) as u128;
    let need = (deficit_cpu_us as u128).saturating_mul(100) / (rate * cores);
    need.clamp(1_000, 5_000) as u64
}

/// Maximum total sleep one checkpoint call spends catching up a rate deficit.
/// Rate throttling is cooperative and best effort; this bound keeps a single
/// checkpoint from stalling indefinitely when other threads never checkpoint.
const MAX_RATE_SLEEP_PER_CHECKPOINT_US: u64 = 100_000;
/// Refresh interval for the cheap cached CPU-budget check used by host calls.
const CPU_CACHED_REFRESH_US: u64 = 10_000;
/// Fixed wake interval for the CPU-budget monitor thread.
const CPU_MONITOR_INTERVAL_MS: u64 = 50;
/// Small stack for the monitor thread (it only reads CPU time and sleeps).
const CPU_MONITOR_STACK_BYTES: usize = 128 * 1024;

struct CpuState {
    base_wall: Instant,
    base_cpu_us: u64,
}

static CPU_STATE: OnceLock<CpuState> = OnceLock::new();
static CPU_CHECKS: AtomicU64 = AtomicU64::new(0);
static CPU_THROTTLED: AtomicU64 = AtomicU64::new(0);
static CPU_THROTTLE_SLEEP_US: AtomicU64 = AtomicU64::new(0);
static CPU_THROTTLE_CAPPED: AtomicU64 = AtomicU64::new(0);
static CPU_LAST_CACHED_US: AtomicU64 = AtomicU64::new(u64::MAX);
static CPU_MONITOR: AtomicU8 = AtomicU8::new(0);

/// Evidence for the CPU budget/rate path, used by tests and the scheduler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpuSnapshot {
    pub budget_us: u64,
    pub rate_percent: u32,
    pub total_cores: u32,
    pub process_cpu_us: Option<u64>,
    pub rate_cpu_us: u64,
    pub elapsed_wall_us: u64,
    pub rate_allowance_us: u64,
    pub checks: u64,
    pub throttled: u64,
    pub throttle_sleep_us: u64,
    pub throttle_capped: u64,
    pub monitor_started: bool,
    pub source: &'static str,
}

fn cpu_state() -> &'static CpuState {
    CPU_STATE.get_or_init(|| {
        let (cpu_us, _source) = read_process_cpu();
        CpuState {
            base_wall: Instant::now(),
            base_cpu_us: cpu_us.unwrap_or(0),
        }
    })
}

/// Process-wide CPU time (user + system, all threads) in microseconds.
/// Primary path is in-process `getrusage(RUSAGE_SELF)`; `CLOCK_PROCESS_CPUTIME_ID`
/// is the fallback. Returns `None` when neither is available.
pub fn process_cpu_us() -> Option<u64> {
    read_process_cpu().0
}

fn read_process_cpu() -> (Option<u64>, &'static str) {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        if let Some(value) = cpu_sys::getrusage_cpu_us() {
            return (Some(value), "getrusage");
        }
        if let Some(value) = cpu_sys::clock_process_cpu_us() {
            return (Some(value), "clock_gettime");
        }
    }
    (None, "unavailable")
}

/// Checks the absolute CPU budget and then applies the cooperative rate
/// ceiling. Called at task checkpoints and task spawn/join/cancel/deadline.
pub fn cpu_checkpoint() {
    maybe_check_memory_pressure();
    let config = config_inner();
    if config.cpu_budget_us == 0 && config.cpu_rate_percent >= 100 {
        return;
    }
    if config.cpu_budget_us > 0 {
        ensure_cpu_monitor();
    }
    CPU_CHECKS.fetch_add(1, Ordering::Relaxed);
    let Some(observed_us) = process_cpu_us() else {
        return;
    };
    if config.cpu_budget_us > 0 && observed_us > config.cpu_budget_us {
        fail_fast_cpu_budget(observed_us, config.cpu_budget_us, "checkpoint");
    }
    if config.cpu_rate_percent < 100 {
        throttle_to_rate(config, observed_us);
    }
}

/// Cheap CPU-budget check for host calls that can block or allocate. The CPU
/// reading is refreshed at most every 10 ms; no rate throttling happens here.
pub fn cpu_check_cached() {
    let config = config_inner();
    if config.cpu_budget_us == 0 {
        return;
    }
    ensure_cpu_monitor();
    let state = cpu_state();
    let now_us = state.base_wall.elapsed().as_micros().min(u64::MAX as u128) as u64;
    let last = CPU_LAST_CACHED_US.load(Ordering::Relaxed);
    if last != u64::MAX && now_us.saturating_sub(last) < CPU_CACHED_REFRESH_US {
        return;
    }
    if CPU_LAST_CACHED_US
        .compare_exchange(last, now_us, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    if let Some(observed_us) = process_cpu_us() {
        if observed_us > config.cpu_budget_us {
            fail_fast_cpu_budget(observed_us, config.cpu_budget_us, "host call");
        }
    }
}

fn throttle_to_rate(config: &Config, initial_cpu_us: u64) {
    let state = cpu_state();
    let mut cpu_delta = initial_cpu_us.saturating_sub(state.base_cpu_us);
    let mut slept_us = 0u64;
    loop {
        let elapsed_us = state.base_wall.elapsed().as_micros().min(u64::MAX as u128) as u64;
        let allowed = rate_allowance_us(config.cpu_rate_percent, config.total_cores, elapsed_us);
        if cpu_delta <= allowed {
            return;
        }
        if slept_us >= MAX_RATE_SLEEP_PER_CHECKPOINT_US {
            CPU_THROTTLE_CAPPED.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let deficit = cpu_delta - allowed;
        let step = rate_sleep_step_us(deficit, config.cpu_rate_percent, config.total_cores)
            .min(MAX_RATE_SLEEP_PER_CHECKPOINT_US - slept_us);
        CPU_THROTTLED.fetch_add(1, Ordering::Relaxed);
        CPU_THROTTLE_SLEEP_US.fetch_add(step, Ordering::Relaxed);
        slept_us += step;
        std::thread::sleep(Duration::from_micros(step));
        if let Some(current) = process_cpu_us() {
            cpu_delta = current.saturating_sub(state.base_cpu_us);
        }
    }
}

/// Starts the runtime monitor thread when an absolute CPU budget is
/// configured. The monitor is the second fixed runtime thread (with the main
/// thread) counted in `FIXED_THREADS` by the scheduler's worker cap.
pub fn ensure_cpu_monitor() {
    if config_inner().cpu_budget_us == 0 {
        return;
    }
    if CPU_MONITOR
        .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("themis-resource-monitor".to_string())
        .stack_size(CPU_MONITOR_STACK_BYTES)
        .spawn(|| {
            CPU_MONITOR.store(2, Ordering::SeqCst);
            loop {
                std::thread::sleep(Duration::from_millis(CPU_MONITOR_INTERVAL_MS));
                let config = config_inner();
                if config.cpu_budget_us == 0 {
                    return;
                }
                if let Some(observed_us) = process_cpu_us() {
                    if observed_us > config.cpu_budget_us {
                        fail_fast_cpu_budget(observed_us, config.cpu_budget_us, "monitor");
                    }
                }
            }
        });
    if spawned.is_err() {
        CPU_MONITOR.store(3, Ordering::SeqCst);
    }
}

/// CPU budget/rate evidence for tests and diagnostics.
pub fn cpu_snapshot() -> CpuSnapshot {
    let config = config_inner();
    let state = cpu_state();
    let (process_cpu, source) = read_process_cpu();
    let elapsed_wall_us = state.base_wall.elapsed().as_micros().min(u64::MAX as u128) as u64;
    CpuSnapshot {
        budget_us: config.cpu_budget_us,
        rate_percent: config.cpu_rate_percent,
        total_cores: config.total_cores,
        process_cpu_us: process_cpu,
        rate_cpu_us: process_cpu
            .map(|cpu| cpu.saturating_sub(state.base_cpu_us))
            .unwrap_or(0),
        elapsed_wall_us,
        rate_allowance_us: rate_allowance_us(
            config.cpu_rate_percent,
            config.total_cores,
            elapsed_wall_us,
        ),
        checks: CPU_CHECKS.load(Ordering::Relaxed),
        throttled: CPU_THROTTLED.load(Ordering::Relaxed),
        throttle_sleep_us: CPU_THROTTLE_SLEEP_US.load(Ordering::Relaxed),
        throttle_capped: CPU_THROTTLE_CAPPED.load(Ordering::Relaxed),
        monitor_started: CPU_MONITOR.load(Ordering::SeqCst) == 2,
        source,
    }
}

/// CPU-budget fail-fast: clean diagnostic and exit 71. Reports the observed
/// process CPU time and the configured budget in microseconds.
pub fn fail_fast_cpu_budget(observed_us: u64, budget_us: u64, origin: &'static str) -> ! {
    let _ = FAILING.swap(true, Ordering::SeqCst);
    let mut err = std::io::stderr().lock();
    let _ = std::io::Write::write_fmt(
        &mut err,
        format_args!(
            "themis-runtime: RES-E-CPU-BUDGET: process CPU time {} microseconds exceeded the configured budget of {} microseconds (detected at {})\n",
            observed_us, budget_us, origin
        ),
    );
    let _ = std::io::Write::flush(&mut err);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::process::exit(EXIT_CPU_BUDGET);
}

#[cfg(target_os = "macos")]
mod cpu_sys {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Timeval {
        tv_sec: i64,
        tv_usec: i32,
    }

    #[repr(C)]
    struct Rusage {
        ru_utime: Timeval,
        ru_stime: Timeval,
        opaque: [i64; 14],
    }

    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }

    extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }

    const RUSAGE_SELF: i32 = 0;
    // `_CLOCK_PROCESS_CPUTIME_ID` in macOS `<time.h>` is 12.
    const CLOCK_PROCESS_CPUTIME_ID: i32 = 12;

    fn timeval_us(sec: i64, usec: i32) -> u64 {
        let total = (sec.max(0) as u128)
            .saturating_mul(1_000_000)
            .saturating_add(usec.max(0) as u128);
        total.min(u64::MAX as u128) as u64
    }

    pub fn getrusage_cpu_us() -> Option<u64> {
        let mut usage: Rusage = unsafe { std::mem::zeroed() };
        let rc = unsafe { getrusage(RUSAGE_SELF, &mut usage) };
        if rc != 0 {
            return None;
        }
        let user = timeval_us(usage.ru_utime.tv_sec, usage.ru_utime.tv_usec);
        let system = timeval_us(usage.ru_stime.tv_sec, usage.ru_stime.tv_usec);
        Some(user.saturating_add(system))
    }

    pub fn clock_process_cpu_us() -> Option<u64> {
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
        if rc != 0 {
            return None;
        }
        let total = (ts.tv_sec.max(0) as u128)
            .saturating_mul(1_000_000)
            .saturating_add((ts.tv_nsec.max(0) as u128) / 1_000);
        Some(total.min(u64::MAX as u128) as u64)
    }
}

#[cfg(target_os = "linux")]
mod cpu_sys {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Timeval {
        tv_sec: i64,
        tv_usec: i64,
    }

    #[repr(C)]
    struct Rusage {
        ru_utime: Timeval,
        ru_stime: Timeval,
        opaque: [i64; 14],
    }

    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }

    extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }

    const RUSAGE_SELF: i32 = 0;
    const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;

    fn timeval_us(sec: i64, usec: i64) -> u64 {
        let total = (sec.max(0) as u128)
            .saturating_mul(1_000_000)
            .saturating_add(usec.max(0) as u128);
        total.min(u64::MAX as u128) as u64
    }

    pub fn getrusage_cpu_us() -> Option<u64> {
        let mut usage: Rusage = unsafe { std::mem::zeroed() };
        let rc = unsafe { getrusage(RUSAGE_SELF, &mut usage) };
        if rc != 0 {
            return None;
        }
        let user = timeval_us(usage.ru_utime.tv_sec, usage.ru_utime.tv_usec);
        let system = timeval_us(usage.ru_stime.tv_sec, usage.ru_stime.tv_usec);
        Some(user.saturating_add(system))
    }

    pub fn clock_process_cpu_us() -> Option<u64> {
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let rc = unsafe { clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts) };
        if rc != 0 {
            return None;
        }
        let total = (ts.tv_sec.max(0) as u128)
            .saturating_mul(1_000_000)
            .saturating_add((ts.tv_nsec.max(0) as u128) / 1_000);
        Some(total.min(u64::MAX as u128) as u64)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod cpu_sys {
    pub fn getrusage_cpu_us() -> Option<u64> {
        None
    }
    pub fn clock_process_cpu_us() -> Option<u64> {
        None
    }
}

// ---------------------------------------------------------------------------
// Local default detection (direct launch without the wrapper contract)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn detect_memory() -> Option<(u64, u64)> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};

    extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> c_int;
        fn host_statistics64(host: u32, flavor: i32, info: *mut u8, count: *mut u32) -> c_int;
        fn mach_host_self() -> u32;
    }

    fn sysctl_u64(name: &str) -> Option<u64> {
        let c_name = CString::new(name).ok()?;
        let mut value: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        let result = unsafe {
            sysctlbyname(
                c_name.as_ptr(),
                &mut value as *mut u64 as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if result == 0 {
            Some(value)
        } else {
            None
        }
    }

    fn u32_at(raw: &[u8; 416], offset: usize) -> u32 {
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&raw[offset..offset + 4]);
        u32::from_ne_bytes(bytes)
    }

    let total = sysctl_u64("hw.memsize")?;
    let page_size = sysctl_u64("hw.pagesize").unwrap_or(16384);
    let mut raw = [0u8; 416];
    let mut count: u32 = 104;
    let result = unsafe { host_statistics64(mach_host_self(), 4, raw.as_mut_ptr(), &mut count) };
    if result != 0 {
        return Some((total, total));
    }
    let pages = u32_at(&raw, 0) as u64
        + u32_at(&raw, 8) as u64
        + u32_at(&raw, 88) as u64
        + u32_at(&raw, 92) as u64;
    let available = pages.saturating_mul(page_size).min(total);
    Some((total, available))
}

#[cfg(target_os = "linux")]
fn detect_memory() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = None;
    let mut available = None;
    for line in text.lines() {
        let (name, rest) = line.split_once(':')?;
        let value = rest.split_whitespace().next()?.parse::<u64>().ok()?;
        match name.trim() {
            "MemTotal" => total = Some(value.saturating_mul(1024)),
            "MemAvailable" => available = Some(value.saturating_mul(1024)),
            _ => {}
        }
    }
    let total = total?;
    let available = available.unwrap_or(total);
    Some((total, available))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn detect_memory() -> Option<(u64, u64)> {
    None
}

#[cfg(target_os = "macos")]
fn detect_cores() -> Option<(u32, u32)> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};
    extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> c_int;
    }
    let c_name = CString::new("hw.logicalcpu").ok()?;
    let mut value: u32 = 0;
    let mut len = std::mem::size_of::<u32>();
    let result = unsafe {
        sysctlbyname(
            c_name.as_ptr(),
            &mut value as *mut u32 as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if result == 0 && value > 0 {
        Some((value, value))
    } else {
        None
    }
}

#[cfg(not(target_os = "macos"))]
fn detect_cores() -> Option<(u32, u32)> {
    let count = std::thread::available_parallelism().ok()?.get() as u32;
    if count > 0 {
        Some((count, count))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(values: &[(&str, &str)]) -> Vec<(String, String)> {
        values
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn default_policy_from_detection_uses_85_percent_and_available() {
        let total = 16 * 1024 * 1024 * 1024u64;
        let available = 12 * 1024 * 1024 * 1024u64;
        let config =
            config_from_pairs(&[], Some((total, available)), Some((10, 10))).expect("config");
        assert_eq!(config.limit_bytes, available);
        assert_eq!(config.capacity_bytes, available - config.reserve_bytes);
        assert_eq!(config.jobs, 8);
        assert_eq!(config.max_threads, 10);
        assert_eq!(config.max_tasks, 72);
        assert_eq!(config.cpu_rate_percent, 85);
        assert_eq!(config.cpu_budget_us, 0);
        assert_eq!(config.policy, "auto");
        assert_eq!(config.detection, "os");
        let _ = take_warnings();
        // More than 85 percent free: the percentage binds.
        let config = config_from_pairs(&[], Some((total, total)), Some((10, 10))).expect("config");
        assert_eq!(config.limit_bytes, PERCENT * total / 100);
        let _ = take_warnings();
    }

    #[test]
    fn fallback_when_detection_is_unavailable() {
        let config = config_from_pairs(&[], None, None).expect("config");
        assert_eq!(config.limit_bytes, FALLBACK_MEMORY);
        assert_eq!(config.jobs, 1);
        assert_eq!(config.detection, "fallback");
        let warnings = take_warnings();
        assert!(warnings
            .iter()
            .any(|(code, _)| *code == "RES-W-DETECTION-FALLBACK"));
    }

    #[test]
    fn explicit_contract_values_are_honoured_and_validated() {
        let total = 16 * 1024 * 1024 * 1024u64;
        let config = config_from_pairs(
            &pairs(&[
                ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "67108864"),
                ("THEMIS_RESOURCE_JOBS", "2"),
                ("THEMIS_RESOURCE_MAX_TASKS", "8"),
                ("THEMIS_RESOURCE_MAX_THREADS", "4"),
                ("THEMIS_RESOURCE_CPU_BUDGET_US", "5000000"),
                ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "50"),
            ]),
            Some((total, 12 * 1024 * 1024 * 1024)),
            Some((8, 8)),
        )
        .expect("config");
        assert_eq!(config.limit_bytes, 67_108_864);
        assert_eq!(config.jobs, 2);
        assert_eq!(config.max_tasks, 8);
        assert_eq!(config.max_threads, 4);
        assert_eq!(config.cpu_budget_us, 5_000_000);
        assert_eq!(config.cpu_rate_percent, 50);
        assert_eq!(config.policy, "explicit");
        let _ = take_warnings();

        // Explicit above the hard ceiling is clamped with a warning.
        let config = config_from_pairs(
            &pairs(&[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "68719476736")]),
            Some((total, 4 * 1024 * 1024 * 1024)),
            Some((8, 8)),
        )
        .expect("config");
        assert_eq!(config.limit_bytes, 4 * 1024 * 1024 * 1024);
        assert!(take_warnings()
            .iter()
            .any(|(code, _)| *code == "RES-W-MEMORY-CLAMPED"));
    }

    #[test]
    fn invalid_or_too_small_environment_is_a_clean_error() {
        let total = 16 * 1024 * 1024 * 1024u64;
        for (env, code, exit) in [
            (
                vec![("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "abc")],
                "RES-E-MEMORY-FORMAT",
                2,
            ),
            (
                vec![("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "8388608")],
                "RES-E-MEMORY-RANGE",
                2,
            ),
            (vec![("THEMIS_RESOURCE_JOBS", "0")], "RES-E-JOBS-RANGE", 2),
            (vec![("THEMIS_RESOURCE_JOBS", "257")], "RES-E-JOBS-RANGE", 2),
            (
                vec![("THEMIS_RESOURCE_MAX_TASKS", "5000")],
                "RES-E-TASKS-RANGE",
                2,
            ),
            (
                vec![("THEMIS_RESOURCE_MAX_THREADS", "2")],
                "RES-E-THREADS-RANGE",
                2,
            ),
            (
                vec![("THEMIS_RESOURCE_CPU_RATE_PERCENT", "101")],
                "RES-E-CPU-RATE-RANGE",
                2,
            ),
            (
                vec![("THEMIS_RESOURCE_CPU_BUDGET_US", "soon")],
                "RES-E-CPU-BUDGET-FORMAT",
                2,
            ),
            (
                vec![("THEMIS_RESOURCE_CPU_BUDGET_US", "0")],
                "RES-E-CPU-BUDGET-FORMAT",
                2,
            ),
            (
                vec![("THEMIS_RESOURCE_CPU_BUDGET_US", "-1")],
                "RES-E-CPU-BUDGET-FORMAT",
                2,
            ),
        ] {
            let error = config_from_pairs(&pairs(&env), Some((total, total)), Some((8, 8)))
                .expect_err("error");
            assert_eq!(error.code, code, "env {:?}", env);
            assert_eq!(error.exit_code, exit);
            let _ = take_warnings();
        }
        // A detected policy below 16 MiB is refused with the resource status.
        let error = config_from_pairs(&[], Some((8 * 1024 * 1024, 8 * 1024 * 1024)), Some((2, 2)))
            .expect_err("error");
        assert_eq!(error.code, "RES-E-MEMORY-TOO-LOW");
        assert_eq!(error.exit_code, EXIT_MEMORY_QUOTA);
        let _ = take_warnings();
    }

    #[test]
    fn budget_charges_credits_and_refuses() {
        let mut budget = Budget::new(1000);
        assert!(budget.try_charge(400, true));
        assert!(budget.try_charge(600, false));
        assert_eq!(budget.accounted, 1000);
        assert_eq!(budget.peak, 1000);
        assert!(!budget.try_charge(1, true));
        assert_eq!(budget.refusals_explicit, 1);
        assert!(!budget.try_charge(1, false));
        assert_eq!(budget.refusals_implicit, 1);
        budget.release(400);
        assert_eq!(budget.accounted, 600);
        assert!(budget.try_charge(400, true));
        assert_eq!(budget.peak, 1000);
        // Zero-size charges never consume capacity.
        assert!(budget.try_charge(0, false));
    }

    #[test]
    fn wrapper_contract_limit_is_honoured_without_reclamping() {
        let total = 16 * 1024 * 1024 * 1024u64;
        let config = config_from_pairs(
            &pairs(&[
                ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "7000000000"),
                ("THEMIS_RESOURCE_POLICY", "auto"),
                ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
                ("THEMIS_RESOURCE_USABLE_CORES", "10"),
                ("THEMIS_RESOURCE_JOBS", "8"),
                ("THEMIS_RESOURCE_MAX_TASKS", "72"),
                ("THEMIS_RESOURCE_MAX_THREADS", "10"),
                ("THEMIS_RESOURCE_CPU_BUDGET_US", "auto"),
                ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "85"),
            ]),
            Some((total, 6 * 1024 * 1024 * 1024)),
            Some((10, 10)),
        )
        .expect("config");
        assert_eq!(config.limit_bytes, 7_000_000_000);
        assert_eq!(config.capacity_bytes, 7_000_000_000 - config.reserve_bytes);
        assert_eq!(config.cpu_budget_us, 0);
        assert_eq!(config.policy, "auto");
        assert_eq!(config.detection, "os");
        assert!(!take_warnings()
            .iter()
            .any(|(code, _)| *code == "RES-W-MEMORY-CLAMPED"));
    }

    #[test]
    fn config_exposes_contract_for_scheduler_consumers() {
        let config = config_from_pairs(
            &pairs(&[
                ("THEMIS_RESOURCE_JOBS", "4"),
                ("THEMIS_RESOURCE_MAX_TASKS", "20"),
                ("THEMIS_RESOURCE_MAX_THREADS", "6"),
                ("THEMIS_RESOURCE_TOTAL_CORES", "12"),
                ("THEMIS_RESOURCE_USABLE_CORES", "8"),
            ]),
            Some((16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024)),
            Some((12, 8)),
        )
        .expect("config");
        assert_eq!(config.jobs, 4);
        assert_eq!(config.max_tasks, 20);
        assert_eq!(config.max_threads, 6);
        assert_eq!(config.total_cores, 12);
        assert_eq!(config.usable_cores, 8);
        let _ = take_warnings();
    }

    #[test]
    fn cpu_budget_auto_empty_and_absent_mean_no_cap_zero_is_rejected() {
        let total = 16 * 1024 * 1024 * 1024u64;
        for value in ["auto", "AUTO", ""] {
            let config = config_from_pairs(
                &pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", value)]),
                Some((total, total)),
                Some((10, 10)),
            )
            .expect("auto budget");
            assert_eq!(config.cpu_budget_us, 0, "value {value:?}");
            assert_eq!(config.policy, "auto");
            let _ = take_warnings();
        }
        let error = config_from_pairs(
            &pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", "0")]),
            Some((total, total)),
            Some((10, 10)),
        )
        .expect_err("zero CPU budget");
        assert_eq!(error.code, "RES-E-CPU-BUDGET-FORMAT");
        assert_eq!(error.exit_code, 2);
        assert!(error.message.contains("must be positive"));
        let _ = take_warnings();
        let config = config_from_pairs(
            &pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", "7")]),
            Some((total, total)),
            Some((10, 10)),
        )
        .expect("positive budget");
        assert_eq!(config.cpu_budget_us, 7);
        assert_eq!(config.policy, "explicit");
        let _ = take_warnings();
    }

    #[test]
    fn memory_pressure_decision_is_bounded() {
        let gib = 1024 * 1024 * 1024u64;
        let total = 16 * gib;
        let capacity = 14 * 1024 * 1024u64;
        let near = 13 * 1024 * 1024u64;
        let far = 4 * 1024 * 1024u64;
        // Far below the accounted budget: pressure never fires.
        assert_eq!(
            memory_pressure_reason(0, total, far, capacity, Some(2 * gib), Some(0)),
            None
        );
        // Near budget and below the emergency floor: breach.
        let floor = emergency_memory_floor(total);
        assert_eq!(
            memory_pressure_reason(floor - 1, total, near, capacity, None, None),
            Some("available memory below emergency floor")
        );
        assert_eq!(
            memory_pressure_reason(floor, total, near, capacity, None, None),
            None
        );
        // Swap growth above max(1 MiB, 1 percent total) while near budget.
        let small_total = 1 * gib;
        let small_cap = 14 * 1024 * 1024u64;
        let small_near = 13 * 1024 * 1024u64;
        let enough_available = emergency_memory_floor(small_total) + 1;
        let threshold = (small_total / 100).max(1024 * 1024);
        assert_eq!(
            memory_pressure_reason(
                enough_available,
                small_total,
                small_near,
                small_cap,
                Some(threshold + 2),
                Some(1)
            ),
            Some("swap usage growing while near memory budget")
        );
        assert_eq!(
            memory_pressure_reason(
                enough_available,
                small_total,
                small_near,
                small_cap,
                Some(threshold),
                Some(1)
            ),
            None
        );
        // No accounting capacity: never fires.
        assert_eq!(
            memory_pressure_reason(0, total, near, 0, Some(2 * gib), Some(0)),
            None
        );
        // The probe exposes swap usage on the reference macOS host.
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        assert!(swap_used_bytes().is_some());
    }

    #[test]
    fn rate_allowance_and_sleep_steps_are_bounded() {
        // 1 percent of 10 cores is 0.1 CPU-seconds per wall second.
        assert_eq!(rate_allowance_us(1, 10, 1_000_000), 100_000);
        assert_eq!(rate_allowance_us(85, 10, 1_000_000), 8_500_000);
        assert_eq!(rate_allowance_us(100, 10, 1_000_000), 10_000_000);
        assert_eq!(rate_allowance_us(85, 10, 0), 0);
        assert_eq!(rate_allowance_us(101, 1, 1_000_000), 1_000_000);
        // Sleep steps catch up the deficit in 1..=5 ms increments.
        assert_eq!(rate_sleep_step_us(100, 1, 10), 1_000);
        assert_eq!(rate_sleep_step_us(500, 1, 10), 5_000);
        assert_eq!(rate_sleep_step_us(10_000, 1, 10), 5_000);
        assert_eq!(rate_sleep_step_us(1, 1, 10), 1_000);
        assert_eq!(rate_sleep_step_us(u64::MAX, 100, 1), 5_000);
        // A higher rate needs less sleep for the same deficit.
        let slow = rate_sleep_step_us(2_000, 1, 10);
        let fast = rate_sleep_step_us(2_000, 50, 10);
        assert!(fast <= slow);
    }

    #[test]
    fn process_cpu_reader_reports_monotonic_time() {
        let first = process_cpu_us().expect("in-process CPU reader available");
        let spin_until = Instant::now() + Duration::from_millis(5);
        while Instant::now() < spin_until {
            std::hint::spin_loop();
        }
        let second = process_cpu_us().expect("in-process CPU reader available");
        assert!(second >= first, "process CPU time went backwards");
        assert!(second > 0);
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            assert!(cpu_sys::clock_process_cpu_us().is_some());
        }
    }

    #[test]
    fn cpu_snapshot_reports_config_and_rate_fields() {
        let config = config_inner();
        let snapshot = cpu_snapshot();
        assert_eq!(snapshot.budget_us, config.cpu_budget_us);
        assert_eq!(snapshot.rate_percent, config.cpu_rate_percent);
        assert_eq!(snapshot.total_cores, config.total_cores);
        assert_eq!(
            snapshot.rate_allowance_us,
            rate_allowance_us(
                snapshot.rate_percent,
                snapshot.total_cores,
                snapshot.elapsed_wall_us
            )
        );
        assert!(snapshot.rate_cpu_us <= snapshot.process_cpu_us.unwrap_or(u64::MAX));
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            assert!(snapshot.process_cpu_us.is_some());
            assert!(matches!(snapshot.source, "getrusage" | "clock_gettime"));
        }
        let _ = take_warnings();
    }
}

//! Bounded worker-pool task scheduler for the structured task ABI.
//!
//! The five published task symbols (`themis_rt_task_spawn`, `task_join`,
//! `task_cancel`, `task_checkpoint`, `task_set_deadline`) keep their ABI 0.5.0
//! signatures, status codes and cooperative scope semantics. The scheduler in
//! this module replaces the old one-OS-thread-per-task implementation for
//! `task_spawn` with a fixed pool of `N` worker threads, per-worker deques,
//! work stealing and target-first join helping. See
//! `docs/design/runtime-task-scheduler.md` for the design and the test plan.
//!
//! The module uses only the Rust standard library: the standard-library QA
//! harness compiles `host-runtime/src/lib.rs` directly with `rustc` and no
//! dependencies, and the LLVM build embeds the crate's static archive.

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread;

use crate::{TaskCompletion, TaskEntry};

/// `task_join` status recorded when a child body panics.
pub const TASK_STATUS_PANIC: i64 = -2;

/// Fixed stack reservation for each worker thread (the same 2 MiB that Rust
/// uses for a default spawned thread in the previous thread-per-task code).
pub const WORKER_STACK_BYTES: usize = 2 * 1024 * 1024;
/// Conservative size estimate for one queued job slot.
pub const QUEUE_SLOT_BYTES: u64 = 64;
/// Fixed per-outstanding-task estimate charged to the memory admission budget.
pub const TASK_ESTIMATE_BYTES: u64 = 64 * 1024;
/// Memory budget used when physical memory detection fails.
pub const FALLBACK_MEMORY_BYTES: u64 = 128 * 1024 * 1024;
/// Worker count used when physical memory detection fails and no explicit
/// worker count was configured.
pub const FALLBACK_WORKERS: usize = 1;
pub const MIN_WORKERS: usize = 1;
pub const MAX_WORKERS: usize = 256;
pub const MAX_QUEUE_CAPACITY: usize = 4096;
pub const DEFAULT_QUEUE_FLOOR: usize = 64;
/// Hard cap on live task handles (running + queued), matching the runtime
/// resource contract's `THEMIS_RESOURCE_MAX_TASKS` maximum.
pub const MAX_LIVE_TASKS: usize = 4096;
/// Hard cap on runtime-created threads including the main and monitor threads.
pub const MAX_THREADS_LIMIT: usize = 4096;
/// Minimum `max_threads` value: main + monitor + at least one worker.
pub const MIN_THREADS: usize = FIXED_THREADS + 1;
/// Main thread plus one runtime monitor/helper thread, matching the runtime
/// resource manager's `FIXED_THREADS`.
pub const FIXED_THREADS: usize = 2;

/// QOS class constants from `<sys/qos.h>` on macOS (u32 values of `qos_class_t`).
const QOS_CLASS_USER_INITIATED: u32 = 0x19;
const QOS_CLASS_DEFAULT: u32 = 0x15;
const QOS_CLASS_UTILITY: u32 = 0x11;
const QOS_CLASS_BACKGROUND: u32 = 0x09;
/// `THREAD_AFFINITY_POLICY` and its count from `<mach/thread_policy.h>`.
const THREAD_AFFINITY_POLICY: u32 = 4;
const THREAD_AFFINITY_POLICY_COUNT: u32 = 1;
/// `PRIO_DARWIN_THREAD` / `PRIO_DARWIN_BG` from `<sys/resource.h>`.
const PRIO_DARWIN_THREAD: i32 = 3;
const PRIO_DARWIN_BG: i32 = 0x1000;

/// Worker quality-of-service / priority class (pool-wide; the ABI has no
/// per-task priority argument).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerPriority {
    Default,
    UserInitiated,
    Utility,
    Background,
}

impl WorkerPriority {
    pub fn as_str(self) -> &'static str {
        match self {
            WorkerPriority::Default => "default",
            WorkerPriority::UserInitiated => "user_initiated",
            WorkerPriority::Utility => "utility",
            WorkerPriority::Background => "background",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "default" => Some(WorkerPriority::Default),
            "user_initiated" | "user-initiated" | "userinitiated" => {
                Some(WorkerPriority::UserInitiated)
            }
            "utility" => Some(WorkerPriority::Utility),
            "background" => Some(WorkerPriority::Background),
            _ => None,
        }
    }

    fn qos_class(self) -> u32 {
        match self {
            WorkerPriority::Default => QOS_CLASS_DEFAULT,
            WorkerPriority::UserInitiated => QOS_CLASS_USER_INITIATED,
            WorkerPriority::Utility => QOS_CLASS_UTILITY,
            WorkerPriority::Background => QOS_CLASS_BACKGROUND,
        }
    }
}

/// Whether the worker startup attempts the experimental Mach affinity hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AffinityMode {
    Auto,
    Off,
}

impl AffinityMode {
    pub fn as_str(self) -> &'static str {
        match self {
            AffinityMode::Auto => "auto",
            AffinityMode::Off => "off",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "auto" | "on" | "1" | "true" => Some(AffinityMode::Auto),
            "off" | "0" | "false" | "none" => Some(AffinityMode::Off),
            _ => None,
        }
    }
}

/// Recorded outcome of the best-effort affinity attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AffinityStatus {
    Pending,
    Applied,
    Unsupported,
    Disabled,
    UnsupportedPlatform,
}

/// Recorded outcome of the best-effort priority (QoS) attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriorityStatus {
    Pending,
    Applied,
    Unsupported,
    BackgroundFallback,
    UnsupportedPlatform,
}

impl AffinityStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            AffinityStatus::Pending => "pending",
            AffinityStatus::Applied => "applied",
            AffinityStatus::Unsupported => "unsupported",
            AffinityStatus::Disabled => "disabled",
            AffinityStatus::UnsupportedPlatform => "unsupported_platform",
        }
    }
}

impl PriorityStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            PriorityStatus::Pending => "pending",
            PriorityStatus::Applied => "applied",
            PriorityStatus::Unsupported => "unsupported",
            PriorityStatus::BackgroundFallback => "background_fallback",
            PriorityStatus::UnsupportedPlatform => "unsupported_platform",
        }
    }
}

/// Which precedence layer supplied a configuration knob.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigSource {
    Auto,
    Api,
    Env,
    Argv,
}

impl ConfigSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ConfigSource::Auto => "auto",
            ConfigSource::Api => "api",
            ConfigSource::Env => "env",
            ConfigSource::Argv => "argv",
        }
    }
}

/// Rust-only configuration for the process scheduler. Every field is optional
/// so a source can set one knob without overriding lower-precedence sources for
/// the others. Settable through `scheduler_configure` before the first task;
/// command-line flags and environment variables take precedence over it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub workers: Option<usize>,
    pub queue_capacity: Option<usize>,
    /// Canonical `THEMIS_RESOURCE_MAX_TASKS` live-task cap; the queue capacity
    /// is `max(1, max_tasks - workers_effective)` when no direct queue value
    /// is supplied.
    pub max_tasks: Option<usize>,
    /// Canonical `THEMIS_RESOURCE_MAX_THREADS`; caps an automatic worker count
    /// at `max(1, max_threads - FIXED_THREADS)`.
    pub max_threads: Option<usize>,
    pub memory_budget_bytes: Option<u64>,
    pub priority: Option<WorkerPriority>,
    pub affinity: Option<AffinityMode>,
    pub log: Option<bool>,
}

/// Errors from `scheduler_configure`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchedulerConfigError {
    AlreadyInitialized,
    Invalid(String),
}

/// Per-worker startup report. `affinity_rc` is the `thread_policy_set`
/// return (`0` = `KERN_SUCCESS`, `46` = `KERN_NOT_SUPPORTED` on the recorded
/// macOS 27.3.1 arm64 host); `qos_rc` is the
/// `pthread_set_qos_class_self_np` return (`0` success, otherwise errno).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerReport {
    pub index: usize,
    pub affinity_tag: i32,
    pub affinity_requested: bool,
    pub affinity_rc: i32,
    pub affinity_status: AffinityStatus,
    pub qos_requested: u32,
    pub qos_rc: i32,
    pub qos_observed: u32,
    pub qos_relative: i32,
    pub priority_status: PriorityStatus,
}

/// Snapshot of the process scheduler. All values are recorded under the
/// admission lock or atomics; see the design note section 7.1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulerStats {
    pub initialized: bool,
    pub workers_policy: usize,
    pub workers_effective: usize,
    pub workers_started: usize,
    pub worker_stack_bytes: usize,
    pub queue_capacity: usize,
    pub max_tasks: usize,
    pub max_threads: usize,
    pub queued: usize,
    pub live_tasks: usize,
    pub peak_live_tasks: usize,
    pub running: usize,
    pub peak_running: usize,
    pub submitted: u64,
    pub completed: u64,
    pub panicked: u64,
    pub stolen: u64,
    pub helped: u64,
    pub refused_capacity: u64,
    pub refused_tasks: u64,
    pub refused_memory: u64,
    pub refused_no_workers: u64,
    pub memory_budget_bytes: u64,
    pub fixed_reserve_bytes: u64,
    pub task_admission_budget_bytes: u64,
    pub committed_task_bytes: u64,
    pub peak_committed_task_bytes: u64,
    pub cpu_total: usize,
    pub cpu_usable: usize,
    pub cpu_budget_us: u64,
    pub cpu_rate_percent: u32,
    pub cpu_total_cores: u32,
    pub total_ram_bytes: Option<u64>,
    pub config_fallback: bool,
    pub workers_source: ConfigSource,
    pub queue_source: ConfigSource,
    pub memory_source: ConfigSource,
    pub priority_source: ConfigSource,
    pub affinity_source: ConfigSource,
    pub priority: WorkerPriority,
    pub affinity: AffinityMode,
    pub affinity_status: AffinityStatus,
    pub priority_status: PriorityStatus,
    pub warnings: u64,
}

/// Resolved immutable configuration for one scheduler instance.
#[derive(Clone, Debug)]
struct ResolvedConfig {
    cpu_total: usize,
    cpu_usable: usize,
    cpu_budget_us: u64,
    cpu_rate_percent: u32,
    cpu_total_cores: u32,
    total_ram_bytes: Option<u64>,
    perflevel0: usize,
    workers_policy: usize,
    workers_effective: usize,
    queue_capacity: usize,
    max_tasks: usize,
    max_threads: usize,
    memory_budget_bytes: u64,
    fixed_reserve_bytes: u64,
    task_admission_budget_bytes: u64,
    priority: WorkerPriority,
    affinity: AffinityMode,
    log: bool,
    config_fallback: bool,
    workers_source: ConfigSource,
    queue_source: ConfigSource,
    memory_source: ConfigSource,
    priority_source: ConfigSource,
    affinity_source: ConfigSource,
    warning_messages: Vec<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// `C_policy = floor(85 * total / 100)`; `workers = clamp(min(usable, C_policy), 1, 256)`.
pub fn workers_for_cpus(cpu_total: usize, cpu_usable: usize) -> usize {
    let total = cpu_total.max(1);
    let usable = if cpu_usable == 0 {
        total
    } else {
        cpu_usable.min(total)
    };
    let policy = ((85u128 * total as u128) / 100) as usize;
    usable.min(policy).clamp(MIN_WORKERS, MAX_WORKERS)
}

/// Default queue capacity: `clamp(max(64, 4 * workers), 1, 4096)`.
pub fn default_queue_capacity(workers: usize) -> usize {
    workers
        .saturating_mul(4)
        .max(DEFAULT_QUEUE_FLOOR)
        .clamp(1, MAX_QUEUE_CAPACITY)
}

/// Parses a size with an optional unit suffix (`MB`, `MiB`, `GB`, `GiB`; bare
/// integer means MiB). Returns `None` for malformed, zero or overflowing input.
pub fn parse_size_bytes(text: &str) -> Option<u64> {
    if text.is_empty() || !text.is_ascii() || text != text.trim() {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let (digits, multiplier) = if let Some(rest) = lower.strip_suffix("mib") {
        (rest, 1_048_576u128)
    } else if let Some(rest) = lower.strip_suffix("mb") {
        (rest, 1_000_000u128)
    } else if let Some(rest) = lower.strip_suffix("gib") {
        (rest, 1_073_741_824u128)
    } else if let Some(rest) = lower.strip_suffix("gb") {
        (rest, 1_000_000_000u128)
    } else {
        (lower.as_str(), 1_048_576u128)
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: u128 = digits.parse().ok()?;
    let bytes = value.checked_mul(multiplier)?;
    if bytes == 0 || bytes > u64::MAX as u128 {
        return None;
    }
    Some(bytes as u64)
}

fn parse_bool(text: &str) -> Option<bool> {
    match text.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_workers(text: &str) -> Result<Option<usize>, String> {
    if text.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    match text.parse::<usize>() {
        Ok(value) if (MIN_WORKERS..=MAX_WORKERS).contains(&value) => Ok(Some(value)),
        _ => Err(format!(
            "workers value '{}' is not auto or an integer in {}..={}",
            text, MIN_WORKERS, MAX_WORKERS
        )),
    }
}

fn parse_queue(text: &str) -> Result<usize, String> {
    match text.parse::<usize>() {
        Ok(value) if (1..=MAX_QUEUE_CAPACITY).contains(&value) => Ok(value),
        _ => Err(format!(
            "queue value '{}' is not an integer in 1..={}",
            text, MAX_QUEUE_CAPACITY
        )),
    }
}

fn parse_max_threads(text: &str) -> Result<usize, String> {
    match text.parse::<usize>() {
        Ok(value) if (MIN_THREADS..=MAX_THREADS_LIMIT).contains(&value) => Ok(value),
        _ => Err(format!(
            "max_threads value '{}' is not an integer in {}..={}",
            text, MIN_THREADS, MAX_THREADS_LIMIT
        )),
    }
}

fn parse_memory(text: &str) -> Result<Option<u64>, String> {
    if text.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    match parse_size_bytes(text) {
        Some(bytes) => Ok(Some(bytes)),
        None => Err(format!(
            "memory value '{}' is not auto or a size with MB/MiB/GB/GiB",
            text
        )),
    }
}

fn parse_unsigned_bytes(text: &str) -> Result<u64, String> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "bytes value '{}' is not a decimal byte count",
            text
        ));
    }
    match text.parse::<u64>() {
        Ok(value) if value > 0 => Ok(value),
        _ => Err(format!("bytes value '{}' is zero or overflows", text)),
    }
}

fn parse_priority(text: &str) -> Result<WorkerPriority, String> {
    WorkerPriority::parse(text).ok_or_else(|| {
        format!(
            "priority value '{}' is not default, user_initiated, utility or background",
            text
        )
    })
}

fn parse_affinity(text: &str) -> Result<AffinityMode, String> {
    AffinityMode::parse(text).ok_or_else(|| format!("affinity value '{}' is not auto or off", text))
}

/// Pending configuration sources collected before the pool initializes.
#[derive(Default)]
struct Pending {
    api: SchedulerConfig,
    argv: SchedulerConfig,
    argv_warnings: Vec<String>,
    frozen: bool,
}

fn pending() -> MutexGuard<'static, Pending> {
    static PENDING: OnceLock<Mutex<Pending>> = OnceLock::new();
    lock(PENDING.get_or_init(|| Mutex::new(Pending::default())))
}

/// Recognizes `--themis-runtime-*` flags. Returns the knob index and the
/// inline `=value` when present. Unknown `--themis-runtime-*` names return
/// `None` and stay in the application argument list.
fn split_runtime_flag(text: &str) -> Option<(usize, Option<&str>)> {
    const FLAGS: [(&str, usize); 6] = [
        ("--themis-runtime-workers", 0),
        ("--themis-runtime-task-queue", 1),
        ("--themis-runtime-memory", 2),
        ("--themis-runtime-priority", 3),
        ("--themis-runtime-affinity", 4),
        ("--themis-runtime-scheduler-log", 5),
    ];
    for (name, index) in FLAGS {
        if text == name {
            return Some((index, None));
        }
        if let Some(rest) = text.strip_prefix(name) {
            if let Some(value) = rest.strip_prefix('=') {
                return Some((index, Some(value)));
            }
        }
    }
    None
}

fn apply_parsed(
    config: &mut SchedulerConfig,
    index: usize,
    value: &str,
    warnings: &mut Vec<String>,
) {
    let outcome: Result<(), String> = match index {
        0 => parse_workers(value).map(|v| config.workers = v),
        1 => parse_queue(value).map(|v| config.queue_capacity = Some(v)),
        2 => parse_memory(value).map(|v| config.memory_budget_bytes = v),
        3 => parse_priority(value).map(|v| config.priority = Some(v)),
        4 => parse_affinity(value).map(|v| config.affinity = Some(v)),
        5 => parse_bool(value)
            .ok_or_else(|| format!("log value '{}' is not 0, 1, true or false", value))
            .map(|v| config.log = Some(v)),
        _ => Ok(()),
    };
    if let Err(message) = outcome {
        warnings.push(format!("ignoring invalid value: {}", message));
    }
}

/// Parses and removes recognized `--themis-runtime-*` flags from `args`.
/// Returns the application arguments that remain, the parsed config and
/// warning messages. Recognized flags are consumed even when their value is
/// invalid; unknown `--themis-runtime-*` flags and all other arguments remain.
fn parse_argv(args: &[Vec<u8>]) -> (SchedulerConfig, Vec<Vec<u8>>, Vec<String>) {
    let mut config = SchedulerConfig::default();
    let mut remaining = Vec::new();
    let mut warnings = Vec::new();
    let mut seen = [false; 6];
    let mut index = 0usize;
    while index < args.len() {
        let raw = &args[index];
        let text = match std::str::from_utf8(raw) {
            Ok(text) => text,
            Err(_) => {
                remaining.push(raw.clone());
                index += 1;
                continue;
            }
        };
        let Some((knob, inline)) = split_runtime_flag(text) else {
            remaining.push(raw.clone());
            index += 1;
            continue;
        };
        let mut consumed_next = false;
        let value: Option<String> = if let Some(value) = inline {
            Some(value.to_string())
        } else if index + 1 < args.len() {
            match std::str::from_utf8(&args[index + 1]) {
                Ok(value) => {
                    consumed_next = true;
                    Some(value.to_string())
                }
                Err(_) => None,
            }
        } else {
            None
        };
        if seen[knob] {
            warnings.push(format!("ignoring duplicate runtime flag '{}'", text));
        } else {
            seen[knob] = true;
            match value {
                Some(value) => apply_parsed(&mut config, knob, &value, &mut warnings),
                None => warnings.push(format!("ignoring runtime flag '{}' with no value", text)),
            }
        }
        index += 1 + usize::from(consumed_next);
    }
    (config, remaining, warnings)
}

/// Parses the recognized environment variables. Canonical `THEMIS_RESOURCE_*`
/// names (the runtime resource manager contract) take precedence over the
/// legacy `THEMIS_RUNTIME_*` aliases for the knobs they cover. An invalid value
/// produces a warning and leaves that knob unset so the next precedence layer
/// applies.
fn env_value<'a>(env: &'a [(String, String)], name: &str) -> Option<&'a str> {
    env.iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn parse_env(env: &[(String, String)]) -> (SchedulerConfig, Vec<String>) {
    let mut config = SchedulerConfig::default();
    let mut warnings = Vec::new();

    // Workers: canonical THEMIS_RESOURCE_JOBS, then legacy alias.
    let workers_raw = env_value(env, "THEMIS_RESOURCE_JOBS")
        .map(|v| ("THEMIS_RESOURCE_JOBS", v))
        .or_else(|| {
            env_value(env, "THEMIS_RUNTIME_WORKERS").map(|v| ("THEMIS_RUNTIME_WORKERS", v))
        });
    if let Some((name, value)) = workers_raw {
        match parse_workers(value) {
            Ok(parsed) => config.workers = parsed,
            Err(message) => warnings.push(format!("{}: {}", name, message)),
        }
    }

    // Live task cap: canonical THEMIS_RESOURCE_MAX_TASKS; the legacy queue
    // alias applies only when the canonical cap is absent.
    if let Some(value) = env_value(env, "THEMIS_RESOURCE_MAX_TASKS") {
        match parse_queue(value) {
            Ok(parsed) => config.max_tasks = Some(parsed),
            Err(message) => warnings.push(format!("THEMIS_RESOURCE_MAX_TASKS: {}", message)),
        }
    } else if let Some(value) = env_value(env, "THEMIS_RUNTIME_TASK_QUEUE") {
        match parse_queue(value) {
            Ok(parsed) => config.queue_capacity = Some(parsed),
            Err(message) => warnings.push(format!("THEMIS_RUNTIME_TASK_QUEUE: {}", message)),
        }
    }

    // Thread cap: canonical THEMIS_RESOURCE_MAX_THREADS.
    if let Some(value) = env_value(env, "THEMIS_RESOURCE_MAX_THREADS") {
        match parse_max_threads(value) {
            Ok(parsed) => config.max_threads = Some(parsed),
            Err(message) => warnings.push(format!("THEMIS_RESOURCE_MAX_THREADS: {}", message)),
        }
    }

    // Memory: canonical exact byte count, then legacy size alias.
    if let Some(value) = env_value(env, "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES") {
        match parse_unsigned_bytes(value) {
            Ok(parsed) => config.memory_budget_bytes = Some(parsed),
            Err(message) => {
                warnings.push(format!("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES: {}", message))
            }
        }
    } else if let Some(value) = env_value(env, "THEMIS_RUNTIME_TASK_MEMORY") {
        match parse_memory(value) {
            Ok(parsed) => config.memory_budget_bytes = parsed,
            Err(message) => warnings.push(format!("THEMIS_RUNTIME_TASK_MEMORY: {}", message)),
        }
    }

    if let Some(value) = env_value(env, "THEMIS_RUNTIME_TASK_PRIORITY") {
        match parse_priority(value) {
            Ok(parsed) => config.priority = Some(parsed),
            Err(message) => warnings.push(format!("THEMIS_RUNTIME_TASK_PRIORITY: {}", message)),
        }
    }
    if let Some(value) = env_value(env, "THEMIS_RUNTIME_AFFINITY") {
        match parse_affinity(value) {
            Ok(parsed) => config.affinity = Some(parsed),
            Err(message) => warnings.push(format!("THEMIS_RUNTIME_AFFINITY: {}", message)),
        }
    }
    if let Some(value) = env_value(env, "THEMIS_RUNTIME_SCHEDULER_LOG") {
        match parse_bool(value) {
            Some(parsed) => config.log = Some(parsed),
            None => warnings.push(format!(
                "THEMIS_RUNTIME_SCHEDULER_LOG: '{}' is not 0, 1, true or false",
                value
            )),
        }
    }
    // THEMIS_RESOURCE_CPU_RATE_PERCENT and the other runtime-wide resource
    // variables are owned by the runtime resource manager; the task scheduler
    // does not read them.
    (config, warnings)
}

/// Records the argv runtime flags for the process scheduler and returns the
/// application arguments with the recognized flags removed. Called by
/// `themis_rt_process_init` for every target.
pub(crate) fn record_argv_flags(args: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let (config, remaining, warnings) = parse_argv(args);
    let mut pending = pending();
    pending.argv = config;
    pending.argv_warnings = warnings;
    remaining
}

fn pick<T: Copy>(argv: Option<T>, env: Option<T>, api: Option<T>, default: T) -> (T, ConfigSource) {
    if let Some(value) = argv {
        (value, ConfigSource::Argv)
    } else if let Some(value) = env {
        (value, ConfigSource::Env)
    } else if let Some(value) = api {
        (value, ConfigSource::Api)
    } else {
        (default, ConfigSource::Auto)
    }
}

fn pick_opt<T: Copy>(argv: Option<T>, env: Option<T>, api: Option<T>) -> (Option<T>, ConfigSource) {
    if let Some(value) = argv {
        (Some(value), ConfigSource::Argv)
    } else if let Some(value) = env {
        (Some(value), ConfigSource::Env)
    } else if let Some(value) = api {
        (Some(value), ConfigSource::Api)
    } else {
        (None, ConfigSource::Auto)
    }
}

fn fixed_reserve_bytes(workers: usize, queue_capacity: usize) -> u64 {
    (workers as u64)
        .saturating_mul(WORKER_STACK_BYTES as u64)
        .saturating_add((queue_capacity as u64).saturating_mul(QUEUE_SLOT_BYTES))
}

fn memory_85_percent(total_ram_bytes: u64) -> u64 {
    ((85u128 * total_ram_bytes as u128) / 100) as u64
}

/// Resolves one immutable configuration from the three configuration layers
/// and detected hardware. Pure apart from the warning strings it returns.
fn resolve_config(
    api: &SchedulerConfig,
    argv: &SchedulerConfig,
    env: &SchedulerConfig,
    cpu_total_in: usize,
    cpu_usable_in: usize,
    total_ram_in: Option<u64>,
) -> ResolvedConfig {
    let mut warnings = Vec::new();
    let cpu_total = cpu_total_in.max(1);
    let cpu_usable = if cpu_usable_in == 0 {
        cpu_total
    } else {
        cpu_usable_in.min(cpu_total)
    };
    let total_ram_bytes = total_ram_in.filter(|bytes| *bytes > 0);
    let workers_policy = workers_for_cpus(cpu_total, cpu_usable);

    let mut explicit_workers = pick_opt(argv.workers, env.workers, api.workers);
    if let Some(value) = explicit_workers.0 {
        if !(MIN_WORKERS..=MAX_WORKERS).contains(&value) {
            warnings.push(format!(
                "ignoring workers value {} outside {}..={}",
                value, MIN_WORKERS, MAX_WORKERS
            ));
            explicit_workers = (None, ConfigSource::Auto);
        }
    }
    let config_fallback = total_ram_bytes.is_none();
    let workers_was_explicit = explicit_workers.0.is_some();
    let (mut workers_effective, mut workers_source) = match explicit_workers {
        (Some(value), source) => (value, source),
        (None, _) if config_fallback => (FALLBACK_WORKERS, ConfigSource::Auto),
        (None, _) => (workers_policy, ConfigSource::Auto),
    };
    // THEMIS_RESOURCE_MAX_THREADS bounds runtime threads including the main
    // thread and the CPU monitor (FIXED_THREADS = 2). It caps every worker
    // count, including an explicit one: workers + FIXED_THREADS <= max_threads.
    let mut explicit_max_threads = pick_opt(None, env.max_threads, api.max_threads);
    if let Some(value) = explicit_max_threads.0 {
        if !(MIN_THREADS..=MAX_THREADS_LIMIT).contains(&value) {
            warnings.push(format!(
                "ignoring max_threads value {} outside {}..={}",
                value, MIN_THREADS, MAX_THREADS_LIMIT
            ));
            explicit_max_threads = (None, ConfigSource::Auto);
        }
    }
    if let Some(max_threads) = explicit_max_threads.0 {
        let cap = max_threads.saturating_sub(FIXED_THREADS).max(1);
        if workers_effective > cap {
            workers_effective = cap;
            if workers_was_explicit {
                warnings.push(format!(
                    "max_threads {} lowered the explicit worker count to {}",
                    max_threads, cap
                ));
            } else {
                workers_source = explicit_max_threads.1;
            }
        }
    }

    // Queue capacity precedence: argv direct queue, env canonical MAX_TASKS,
    // env legacy queue alias, API direct queue, API max_tasks, default. A
    // canonical MAX_TASKS is converted with the effective worker count.
    let mut explicit_queue = pick_opt(argv.queue_capacity, env.queue_capacity, api.queue_capacity);
    let mut queue_from_max_tasks: Option<(usize, ConfigSource)> = None;
    if explicit_queue.0.is_none() {
        if let Some(max_tasks) = env.max_tasks {
            queue_from_max_tasks = Some((max_tasks, ConfigSource::Env));
        } else if let Some(max_tasks) = api.max_tasks {
            queue_from_max_tasks = Some((max_tasks, ConfigSource::Api));
        }
    }
    if let Some(value) = explicit_queue.0 {
        if !(1..=MAX_QUEUE_CAPACITY).contains(&value) {
            warnings.push(format!(
                "ignoring queue value {} outside 1..={}",
                value, MAX_QUEUE_CAPACITY
            ));
            explicit_queue = (None, ConfigSource::Auto);
        }
    }
    let (mut queue_capacity, queue_source) =
        if let Some((value, source)) = explicit_queue.0.map(|v| (v, explicit_queue.1)) {
            (value, source)
        } else if let Some((max_tasks, source)) = queue_from_max_tasks {
            if !(1..=MAX_QUEUE_CAPACITY).contains(&max_tasks) {
                warnings.push(format!(
                    "ignoring max_tasks value {} outside 1..={}",
                    max_tasks, MAX_QUEUE_CAPACITY
                ));
                (
                    default_queue_capacity(workers_effective),
                    ConfigSource::Auto,
                )
            } else {
                (max_tasks.saturating_sub(workers_effective).max(1), source)
            }
        } else {
            (
                default_queue_capacity(workers_effective),
                ConfigSource::Auto,
            )
        };

    let mut explicit_memory = pick_opt(
        argv.memory_budget_bytes,
        env.memory_budget_bytes,
        api.memory_budget_bytes,
    );
    if let Some(value) = explicit_memory.0 {
        if value == 0 {
            warnings.push("ignoring memory value 0".to_string());
            explicit_memory = (None, ConfigSource::Auto);
        }
    }
    let (mut memory_budget_bytes, memory_source) = match explicit_memory {
        (Some(requested), source) => {
            let effective = match total_ram_bytes {
                Some(total) if requested > total => {
                    warnings.push(format!(
                        "memory budget {} clamped to detected total {}",
                        requested, total
                    ));
                    total
                }
                _ => requested,
            };
            (effective, source)
        }
        (None, _) => match total_ram_bytes {
            Some(total) => (memory_85_percent(total), ConfigSource::Auto),
            None => {
                warnings.push(
                    "memory detection failed; using fallback memory 128 MiB and 1 worker"
                        .to_string(),
                );
                (FALLBACK_MEMORY_BYTES, ConfigSource::Auto)
            }
        },
    };

    // The scheduler must be able to hold one worker stack and admit one task.
    // Lower workers and then queue capacity when an explicit budget is tiny,
    // and never exceed the detected total physical memory.
    let mut reduced_for_memory = false;
    loop {
        let fixed = fixed_reserve_bytes(workers_effective, queue_capacity);
        if fixed.saturating_add(TASK_ESTIMATE_BYTES) <= memory_budget_bytes {
            break;
        }
        if workers_effective > MIN_WORKERS {
            workers_effective -= 1;
            if explicit_queue.0.is_none() {
                queue_capacity = match queue_from_max_tasks {
                    Some((max_tasks, _)) => max_tasks.saturating_sub(workers_effective).max(1),
                    None => default_queue_capacity(workers_effective),
                };
            }
            if !reduced_for_memory {
                reduced_for_memory = true;
                warnings.push(format!(
                    "memory budget lowered worker count to {} and queue capacity to {}",
                    workers_effective, queue_capacity
                ));
            }
            continue;
        }
        if queue_capacity > 1 {
            queue_capacity -= 1;
            continue;
        }
        let minimum = fixed.saturating_add(TASK_ESTIMATE_BYTES);
        warnings.push(format!(
            "memory budget {} raised to the minimum usable value {}",
            memory_budget_bytes, minimum
        ));
        memory_budget_bytes = minimum;
        break;
    }
    if let Some(total) = total_ram_bytes {
        if memory_budget_bytes > total {
            warnings.push(format!(
                "memory budget {} clamped to detected total {}",
                memory_budget_bytes, total
            ));
            memory_budget_bytes = total;
        }
    }

    let fixed_reserve_bytes = fixed_reserve_bytes(workers_effective, queue_capacity);
    let task_admission_budget_bytes = memory_budget_bytes.saturating_sub(fixed_reserve_bytes);

    // Live task cap: an explicit max_tasks (canonical THEMIS_RESOURCE_MAX_TASKS
    // or API) bounds running + queued tasks; otherwise the pool and queue
    // bounds imply workers + queue.
    let mut explicit_max_tasks = pick_opt(None, env.max_tasks, api.max_tasks);
    if let Some(value) = explicit_max_tasks.0 {
        if !(1..=MAX_LIVE_TASKS).contains(&value) {
            warnings.push(format!(
                "ignoring max_tasks value {} outside 1..={}",
                value, MAX_LIVE_TASKS
            ));
            explicit_max_tasks = (None, ConfigSource::Auto);
        }
    }
    let max_tasks = match explicit_max_tasks.0 {
        Some(value) => value,
        None => workers_effective
            .saturating_add(queue_capacity)
            .clamp(1, MAX_LIVE_TASKS),
    };
    let max_threads = match explicit_max_threads.0 {
        Some(value) => value,
        None => workers_effective
            .saturating_add(FIXED_THREADS)
            .min(MAX_THREADS_LIMIT),
    };

    let (priority, priority_source) = pick(
        argv.priority,
        env.priority,
        api.priority,
        WorkerPriority::Default,
    );
    let (affinity, affinity_source) = pick(
        argv.affinity,
        env.affinity,
        api.affinity,
        AffinityMode::Auto,
    );
    let (log, _) = pick(argv.log, env.log, api.log, false);

    ResolvedConfig {
        cpu_total,
        cpu_usable,
        cpu_budget_us: 0,
        cpu_rate_percent: 85,
        cpu_total_cores: cpu_total.min(u32::MAX as usize) as u32,
        total_ram_bytes,
        perflevel0: detect_perflevel0(),
        workers_policy,
        workers_effective,
        queue_capacity,
        max_tasks,
        max_threads,
        memory_budget_bytes,
        fixed_reserve_bytes,
        task_admission_budget_bytes,
        priority,
        affinity,
        log,
        config_fallback,
        workers_source,
        queue_source,
        memory_source,
        priority_source,
        affinity_source,
        warning_messages: warnings,
    }
}

// ---------------------------------------------------------------------------
// Platform detection and worker placement (macOS arm64 best effort).
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod darwin {
    use std::ffi::{c_char, c_void};

    extern "C" {
        pub fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> i32;
        pub fn pthread_self() -> *mut c_void;
        pub fn pthread_mach_thread_np(thread: *mut c_void) -> u32;
        pub fn thread_policy_set(thread: u32, flavor: u32, policy: *mut i32, count: u32) -> i32;
        pub fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
        pub fn pthread_get_qos_class_np(
            thread: *mut c_void,
            qos_class: *mut u32,
            relative_priority: *mut i32,
        ) -> i32;
        pub fn setpriority(which: i32, who: u32, prio: i32) -> i32;
    }

    fn sysctl_raw(name: &str, out: &mut [u8]) -> Option<usize> {
        let c_name = std::ffi::CString::new(name).ok()?;
        let mut len = out.len();
        let rc = unsafe {
            sysctlbyname(
                c_name.as_ptr(),
                out.as_mut_ptr() as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if rc == 0 && len <= out.len() {
            Some(len)
        } else {
            None
        }
    }

    pub fn sysctl_i32(name: &str) -> Option<i32> {
        let mut bytes = [0u8; 8];
        let len = sysctl_raw(name, &mut bytes)?;
        if len == 4 {
            let mut value = [0u8; 4];
            value.copy_from_slice(&bytes[..4]);
            Some(i32::from_ne_bytes(value))
        } else {
            None
        }
    }

    pub fn sysctl_u64(name: &str) -> Option<u64> {
        let mut bytes = [0u8; 8];
        let len = sysctl_raw(name, &mut bytes)?;
        if len == 8 {
            Some(u64::from_ne_bytes(bytes))
        } else {
            None
        }
    }
}

fn detect_total_ram() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        if let Some(bytes) = darwin::sysctl_u64("hw.memsize") {
            if bytes > 0 {
                return Some(bytes);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    let mut parts = rest.split_whitespace();
                    if let (Some(number), Some(_unit)) = (parts.next(), parts.next()) {
                        if let Ok(kib) = number.parse::<u64>() {
                            return kib.checked_mul(1024).filter(|bytes| *bytes > 0);
                        }
                    }
                }
            }
        }
    }
    None
}

fn detect_perflevel0() -> usize {
    #[cfg(target_os = "macos")]
    {
        if let Some(count) = darwin::sysctl_i32("hw.perflevel0.physicalcpu") {
            if count > 0 {
                return count as usize;
            }
        }
    }
    0
}

/// Applies the best-effort affinity hint to the calling worker thread.
/// Returns `(requested, affinity_tag, raw_return, status)`.
fn apply_affinity(index: usize, perflevel0: usize) -> (bool, i32, i32, AffinityStatus) {
    let tag: i32 = if perflevel0 > 0 && index >= perflevel0 {
        2
    } else {
        1
    };
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        let mut tag_value = tag;
        let port = unsafe { darwin::pthread_mach_thread_np(darwin::pthread_self()) };
        let rc = unsafe {
            darwin::thread_policy_set(
                port,
                THREAD_AFFINITY_POLICY,
                &mut tag_value as *mut i32,
                THREAD_AFFINITY_POLICY_COUNT,
            )
        };
        if rc == 0 {
            (true, tag, rc, AffinityStatus::Applied)
        } else {
            (true, tag, rc, AffinityStatus::Unsupported)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = tag;
        (false, 0, 0, AffinityStatus::UnsupportedPlatform)
    }
}

/// Applies the configured QoS class to the calling worker thread and reads it
/// back. Returns `(requested_class, raw_return, observed_class, observed_relative, status)`.
fn apply_priority(priority: WorkerPriority) -> (u32, i32, u32, i32, PriorityStatus) {
    let requested = priority.qos_class();
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    {
        let rc = unsafe { darwin::pthread_set_qos_class_self_np(requested, 0) };
        let mut observed = 0u32;
        let mut relative = 0i32;
        unsafe {
            darwin::pthread_get_qos_class_np(
                darwin::pthread_self(),
                &mut observed as *mut u32,
                &mut relative as *mut i32,
            );
        }
        let mut status = if rc == 0 {
            PriorityStatus::Applied
        } else {
            PriorityStatus::Unsupported
        };
        if rc != 0 && priority == WorkerPriority::Background {
            let bg_rc = unsafe { darwin::setpriority(PRIO_DARWIN_THREAD, 0, PRIO_DARWIN_BG) };
            if bg_rc == 0 {
                status = PriorityStatus::BackgroundFallback;
            }
        }
        (requested, rc, observed, relative, status)
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    {
        let _ = requested;
        (
            priority.qos_class(),
            0,
            0,
            0,
            PriorityStatus::UnsupportedPlatform,
        )
    }
}

fn apply_placement(index: usize, config: &ResolvedConfig) -> WorkerReport {
    let (affinity_requested, affinity_tag, affinity_rc, affinity_status) = match config.affinity {
        AffinityMode::Off => (false, 0, 0, AffinityStatus::Disabled),
        AffinityMode::Auto => apply_affinity(index, config.perflevel0),
    };
    let (qos_requested, qos_rc, qos_observed, qos_relative, priority_status) =
        apply_priority(config.priority);
    WorkerReport {
        index,
        affinity_tag,
        affinity_requested,
        affinity_rc,
        affinity_status,
        qos_requested,
        qos_rc,
        qos_observed,
        qos_relative,
        priority_status,
    }
}

// ---------------------------------------------------------------------------
// Worker pool.
// ---------------------------------------------------------------------------

thread_local! {
    static WORKER_INDEX: Cell<usize> = Cell::new(usize::MAX);
    static CURRENT_TASK: Cell<i64> = Cell::new(0);
}

fn current_worker() -> Option<usize> {
    WORKER_INDEX.with(|cell| {
        let index = cell.get();
        if index == usize::MAX {
            None
        } else {
            Some(index)
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SubmitError {
    Capacity,
    Tasks,
    Memory,
    NoWorkers,
}

struct Job {
    handle: i64,
    entry: TaskEntry,
    env_ptr: i64,
    completion: Arc<TaskCompletion>,
}

struct WorkerSlot {
    queue: Mutex<VecDeque<Job>>,
}

struct Admission {
    queued: usize,
    outstanding: usize,
    peak_outstanding: usize,
    committed_task_bytes: u64,
    peak_committed_task_bytes: u64,
}

struct PoolState {
    sleeping: usize,
}

struct Shared {
    config: ResolvedConfig,
    workers: Vec<WorkerSlot>,
    admission: Mutex<Admission>,
    state: Mutex<PoolState>,
    ready: Condvar,
    workers_spawned: AtomicUsize,
    workers_started: AtomicUsize,
    next_external: AtomicUsize,
    steal_cursor: AtomicUsize,
    running: AtomicUsize,
    peak_running: AtomicUsize,
    submitted: AtomicU64,
    completed: AtomicU64,
    panicked: AtomicU64,
    stolen: AtomicU64,
    helped: AtomicU64,
    refused_capacity: AtomicU64,
    refused_tasks: AtomicU64,
    refused_memory: AtomicU64,
    refused_no_workers: AtomicU64,
    reports: Mutex<Vec<Option<WorkerReport>>>,
}

impl Shared {
    fn new(config: ResolvedConfig) -> Shared {
        let count = config.workers_effective.max(1);
        let workers = (0..count)
            .map(|_| WorkerSlot {
                queue: Mutex::new(VecDeque::new()),
            })
            .collect();
        let reports = (0..count).map(|_| None).collect();
        Shared {
            config,
            workers,
            admission: Mutex::new(Admission {
                queued: 0,
                outstanding: 0,
                peak_outstanding: 0,
                committed_task_bytes: 0,
                peak_committed_task_bytes: 0,
            }),
            state: Mutex::new(PoolState { sleeping: 0 }),
            ready: Condvar::new(),
            workers_spawned: AtomicUsize::new(0),
            workers_started: AtomicUsize::new(0),
            next_external: AtomicUsize::new(0),
            steal_cursor: AtomicUsize::new(0),
            running: AtomicUsize::new(0),
            peak_running: AtomicUsize::new(0),
            submitted: AtomicU64::new(0),
            completed: AtomicU64::new(0),
            panicked: AtomicU64::new(0),
            stolen: AtomicU64::new(0),
            helped: AtomicU64::new(0),
            refused_capacity: AtomicU64::new(0),
            refused_tasks: AtomicU64::new(0),
            refused_memory: AtomicU64::new(0),
            refused_no_workers: AtomicU64::new(0),
            reports: Mutex::new(reports),
        }
    }

    fn notify_one(&self) {
        let state = lock(&self.state);
        if state.sleeping > 0 {
            self.ready.notify_one();
        }
    }

    fn record_dequeued(&self, stolen: bool) {
        {
            let mut admission = lock(&self.admission);
            admission.queued = admission.queued.saturating_sub(1);
        }
        if stolen {
            self.stolen.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Worker pop: own deque from the back (LIFO), then steal from the other
    /// workers' deque fronts in rotating order.
    fn pop_for_worker(&self, me: usize) -> Option<Job> {
        let count = self.workers.len();
        if count == 0 {
            return None;
        }
        for offset in 0..count {
            let index = (me + offset) % count;
            let popped = {
                let mut queue = lock(&self.workers[index].queue);
                if offset == 0 {
                    queue.pop_back()
                } else {
                    queue.pop_front()
                }
            };
            if let Some(job) = popped {
                self.record_dequeued(offset != 0);
                return Some(job);
            }
        }
        None
    }

    /// Join helper pop: claim the awaited handle first (target-first), then
    /// any queued job (own front for a worker, rotating steal for a non-worker).
    fn pop_for_helper(&self, target: i64, me: Option<usize>) -> Option<Job> {
        let count = self.workers.len();
        if count == 0 {
            return None;
        }
        for offset in 0..count {
            let index = match me {
                Some(worker) => (worker + offset) % count,
                None => offset,
            };
            let found = {
                let mut queue = lock(&self.workers[index].queue);
                match queue.iter().position(|job| job.handle == target) {
                    Some(position) => queue.remove(position),
                    None => None,
                }
            };
            if let Some(job) = found {
                self.record_dequeued(false);
                return Some(job);
            }
        }
        let start = match me {
            Some(worker) => worker,
            None => self.steal_cursor.fetch_add(1, Ordering::Relaxed) % count,
        };
        for offset in 0..count {
            let index = (start + offset) % count;
            let popped = {
                let mut queue = lock(&self.workers[index].queue);
                queue.pop_front()
            };
            if let Some(job) = popped {
                self.record_dequeued(false);
                return Some(job);
            }
        }
        None
    }

    fn execute(&self, job: Job, _runner: Option<usize>) {
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        raise_peak(&self.peak_running, now);
        let previous_task = CURRENT_TASK.with(|cell| {
            let previous = cell.get();
            cell.set(job.handle);
            previous
        });
        // Catch unwinding so a panicking child is reported as status -2
        // instead of tearing down the host runtime process.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            (job.entry)(job.env_ptr)
        }));
        match result {
            Ok(status) => job.completion.finish(status),
            Err(_) => {
                self.panicked.fetch_add(1, Ordering::Relaxed);
                job.completion.finish(TASK_STATUS_PANIC);
            }
        }
        {
            let mut admission = lock(&self.admission);
            admission.committed_task_bytes = admission
                .committed_task_bytes
                .saturating_sub(TASK_ESTIMATE_BYTES);
            admission.outstanding = admission.outstanding.saturating_sub(1);
        }
        self.running.fetch_sub(1, Ordering::SeqCst);
        self.completed.fetch_add(1, Ordering::Relaxed);
        CURRENT_TASK.with(|cell| cell.set(previous_task));
    }

    fn submit(
        &self,
        handle: i64,
        entry: TaskEntry,
        env_ptr: i64,
        completion: Arc<TaskCompletion>,
    ) -> Result<(), SubmitError> {
        if self.workers_spawned.load(Ordering::SeqCst) == 0 || self.workers.is_empty() {
            self.refused_no_workers.fetch_add(1, Ordering::Relaxed);
            return Err(SubmitError::NoWorkers);
        }
        {
            let mut admission = lock(&self.admission);
            if admission.queued >= self.config.queue_capacity {
                drop(admission);
                self.refused_capacity.fetch_add(1, Ordering::Relaxed);
                return Err(SubmitError::Capacity);
            }
            if admission.outstanding >= self.config.max_tasks {
                drop(admission);
                self.refused_tasks.fetch_add(1, Ordering::Relaxed);
                return Err(SubmitError::Tasks);
            }
            let committed = admission
                .committed_task_bytes
                .saturating_add(TASK_ESTIMATE_BYTES);
            if committed > self.config.task_admission_budget_bytes {
                drop(admission);
                self.refused_memory.fetch_add(1, Ordering::Relaxed);
                return Err(SubmitError::Memory);
            }
            admission.queued += 1;
            admission.outstanding += 1;
            if admission.outstanding > admission.peak_outstanding {
                admission.peak_outstanding = admission.outstanding;
            }
            admission.committed_task_bytes = committed;
            if committed > admission.peak_committed_task_bytes {
                admission.peak_committed_task_bytes = committed;
            }
        }
        let count = self.workers.len();
        let target = match current_worker() {
            Some(index) if index < count => index,
            _ => self.next_external.fetch_add(1, Ordering::Relaxed) % count,
        };
        let job = Job {
            handle,
            entry,
            env_ptr,
            completion,
        };
        {
            let mut queue = lock(&self.workers[target].queue);
            queue.push_back(job);
        }
        self.submitted.fetch_add(1, Ordering::Relaxed);
        self.notify_one();
        Ok(())
    }

    fn join(&self, handle: i64, completion: &TaskCompletion) -> i64 {
        let me = current_worker();
        loop {
            if let Some(status) = completion.try_status() {
                return status;
            }
            if let Some(job) = self.pop_for_helper(handle, me) {
                self.helped.fetch_add(1, Ordering::Relaxed);
                self.execute(job, me);
                continue;
            }
            return completion.wait();
        }
    }

    fn worker_reports(&self) -> Vec<WorkerReport> {
        lock(&self.reports)
            .iter()
            .filter_map(|report| report.clone())
            .collect()
    }

    fn stats(&self, initialized: bool) -> SchedulerStats {
        let (queued, outstanding, peak_outstanding, committed, peak_committed) = {
            let admission = lock(&self.admission);
            (
                admission.queued,
                admission.outstanding,
                admission.peak_outstanding,
                admission.committed_task_bytes,
                admission.peak_committed_task_bytes,
            )
        };
        let reports = self.worker_reports();
        let (affinity_status, priority_status) = aggregate_statuses(&reports, &self.config);
        SchedulerStats {
            initialized,
            workers_policy: self.config.workers_policy,
            workers_effective: self.config.workers_effective,
            workers_started: self.workers_started.load(Ordering::SeqCst),
            worker_stack_bytes: WORKER_STACK_BYTES,
            queue_capacity: self.config.queue_capacity,
            max_tasks: self.config.max_tasks,
            max_threads: self.config.max_threads,
            queued,
            live_tasks: outstanding,
            peak_live_tasks: peak_outstanding,
            running: self.running.load(Ordering::SeqCst),
            peak_running: self.peak_running.load(Ordering::SeqCst),
            submitted: self.submitted.load(Ordering::Relaxed),
            completed: self.completed.load(Ordering::Relaxed),
            panicked: self.panicked.load(Ordering::Relaxed),
            stolen: self.stolen.load(Ordering::Relaxed),
            helped: self.helped.load(Ordering::Relaxed),
            refused_capacity: self.refused_capacity.load(Ordering::Relaxed),
            refused_tasks: self.refused_tasks.load(Ordering::Relaxed),
            refused_memory: self.refused_memory.load(Ordering::Relaxed),
            refused_no_workers: self.refused_no_workers.load(Ordering::Relaxed),
            memory_budget_bytes: self.config.memory_budget_bytes,
            fixed_reserve_bytes: self.config.fixed_reserve_bytes,
            task_admission_budget_bytes: self.config.task_admission_budget_bytes,
            committed_task_bytes: committed,
            peak_committed_task_bytes: peak_committed,
            cpu_total: self.config.cpu_total,
            cpu_usable: self.config.cpu_usable,
            cpu_budget_us: self.config.cpu_budget_us,
            cpu_rate_percent: self.config.cpu_rate_percent,
            cpu_total_cores: self.config.cpu_total_cores,
            total_ram_bytes: self.config.total_ram_bytes,
            config_fallback: self.config.config_fallback,
            workers_source: self.config.workers_source,
            queue_source: self.config.queue_source,
            memory_source: self.config.memory_source,
            priority_source: self.config.priority_source,
            affinity_source: self.config.affinity_source,
            priority: self.config.priority,
            affinity: self.config.affinity,
            affinity_status,
            priority_status,
            warnings: self.config.warning_messages.len() as u64,
        }
    }
}

fn raise_peak(peak: &AtomicUsize, value: usize) {
    let mut current = peak.load(Ordering::Relaxed);
    while value > current {
        match peak.compare_exchange_weak(current, value, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(actual) => current = actual,
        }
    }
}

fn aggregate_statuses(
    reports: &[WorkerReport],
    config: &ResolvedConfig,
) -> (AffinityStatus, PriorityStatus) {
    let affinity = if config.affinity == AffinityMode::Off {
        AffinityStatus::Disabled
    } else if reports.is_empty() {
        if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
            AffinityStatus::Pending
        } else {
            AffinityStatus::UnsupportedPlatform
        }
    } else if reports
        .iter()
        .all(|report| report.affinity_status == AffinityStatus::Applied)
    {
        AffinityStatus::Applied
    } else if reports
        .iter()
        .any(|report| report.affinity_status == AffinityStatus::UnsupportedPlatform)
    {
        AffinityStatus::UnsupportedPlatform
    } else {
        AffinityStatus::Unsupported
    };
    let priority = if reports.is_empty() {
        if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
            PriorityStatus::Pending
        } else {
            PriorityStatus::UnsupportedPlatform
        }
    } else if reports
        .iter()
        .all(|report| report.priority_status == PriorityStatus::Applied)
    {
        PriorityStatus::Applied
    } else if reports
        .iter()
        .any(|report| report.priority_status == PriorityStatus::BackgroundFallback)
    {
        PriorityStatus::BackgroundFallback
    } else if reports
        .iter()
        .all(|report| report.priority_status == PriorityStatus::UnsupportedPlatform)
    {
        PriorityStatus::UnsupportedPlatform
    } else {
        PriorityStatus::Unsupported
    };
    (affinity, priority)
}

fn worker_main(shared: Arc<Shared>, index: usize) {
    WORKER_INDEX.with(|cell| cell.set(index));
    let report = apply_placement(index, &shared.config);
    {
        let mut reports = lock(&shared.reports);
        if index < reports.len() {
            reports[index] = Some(report);
        }
    }
    shared.workers_started.fetch_add(1, Ordering::SeqCst);

    loop {
        if let Some(job) = shared.pop_for_worker(index) {
            shared.execute(job, Some(index));
            continue;
        }
        let mut state = lock(&shared.state);
        loop {
            if let Some(job) = shared.pop_for_worker(index) {
                drop(state);
                shared.execute(job, Some(index));
                break;
            }
            state.sleeping += 1;
            state = shared
                .ready
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.sleeping = state.sleeping.saturating_sub(1);
        }
    }
}

struct Scheduler {
    shared: Arc<Shared>,
}

impl Scheduler {
    fn new(config: ResolvedConfig) -> Scheduler {
        let shared = Arc::new(Shared::new(config));
        let count = shared.workers.len();
        let mut spawned = 0usize;
        for index in 0..count {
            let worker_shared = Arc::clone(&shared);
            let builder = thread::Builder::new()
                .name(format!("themis-worker-{index}"))
                .stack_size(WORKER_STACK_BYTES);
            if builder
                .spawn(move || worker_main(worker_shared, index))
                .is_ok()
            {
                spawned += 1;
            }
        }
        shared.workers_spawned.store(spawned, Ordering::SeqCst);
        Scheduler { shared }
    }

    fn submit(
        &self,
        handle: i64,
        entry: TaskEntry,
        env_ptr: i64,
        completion: Arc<TaskCompletion>,
    ) -> Result<(), SubmitError> {
        self.shared.submit(handle, entry, env_ptr, completion)
    }

    fn join(&self, handle: i64, completion: &TaskCompletion) -> i64 {
        self.shared.join(handle, completion)
    }

    fn stats(&self) -> SchedulerStats {
        self.shared.stats(true)
    }

    fn worker_reports(&self) -> Vec<WorkerReport> {
        self.shared.worker_reports()
    }
}

// ---------------------------------------------------------------------------
// Process-wide scheduler and public configuration/diagnostics API.
// ---------------------------------------------------------------------------

static SCHEDULER: OnceLock<Arc<Scheduler>> = OnceLock::new();

fn env_pairs() -> Vec<(String, String)> {
    std::env::vars_os()
        .filter_map(|(name, value)| Some((name.to_str()?.to_string(), value.to_str()?.to_string())))
        .collect()
}

/// Consumes the runtime resource manager's effective `THEMIS_RESOURCE_*`
/// configuration for the knobs shared with the scheduler. The resource module
/// validates the canonical contract and owns memory availability, clamping and
/// the fail-fast path; the scheduler uses its effective values so both views
/// agree. Legacy `THEMIS_RUNTIME_*` aliases remain a fallback handled by
/// `parse_env` when the canonical name is absent.
fn resource_env_config(env: &[(String, String)]) -> SchedulerConfig {
    let present = |name: &str| env.iter().any(|(key, _)| key == name);
    let mut config = SchedulerConfig::default();
    // TOTAL_CORES/USABLE_CORES are authoritative inputs to the resource
    // manager's jobs/max_threads/max_tasks derivation, so they must trigger
    // mirroring even when JOBS/MAX_TASKS/MAX_THREADS themselves are absent.
    let core_authoritative =
        present("THEMIS_RESOURCE_TOTAL_CORES") || present("THEMIS_RESOURCE_USABLE_CORES");
    if !(present("THEMIS_RESOURCE_JOBS")
        || present("THEMIS_RESOURCE_MAX_TASKS")
        || present("THEMIS_RESOURCE_MAX_THREADS")
        || present("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES")
        || core_authoritative)
    {
        return config;
    }
    let resources = crate::resources::config();
    if present("THEMIS_RESOURCE_JOBS") || core_authoritative {
        config.workers = Some(resources.jobs as usize);
    }
    if present("THEMIS_RESOURCE_MAX_TASKS") || core_authoritative {
        config.max_tasks = Some(resources.max_tasks as usize);
    }
    if present("THEMIS_RESOURCE_MAX_THREADS") || core_authoritative {
        config.max_threads = Some(resources.max_threads as usize);
    }
    if present("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES") {
        config.memory_budget_bytes = Some(resources.limit_bytes);
    }
    config
}

fn resolve_pending_config() -> ResolvedConfig {
    let (api, argv, argv_warnings) = {
        let pending = pending();
        (
            pending.api.clone(),
            pending.argv.clone(),
            pending.argv_warnings.clone(),
        )
    };
    let env_pairs = env_pairs();
    let resource_config = resource_env_config(&env_pairs);
    let (mut env_config, env_warnings) = parse_env(&env_pairs);
    if resource_config.workers.is_some() {
        env_config.workers = resource_config.workers;
    }
    if resource_config.max_tasks.is_some() {
        env_config.max_tasks = resource_config.max_tasks;
    }
    if resource_config.max_threads.is_some() {
        env_config.max_threads = resource_config.max_threads;
    }
    if resource_config.memory_budget_bytes.is_some() {
        env_config.memory_budget_bytes = resource_config.memory_budget_bytes;
    }
    // Core counts for the worker policy come from the resource manager so
    // TOTAL_CORES/USABLE_CORES overrides and detection stay consistent with
    // resources::config().
    let resources = crate::resources::config();
    let (cpu_total, cpu_usable) = (
        resources.total_cores as usize,
        resources.usable_cores as usize,
    );
    let total_ram = detect_total_ram();
    let mut config = resolve_config(&api, &argv, &env_config, cpu_total, cpu_usable, total_ram);
    // CPU budget/rate and the effective core count belong to the runtime
    // resource manager; mirror them into the scheduler snapshot.
    config.cpu_budget_us = resources.cpu_budget_us;
    config.cpu_rate_percent = resources.cpu_rate_percent;
    config.cpu_total_cores = resources.total_cores;
    let mut warnings = Vec::new();
    warnings.extend(argv_warnings);
    warnings.extend(env_warnings);
    warnings.extend(config.warning_messages.iter().cloned());
    config.warning_messages = warnings;
    config
}

fn scheduler() -> &'static Arc<Scheduler> {
    SCHEDULER.get_or_init(|| {
        {
            let mut pending = pending();
            pending.frozen = true;
        }
        let config = resolve_pending_config();
        let warnings = config.warning_messages.clone();
        let log_enabled = config.log;
        let scheduler = Scheduler::new(config);
        for warning in &warnings {
            eprintln!("themis-runtime-scheduler: {}", warning);
        }
        if log_enabled {
            emit_log_line(&scheduler);
        }
        Arc::new(scheduler)
    })
}

fn emit_log_line(scheduler: &Scheduler) {
    // Give workers a short chance to record their startup reports so the line
    // reflects the pool that is coming up; never block initialization for long.
    let started_target = scheduler.shared.workers_spawned.load(Ordering::SeqCst);
    for _ in 0..100 {
        if scheduler.shared.workers_started.load(Ordering::SeqCst) >= started_target {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(1));
    }
    let stats = scheduler.stats();
    eprintln!(
        "themis-runtime-scheduler: workers={}/{} policy={} started={} queue={} max_tasks={} max_threads={} memory_budget={} fixed_reserve={} cpu={} usable={} cpu_budget_us={} cpu_rate={} priority={} affinity={}/{}",
        stats.workers_effective,
        stats.workers_policy,
        stats.workers_policy,
        stats.workers_started,
        stats.queue_capacity,
        stats.max_tasks,
        stats.max_threads,
        stats.memory_budget_bytes,
        stats.fixed_reserve_bytes,
        stats.cpu_total,
        stats.cpu_usable,
        stats.cpu_budget_us,
        stats.cpu_rate_percent,
        stats.priority.as_str(),
        stats.affinity.as_str(),
        stats.affinity_status.as_str(),
    );
}

/// Writes the optional one-line scheduler summary when the log is enabled and
/// the scheduler initialized. Called from `finish_runtime`; a no-op otherwise.
pub(crate) fn log_summary_if_enabled() {
    let Some(scheduler) = SCHEDULER.get() else {
        return;
    };
    if !scheduler.shared.config.log {
        return;
    }
    static REPORTED: AtomicBool = AtomicBool::new(false);
    if REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let stats = scheduler.stats();
    eprintln!(
        "themis-runtime-scheduler: summary submitted={} completed={} panicked={} stolen={} helped={} refused_capacity={} refused_tasks={} refused_memory={} refused_no_workers={} peak_running={} peak_live_tasks={} peak_committed_task_bytes={}",
        stats.submitted,
        stats.completed,
        stats.panicked,
        stats.stolen,
        stats.helped,
        stats.refused_capacity,
        stats.refused_tasks,
        stats.refused_memory,
        stats.refused_no_workers,
        stats.peak_running,
        stats.peak_live_tasks,
        stats.peak_committed_task_bytes,
    );
}

fn uninitialized_stats() -> SchedulerStats {
    let config = resolve_pending_config();
    let (affinity_status, priority_status) = aggregate_statuses(&[], &config);
    SchedulerStats {
        initialized: false,
        workers_policy: config.workers_policy,
        workers_effective: config.workers_effective,
        workers_started: 0,
        worker_stack_bytes: WORKER_STACK_BYTES,
        queue_capacity: config.queue_capacity,
        max_tasks: config.max_tasks,
        max_threads: config.max_threads,
        queued: 0,
        live_tasks: 0,
        peak_live_tasks: 0,
        running: 0,
        peak_running: 0,
        submitted: 0,
        completed: 0,
        panicked: 0,
        stolen: 0,
        helped: 0,
        refused_capacity: 0,
        refused_tasks: 0,
        refused_memory: 0,
        refused_no_workers: 0,
        memory_budget_bytes: config.memory_budget_bytes,
        fixed_reserve_bytes: config.fixed_reserve_bytes,
        task_admission_budget_bytes: config.task_admission_budget_bytes,
        committed_task_bytes: 0,
        peak_committed_task_bytes: 0,
        cpu_total: config.cpu_total,
        cpu_usable: config.cpu_usable,
        cpu_budget_us: config.cpu_budget_us,
        cpu_rate_percent: config.cpu_rate_percent,
        cpu_total_cores: config.cpu_total_cores,
        total_ram_bytes: config.total_ram_bytes,
        config_fallback: config.config_fallback,
        workers_source: config.workers_source,
        queue_source: config.queue_source,
        memory_source: config.memory_source,
        priority_source: config.priority_source,
        affinity_source: config.affinity_source,
        priority: config.priority,
        affinity: config.affinity,
        affinity_status,
        priority_status,
        warnings: config.warning_messages.len() as u64,
    }
}

/// Snapshot of the process scheduler; before initialization this reports the
/// resolved policy with `initialized: false` and zeroed counters.
pub fn scheduler_stats() -> SchedulerStats {
    match SCHEDULER.get() {
        Some(scheduler) => scheduler.stats(),
        None => uninitialized_stats(),
    }
}

/// One report per started worker, in index order; empty before initialization.
pub fn scheduler_worker_reports() -> Vec<WorkerReport> {
    match SCHEDULER.get() {
        Some(scheduler) => scheduler.worker_reports(),
        None => Vec::new(),
    }
}

/// Whether the process scheduler has initialized and started its pool.
pub fn scheduler_is_initialized() -> bool {
    SCHEDULER.get().is_some()
}

fn validate_config(config: &SchedulerConfig) -> Result<(), SchedulerConfigError> {
    if let Some(workers) = config.workers {
        if !(MIN_WORKERS..=MAX_WORKERS).contains(&workers) {
            return Err(SchedulerConfigError::Invalid(format!(
                "workers {} outside {}..={}",
                workers, MIN_WORKERS, MAX_WORKERS
            )));
        }
    }
    if let Some(queue) = config.queue_capacity {
        if !(1..=MAX_QUEUE_CAPACITY).contains(&queue) {
            return Err(SchedulerConfigError::Invalid(format!(
                "queue_capacity {} outside 1..={}",
                queue, MAX_QUEUE_CAPACITY
            )));
        }
    }
    if let Some(max_tasks) = config.max_tasks {
        if !(1..=MAX_QUEUE_CAPACITY).contains(&max_tasks) {
            return Err(SchedulerConfigError::Invalid(format!(
                "max_tasks {} outside 1..={}",
                max_tasks, MAX_QUEUE_CAPACITY
            )));
        }
    }
    if let Some(max_threads) = config.max_threads {
        if !(MIN_THREADS..=MAX_THREADS_LIMIT).contains(&max_threads) {
            return Err(SchedulerConfigError::Invalid(format!(
                "max_threads {} outside {}..={}",
                max_threads, MIN_THREADS, MAX_THREADS_LIMIT
            )));
        }
    }
    if let Some(memory) = config.memory_budget_bytes {
        if memory == 0 {
            return Err(SchedulerConfigError::Invalid(
                "memory_budget_bytes must be positive".to_string(),
            ));
        }
    }
    Ok(())
}

/// Sets the programmatic configuration before the scheduler initializes.
/// Command-line flags and environment variables take precedence when present.
pub fn scheduler_configure(config: SchedulerConfig) -> Result<(), SchedulerConfigError> {
    validate_config(&config)?;
    let mut pending = pending();
    if pending.frozen || SCHEDULER.get().is_some() {
        return Err(SchedulerConfigError::AlreadyInitialized);
    }
    pending.api = config;
    Ok(())
}

/// Submits one task job to the process scheduler.
pub(crate) fn submit(
    handle: i64,
    entry: TaskEntry,
    env_ptr: i64,
    completion: Arc<TaskCompletion>,
) -> Result<(), SubmitError> {
    scheduler().submit(handle, entry, env_ptr, completion)
}

/// Joins one task through the process scheduler, helping execute queued work
/// while waiting. The caller has already resolved `handle` to `completion`.
pub(crate) fn join(handle: i64, completion: &TaskCompletion) -> i64 {
    scheduler().join(handle, completion)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn cfg(api: SchedulerConfig, cpu: usize, ram: Option<u64>) -> ResolvedConfig {
        resolve_config(
            &api,
            &SchedulerConfig::default(),
            &SchedulerConfig::default(),
            cpu,
            cpu,
            ram,
        )
    }

    fn wait_until<F: Fn() -> bool>(what: &str, condition: F) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !condition() {
            if Instant::now() > deadline {
                panic!("timed out waiting for {what}");
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn worker_policy_uses_85_percent_and_clamps() {
        let table = [
            (1usize, 1usize),
            (2, 1),
            (3, 2),
            (4, 3),
            (5, 4),
            (6, 5),
            (7, 5),
            (8, 6),
            (10, 8),
            (12, 10),
            (16, 13),
            (20, 17),
            (24, 20),
            (32, 27),
            (48, 40),
            (64, 54),
        ];
        for (total, expected) in table {
            assert_eq!(workers_for_cpus(total, total), expected, "total {total}");
        }
        assert_eq!(workers_for_cpus(10, 4), 4);
        assert_eq!(workers_for_cpus(16, 2), 2);
        assert_eq!(workers_for_cpus(0, 0), 1);
        assert_eq!(workers_for_cpus(1000, 1000), 256);
        assert_eq!(default_queue_capacity(1), 64);
        assert_eq!(default_queue_capacity(8), 64);
        assert_eq!(default_queue_capacity(20), 80);
        assert_eq!(default_queue_capacity(256), 1024);
    }

    #[test]
    fn size_parser_accepts_documented_units() {
        assert_eq!(parse_size_bytes("1MB"), Some(1_000_000));
        assert_eq!(parse_size_bytes("1mib"), Some(1_048_576));
        assert_eq!(parse_size_bytes("2GiB"), Some(2 * GIB));
        assert_eq!(parse_size_bytes("2gb"), Some(2_000_000_000));
        assert_eq!(parse_size_bytes("4"), Some(4 * 1024 * 1024));
        for bad in [
            "",
            "0",
            "-1",
            "1.5GiB",
            "1 GiB",
            "1Gi",
            "GiB",
            "1e3",
            " 1MiB",
            "1MiB ",
            "18446744073709551616GiB",
        ] {
            assert_eq!(parse_size_bytes(bad), None, "bad input {bad}");
        }
    }

    #[test]
    fn resolve_config_precedence_and_fallbacks() {
        let api = SchedulerConfig {
            workers: Some(1),
            queue_capacity: Some(10),
            memory_budget_bytes: Some(3 * GIB / 2),
            priority: Some(WorkerPriority::Utility),
            affinity: Some(AffinityMode::Off),
            log: Some(false),
            ..SchedulerConfig::default()
        };
        let env = SchedulerConfig {
            workers: Some(2),
            queue_capacity: Some(20),
            priority: Some(WorkerPriority::Background),
            ..SchedulerConfig::default()
        };
        let argv = SchedulerConfig {
            workers: Some(3),
            queue_capacity: Some(7),
            memory_budget_bytes: Some(8 * 1024 * 1024),
            priority: Some(WorkerPriority::UserInitiated),
            ..SchedulerConfig::default()
        };
        let resolved = resolve_config(&api, &argv, &env, 10, 10, Some(16 * GIB));
        assert_eq!(resolved.workers_policy, 8);
        assert_eq!(resolved.workers_effective, 3);
        assert_eq!(resolved.workers_source, ConfigSource::Argv);
        assert_eq!(resolved.queue_capacity, 7);
        assert_eq!(resolved.queue_source, ConfigSource::Argv);
        assert_eq!(resolved.memory_budget_bytes, 8 * 1024 * 1024);
        assert_eq!(resolved.memory_source, ConfigSource::Argv);
        assert_eq!(resolved.priority, WorkerPriority::UserInitiated);
        assert_eq!(resolved.priority_source, ConfigSource::Argv);
        assert_eq!(resolved.affinity, AffinityMode::Off);
        assert_eq!(resolved.affinity_source, ConfigSource::Api);
        assert!(!resolved.config_fallback);
        assert_eq!(
            resolved.fixed_reserve_bytes,
            3 * WORKER_STACK_BYTES as u64 + 7 * QUEUE_SLOT_BYTES
        );
        assert_eq!(
            resolved.task_admission_budget_bytes,
            resolved.memory_budget_bytes - resolved.fixed_reserve_bytes
        );

        // Env beats the programmatic API when no argv flag is present.
        let resolved = resolve_config(
            &api,
            &SchedulerConfig::default(),
            &env,
            10,
            10,
            Some(16 * GIB),
        );
        assert_eq!(resolved.workers_effective, 2);
        assert_eq!(resolved.workers_source, ConfigSource::Env);
        assert_eq!(resolved.priority, WorkerPriority::Background);
        assert_eq!(resolved.priority_source, ConfigSource::Env);
        assert_eq!(resolved.affinity_source, ConfigSource::Api);

        // Memory detection failure uses the 128 MiB / 1 worker fallback.
        let resolved = cfg(SchedulerConfig::default(), 10, None);
        assert_eq!(resolved.workers_effective, 1);
        assert_eq!(resolved.memory_budget_bytes, FALLBACK_MEMORY_BYTES);
        assert!(resolved.config_fallback);
        assert!(!resolved.warning_messages.is_empty());
        assert_eq!(resolved.workers_source, ConfigSource::Auto);

        // Explicit workers still apply when memory detection fails.
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(4),
                ..SchedulerConfig::default()
            },
            10,
            None,
        );
        assert_eq!(resolved.workers_effective, 4);
        assert_eq!(resolved.memory_budget_bytes, FALLBACK_MEMORY_BYTES);
        assert!(resolved.config_fallback);

        // An explicit budget above total RAM is clamped to total.
        let resolved = cfg(
            SchedulerConfig {
                memory_budget_bytes: Some(64 * GIB),
                ..SchedulerConfig::default()
            },
            10,
            Some(16 * GIB),
        );
        assert_eq!(resolved.memory_budget_bytes, 16 * GIB);
        assert!(resolved
            .warning_messages
            .iter()
            .any(|w| w.contains("clamped")));

        // A tiny explicit budget lowers workers (and possibly the queue) to a
        // usable minimum instead of failing.
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(4),
                queue_capacity: Some(8),
                memory_budget_bytes: Some(3 * 1024 * 1024),
                ..SchedulerConfig::default()
            },
            10,
            Some(16 * GIB),
        );
        assert_eq!(resolved.workers_effective, 1);
        assert_eq!(resolved.queue_capacity, 8);
        assert!(resolved.task_admission_budget_bytes >= TASK_ESTIMATE_BYTES);
    }

    #[test]
    fn parse_env_and_argv_recognize_flags_and_warn() {
        // Canonical THEMIS_RESOURCE_* names, as written by themis-run, win.
        let env: Vec<(String, String)> = vec![
            ("THEMIS_RESOURCE_JOBS".into(), "2".into()),
            ("THEMIS_RESOURCE_MAX_TASKS".into(), "7".into()),
            ("THEMIS_RESOURCE_MAX_THREADS".into(), "4".into()),
            (
                "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES".into(),
                "536870912".into(),
            ),
            ("THEMIS_RUNTIME_WORKERS".into(), "9".into()),
            ("THEMIS_RUNTIME_TASK_QUEUE".into(), "44".into()),
            ("THEMIS_RUNTIME_TASK_MEMORY".into(), "2MiB".into()),
            ("THEMIS_RUNTIME_TASK_PRIORITY".into(), "utility".into()),
            ("THEMIS_RUNTIME_AFFINITY".into(), "off".into()),
            ("THEMIS_RUNTIME_SCHEDULER_LOG".into(), "1".into()),
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT".into(), "85".into()),
            ("THEMIS_RESOURCE_UNRELATED".into(), "ignored".into()),
        ];
        let (parsed, warnings) = parse_env(&env);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(parsed.workers, Some(2));
        assert_eq!(parsed.max_tasks, Some(7));
        assert_eq!(parsed.queue_capacity, None);
        assert_eq!(parsed.max_threads, Some(4));
        assert_eq!(parsed.memory_budget_bytes, Some(512 * 1024 * 1024));
        assert_eq!(parsed.priority, Some(WorkerPriority::Utility));
        assert_eq!(parsed.affinity, Some(AffinityMode::Off));
        assert_eq!(parsed.log, Some(true));

        // Legacy aliases still apply when the canonical names are absent.
        let aliases: Vec<(String, String)> = vec![
            ("THEMIS_RUNTIME_WORKERS".into(), "3".into()),
            ("THEMIS_RUNTIME_TASK_QUEUE".into(), "5".into()),
            ("THEMIS_RUNTIME_TASK_MEMORY".into(), "2MiB".into()),
        ];
        let (parsed, warnings) = parse_env(&aliases);
        assert!(warnings.is_empty());
        assert_eq!(parsed.workers, Some(3));
        assert_eq!(parsed.queue_capacity, Some(5));
        assert_eq!(parsed.max_tasks, None);
        assert_eq!(parsed.memory_budget_bytes, Some(2 * 1024 * 1024));

        let bad_env: Vec<(String, String)> = vec![
            ("THEMIS_RESOURCE_JOBS".into(), "0".into()),
            ("THEMIS_RESOURCE_MAX_TASKS".into(), "999999".into()),
            ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES".into(), "12MiB".into()),
        ];
        let (parsed, warnings) = parse_env(&bad_env);
        assert_eq!(parsed.workers, None);
        assert_eq!(parsed.max_tasks, None);
        assert_eq!(parsed.memory_budget_bytes, None);
        assert_eq!(warnings.len(), 3);

        let args: Vec<Vec<u8>> = vec![
            b"app".to_vec(),
            b"--themis-runtime-workers=3".to_vec(),
            b"--themis-runtime-task-queue".to_vec(),
            b"7".to_vec(),
            b"--themis-runtime-memory=2MiB".to_vec(),
            b"--themis-runtime-priority=bogus".to_vec(),
            b"app-arg".to_vec(),
            b"--themis-runtime-unknown=1".to_vec(),
            b"--themis-runtime-workers=4".to_vec(),
        ];
        let (parsed, remaining, warnings) = parse_argv(&args);
        assert_eq!(parsed.workers, Some(3));
        assert_eq!(parsed.queue_capacity, Some(7));
        assert_eq!(parsed.memory_budget_bytes, Some(2 * 1024 * 1024));
        assert_eq!(parsed.priority, None);
        assert_eq!(
            remaining,
            vec![
                b"app".to_vec(),
                b"app-arg".to_vec(),
                b"--themis-runtime-unknown=1".to_vec()
            ]
        );
        assert_eq!(warnings.len(), 2, "warnings: {warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("priority")));
        assert!(warnings.iter().any(|w| w.contains("duplicate")));
    }

    #[test]
    fn resource_max_tasks_and_max_threads_map_to_scheduler_knobs() {
        let env = SchedulerConfig {
            workers: Some(2),
            max_tasks: Some(9),
            max_threads: Some(4),
            ..SchedulerConfig::default()
        };
        let resolved = resolve_config(
            &SchedulerConfig::default(),
            &SchedulerConfig::default(),
            &env,
            10,
            10,
            Some(16 * GIB),
        );
        assert_eq!(resolved.workers_effective, 2);
        assert_eq!(resolved.queue_capacity, 7);
        assert_eq!(resolved.queue_source, ConfigSource::Env);
        assert_eq!(resolved.workers_source, ConfigSource::Env);
        assert_eq!(resolved.max_tasks, 9);
        assert_eq!(resolved.max_threads, 4);

        // max_threads caps an automatic worker count at max_threads - 2.
        let env = SchedulerConfig {
            max_threads: Some(4),
            ..SchedulerConfig::default()
        };
        let resolved = resolve_config(
            &SchedulerConfig::default(),
            &SchedulerConfig::default(),
            &env,
            10,
            10,
            Some(16 * GIB),
        );
        assert_eq!(resolved.workers_policy, 8);
        assert_eq!(resolved.workers_effective, 2);
        assert_eq!(resolved.workers_source, ConfigSource::Env);
        assert_eq!(resolved.queue_capacity, 64);
        assert_eq!(resolved.max_tasks, 66);
        assert_eq!(resolved.max_threads, 4);

        // An explicit worker count is also bounded so workers + FIXED_THREADS
        // never exceeds max_threads.
        let env = SchedulerConfig {
            workers: Some(5),
            max_threads: Some(4),
            ..SchedulerConfig::default()
        };
        let resolved = resolve_config(
            &SchedulerConfig::default(),
            &SchedulerConfig::default(),
            &env,
            10,
            10,
            Some(16 * GIB),
        );
        assert_eq!(resolved.workers_effective, 2);
        assert_eq!(resolved.workers_source, ConfigSource::Env);
        assert_eq!(resolved.max_threads, 4);
        assert!(resolved
            .warning_messages
            .iter()
            .any(|warning| warning.contains("max_threads")));
    }

    #[test]
    fn max_tasks_caps_live_tasks_and_refuses_admission() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(1),
                queue_capacity: Some(8),
                max_tasks: Some(2),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            1,
            Some(16 * GIB),
        );
        assert_eq!(resolved.workers_effective, 1);
        assert_eq!(resolved.queue_capacity, 8);
        assert_eq!(resolved.max_tasks, 2);
        assert_eq!(resolved.max_threads, 3);
        let scheduler = Scheduler::new(resolved);
        let state = BlockState::new();
        let env = &state as *const BlockState as usize as i64;
        let blocker = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(0, blocked_child, env, blocker.clone())
            .is_ok());
        wait_until("blocker running", || state.running.load(Ordering::SeqCst));
        let queued = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(1, short_child, env, queued.clone())
            .is_ok());
        // queued (1) is below the queue bound (8), but live tasks (2) reach
        // the max_tasks cap, so the third spawn is refused by the task cap.
        let third = Arc::new(TaskCompletion::new());
        assert_eq!(
            scheduler.submit(2, short_child, env, third),
            Err(SubmitError::Tasks)
        );
        let stats = scheduler.stats();
        assert_eq!(stats.refused_tasks, 1);
        assert_eq!(stats.live_tasks, 2);
        assert_eq!(stats.peak_live_tasks, 2);
        assert_eq!(stats.max_tasks, 2);
        state.release.store(true, Ordering::SeqCst);
        assert_eq!(scheduler.join(0, &blocker), 0);
        assert_eq!(scheduler.join(1, &queued), 0);
        wait_until("live tasks drained", || {
            let stats = scheduler.stats();
            stats.live_tasks == 0 && stats.queued == 0 && stats.running == 0
        });
    }

    struct ThreadState {
        threads: Mutex<Vec<thread::ThreadId>>,
        done: AtomicUsize,
    }

    extern "C-unwind" fn record_thread(env: i64) -> i64 {
        let state = unsafe { &*(env as usize as *const ThreadState) };
        let id = thread::current().id();
        {
            let mut threads = state.threads.lock().unwrap_or_else(|e| e.into_inner());
            if !threads.contains(&id) {
                threads.push(id);
            }
        }
        state.done.fetch_add(1, Ordering::SeqCst);
        0
    }

    #[test]
    fn worker_bound_stress_many_tasks_two_workers() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(2),
                queue_capacity: Some(256),
                memory_budget_bytes: Some(4 * GIB),
                ..SchedulerConfig::default()
            },
            2,
            Some(16 * GIB),
        );
        let scheduler = Scheduler::new(resolved);
        let state = ThreadState {
            threads: Mutex::new(Vec::new()),
            done: AtomicUsize::new(0),
        };
        let env = &state as *const ThreadState as usize as i64;
        for handle in 0..200i64 {
            let completion = Arc::new(TaskCompletion::new());
            scheduler
                .submit(handle, record_thread, env, completion)
                .expect("admission");
        }
        wait_until("200 tasks done", || {
            state.done.load(Ordering::SeqCst) == 200
        });
        wait_until("stats completed", || scheduler.stats().completed == 200);
        let stats = scheduler.stats();
        assert_eq!(stats.workers_started, 2);
        assert_eq!(stats.completed, 200);
        assert_eq!(stats.queued, 0);
        assert_eq!(stats.running, 0);
        assert_eq!(stats.helped, 0);
        assert!(stats.peak_running <= 2, "peak {}", stats.peak_running);
        let threads = state.threads.lock().unwrap().len();
        assert!(
            threads <= 2,
            "expected at most 2 executing threads, saw {threads}"
        );
    }

    struct NestedState {
        sched_addr: usize,
        next_handle: AtomicI64,
        remaining: AtomicI64,
        leaf_status: i64,
    }

    extern "C-unwind" fn nested_body(env: i64) -> i64 {
        let state = unsafe { &*(env as usize as *const NestedState) };
        let remaining = state.remaining.fetch_sub(1, Ordering::SeqCst);
        if remaining <= 0 {
            return state.leaf_status;
        }
        let scheduler = unsafe { &*(state.sched_addr as *const Scheduler) };
        let handle = state.next_handle.fetch_add(1, Ordering::SeqCst);
        let completion = Arc::new(TaskCompletion::new());
        if scheduler
            .submit(handle, nested_body, env, completion.clone())
            .is_err()
        {
            return 99;
        }
        scheduler.join(handle, &completion)
    }

    #[test]
    fn single_worker_nested_spawn_join_does_not_deadlock() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(1),
                queue_capacity: Some(32),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            1,
            Some(16 * GIB),
        );
        let scheduler = Arc::new(Scheduler::new(resolved));
        let state = Arc::new(NestedState {
            sched_addr: Arc::as_ptr(&scheduler) as usize,
            next_handle: AtomicI64::new(1),
            remaining: AtomicI64::new(3),
            leaf_status: 7,
        });
        let (tx, rx) = mpsc::channel();
        let thread_scheduler = Arc::clone(&scheduler);
        let thread_state = Arc::clone(&state);
        let waiter = thread::spawn(move || {
            let env = Arc::as_ptr(&thread_state) as usize as i64;
            let completion = Arc::new(TaskCompletion::new());
            let submitted = thread_scheduler
                .submit(0, nested_body, env, completion.clone())
                .is_ok();
            let status = if submitted {
                thread_scheduler.join(0, &completion)
            } else {
                88
            };
            let _ = tx.send(status);
        });
        let status = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("single-worker nested spawn/join deadlocked");
        assert_eq!(status, 7);
        waiter.join().expect("waiter thread");
        let stats = scheduler.stats();
        assert_eq!(stats.completed, 4);
        assert!(stats.helped >= 1, "expected helping, got {stats:?}");
    }

    #[test]
    fn all_workers_join_their_children() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(2),
                queue_capacity: Some(32),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            2,
            Some(16 * GIB),
        );
        let scheduler = Arc::new(Scheduler::new(resolved));
        let state_a = Arc::new(NestedState {
            sched_addr: Arc::as_ptr(&scheduler) as usize,
            next_handle: AtomicI64::new(10),
            remaining: AtomicI64::new(1),
            leaf_status: 7,
        });
        let state_b = Arc::new(NestedState {
            sched_addr: Arc::as_ptr(&scheduler) as usize,
            next_handle: AtomicI64::new(20),
            remaining: AtomicI64::new(1),
            leaf_status: 7,
        });
        let (tx, rx) = mpsc::channel();
        let thread_scheduler = Arc::clone(&scheduler);
        let thread_a = Arc::clone(&state_a);
        let thread_b = Arc::clone(&state_b);
        let waiter = thread::spawn(move || {
            let env_a = Arc::as_ptr(&thread_a) as usize as i64;
            let env_b = Arc::as_ptr(&thread_b) as usize as i64;
            let ca = Arc::new(TaskCompletion::new());
            let cb = Arc::new(TaskCompletion::new());
            let ok = thread_scheduler
                .submit(1, nested_body, env_a, ca.clone())
                .is_ok()
                && thread_scheduler
                    .submit(2, nested_body, env_b, cb.clone())
                    .is_ok();
            let result = if ok {
                (thread_scheduler.join(1, &ca), thread_scheduler.join(2, &cb))
            } else {
                (88, 88)
            };
            let _ = tx.send(result);
        });
        let result = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("all-workers-joining deadlocked");
        assert_eq!(result, (7, 7));
        waiter.join().expect("waiter thread");
        let stats = scheduler.stats();
        assert!(
            stats.helped + stats.stolen >= 1,
            "expected helping or stealing: {stats:?}"
        );
        assert_eq!(stats.completed, 4);
    }

    extern "C-unwind" fn slow_status(env: i64) -> i64 {
        thread::sleep(Duration::from_millis(30));
        env
    }

    #[test]
    fn join_is_idempotent_and_concurrent_joiners_agree() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(2),
                queue_capacity: Some(16),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            2,
            Some(16 * GIB),
        );
        let scheduler = Arc::new(Scheduler::new(resolved));
        let completion = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(5, slow_status, 21, completion.clone())
            .is_ok());
        let (tx, rx) = mpsc::channel();
        for _ in 0..3 {
            let sched = Arc::clone(&scheduler);
            let comp = Arc::clone(&completion);
            let sender = tx.clone();
            thread::spawn(move || {
                let _ = sender.send(sched.join(5, &comp));
            });
        }
        drop(tx);
        let mut results = Vec::new();
        for _ in 0..3 {
            results.push(
                rx.recv_timeout(Duration::from_secs(10))
                    .expect("joiner timed out"),
            );
        }
        assert_eq!(results, vec![21, 21, 21]);
        assert_eq!(scheduler.join(5, &completion), 21);
        assert_eq!(scheduler.join(5, &completion), 21);
    }

    struct BlockState {
        running: AtomicBool,
        release: AtomicBool,
        done: AtomicUsize,
    }

    impl BlockState {
        fn new() -> Self {
            BlockState {
                running: AtomicBool::new(false),
                release: AtomicBool::new(false),
                done: AtomicUsize::new(0),
            }
        }
    }

    extern "C-unwind" fn blocked_child(env: i64) -> i64 {
        let state = unsafe { &*(env as usize as *const BlockState) };
        state.running.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !state.release.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(1));
        }
        0
    }

    extern "C-unwind" fn short_child(env: i64) -> i64 {
        let state = unsafe { &*(env as usize as *const BlockState) };
        state.done.fetch_add(1, Ordering::SeqCst);
        0
    }

    #[test]
    fn queue_bound_refuses_spawn_without_unbounded_growth() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(1),
                queue_capacity: Some(2),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            1,
            Some(16 * GIB),
        );
        let scheduler = Scheduler::new(resolved);
        let state = BlockState::new();
        let env = &state as *const BlockState as usize as i64;
        let blocker = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(0, blocked_child, env, blocker.clone())
            .is_ok());
        wait_until("blocker running", || state.running.load(Ordering::SeqCst));
        let c1 = Arc::new(TaskCompletion::new());
        let c2 = Arc::new(TaskCompletion::new());
        assert!(scheduler.submit(1, short_child, env, c1.clone()).is_ok());
        assert!(scheduler.submit(2, short_child, env, c2.clone()).is_ok());
        let c3 = Arc::new(TaskCompletion::new());
        assert_eq!(
            scheduler.submit(3, short_child, env, c3),
            Err(SubmitError::Capacity)
        );
        let stats = scheduler.stats();
        assert_eq!(stats.refused_capacity, 1);
        assert_eq!(stats.queued, 2);
        assert_eq!(stats.running, 1);
        state.release.store(true, Ordering::SeqCst);
        assert_eq!(scheduler.join(0, &blocker), 0);
        assert_eq!(scheduler.join(1, &c1), 0);
        assert_eq!(scheduler.join(2, &c2), 0);
        wait_until("stats drained", || {
            let stats = scheduler.stats();
            stats.queued == 0 && stats.running == 0 && stats.committed_task_bytes == 0
        });
    }

    #[test]
    fn memory_budget_refuses_admission() {
        let base = cfg(
            SchedulerConfig {
                workers: Some(1),
                queue_capacity: Some(8),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            1,
            Some(16 * GIB),
        );
        let fixed = base.fixed_reserve_bytes;
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(1),
                queue_capacity: Some(8),
                memory_budget_bytes: Some(fixed + 2 * TASK_ESTIMATE_BYTES),
                ..SchedulerConfig::default()
            },
            1,
            Some(16 * GIB),
        );
        assert_eq!(
            resolved.task_admission_budget_bytes,
            2 * TASK_ESTIMATE_BYTES
        );
        let scheduler = Scheduler::new(resolved);
        let state = BlockState::new();
        let env = &state as *const BlockState as usize as i64;
        let blocker = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(0, blocked_child, env, blocker.clone())
            .is_ok());
        wait_until("blocker running", || state.running.load(Ordering::SeqCst));
        let queued = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(1, short_child, env, queued.clone())
            .is_ok());
        let third = Arc::new(TaskCompletion::new());
        assert_eq!(
            scheduler.submit(2, short_child, env, third),
            Err(SubmitError::Memory)
        );
        assert_eq!(scheduler.stats().refused_memory, 1);
        assert_eq!(scheduler.stats().queued, 1);
        state.release.store(true, Ordering::SeqCst);
        assert_eq!(scheduler.join(0, &blocker), 0);
        assert_eq!(scheduler.join(1, &queued), 0);
        wait_until("committed released", || {
            scheduler.stats().committed_task_bytes == 0
        });
        let again = Arc::new(TaskCompletion::new());
        assert!(scheduler.submit(3, short_child, env, again.clone()).is_ok());
        assert_eq!(scheduler.join(3, &again), 0);
    }

    #[test]
    fn work_stealing_moves_queued_jobs_from_a_blocked_worker() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(2),
                queue_capacity: Some(16),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            2,
            Some(16 * GIB),
        );
        let scheduler = Scheduler::new(resolved);
        let state = BlockState::new();
        let env = &state as *const BlockState as usize as i64;
        let blocker = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(0, blocked_child, env, blocker.clone())
            .is_ok());
        wait_until("blocker running", || state.running.load(Ordering::SeqCst));
        let mut handles = Vec::new();
        for handle in 1..=8i64 {
            let completion = Arc::new(TaskCompletion::new());
            assert!(scheduler
                .submit(handle, short_child, env, completion.clone())
                .is_ok());
            handles.push((handle, completion));
        }
        wait_until("short jobs done", || state.done.load(Ordering::SeqCst) == 8);
        wait_until("short jobs completed", || scheduler.stats().completed >= 8);
        let stats = scheduler.stats();
        assert!(
            stats.stolen >= 4,
            "expected worker 1 to steal the queued jobs: {stats:?}"
        );
        assert!(state.running.load(Ordering::SeqCst));
        state.release.store(true, Ordering::SeqCst);
        assert_eq!(scheduler.join(0, &blocker), 0);
        for (handle, completion) in handles {
            assert_eq!(scheduler.join(handle, &completion), 0);
        }
        let stats = scheduler.stats();
        assert_eq!(stats.completed, 9);
        assert_eq!(stats.queued, 0);
    }

    extern "C-unwind" fn panic_child(_env: i64) -> i64 {
        panic!("scheduler test panic");
    }

    extern "C-unwind" fn status_child(env: i64) -> i64 {
        env
    }

    #[test]
    fn panic_is_reported_and_worker_pool_survives() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(1),
                queue_capacity: Some(8),
                memory_budget_bytes: Some(2 * GIB),
                ..SchedulerConfig::default()
            },
            1,
            Some(16 * GIB),
        );
        let scheduler = Scheduler::new(resolved);
        let panicked = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(1, panic_child, 0, panicked.clone())
            .is_ok());
        assert_eq!(scheduler.join(1, &panicked), -2);
        let next = Arc::new(TaskCompletion::new());
        assert!(scheduler.submit(2, status_child, 5, next.clone()).is_ok());
        assert_eq!(scheduler.join(2, &next), 5);
        let stats = scheduler.stats();
        assert_eq!(stats.panicked, 1);
        assert_eq!(stats.completed, 2);
        assert_eq!(stats.running, 0);
    }

    #[test]
    fn affinity_and_priority_are_best_effort() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(2),
                queue_capacity: Some(8),
                memory_budget_bytes: Some(2 * GIB),
                priority: Some(WorkerPriority::Utility),
                affinity: Some(AffinityMode::Auto),
                ..SchedulerConfig::default()
            },
            2,
            Some(16 * GIB),
        );
        let scheduler = Scheduler::new(resolved);
        wait_until("worker reports", || {
            scheduler.stats().workers_started == 2 && scheduler.worker_reports().len() == 2
        });
        let reports = scheduler.worker_reports();
        assert_eq!(reports.len(), 2);
        for report in &reports {
            assert_eq!(report.qos_requested, QOS_CLASS_UTILITY);
            #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
            {
                assert!(
                    matches!(
                        report.affinity_status,
                        AffinityStatus::Applied | AffinityStatus::Unsupported
                    ),
                    "affinity status {:?}",
                    report.affinity_status
                );
                if report.affinity_status == AffinityStatus::Applied {
                    assert_eq!(report.affinity_rc, 0);
                } else {
                    assert_ne!(report.affinity_rc, 0);
                }
                if report.qos_rc == 0 {
                    assert_eq!(report.priority_status, PriorityStatus::Applied);
                    assert_eq!(report.qos_observed, QOS_CLASS_UTILITY);
                } else {
                    assert_eq!(report.priority_status, PriorityStatus::Unsupported);
                }
            }
            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
            {
                assert_eq!(report.affinity_status, AffinityStatus::UnsupportedPlatform);
                assert!(!report.affinity_requested);
                assert_eq!(report.priority_status, PriorityStatus::UnsupportedPlatform);
            }
        }
        // Placement failures must never fail a task.
        let completion = Arc::new(TaskCompletion::new());
        assert!(scheduler
            .submit(10, status_child, 3, completion.clone())
            .is_ok());
        assert_eq!(scheduler.join(10, &completion), 3);
        let stats = scheduler.stats();
        assert!(matches!(
            stats.affinity_status,
            AffinityStatus::Applied | AffinityStatus::Unsupported
        ));
        assert!(matches!(
            stats.priority_status,
            PriorityStatus::Applied | PriorityStatus::Unsupported
        ));
    }

    #[test]
    fn stress_spawn_join_tasks_with_panics() {
        let resolved = cfg(
            SchedulerConfig {
                workers: Some(4),
                queue_capacity: Some(1024),
                memory_budget_bytes: Some(4 * GIB),
                ..SchedulerConfig::default()
            },
            4,
            Some(16 * GIB),
        );
        let scheduler = Scheduler::new(resolved);
        let handles: Vec<(i64, Arc<TaskCompletion>)> = (0..1000i64)
            .map(|handle| (handle, Arc::new(TaskCompletion::new())))
            .collect();
        let mut expected = Vec::with_capacity(handles.len());
        for (handle, completion) in &handles {
            if handle % 10 == 0 {
                assert!(scheduler
                    .submit(*handle, panic_child, 0, Arc::clone(completion))
                    .is_ok());
                expected.push(-2);
            } else {
                assert!(scheduler
                    .submit(*handle, status_child, 9, Arc::clone(completion))
                    .is_ok());
                expected.push(9);
            }
        }
        for ((handle, completion), status) in handles.iter().zip(expected) {
            assert_eq!(
                scheduler.join(*handle, completion),
                status,
                "handle {handle}"
            );
        }
        wait_until("stress drained", || {
            let stats = scheduler.stats();
            stats.queued == 0 && stats.running == 0 && stats.completed == 1000
        });
        let stats = scheduler.stats();
        assert_eq!(stats.panicked, 100);
        assert_eq!(stats.refused_capacity, 0);
        assert_eq!(stats.refused_memory, 0);
    }
}

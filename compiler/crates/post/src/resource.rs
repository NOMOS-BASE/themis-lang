// SPDX-License-Identifier: Apache-2.0

//! Runtime resource contract (`THEMIS_RESOURCE_*`) for the post-V1 runtime.
//!
//! The post runtime is safe Rust with its own step/task limits. This module
//! adds the shared contract slice it can enforce today: startup validation of
//! the environment contract (invalid configuration exits 2 through
//! `themis_runner`'s parser), a process CPU budget checked from the interpreter
//! tick (fail-fast exit 71 with `RES-E-CPU-BUDGET`), cooperative rate
//! throttling only when a rate was explicitly configured, and the declared
//! task/thread caps (`max_tasks`/`max_threads`) as additional limits on top of
//! `Limits::max_tasks`. Heap accounting for interpreter values and a
//! `jobs`-based concurrency cap remain documented gaps in
//! `docs/design/runtime-resource-manager.md`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use themis_runner::runtime_contract::{contract_or_exit, cpu_tick, Contract};

use crate::value::Value;

const MIB: u64 = 1024 * 1024;
/// Base estimate for one interpreter environment frame (map/cell/Arc overhead
/// and Rust allocator slack).
pub const FRAME_BASE_BYTES: u64 = 4 * 1024;
/// Estimate for one lexical environment binding plus its cell/key overhead.
const ENV_ENTRY_BYTES: u64 = 64;
/// Fixed per-value estimate (enum tag, String/Vec header).
const VALUE_BASE_BYTES: u64 = 24;

struct MemoryBudget {
    limit: u64,
    capacity: u64,
    used: AtomicU64,
    peak: AtomicU64,
}

static MEMORY: OnceLock<MemoryBudget> = OnceLock::new();

fn reserve_for(limit: u64) -> u64 {
    (limit / 10).clamp(2 * MIB, 32 * MIB)
}

fn memory_budget() -> &'static MemoryBudget {
    MEMORY.get_or_init(|| {
        let contract = contract();
        let limit = contract.effective.memory_limit_bytes;
        let capacity = if contract.requested.memory_limit_bytes.is_some() {
            limit.saturating_sub(reserve_for(limit))
        } else {
            0
        };
        MemoryBudget {
            limit,
            capacity,
            used: AtomicU64::new(0),
            peak: AtomicU64::new(0),
        }
    })
}

/// Estimated bytes of one post-runtime value payload.
pub fn value_bytes(value: &Value) -> u64 {
    match value {
        Value::Text(text) => VALUE_BASE_BYTES + text.len() as u64,
        Value::Tuple(items) => items.iter().fold(VALUE_BASE_BYTES, |total, item| {
            total.saturating_add(value_bytes(item))
        }),
        Value::Fn(name) => VALUE_BASE_BYTES + name.len() as u64,
        _ => VALUE_BASE_BYTES,
    }
}

fn fail_memory(requested: u64, used: u64, limit: u64) {
    use std::io::Write;
    let budget = memory_budget();
    let mut err = std::io::stderr().lock();
    let _ = writeln!(
        err,
        "themis-runtime: RES-E-MEMORY-QUOTA: implicit allocation of {} bytes refused: accounted {} of capacity {} (limit {} bytes)",
        requested, used, budget.capacity, limit
    );
    let _ = err.flush();
    let _ = std::io::stdout().flush();
    std::process::exit(themis_runner::error::EXIT_MEMORY_QUOTA);
}

/// Charge the explicit memory budget; fail-fast exit 70 with
/// `RES-E-MEMORY-QUOTA` when the estimate would exceed the usable capacity.
/// Returns the bytes charged (0 when accounting is inactive).
pub fn charge_env(bytes: u64) -> u64 {
    if bytes == 0 {
        return 0;
    }
    let budget = memory_budget();
    if budget.capacity == 0 {
        return 0;
    }
    let mut current = budget.used.load(Ordering::Relaxed);
    loop {
        let next = current.saturating_add(bytes);
        if next > budget.capacity {
            fail_memory(bytes, current, budget.limit);
        }
        match budget
            .used
            .compare_exchange_weak(current, next, Ordering::SeqCst, Ordering::Relaxed)
        {
            Ok(_) => {
                budget.peak.fetch_max(next, Ordering::Relaxed);
                break;
            }
            Err(actual) => current = actual,
        }
    }
    bytes
}

/// Credit bytes back to the memory budget (saturating).
pub fn release_env(bytes: u64) {
    if bytes == 0 {
        return;
    }
    let budget = memory_budget();
    if budget.capacity == 0 {
        return;
    }
    loop {
        let current = budget.used.load(Ordering::Relaxed);
        let next = current.saturating_sub(bytes);
        if budget
            .used
            .compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            break;
        }
    }
}

/// Estimated bytes for one lexical environment binding (base frame + entry +
/// key + value payload estimate).
pub fn binding_bytes(name: &str, value: &Value) -> u64 {
    FRAME_BASE_BYTES
        .saturating_add(ENV_ENTRY_BYTES)
        .saturating_add(name.len() as u64)
        .saturating_add(value_bytes(value))
}

/// Estimated bytes for a root environment frame (no bindings yet).
pub fn root_bytes() -> u64 {
    FRAME_BASE_BYTES
}

/// `(used, peak, capacity, limit)` snapshot for tests and diagnostics.
pub fn memory_snapshot() -> (u64, u64, u64, u64) {
    let budget = memory_budget();
    (
        budget.used.load(Ordering::Relaxed),
        budget.peak.load(Ordering::Relaxed),
        budget.capacity,
        budget.limit,
    )
}

/// Process contract; validates the environment on first use (exit 2 on an
/// invalid configuration before any source is executed).
pub fn contract() -> &'static Contract {
    contract_or_exit()
}

/// Validate/initialize the contract at runtime start.
pub fn init() {
    let _ = contract();
}

/// Flow-control CPU budget/rate checkpoint called from the interpreter tick.
pub fn tick() {
    let _ = cpu_tick(contract(), "post tick", true);
}

/// Effective detached-task cap for `own_limit` (`Limits::max_tasks`). The
/// contract binds only when `THEMIS_RESOURCE_MAX_TASKS` or
/// `THEMIS_RESOURCE_MAX_THREADS` is explicitly configured. Post runs one OS
/// thread per detached task; the main thread plus that monitor-free model
/// leaves `max_threads - 1` task threads, matching the contract's
/// "runtime-created threads including the main thread" accounting for this
/// runtime. Returns `(limit, resource_bound)`.
pub fn task_limit(own_limit: u64) -> (u64, bool) {
    let contract = contract();
    let mut limit = own_limit;
    let mut resource_bound = false;
    if contract.requested.max_tasks.is_some() {
        let cap = u64::from(contract.effective.max_tasks).max(1);
        if cap < limit {
            limit = cap;
            resource_bound = true;
        }
    }
    if contract.requested.max_threads.is_some() {
        let cap = u64::from(contract.effective.max_threads)
            .saturating_sub(1)
            .max(1);
        if cap < limit {
            limit = cap;
            resource_bound = true;
        }
    }
    (limit, resource_bound)
}

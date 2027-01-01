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

use themis_runner::runtime_contract::{contract_or_exit, cpu_tick, Contract};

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

// SPDX-License-Identifier: Apache-2.0

//! Runtime resource contract (`THEMIS_RESOURCE_*`) slice for the VM.
//!
//! The VM is a safe-Rust interpreter embedded in `themis-runtime-demo`, the
//! stdlib harness and test harnesses. This module validates the shared
//! environment contract at execution start (invalid configuration exits 2 via
//! `themis_runner`), checks the absolute process CPU budget / explicit
//! cooperative rate ceiling from the interpreter loops (fail-fast exit 71 with
//! `RES-E-CPU-BUDGET`), and enforces the explicit memory budget with
//! conservative accounting for the decoded module image, per-function frames,
//! environment bindings and their `Text`/`Bytes`/`Fn` payloads (fail-fast exit
//! 70 with `RES-E-MEMORY-QUOTA`).
//!
//! Memory accounting is activated when `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` is
//! explicitly present (the `themis-run` wrapper always writes it); a direct
//! launch without the contract keeps the VM's existing behaviour and the
//! wrapper watchdog. The accounting is an estimate: Rust `Vec`/`BTreeMap`
//! allocator slack, BTreeMap node overhead and transient temporaries are
//! covered by the frame base estimate and the reserve, not exact byte counts.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use themis_runner::runtime_contract::{contract_or_exit, cpu_tick, Contract};

use crate::{Instr, Module, Value};

const MIB: u64 = 1024 * 1024;
/// Fixed per-frame estimate for interpreter state and map/cell overhead.
const FRAME_BASE_BYTES: u64 = 4 * 1024;
/// Fixed per-environment-binding estimate (map node, String key, cell).
const ENV_ENTRY_BYTES: u64 = 64;
/// Fixed per-value estimate (enum tag, Vec/String header).
const VALUE_BASE_BYTES: u64 = 24;
/// Fixed per-instruction/module-metadata estimate.
const INSTRUCTION_BYTES: u64 = 64;

struct MemoryBudget {
    /// Effective total budget B from the contract.
    limit: u64,
    /// Usable capacity B - overhead_reserve; 0 means accounting inactive.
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

pub fn contract() -> &'static Contract {
    contract_or_exit()
}

/// Validate/initialize the contract at VM execution start.
pub fn init() {
    let _ = contract();
    let _ = memory_budget();
}

/// Flow-control CPU budget/rate checkpoint called from interpreter loops.
pub fn tick() {
    let _ = cpu_tick(contract(), "vm instruction", true);
}

/// Estimated bytes of one value payload.
pub fn value_bytes(value: &Value) -> u64 {
    match value {
        Value::Text(bytes) | Value::Bytes(bytes) => VALUE_BASE_BYTES + bytes.len() as u64,
        Value::Fn(symbol) => VALUE_BASE_BYTES + symbol.len() as u64,
        _ => VALUE_BASE_BYTES,
    }
}

fn env_bytes(env: &BTreeMap<String, Value>) -> u64 {
    let mut total = FRAME_BASE_BYTES;
    for (name, value) in env {
        total = total
            .saturating_add(ENV_ENTRY_BYTES)
            .saturating_add(name.len() as u64)
            .saturating_add(value_bytes(value));
    }
    total
}

/// Frame bytes for one function call with its argument values.
pub fn frame_bytes_for_args(args: &[Value]) -> u64 {
    let mut total = FRAME_BASE_BYTES;
    for arg in args {
        total = total
            .saturating_add(ENV_ENTRY_BYTES)
            .saturating_add(value_bytes(arg));
    }
    total
}

/// Conservative estimate of the decoded module image (instruction metadata,
/// identifiers, and `Text`/`Bytes` constant payloads).
pub fn module_bytes(module: &Module) -> u64 {
    let mut total: u64 = 512;
    for function in &module.functions {
        total = total
            .saturating_add(256)
            .saturating_add(function.id.len() as u64)
            .saturating_add(function.name.len() as u64);
        for param in &function.params {
            total = total.saturating_add(32 + param.id.len() as u64);
        }
        for block in &function.blocks {
            total = total
                .saturating_add(64)
                .saturating_add(block.id.len() as u64)
                .saturating_add(
                    (block.instructions.len() as u64).saturating_mul(INSTRUCTION_BYTES),
                );
            for instr in &block.instructions {
                total = total.saturating_add(instr_metadata_bytes(instr));
            }
        }
    }
    total
}

fn instr_metadata_bytes(instr: &Instr) -> u64 {
    match instr {
        Instr::Const { id, value } => 32 + id.len() as u64 + value_bytes(value),
        Instr::Let { id, value } => 32 + id.len() as u64 + value.len() as u64,
        Instr::BinOp { id, operands, .. } => {
            32 + id.len() as u64 + operands.iter().map(|name| name.len() as u64).sum::<u64>()
        }
        Instr::Call {
            id,
            callee,
            arguments,
        }
        | Instr::CallIndirect {
            id,
            callee,
            arguments,
        } => {
            32 + id.len() as u64
                + callee.len() as u64
                + arguments.iter().map(|name| name.len() as u64).sum::<u64>()
        }
        Instr::BytesFromText { id, text } | Instr::TextFromBytes { id, bytes: text } => {
            32 + id.len() as u64 + text.len() as u64
        }
        Instr::BytesEq { id, operands, .. } => {
            32 + id.len() as u64 + operands.iter().map(|name| name.len() as u64).sum::<u64>()
        }
        Instr::FnRef { id, symbol } => 32 + id.len() as u64 + symbol.len() as u64,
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

/// Charge `bytes` to the explicit memory budget; fail-fast exit 70 when it
/// would exceed the capacity. Returns the bytes charged (0 when accounting is
/// inactive).
pub fn charge(bytes: u64, origin: &'static str) -> u64 {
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
    let _ = origin;
    bytes
}

/// Credit `bytes` back to the memory budget (saturating).
pub fn release(bytes: u64) {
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

/// RAII charge for the decoded module image; released when the top-level
/// evaluation returns.
pub struct ModuleGuard {
    bytes: u64,
}

impl ModuleGuard {
    pub fn new(module: &Module) -> ModuleGuard {
        ModuleGuard {
            bytes: charge(module_bytes(module), "vm module"),
        }
    }

    /// Build a module-image guard from a precomputed byte estimate (the
    /// bytecode interpreter estimates the decoded image from its container).
    pub fn from_estimate(bytes: u64) -> ModuleGuard {
        ModuleGuard {
            bytes: charge(bytes, "vm module"),
        }
    }
}

impl Drop for ModuleGuard {
    fn drop(&mut self) {
        release(self.bytes);
    }
}

/// RAII frame/environment charge for one function activation. `track_env`
/// adjusts the charge to the current environment size (charging growth before
/// the next instruction and crediting shrinks); `Drop` credits the final
/// amount. Inactive (bytes 0) when no explicit memory contract is present.
pub struct FrameGuard {
    bytes: u64,
}

impl FrameGuard {
    pub fn new(initial: u64) -> FrameGuard {
        FrameGuard {
            bytes: charge(initial, "vm frame"),
        }
    }

    pub fn track_env(&mut self, env: &BTreeMap<String, Value>) {
        let budget = memory_budget();
        if budget.capacity == 0 {
            return;
        }
        let target = env_bytes(env);
        if target > self.bytes {
            self.bytes += charge(target - self.bytes, "vm environment");
        } else if target < self.bytes {
            release(self.bytes - target);
            self.bytes = target;
        }
    }
}

impl Drop for FrameGuard {
    fn drop(&mut self) {
        release(self.bytes);
    }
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

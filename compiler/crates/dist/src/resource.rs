// SPDX-License-Identifier: Apache-2.0

//! Runtime resource contract (`THEMIS_RESOURCE_*`) slice for the distributed
//! node.
//!
//! The node validates the ambient contract at startup through the shared
//! `themis_runner` parser/policy. An invalid ambient value is mapped to
//! `DIST-ERR-USAGE` (exit 2), preserving the closed config error exit 1 for
//! node configuration files. In-process expression evaluation checks the
//! absolute process CPU budget at its evaluation checkpoint and maps an
//! overrun to the closed `DIST-ERR-RESOURCE` invocation error without exiting
//! the shared node; the active-request entry is removed on that path as on any
//! other failure. Exec bridge children inherit the node's environment through
//! the existing spawn path.
//!
//! Rate throttling is cooperative at the evaluation checkpoint when
//! `THEMIS_RESOURCE_CPU_RATE_PERCENT` is explicitly configured below 100; no
//! sleep is added when no rate is explicitly configured. Gaps (recorded in
//! `docs/design/runtime-resource-manager.md`): value/heap accounting, task and
//! thread caps, and per-invocation overrides in the dispatch envelope. The CPU
//! slice, error mapping and dependency are documented in THEMIS-DIST-001
//! sections 1.5 and 4 rule 3.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use themis_runner::error::RunnerError;
use themis_runner::runtime_contract::Contract;
use themis_tir::Value;

use crate::error::{DistError, Result, DIST_ERR_USAGE};

const MIB: u64 = 1024 * 1024;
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
        let (limit, capacity) = match current() {
            Some(contract) if contract.requested.memory_limit_bytes.is_some() => {
                let limit = contract.effective.memory_limit_bytes;
                (limit, limit.saturating_sub(reserve_for(limit)))
            }
            _ => (0, 0),
        };
        MemoryBudget {
            limit,
            capacity,
            used: AtomicU64::new(0),
            peak: AtomicU64::new(0),
        }
    })
}

/// Estimated heap bytes of one distributed expression value.
pub fn value_bytes(value: &Value) -> u64 {
    match value {
        Value::String(text) => VALUE_BASE_BYTES + text.len() as u64,
        Value::Array(items) => items.iter().fold(VALUE_BASE_BYTES, |total, item| {
            total.saturating_add(value_bytes(item))
        }),
        Value::Object(entries) => entries
            .iter()
            .fold(VALUE_BASE_BYTES, |total, (key, value)| {
                total
                    .saturating_add(VALUE_BASE_BYTES)
                    .saturating_add(key.len() as u64)
                    .saturating_add(value_bytes(value))
            }),
        _ => VALUE_BASE_BYTES,
    }
}

/// A memory admission refusal for one invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryLimit {
    pub requested: u64,
    pub used: u64,
    pub capacity: u64,
    pub limit: u64,
}

impl MemoryLimit {
    /// Deterministic invocation error message for `DIST-ERR-RESOURCE`.
    pub fn dispatch_message(&self, request_id: &str) -> String {
        format!(
            "dispatch '{}' exceeded the memory budget of {} bytes while evaluating the invocation",
            request_id, self.limit
        )
    }
}

fn try_charge(bytes: u64) -> std::result::Result<u64, MemoryLimit> {
    if bytes == 0 {
        return Ok(0);
    }
    let budget = memory_budget();
    if budget.capacity == 0 {
        return Ok(0);
    }
    let mut current = budget.used.load(Ordering::Relaxed);
    loop {
        let next = current.saturating_add(bytes);
        if next > budget.capacity {
            return Err(MemoryLimit {
                requested: bytes,
                used: current,
                capacity: budget.capacity,
                limit: budget.limit,
            });
        }
        match budget
            .used
            .compare_exchange_weak(current, next, Ordering::SeqCst, Ordering::Relaxed)
        {
            Ok(_) => {
                budget.peak.fetch_max(next, Ordering::Relaxed);
                return Ok(bytes);
            }
            Err(actual) => current = actual,
        }
    }
}

fn release(bytes: u64) {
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

/// RAII per-invocation memory charge set. Request payload values are charged
/// before evaluation and the result payload is charged when produced; `Drop`
/// credits everything on every path (including resource errors), so a failed
/// invocation never leaks budget from the shared node.
#[derive(Default)]
pub struct InvocationMemory {
    charged: u64,
}

impl InvocationMemory {
    pub fn new() -> InvocationMemory {
        InvocationMemory { charged: 0 }
    }

    pub fn charge(&mut self, bytes: u64) -> std::result::Result<(), MemoryLimit> {
        match try_charge(bytes) {
            Ok(charged) => {
                self.charged = self.charged.saturating_add(charged);
                Ok(())
            }
            Err(limit) => Err(limit),
        }
    }

    pub fn charged(&self) -> u64 {
        self.charged
    }
}

impl Drop for InvocationMemory {
    fn drop(&mut self) {
        release(self.charged);
    }
}

/// `(used, peak, capacity, limit)` memory snapshot for tests/diagnostics.
pub fn memory_snapshot() -> (u64, u64, u64, u64) {
    let budget = memory_budget();
    (
        budget.used.load(Ordering::Relaxed),
        budget.peak.load(Ordering::Relaxed),
        budget.capacity,
        budget.limit,
    )
}

/// Map a shared contract validation error to the node's closed usage error
/// (exit 2). Existing `DIST-ERR-CONFIG` node-file errors keep exit 1.
pub fn map_env_error(error: RunnerError) -> DistError {
    DistError::new(
        DIST_ERR_USAGE,
        format!(
            "resource contract configuration error: {}: {}",
            error.code, error.message
        ),
    )
}

/// Validate environment pairs and compute the effective contract.
pub fn contract_from_pairs(pairs: &[(String, String)]) -> Result<Contract> {
    Contract::from_pairs(pairs).map_err(map_env_error)
}

static CONTRACT: OnceLock<Contract> = OnceLock::new();

/// Read and validate the ambient contract at node startup. Idempotent.
pub fn init_from_env() -> Result<()> {
    let contract = Contract::from_env().map_err(map_env_error)?;
    let _ = CONTRACT.set(contract);
    Ok(())
}

/// The node's validated contract, if startup initialized it.
pub fn current() -> Option<&'static Contract> {
    CONTRACT.get()
}

/// Deterministic CPU-budget invocation error message for `DIST-ERR-RESOURCE`.
pub fn cpu_budget_dispatch_message(request_id: &str, budget_us: u64) -> String {
    format!(
        "dispatch '{}' exceeded the CPU budget of {} us at an evaluation checkpoint",
        request_id, budget_us
    )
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
    fn valid_contract_pairs_are_accepted() {
        let contract = contract_from_pairs(&pairs(&[
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "5000"),
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "85"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ]))
        .expect("contract");
        assert_eq!(contract.effective.cpu_budget_us, 5000);
        assert!(contract.rate_explicit());
    }

    #[test]
    fn invalid_contract_maps_to_usage_error_with_res_e_code() {
        for (value, res_code) in [
            ("0", "RES-E-CPU-BUDGET-FORMAT"),
            ("-1", "RES-E-CPU-BUDGET-FORMAT"),
            ("soon", "RES-E-CPU-BUDGET-FORMAT"),
        ] {
            let error = contract_from_pairs(&pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", value)]))
                .expect_err("invalid contract");
            assert_eq!(error.code, DIST_ERR_USAGE);
            assert!(error.is_usage());
            assert_eq!(crate::error::status_for(&error.code), 0);
            assert!(
                error.message.contains(res_code),
                "message: {}",
                error.message
            );
        }
        let error = contract_from_pairs(&pairs(&[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "abc")]))
            .expect_err("invalid memory");
        assert_eq!(error.code, DIST_ERR_USAGE);
        assert!(error.message.contains("RES-E-MEMORY-FORMAT"));
    }

    #[test]
    fn memory_value_estimate_and_message_are_deterministic() {
        let value = Value::Array(vec![
            Value::String("abc".to_string()),
            Value::Object(
                [("k".to_string(), Value::String("v".to_string()))]
                    .into_iter()
                    .collect(),
            ),
            Value::Int(7),
        ]);
        let bytes = value_bytes(&value);
        assert!(bytes > 3, "estimate should include payloads: {bytes}");
        let limit = MemoryLimit {
            requested: 16,
            used: 8,
            capacity: 32,
            limit: 40,
        };
        let message = limit.dispatch_message("req-mem");
        assert_eq!(
            message,
            "dispatch 'req-mem' exceeded the memory budget of 40 bytes while evaluating the invocation"
        );
    }

    #[test]
    fn cpu_budget_message_is_deterministic() {
        let message = cpu_budget_dispatch_message("req-1", 1234);
        assert_eq!(
            message,
            "dispatch 'req-1' exceeded the CPU budget of 1234 us at an evaluation checkpoint"
        );
        assert!(!message.contains("evaluation step budget"));
    }
}

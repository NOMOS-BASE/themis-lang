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

use std::sync::OnceLock;

use themis_runner::error::RunnerError;
use themis_runner::runtime_contract::Contract;

use crate::error::{DistError, Result, DIST_ERR_USAGE};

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
    fn cpu_budget_message_is_deterministic() {
        let message = cpu_budget_dispatch_message("req-1", 1234);
        assert_eq!(
            message,
            "dispatch 'req-1' exceeded the CPU budget of 1234 us at an evaluation checkpoint"
        );
        assert!(!message.contains("evaluation step budget"));
    }
}

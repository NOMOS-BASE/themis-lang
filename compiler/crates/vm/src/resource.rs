// SPDX-License-Identifier: Apache-2.0

//! Runtime resource contract (`THEMIS_RESOURCE_*`) slice for the VM.
//!
//! The VM is a safe-Rust interpreter embedded in `themis-runtime-demo`, the
//! stdlib harness and test harnesses. This module validates the shared
//! environment contract at execution start (invalid configuration exits 2 via
//! `themis_runner`), and checks the absolute process CPU budget / explicit
//! cooperative rate ceiling from the interpreter loops (fail-fast exit 71 with
//! `RES-E-CPU-BUDGET`). Value/heap memory accounting for VM-owned Rust
//! collections and task/thread limits (the VM has no task implementation) are
//! documented gaps in `docs/design/runtime-resource-manager.md`.

use themis_runner::runtime_contract::{contract_or_exit, cpu_tick, Contract};

pub fn contract() -> &'static Contract {
    contract_or_exit()
}

/// Validate/initialize the contract at VM execution start.
pub fn init() {
    let _ = contract();
}

/// Flow-control CPU budget/rate checkpoint called from interpreter loops.
pub fn tick() {
    let _ = cpu_tick(contract(), "vm instruction", true);
}

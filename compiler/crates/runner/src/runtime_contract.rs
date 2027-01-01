// SPDX-License-Identifier: Apache-2.0

//! Shared runtime-side view of the `THEMIS_RESOURCE_*` contract for the VM,
//! the post-V1 runtime and the distributed evaluator.
//!
//! The wrapper (`themis-run`) and the native host runtime have their own
//! in-process implementation (`compiler/crates/host-runtime/src/resources.rs`).
//! The three interpreters cannot use unsafe code themselves, so this module
//! combines the existing safe policy parser (`env::parse_snapshot`,
//! `detect::detect`, `policy::compute`) with the audited in-process CPU reader
//! in `sys::process_cpu_us`. It deliberately implements only the slice those
//! runtimes can enforce today: validated effective values, an absolute CPU
//! budget checked at interpreter ticks/checkpoints (fail-fast exit 71 or a
//! mapped error), optional cooperative rate throttling when the rate was
//! explicitly configured, and task/thread caps the caller derives from
//! `Contract::requested`/`effective`. Full heap accounting for Rust values and
//! per-invocation distributed overrides remain documented gaps in
//! `docs/design/runtime-resource-manager.md`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::detect::detect;
use crate::env::parse_snapshot;
use crate::error::RunnerError;
use crate::policy::{compute, Effective, Requested};
use crate::sys::process_cpu_us;

/// Effective contract as seen by an in-process runtime.
#[derive(Clone, Debug)]
pub struct Contract {
    pub effective: Effective,
    pub requested: Requested,
    pub total_cores: u32,
    pub usable_cores: u32,
}

impl Contract {
    /// Parse and validate environment pairs and compute effective values with
    /// local hardware detection. Pure apart from the detection probe and the
    /// thread-local warning list; never exits.
    pub fn from_pairs(pairs: &[(String, String)]) -> Result<Contract, RunnerError> {
        let requested = parse_snapshot(pairs)?;
        let detected = detect();
        let computed = compute(&detected, &requested)?;
        Ok(Contract {
            effective: computed.effective,
            requested,
            total_cores: detected.cores_total,
            usable_cores: detected.cores_usable,
        })
    }

    /// Read all process environment variables and compute the contract.
    pub fn from_env() -> Result<Contract, RunnerError> {
        let pairs: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(key, value)| {
                Some((key.to_str()?.to_string(), value.to_str()?.to_string()))
            })
            .collect();
        Contract::from_pairs(&pairs)
    }

    /// True when the contract explicitly configured a CPU rate ceiling.
    pub fn rate_explicit(&self) -> bool {
        self.requested.cpu_rate_percent.is_some()
    }
}

/// Why a CPU checkpoint stopped; `fail_fast` callers exit 71 instead of
/// returning this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuLimit {
    BudgetExceeded { observed_us: u64, budget_us: u64 },
}

const MAX_RATE_SLEEP_PER_CHECKPOINT_US: u64 = 100_000;

struct CpuState {
    base_wall: Instant,
    base_cpu_us: u64,
}

static CPU_STATE: OnceLock<CpuState> = OnceLock::new();
static CPU_TICKS: AtomicU64 = AtomicU64::new(0);
static CPU_THROTTLED: AtomicU64 = AtomicU64::new(0);
static CPU_THROTTLE_SLEEP_US: AtomicU64 = AtomicU64::new(0);

fn cpu_state() -> &'static CpuState {
    CPU_STATE.get_or_init(|| CpuState {
        base_wall: Instant::now(),
        base_cpu_us: process_cpu_us().unwrap_or(0),
    })
}

/// Allowance in microseconds of CPU time for `elapsed_wall_us` at `rate`
/// percent of `total_cores`.
pub fn rate_allowance_us(rate_percent: u32, total_cores: u32, elapsed_wall_us: u64) -> u64 {
    let rate = rate_percent.min(100) as u128;
    let cores = total_cores.max(1) as u128;
    (rate * cores * elapsed_wall_us as u128 / 100).min(u64::MAX as u128) as u64
}

fn rate_sleep_step_us(deficit: u64, rate: u32, cores: u32) -> u64 {
    let denom = (rate.max(1) as u128) * (cores.max(1) as u128);
    ((deficit as u128) * 100 / denom).clamp(1_000, 5_000) as u64
}

/// One CPU checkpoint. With `fail_fast = true`, a budget overrun writes
/// `themis-runtime: RES-E-CPU-BUDGET: ...` to stderr, flushes and exits 71
/// (normal exit, not a signal). With `fail_fast = false`, the overrun is
/// returned so an in-process server can map it to its own error model without
/// killing unrelated work.
pub fn cpu_checkpoint(
    contract: &Contract,
    origin: &'static str,
    fail_fast: bool,
) -> Result<(), CpuLimit> {
    cpu_check_values(
        contract.effective.cpu_budget_us,
        contract.rate_explicit(),
        contract.effective.cpu_rate_percent,
        contract.total_cores,
        origin,
        fail_fast,
    )
}

/// One CPU checkpoint from explicit effective values (used by an evaluator
/// context that carries its own contract fields).
pub fn cpu_check_values(
    budget_us: u64,
    rate_explicit: bool,
    rate_percent: u32,
    total_cores: u32,
    origin: &'static str,
    fail_fast: bool,
) -> Result<(), CpuLimit> {
    let budget = budget_us;
    let rate_explicit = rate_explicit && rate_percent < 100;
    if budget == 0 && !rate_explicit {
        return Ok(());
    }
    let Some(observed_us) = process_cpu_us() else {
        return Ok(());
    };
    if budget > 0 && observed_us > budget {
        if fail_fast {
            fail_fast_cpu_budget(observed_us, budget, origin);
        }
        return Err(CpuLimit::BudgetExceeded {
            observed_us,
            budget_us: budget,
        });
    }
    if rate_explicit {
        throttle_to_rate(rate_percent, total_cores, observed_us);
    }
    Ok(())
}

/// Throttled CPU checkpoint for interpreters: reads process CPU time at most
/// once per 64 calls (the first call always checks) so per-instruction loops
/// stay cheap. Interpreter ticks call this; it is a cooperative checkpoint, not
/// a preemptive cap.
pub fn cpu_tick(
    contract: &Contract,
    origin: &'static str,
    fail_fast: bool,
) -> Result<(), CpuLimit> {
    cpu_tick_values(
        contract.effective.cpu_budget_us,
        contract.rate_explicit(),
        contract.effective.cpu_rate_percent,
        contract.total_cores,
        origin,
        fail_fast,
    )
}

/// Throttled variant of [`cpu_check_values`] for evaluator contexts that carry
/// explicit contract values.
pub fn cpu_tick_values(
    budget_us: u64,
    rate_explicit: bool,
    rate_percent: u32,
    total_cores: u32,
    origin: &'static str,
    fail_fast: bool,
) -> Result<(), CpuLimit> {
    let tick = CPU_TICKS.fetch_add(1, Ordering::Relaxed);
    if tick % 64 != 0 {
        return Ok(());
    }
    cpu_check_values(
        budget_us,
        rate_explicit,
        rate_percent,
        total_cores,
        origin,
        fail_fast,
    )
}

fn throttle_to_rate(rate: u32, cores: u32, initial_cpu_us: u64) {
    let state = cpu_state();
    let mut cpu_delta = initial_cpu_us.saturating_sub(state.base_cpu_us);
    let mut slept_us = 0u64;
    let cores = cores.max(1);
    loop {
        let elapsed_us = state.base_wall.elapsed().as_micros().min(u64::MAX as u128) as u64;
        let allowed = rate_allowance_us(rate, cores, elapsed_us);
        if cpu_delta <= allowed || slept_us >= MAX_RATE_SLEEP_PER_CHECKPOINT_US {
            return;
        }
        let step = rate_sleep_step_us(cpu_delta - allowed, rate, cores)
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

/// Counters for tests and diagnostics: `(throttled, sleep_us)`.
pub fn cpu_throttle_counters() -> (u64, u64) {
    (
        CPU_THROTTLED.load(Ordering::Relaxed),
        CPU_THROTTLE_SLEEP_US.load(Ordering::Relaxed),
    )
}

/// Deterministic CPU-budget diagnostic text shared by runtimes.
pub fn cpu_budget_message(observed_us: u64, budget_us: u64, origin: &'static str) -> String {
    format!(
        "themis-runtime: RES-E-CPU-BUDGET: process CPU time {} microseconds exceeded the configured budget of {} microseconds (detected at {})",
        observed_us, budget_us, origin
    )
}

/// CPU-budget fail-fast: clean diagnostic and exit 71.
pub fn fail_fast_cpu_budget(observed_us: u64, budget_us: u64, origin: &'static str) -> ! {
    use std::io::Write;
    let mut err = std::io::stderr().lock();
    let _ = writeln!(
        err,
        "{}",
        cpu_budget_message(observed_us, budget_us, origin)
    );
    let _ = err.flush();
    let _ = std::io::stdout().flush();
    std::process::exit(crate::error::EXIT_CPU_BUDGET);
}

/// Runtime startup helper: returns the process-wide contract, exiting 2 with
/// `themis-runtime: <RES-E-...>: ...` on an invalid environment contract.
pub fn contract_or_exit() -> &'static Contract {
    static CONTRACT: OnceLock<Contract> = OnceLock::new();
    CONTRACT.get_or_init(|| match Contract::from_env() {
        Ok(contract) => contract,
        Err(error) => {
            eprintln!("themis-runtime: {}: {}", error.code, error.message);
            std::process::exit(error.exit_code);
        }
    })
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
    fn contract_validates_and_exposes_effective_values() {
        let contract = Contract::from_pairs(&pairs(&[
            ("THEMIS_RESOURCE_JOBS", "2"),
            ("THEMIS_RESOURCE_MAX_TASKS", "7"),
            ("THEMIS_RESOURCE_MAX_THREADS", "4"),
            ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216"),
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "5000"),
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "50"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ]))
        .expect("contract");
        assert_eq!(contract.effective.jobs, 2);
        assert_eq!(contract.effective.max_tasks, 7);
        assert_eq!(contract.effective.max_threads, 4);
        assert_eq!(contract.effective.memory_limit_bytes, 16_777_216);
        assert_eq!(contract.effective.cpu_budget_us, 5000);
        assert_eq!(contract.effective.cpu_rate_percent, 50);
        assert_eq!(contract.total_cores, 10);
        assert!(contract.rate_explicit());
    }

    #[test]
    fn zero_cpu_budget_and_negative_values_are_rejected() {
        for value in ["0", "-1", "soon"] {
            let error = Contract::from_pairs(&pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", value)]))
                .expect_err("invalid budget");
            assert_eq!(error.code, "RES-E-CPU-BUDGET-FORMAT", "value {value}");
            assert_eq!(error.exit_code, 2);
        }
        let contract = Contract::from_pairs(&pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", "auto")]))
            .expect("auto");
        assert_eq!(contract.effective.cpu_budget_us, 0);
        assert!(!contract.rate_explicit());
    }

    #[test]
    fn rate_allowance_is_bounded() {
        assert_eq!(rate_allowance_us(1, 10, 1_000_000), 100_000);
        assert_eq!(rate_allowance_us(85, 10, 1_000_000), 8_500_000);
        assert_eq!(rate_allowance_us(100, 10, 1_000_000), 10_000_000);
    }

    #[test]
    fn budget_checkpoint_reports_overrun_and_fail_fast_exits_71() {
        // With fail_fast=false the overrun is returned for server mapping.
        let contract = Contract::from_pairs(&pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", "1")]))
            .expect("contract");
        // A tiny spin ensures at least one microsecond of CPU has been used.
        let until = Instant::now() + Duration::from_millis(2);
        while Instant::now() < until {
            std::hint::spin_loop();
        }
        let outcome = cpu_checkpoint(&contract, "unit test", false);
        assert!(matches!(outcome, Err(CpuLimit::BudgetExceeded { .. })));
        if let Err(CpuLimit::BudgetExceeded {
            observed_us,
            budget_us,
        }) = outcome
        {
            let message = cpu_budget_message(observed_us, budget_us, "unit test");
            assert!(message.contains("RES-E-CPU-BUDGET"));
            assert!(message.contains("microseconds"));
        }
        // A generous budget does not fail and rate is not explicitly set.
        let contract =
            Contract::from_pairs(&pairs(&[("THEMIS_RESOURCE_CPU_BUDGET_US", "60000000")]))
                .expect("contract");
        assert!(cpu_checkpoint(&contract, "unit test", false).is_ok());
    }
}

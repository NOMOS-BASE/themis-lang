// SPDX-License-Identifier: Apache-2.0

//! Conservative memory admission for parallel `--separate` module object
//! builds.
//!
//! `themis-build --workspace --separate` runs at most `--jobs` independent
//! per-module object builds. Each build is a separate `themis-build` worker
//! thread that invokes clang for that module. Without admission, `--jobs N`
//! can start N clang children regardless of the effective compiler memory
//! budget.
//!
//! This module provides the pure estimate/admission arithmetic used by the
//! driver before and during the parallel object loop:
//!
//! - the per-module reservation extends the placeholder estimate table in
//!   `docs/design/compiler-resource-manager.md` section 4.4:
//!   `32 MiB + 80 * TIR bytes + 32 * source bytes`. The TIR ratio is calibrated
//!   from the measured stage0 selfhost build (about 1.91 GB peak RSS for
//!   24.75 MB of per-module TIR, roughly 76 bytes per TIR byte) and rounded up;
//!   the base and source ratio are conservative placeholders;
//! - a unit whose reservation exceeds `memory_limit_bytes - driver_reserve_bytes`
//!   is refused before any clang child starts (`RES-E-UNIT-TOO-LARGE`, exit 1);
//! - units are admitted in canonical module order, skipping a unit that does
//!   not currently fit, and reservations are released when a unit completes;
//!   if the requested `--jobs` set cannot fit together, a deterministic
//!   `RES-W-MEMORY-PRESSURE` warning is emitted and concurrency is reduced.
//!
//! The module is deliberately side-effect free: it does not sample memory or
//! kill children. The driver still has the own-process RSS watchdog; clang
//! child sampling and measured feedback remain the declared R2 residuals in
//! `docs/design/compiler-resource-manager.md`.

/// Estimate-table version recorded in admission diagnostics and the resource
/// report (`res-estimates-v1` is reserved for R2 admission by the policy
/// layer; task-66 defines the `--separate` codegen constants below).
pub const ESTIMATE_TABLE_VERSION: &str = "res-estimates-v1";

/// Conservative base reservation for one codegen child/clang invocation.
pub const CODEGEN_BASE_BYTES: u64 = 32 * 1024 * 1024;
/// Bytes reserved per byte of per-module TIR JSON. Calibrated from the
/// measured stage0 selfhost build (~76 bytes/TIR byte) and rounded up.
pub const CODEGEN_TIR_RATIO: u64 = 80;
/// Bytes reserved per byte of module source.
pub const CODEGEN_SOURCE_RATIO: u64 = 32;

/// Deterministic run-class refusal code when one unit cannot fit the budget.
pub const REFUSAL_CODE: &str = "RES-E-UNIT-TOO-LARGE";
/// Deterministic warning code when admission may reduce concurrency.
pub const PRESSURE_CODE: &str = "RES-W-MEMORY-PRESSURE";

/// One module's conservative memory estimate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitEstimate {
    pub module_id: String,
    pub tir_bytes: u64,
    pub source_bytes: u64,
    pub reservation_bytes: u64,
}

impl UnitEstimate {
    pub fn new(module_id: impl Into<String>, tir_bytes: u64, source_bytes: u64) -> Self {
        let module_id = module_id.into();
        Self {
            module_id,
            tir_bytes,
            source_bytes,
            reservation_bytes: estimate_reservation_bytes(tir_bytes, source_bytes),
        }
    }
}

/// Estimate one codegen child's reservation: base + TIR ratio + source ratio.
/// Saturating arithmetic keeps pathological sizes safe and deterministic.
pub fn estimate_reservation_bytes(tir_bytes: u64, source_bytes: u64) -> u64 {
    CODEGEN_BASE_BYTES
        .saturating_add(tir_bytes.saturating_mul(CODEGEN_TIR_RATIO))
        .saturating_add(source_bytes.saturating_mul(CODEGEN_SOURCE_RATIO))
}

/// Convenience constructor used by the driver.
pub fn estimate_unit(module_id: &str, tir_bytes: u64, source_bytes: u64) -> UnitEstimate {
    UnitEstimate::new(module_id, tir_bytes, source_bytes)
}

/// Effective compiler memory budget and worker limit for one invocation.
/// These values come from `themis_runner::compiler_resource` (explicit
/// `--memory-limit`/`--jobs` or the default 85 percent policy).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdmissionPolicy {
    pub memory_limit_bytes: u64,
    pub driver_reserve_bytes: u64,
    pub jobs: u32,
}

impl AdmissionPolicy {
    /// Budget available to unit reservations after holding back the driver
    /// reserve (`max(8 MiB, min(64 MiB, B / 10))` in the policy layer).
    pub fn capacity_bytes(&self) -> u64 {
        self.memory_limit_bytes
            .saturating_sub(self.driver_reserve_bytes)
    }

    /// Requested worker count clamped to the module count, matching the old
    /// bounded worker pool behavior.
    pub fn requested_workers(&self, module_count: usize) -> usize {
        (self.jobs as usize).max(1).min(module_count.max(1))
    }
}

/// A single module cannot be admitted under the effective budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitTooLarge {
    pub module_id: String,
    pub reservation_bytes: u64,
    pub capacity_bytes: u64,
    pub memory_limit_bytes: u64,
    pub driver_reserve_bytes: u64,
    pub tir_bytes: u64,
    pub source_bytes: u64,
}

impl UnitTooLarge {
    pub fn code(&self) -> &'static str {
        REFUSAL_CODE
    }

    /// Deterministic diagnostic body (the driver prefixes `themis-build: `).
    pub fn rendered(&self) -> String {
        format!(
            "{}: module `{}` requires estimated reservation {} bytes (base={} + tir_bytes={}*{} + source_bytes={}*{}) but admission capacity is {} bytes (memory_limit={} bytes, driver_reserve={} bytes); refusing before starting any clang child (estimate_table={})",
            REFUSAL_CODE,
            self.module_id,
            self.reservation_bytes,
            CODEGEN_BASE_BYTES,
            self.tir_bytes,
            CODEGEN_TIR_RATIO,
            self.source_bytes,
            CODEGEN_SOURCE_RATIO,
            self.capacity_bytes,
            self.memory_limit_bytes,
            self.driver_reserve_bytes,
            ESTIMATE_TABLE_VERSION
        )
    }
}

/// Result of planning admission for all modules in canonical order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmissionPlan {
    pub estimates: Vec<UnitEstimate>,
    pub capacity_bytes: u64,
    pub requested_workers: usize,
    /// Sum of the largest `requested_workers` reservations. If this exceeds
    /// the capacity, the full requested worker set cannot run together and
    /// admission may reduce concurrency.
    pub largest_worker_set_bytes: u64,
    pub total_reservation_bytes: u64,
    pub memory_limit_bytes: u64,
    pub driver_reserve_bytes: u64,
    pub jobs: u32,
}

impl AdmissionPlan {
    /// Preflight every module in module order. Refuses the first module whose
    /// reservation exceeds the admission capacity; no child is started.
    pub fn new(
        estimates: Vec<UnitEstimate>,
        policy: AdmissionPolicy,
    ) -> Result<Self, UnitTooLarge> {
        let capacity_bytes = policy.capacity_bytes();
        for unit in &estimates {
            if unit.reservation_bytes > capacity_bytes {
                return Err(UnitTooLarge {
                    module_id: unit.module_id.clone(),
                    reservation_bytes: unit.reservation_bytes,
                    capacity_bytes,
                    memory_limit_bytes: policy.memory_limit_bytes,
                    driver_reserve_bytes: policy.driver_reserve_bytes,
                    tir_bytes: unit.tir_bytes,
                    source_bytes: unit.source_bytes,
                });
            }
        }
        let requested_workers = policy.requested_workers(estimates.len());
        let mut reservations: Vec<u64> = estimates
            .iter()
            .map(|unit| unit.reservation_bytes)
            .collect();
        reservations.sort_unstable_by(|left, right| right.cmp(left));
        let largest_worker_set_bytes = reservations
            .iter()
            .take(requested_workers)
            .fold(0u64, |acc, value| acc.saturating_add(*value));
        let total_reservation_bytes = reservations
            .iter()
            .fold(0u64, |acc, value| acc.saturating_add(*value));
        Ok(Self {
            estimates,
            capacity_bytes,
            requested_workers,
            largest_worker_set_bytes,
            total_reservation_bytes,
            memory_limit_bytes: policy.memory_limit_bytes,
            driver_reserve_bytes: policy.driver_reserve_bytes,
            jobs: policy.jobs,
        })
    }

    /// True when the requested worker set may not fit together, so admission
    /// can reduce concurrency below `--jobs`.
    pub fn pressure(&self) -> bool {
        self.requested_workers > 1 && self.largest_worker_set_bytes > self.capacity_bytes
    }

    /// Deterministic warning for reduced concurrency; `None` when no reduction
    /// is possible (workers <= 1 or the requested worker set fits).
    pub fn warning_line(&self) -> Option<String> {
        if !self.pressure() {
            return None;
        }
        Some(format!(
            "{}: --separate memory admission may reduce concurrency below jobs={} (capacity={} bytes, requested_workers={}, largest_worker_set={} bytes, total_reservations={} bytes, memory_limit={} bytes, driver_reserve={} bytes, modules={}, estimate_table={}); each module is reserved before its clang child starts",
            PRESSURE_CODE,
            self.jobs,
            self.capacity_bytes,
            self.requested_workers,
            self.largest_worker_set_bytes,
            self.total_reservation_bytes,
            self.memory_limit_bytes,
            self.driver_reserve_bytes,
            self.estimates.len(),
            ESTIMATE_TABLE_VERSION
        ))
    }

    /// Create the thread-safe admission window used by the worker pool.
    pub fn window(&self) -> AdmissionWindow {
        AdmissionWindow {
            estimates: self.estimates.clone(),
            states: vec![UnitState::Pending; self.estimates.len()],
            capacity_bytes: self.capacity_bytes,
            jobs: self.requested_workers.max(1),
            committed_bytes: 0,
            in_flight: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnitState {
    Pending,
    InFlight,
    Done,
}

/// Deterministic admission window: the driver locks it around admission and
/// release, and waits on a condition variable when the next pending unit does
/// not currently fit. Admission considers pending units in canonical module
/// order and takes the first one that fits (`B - driver_reserve` and the
/// requested worker limit). It never oversubscribes the budget, and because
/// `AdmissionPlan::new` refused any unit larger than the capacity, progress is
/// guaranteed once in-flight units release.
#[derive(Clone, Debug)]
pub struct AdmissionWindow {
    estimates: Vec<UnitEstimate>,
    states: Vec<UnitState>,
    capacity_bytes: u64,
    jobs: usize,
    committed_bytes: u64,
    in_flight: usize,
}

impl AdmissionWindow {
    pub fn capacity_bytes(&self) -> u64 {
        self.capacity_bytes
    }

    pub fn requested_jobs(&self) -> usize {
        self.jobs
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    pub fn committed_bytes(&self) -> u64 {
        self.committed_bytes
    }

    pub fn pending_count(&self) -> usize {
        self.states
            .iter()
            .filter(|state| **state == UnitState::Pending)
            .count()
    }

    pub fn completed_count(&self) -> usize {
        self.states
            .iter()
            .filter(|state| **state == UnitState::Done)
            .count()
    }

    pub fn is_drained(&self) -> bool {
        self.states.iter().all(|state| *state == UnitState::Done) && self.in_flight == 0
    }

    /// Try to admit the next unit that fits. Returns the canonical module index
    /// on success, or `None` when no pending unit fits (or the worker limit is
    /// reached). Callers wait for a release and retry; a pending unit is
    /// skipped only when it does not fit, never because of worker timing.
    pub fn try_admit(&mut self) -> Option<usize> {
        if self.in_flight >= self.jobs {
            return None;
        }
        for index in 0..self.estimates.len() {
            if self.states[index] != UnitState::Pending {
                continue;
            }
            let reservation = self.estimates[index].reservation_bytes;
            if self.committed_bytes.saturating_add(reservation) > self.capacity_bytes {
                continue;
            }
            self.states[index] = UnitState::InFlight;
            self.in_flight += 1;
            self.committed_bytes = self.committed_bytes.saturating_add(reservation);
            return Some(index);
        }
        None
    }

    /// Release an admitted unit after it completes. Returns `false` if the
    /// index was not in flight (callers use this only for a debug assertion;
    /// normal admission always releases an admitted index once).
    pub fn release(&mut self, index: usize) -> bool {
        if index >= self.estimates.len() || self.states[index] != UnitState::InFlight {
            return false;
        }
        self.states[index] = UnitState::Done;
        self.in_flight -= 1;
        self.committed_bytes = self
            .committed_bytes
            .saturating_sub(self.estimates[index].reservation_bytes);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(memory_limit_bytes: u64, driver_reserve_bytes: u64, jobs: u32) -> AdmissionPolicy {
        AdmissionPolicy {
            memory_limit_bytes,
            driver_reserve_bytes,
            jobs,
        }
    }

    fn tiny_estimates(count: usize) -> Vec<UnitEstimate> {
        (0..count)
            .map(|index| estimate_unit(&format!("m{}", index), 1_000, 200))
            .collect()
    }

    #[test]
    fn estimate_uses_base_tir_and_source_terms() {
        assert_eq!(estimate_reservation_bytes(0, 0), CODEGEN_BASE_BYTES);
        assert_eq!(
            estimate_reservation_bytes(1_000, 200),
            CODEGEN_BASE_BYTES + 80_000 + 6_400
        );
        let unit = estimate_unit("m", 10, 5);
        assert_eq!(unit.reservation_bytes, CODEGEN_BASE_BYTES + 800 + 160);
    }

    #[test]
    fn estimate_saturates_for_pathological_sizes() {
        assert_eq!(estimate_reservation_bytes(u64::MAX, u64::MAX), u64::MAX);
        assert_eq!(estimate_reservation_bytes(u64::MAX, 0), u64::MAX);
    }

    #[test]
    fn capacity_subtracts_driver_reserve_and_never_underflows() {
        let normal = policy(256 * 1024 * 1024, 25_600_000, 3);
        assert_eq!(normal.capacity_bytes(), 256 * 1024 * 1024 - 25_600_000);
        let small = policy(1_000, 2_000, 3);
        assert_eq!(small.capacity_bytes(), 0);
    }

    #[test]
    fn tiny_three_module_fixture_reduces_concurrency_under_64_mib_budget() {
        let estimates = tiny_estimates(3);
        let plan = AdmissionPlan::new(estimates, policy(64 * 1024 * 1024, 8 * 1024 * 1024, 3))
            .expect("each tiny module fits 64 MiB");
        assert_eq!(plan.requested_workers, 3);
        assert_eq!(plan.capacity_bytes, 56 * 1024 * 1024);
        // Two tiny modules already exceed the 56 MiB admission capacity.
        assert!(plan.pressure());
        let warning = plan.warning_line().expect("pressure warning");
        assert!(warning.contains(PRESSURE_CODE), "{}", warning);
        assert!(warning.contains("jobs=3"), "{}", warning);
        assert!(warning.contains("capacity=58720256"), "{}", warning);
        assert!(warning.contains("estimate_table="), "{}", warning);

        let mut window = plan.window();
        assert_eq!(window.try_admit(), Some(0));
        assert_eq!(window.try_admit(), None, "second tiny module must wait");
        assert_eq!(window.in_flight(), 1);
        assert!(window.release(0));
        assert_eq!(window.try_admit(), Some(1));
        assert_eq!(window.try_admit(), None);
        assert!(window.release(1));
        assert_eq!(window.try_admit(), Some(2));
        assert!(window.release(2));
        assert!(window.is_drained());
        assert_eq!(window.committed_bytes(), 0);
    }

    #[test]
    fn normal_budget_admits_the_full_requested_worker_set() {
        let plan = AdmissionPlan::new(tiny_estimates(3), policy(256 * 1024 * 1024, 25_600_000, 3))
            .expect("tiny modules fit");
        assert_eq!(plan.requested_workers, 3);
        assert!(!plan.pressure());
        assert!(plan.warning_line().is_none());
        let mut window = plan.window();
        assert_eq!(window.try_admit(), Some(0));
        assert_eq!(window.try_admit(), Some(1));
        assert_eq!(window.try_admit(), Some(2));
        assert_eq!(window.try_admit(), None);
        assert_eq!(window.in_flight(), 3);
        for index in 0..3 {
            assert!(window.release(index));
        }
        assert!(window.is_drained());
    }

    #[test]
    fn first_module_too_large_is_refused_with_deterministic_details() {
        let estimates = vec![
            estimate_unit("small", 1_000, 200),
            estimate_unit("large", 4_000_000, 100_000),
            estimate_unit("also-large", 5_000_000, 100_000),
        ];
        let error = AdmissionPlan::new(estimates, policy(64 * 1024 * 1024, 8 * 1024 * 1024, 3))
            .expect_err("large module must be refused");
        assert_eq!(error.module_id, "large");
        assert_eq!(error.code(), REFUSAL_CODE);
        assert_eq!(error.capacity_bytes, 56 * 1024 * 1024);
        assert_eq!(error.memory_limit_bytes, 64 * 1024 * 1024);
        assert_eq!(error.driver_reserve_bytes, 8 * 1024 * 1024);
        let rendered = error.rendered();
        assert!(rendered.contains(REFUSAL_CODE), "{}", rendered);
        assert!(rendered.contains("module `large`"), "{}", rendered);
        assert!(
            rendered.contains("admission capacity is 58720256"),
            "{}",
            rendered
        );
        assert!(
            rendered.contains("refusing before starting any clang child"),
            "{}",
            rendered
        );
        assert!(rendered.contains(ESTIMATE_TABLE_VERSION), "{}", rendered);
        // Rendering is deterministic for fixed inputs.
        let again = AdmissionPlan::new(
            vec![
                estimate_unit("small", 1_000, 200),
                estimate_unit("large", 4_000_000, 100_000),
                estimate_unit("also-large", 5_000_000, 100_000),
            ],
            policy(64 * 1024 * 1024, 8 * 1024 * 1024, 3),
        )
        .expect_err("large module must be refused");
        assert_eq!(rendered, again.rendered());
        // A larger budget admits the same module.
        assert!(AdmissionPlan::new(
            vec![estimate_unit("large", 4_000_000, 100_000)],
            policy(512 * 1024 * 1024, 51_200_000, 3),
        )
        .is_ok());
    }

    #[test]
    fn admission_skips_a_blocked_unit_for_a_later_that_fits() {
        // 60 + 50 + 10 with capacity 80: 60 is admitted, 50 does not fit,
        // 10 fits; admission order is canonical and deterministic.
        let estimates = vec![
            UnitEstimate::new("a", 0, 0), // replaced below for exact values
            UnitEstimate::new("b", 0, 0),
            UnitEstimate::new("c", 0, 0),
        ];
        let mut exact = estimates;
        exact[0].reservation_bytes = 60;
        exact[1].reservation_bytes = 50;
        exact[2].reservation_bytes = 10;
        let plan = AdmissionPlan::new(exact, policy(80, 0, 3)).expect("each fits 80");
        let mut window = plan.window();
        assert_eq!(window.try_admit(), Some(0));
        assert_eq!(window.try_admit(), Some(2));
        assert_eq!(window.try_admit(), None);
        assert!(window.release(0));
        assert_eq!(window.try_admit(), Some(1));
        assert!(window.release(1));
        assert!(window.release(2));
        assert!(window.is_drained());
    }

    #[test]
    fn worker_limit_caps_in_flight_even_when_budget_is_large() {
        let plan =
            AdmissionPlan::new(tiny_estimates(5), policy(1024 * 1024 * 1024, 0, 2)).expect("fit");
        assert_eq!(plan.requested_workers, 2);
        let mut window = plan.window();
        assert_eq!(window.try_admit(), Some(0));
        assert_eq!(window.try_admit(), Some(1));
        assert_eq!(window.try_admit(), None);
        assert_eq!(window.in_flight(), 2);
        assert_eq!(window.pending_count(), 3);
        assert!(window.release(0));
        assert_eq!(window.try_admit(), Some(2));
        assert!(window.release(1));
        assert_eq!(window.try_admit(), Some(3));
        assert!(window.release(2));
        assert_eq!(window.try_admit(), Some(4));
        assert!(window.release(3));
        assert!(window.release(4));
        assert!(window.is_drained());
    }

    #[test]
    fn jobs_never_raise_requested_workers_above_module_count() {
        let plan =
            AdmissionPlan::new(tiny_estimates(3), policy(1024 * 1024 * 1024, 0, 8)).expect("fit");
        assert_eq!(plan.requested_workers, 3);
        assert!(!plan.pressure());
        assert!(plan.warning_line().is_none());
    }

    #[test]
    fn single_worker_never_emits_pressure_warning() {
        let plan = AdmissionPlan::new(
            tiny_estimates(3),
            policy(64 * 1024 * 1024, 8 * 1024 * 1024, 1),
        )
        .expect("each fits");
        assert_eq!(plan.requested_workers, 1);
        assert!(!plan.pressure());
        assert!(plan.warning_line().is_none());
    }

    #[test]
    fn release_rejects_unknown_or_not_in_flight_index() {
        let plan =
            AdmissionPlan::new(tiny_estimates(2), policy(1024 * 1024 * 1024, 0, 2)).expect("fit");
        let mut window = plan.window();
        assert!(!window.release(0));
        assert_eq!(window.try_admit(), Some(0));
        assert!(window.release(0));
        assert!(!window.release(0));
        assert!(!window.release(99));
    }
}

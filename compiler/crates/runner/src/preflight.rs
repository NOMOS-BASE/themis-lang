// SPDX-License-Identifier: Apache-2.0

//! Host-memory preflight guard for `themis-run`.
//!
//! Motivation: during the S33 serial large-target probes on a 16 GiB host the
//! machine ran out of application memory (load above 75, swap 3.29 GB of a 3 GB
//! swap area, macOS "system has run out of application memory") and the OS
//! SIGKILLed the compiler at 1.7-2 GB while the wrapper watchdog stayed below
//! its 3072 MiB budget. The watchdog bounds one child against its own budget;
//! it cannot see host-wide pressure from other processes. This preflight takes
//! one fresh host sample before spawning the child and, in `refuse` mode,
//! declines to launch when the requested budget or the host's free/swap
//! headroom is unsafe. It is a launch-time guard, not a runtime monitor, and it
//! does not replace the per-child memory limit or the watchdog.
//!
//! The evaluation is pure and unit-tested on synthetic samples; only
//! `host_memory::sample` touches the OS.

use crate::host_memory::HostMemory;
use crate::policy::MemoryPreflight;

/// Default minimum available-host-memory percentage for `warn`/`refuse`.
pub const DEFAULT_MIN_FREE_PERCENT: u32 = 15;
/// Default minimum free swap in MiB when host memory is also low.
pub const DEFAULT_MIN_SWAP_FREE_MB: u64 = 256;
/// Hard maximum for `--host-min-free-percent`.
pub const MAX_MIN_FREE_PERCENT: u32 = 100;
/// Hard maximum for `--host-min-swap-free-mb` (1 TiB).
pub const MAX_MIN_SWAP_FREE_MB: u64 = 1_048_576;
/// Swap at or above this used percentage counts as nearly exhausted.
pub const SWAP_USED_PERCENT_MAX: u32 = 90;
/// The swap condition only applies while available host memory is also below
/// this percentage; nearly full swap on a host with plenty of free RAM is not
/// refused.
pub const SWAP_LOW_FREE_PERCENT: u32 = 25;
/// Minimum host headroom kept for the OS, other processes and the wrapper when
/// an explicit memory limit is requested.
pub const RESERVE_MIN_BYTES: u64 = 512 * 1024 * 1024;
/// One MiB in bytes (swap thresholds are configured in MiB).
pub const MIB: u64 = 1024 * 1024;

/// Host headroom thresholds. Both are CLI-only (with these defaults); they are
/// not exported to the child and are not part of the runtime environment
/// contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostThresholds {
    pub min_free_percent: u32,
    pub min_swap_free_mb: u64,
}

impl Default for HostThresholds {
    fn default() -> Self {
        HostThresholds {
            min_free_percent: DEFAULT_MIN_FREE_PERCENT,
            min_swap_free_mb: DEFAULT_MIN_SWAP_FREE_MB,
        }
    }
}

/// Reserve kept out of available host memory for an explicit request:
/// `max(512 MiB, limit / 4)`.
pub fn reserve_bytes(limit_bytes: u64) -> u64 {
    (limit_bytes / 4).max(RESERVE_MIN_BYTES)
}

/// What the preflight decided before the child was started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreflightDecision {
    /// Mode `off`: no host sample was taken and nothing was evaluated.
    #[default]
    Skipped,
    /// The host sample was available and no condition triggered.
    Pass,
    /// Mode `warn` and at least one condition triggered; the child is started.
    Warn,
    /// Mode `refuse` and at least one condition triggered; no child is started.
    Refuse,
    /// The preflight is enabled but host memory could not be sampled; the
    /// child is started with a `RES-W-HOST-MEMORY` warning.
    Unavailable,
}

impl PreflightDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            PreflightDecision::Skipped => "skipped",
            PreflightDecision::Pass => "pass",
            PreflightDecision::Warn => "warn",
            PreflightDecision::Refuse => "refuse",
            PreflightDecision::Unavailable => "unavailable",
        }
    }
}

/// Everything the run record and verbose output need about the preflight.
/// `None` sample fields are rendered as JSON `null`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreflightFacts {
    pub mode: MemoryPreflight,
    pub decision: PreflightDecision,
    /// True when `--memory-limit`/env/config supplied an explicit limit (so
    /// the headroom condition is evaluated); auto limits skip the headroom
    /// condition because the automatic policy already adapts to available RAM.
    pub explicit_limit: bool,
    /// `max(512 MiB, effective_limit / 4)`.
    pub reserve_bytes: u64,
    /// `effective_limit + reserve_bytes` when `explicit_limit`, else `None`.
    pub required_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    /// Available host memory as a percentage of total (integer, floored).
    pub free_percent: Option<u32>,
    pub inactive_bytes: Option<u64>,
    pub compressor_bytes: Option<u64>,
    pub swap_total_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
    pub swap_free_bytes: Option<u64>,
    pub swap_used_percent: Option<u32>,
    pub min_free_percent: u32,
    pub min_swap_free_mb: u64,
    pub reasons: Vec<String>,
}

/// Evaluate the host-memory preflight.
///
/// `explicit_limit` is the merged explicit request (before clamping), and
/// `effective_limit` is the computed budget after clamping to `H`. The
/// headroom condition is only evaluated for an explicit request: an explicit
/// request that clamps to `H` (or fits with less than the reserve) is refused,
/// while an `auto` budget already equals `min(available, 85% total)` and is
/// governed only by the free-percent and swap conditions.
pub fn evaluate(
    mode: MemoryPreflight,
    sample: Option<&HostMemory>,
    explicit_limit: Option<u64>,
    effective_limit: u64,
    thresholds: &HostThresholds,
) -> PreflightFacts {
    let reserve = reserve_bytes(effective_limit);
    let required = explicit_limit.map(|_| effective_limit.saturating_add(reserve));
    let mut facts = PreflightFacts {
        mode,
        decision: PreflightDecision::Skipped,
        explicit_limit: explicit_limit.is_some(),
        reserve_bytes: reserve,
        required_bytes: required,
        min_free_percent: thresholds.min_free_percent,
        min_swap_free_mb: thresholds.min_swap_free_mb,
        ..PreflightFacts::default()
    };
    if mode == MemoryPreflight::Off {
        return facts;
    }
    let Some(sample) = sample else {
        facts.decision = PreflightDecision::Unavailable;
        facts.reasons.push(
            "host memory could not be sampled; the preflight cannot evaluate host headroom"
                .to_string(),
        );
        return facts;
    };

    facts.available_bytes = Some(sample.available_bytes);
    facts.free_bytes = Some(sample.free_bytes);
    facts.total_bytes = Some(sample.total_bytes);
    facts.free_percent = sample.free_percent();
    facts.inactive_bytes = sample.inactive_bytes;
    facts.compressor_bytes = sample.compressor_bytes;
    facts.swap_total_bytes = sample.swap_total_bytes;
    facts.swap_used_bytes = sample.swap_used_bytes;
    facts.swap_free_bytes = sample.swap_free_bytes();
    facts.swap_used_percent = sample.swap_used_percent();

    let mut reasons: Vec<String> = Vec::new();
    let free_percent = facts.free_percent.unwrap_or(0);

    if let Some(required) = required {
        if sample.available_bytes < required {
            reasons.push(format!(
                "available host memory {} bytes is below the requested limit {} bytes plus the {} byte host reserve ({} bytes required)",
                sample.available_bytes, effective_limit, reserve, required
            ));
        }
    }
    if free_percent < thresholds.min_free_percent {
        reasons.push(format!(
            "available host memory is {}% of {} bytes total, below the configured minimum free percentage {}%",
            free_percent, sample.total_bytes, thresholds.min_free_percent
        ));
    }
    if let (Some(swap_total), Some(swap_used), Some(swap_free), Some(swap_used_percent)) = (
        facts.swap_total_bytes,
        facts.swap_used_bytes,
        facts.swap_free_bytes,
        facts.swap_used_percent,
    ) {
        if swap_total > 0 {
            let min_swap_free = thresholds.min_swap_free_mb.saturating_mul(MIB);
            let nearly_exhausted = swap_used_percent >= SWAP_USED_PERCENT_MAX;
            let below_floor = swap_free < min_swap_free;
            if free_percent < SWAP_LOW_FREE_PERCENT && (nearly_exhausted || below_floor) {
                reasons.push(format!(
                    "swap is under pressure: {} of {} bytes used ({}%), {} bytes free, while available host memory is {}% (below {}%) and the configured minimum free swap is {} MiB",
                    swap_used,
                    swap_total,
                    swap_used_percent,
                    swap_free,
                    free_percent,
                    SWAP_LOW_FREE_PERCENT,
                    thresholds.min_swap_free_mb
                ));
            }
        }
    }

    facts.decision = if reasons.is_empty() {
        PreflightDecision::Pass
    } else if mode == MemoryPreflight::Refuse {
        PreflightDecision::Refuse
    } else {
        PreflightDecision::Warn
    };
    facts.reasons = reasons;
    facts
}

/// A one-line diagnostic shared by the error/warning message and the record
/// event. It names the mode and each triggered condition with the sampled
/// numbers.
pub fn diagnostic(facts: &PreflightFacts) -> String {
    let label = match facts.decision {
        PreflightDecision::Refuse => "refused",
        PreflightDecision::Warn => "warning",
        PreflightDecision::Unavailable => "unavailable",
        _ => "passed",
    };
    if facts.reasons.is_empty() {
        format!(
            "host memory preflight {} (mode={}); no host-headroom condition triggered",
            label,
            facts.mode.as_str()
        )
    } else {
        format!(
            "host memory preflight {} (mode={}): {}",
            label,
            facts.mode.as_str(),
            facts.reasons.join("; ")
        )
    }
}

fn opt(value: Option<u64>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "null".to_string(),
    }
}

fn opt_percent(value: Option<u32>) -> String {
    match value {
        Some(value) => format!("{}%", value),
        None => "null".to_string(),
    }
}

/// Verbose summary line (without the `themis-run: ` prefix).
pub fn verbose_line(facts: &PreflightFacts) -> String {
    let reasons = if facts.reasons.is_empty() {
        "none".to_string()
    } else {
        facts.reasons.join(" | ")
    };
    format!(
        "host_preflight mode={} decision={} explicit_limit={} reserve_bytes={} required_bytes={} available_bytes={} free_bytes={} total_bytes={} free_percent={} inactive_bytes={} compressor_bytes={} swap_total_bytes={} swap_used_bytes={} swap_free_bytes={} swap_used_percent={} min_free_percent={} min_swap_free_mb={} reasons={}",
        facts.mode.as_str(),
        facts.decision.as_str(),
        facts.explicit_limit,
        facts.reserve_bytes,
        opt(facts.required_bytes),
        opt(facts.available_bytes),
        opt(facts.free_bytes),
        opt(facts.total_bytes),
        opt_percent(facts.free_percent),
        opt(facts.inactive_bytes),
        opt(facts.compressor_bytes),
        opt(facts.swap_total_bytes),
        opt(facts.swap_used_bytes),
        opt(facts.swap_free_bytes),
        opt_percent(facts.swap_used_percent),
        facts.min_free_percent,
        facts.min_swap_free_mb,
        reasons
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;

    fn host(available: u64, total: u64, swap_used: u64, swap_total: u64) -> HostMemory {
        HostMemory {
            total_bytes: total,
            available_bytes: available,
            free_bytes: available / 2,
            inactive_bytes: Some(available / 2),
            compressor_bytes: Some(0),
            swap_total_bytes: Some(swap_total),
            swap_used_bytes: Some(swap_used),
        }
    }

    fn healthy() -> HostMemory {
        host(8 * GIB, 16 * GIB, 1024 * MIB, 4096 * MIB)
    }

    #[test]
    fn off_skips_sampling_and_policy() {
        let facts = evaluate(
            MemoryPreflight::Off,
            Some(&healthy()),
            Some(1024 * MIB),
            1024 * MIB,
            &HostThresholds::default(),
        );
        assert_eq!(facts.decision, PreflightDecision::Skipped);
        assert_eq!(facts.mode, MemoryPreflight::Off);
        assert!(facts.available_bytes.is_none());
        assert!(facts.reasons.is_empty());
        assert_eq!(facts.reserve_bytes, 512 * MIB);
        assert_eq!(facts.required_bytes, Some(1024 * MIB + 512 * MIB));
    }

    #[test]
    fn small_explicit_limit_passes_on_a_healthy_host() {
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&healthy()),
            Some(64 * MIB),
            64 * MIB,
            &HostThresholds::default(),
        );
        assert_eq!(facts.decision, PreflightDecision::Pass);
        assert_eq!(facts.explicit_limit, true);
        assert_eq!(facts.available_bytes, Some(8 * GIB));
        assert_eq!(facts.free_bytes, Some(4 * GIB));
        assert_eq!(facts.total_bytes, Some(16 * GIB));
        assert_eq!(facts.free_percent, Some(50));
        assert_eq!(facts.swap_used_percent, Some(25));
        assert_eq!(facts.swap_free_bytes, Some(3072 * MIB));
        assert_eq!(facts.required_bytes, Some(64 * MIB + 512 * MIB));
        assert!(facts.reasons.is_empty());
    }

    #[test]
    fn explicit_limit_plus_reserve_must_fit_available_memory() {
        // 3 GiB available, 2.5 GiB request: limit fits, but limit + 640 MiB
        // reserve (3.125 GiB) does not.
        let sample = host(3 * GIB, 16 * GIB, 0, 0);
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            Some(2560 * MIB),
            2560 * MIB,
            &HostThresholds::default(),
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert_eq!(facts.reserve_bytes, 640 * MIB);
        assert_eq!(facts.required_bytes, Some(3200 * MIB));
        assert_eq!(facts.reasons.len(), 1, "{:?}", facts.reasons);
        assert!(facts.reasons[0].contains("below the requested limit"));

        // A request that clamps to the ceiling is always refused: the clamped
        // effective limit equals available memory, so limit + reserve cannot fit.
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&healthy()),
            Some(1024 * GIB),
            8 * GIB,
            &HostThresholds::default(),
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert!(facts.reasons[0].contains("below the requested limit"));
        assert!(facts.reasons[0].contains("host reserve"));
        assert_eq!(facts.required_bytes, Some(8 * GIB + 2 * GIB));
    }

    #[test]
    fn auto_limit_skips_the_headroom_condition() {
        // An auto budget that equals available memory cannot satisfy
        // "available >= limit + reserve"; the headroom condition is therefore
        // only for explicit requests.
        let sample = host(8 * GIB, 16 * GIB, 0, 0);
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            None,
            8 * GIB,
            &HostThresholds::default(),
        );
        assert_eq!(facts.decision, PreflightDecision::Pass);
        assert_eq!(facts.explicit_limit, false);
        assert_eq!(facts.required_bytes, None);
        assert_eq!(facts.reserve_bytes, 2 * GIB);
        assert!(facts.reasons.is_empty());
    }

    #[test]
    fn free_percent_floor_refuses_and_warn_mode_only_warns() {
        // 12% available of 16 GiB is below the default 15% floor.
        let sample = host(1920 * MIB, 16 * GIB, 0, 0);
        let thresholds = HostThresholds::default();
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            Some(64 * MIB),
            64 * MIB,
            &thresholds,
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert_eq!(facts.free_percent, Some(11));
        assert_eq!(facts.reasons.len(), 1);
        assert!(facts.reasons[0].contains("below the configured minimum free percentage 15%"));

        let warned = evaluate(
            MemoryPreflight::Warn,
            Some(&sample),
            Some(64 * MIB),
            64 * MIB,
            &thresholds,
        );
        assert_eq!(warned.decision, PreflightDecision::Warn);
        assert_eq!(warned.reasons, facts.reasons);
    }

    #[test]
    fn free_percent_threshold_is_configurable_and_zero_disables_it() {
        let sample = host(2 * GIB, 16 * GIB, 0, 0);
        let strict = HostThresholds {
            min_free_percent: 20,
            ..HostThresholds::default()
        };
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            Some(64 * MIB),
            64 * MIB,
            &strict,
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert_eq!(facts.free_percent, Some(12));

        let disabled = HostThresholds {
            min_free_percent: 0,
            ..HostThresholds::default()
        };
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            Some(64 * MIB),
            64 * MIB,
            &disabled,
        );
        assert_eq!(facts.decision, PreflightDecision::Pass);

        // 100% is a deterministic forced-refusal floor: available memory never
        // equals total while the OS is running.
        let forced = HostThresholds {
            min_free_percent: 100,
            ..HostThresholds::default()
        };
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&healthy()),
            Some(64 * MIB),
            64 * MIB,
            &forced,
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert!(facts.reasons.iter().any(|reason| reason.contains("100%")));
    }

    #[test]
    fn swap_pressure_needs_low_host_memory() {
        // Swap 97% used but 50% of RAM available: pass.
        let ample_ram = host(8 * GIB, 16 * GIB, 3900 * MIB, 4096 * MIB);
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&ample_ram),
            Some(64 * MIB),
            64 * MIB,
            &HostThresholds::default(),
        );
        assert_eq!(facts.decision, PreflightDecision::Pass);

        // The S33 incident shape: swap used beyond total while RAM is almost
        // exhausted (9% available).
        let incident = HostMemory {
            total_bytes: 16 * GIB,
            available_bytes: 1600 * MIB,
            free_bytes: 200 * MIB,
            inactive_bytes: Some(400 * MIB),
            compressor_bytes: Some(2 * GIB),
            swap_total_bytes: Some(3 * GIB),
            swap_used_bytes: Some(3370 * MIB),
        };
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&incident),
            Some(2560 * MIB),
            2560 * MIB,
            &HostThresholds::default(),
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert_eq!(facts.free_percent, Some(9));
        assert_eq!(facts.swap_used_percent, Some(100));
        assert_eq!(facts.swap_free_bytes, Some(0));
        assert!(
            facts
                .reasons
                .iter()
                .any(|reason| reason.contains("swap is under pressure")),
            "{:?}",
            facts.reasons
        );
        // Both the headroom and the free floor also trigger here.
        assert!(facts.reasons.len() >= 3, "{:?}", facts.reasons);
    }

    #[test]
    fn swap_floor_and_90_percent_rule_are_configurable() {
        // 9% RAM free, 3 GiB of 4 GiB swap used (75%, 1 GiB free): default
        // thresholds pass; a 2 GiB free-swap floor refuses.
        let sample = host(1600 * MIB, 16 * GIB, 3 * GIB, 4 * GIB);
        let base = HostThresholds {
            // Keep the free-percent floor out of this swap-only test.
            min_free_percent: 5,
            ..HostThresholds::default()
        };
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            None,
            1600 * MIB,
            &base,
        );
        assert_eq!(
            facts.decision,
            PreflightDecision::Pass,
            "{:?}",
            facts.reasons
        );

        let floor = HostThresholds {
            min_swap_free_mb: 2048,
            ..base
        };
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            None,
            1600 * MIB,
            &floor,
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert!(facts.reasons[0].contains("swap is under pressure"));
        assert!(facts.reasons[0].contains("minimum free swap is 2048 MiB"));

        // 0 MiB disables the floor, but the 90%-used rule still applies.
        let disabled = HostThresholds {
            min_swap_free_mb: 0,
            ..base
        };
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            None,
            1600 * MIB,
            &disabled,
        );
        assert_eq!(facts.decision, PreflightDecision::Pass);

        let nearly_full = host(1600 * MIB, 16 * GIB, 3800 * MIB, 4096 * MIB);
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&nearly_full),
            None,
            1600 * MIB,
            &disabled,
        );
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert!(facts.reasons[0].contains("swap is under pressure"));
    }

    #[test]
    fn no_swap_configured_never_triggers_the_swap_condition() {
        let sample = host(1600 * MIB, 16 * GIB, 0, 0);
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            None,
            1600 * MIB,
            &HostThresholds::default(),
        );
        // 9% free still hits the free floor, but not the swap condition.
        assert_eq!(facts.decision, PreflightDecision::Refuse);
        assert!(!facts.reasons.iter().any(|reason| reason.contains("swap")));
    }

    #[test]
    fn unavailable_sample_is_recorded_and_never_refuses() {
        for mode in [MemoryPreflight::Warn, MemoryPreflight::Refuse] {
            let facts = evaluate(
                mode,
                None,
                Some(64 * MIB),
                64 * MIB,
                &HostThresholds::default(),
            );
            assert_eq!(
                facts.decision,
                PreflightDecision::Unavailable,
                "mode {:?}",
                mode
            );
            assert!(facts.available_bytes.is_none());
            assert_eq!(facts.reasons.len(), 1);
            assert!(facts.reasons[0].contains("could not be sampled"));
            assert!(diagnostic(&facts).contains("unavailable"));
        }
    }

    #[test]
    fn reserve_is_a_quarter_of_the_limit_with_a_512_mib_floor() {
        assert_eq!(reserve_bytes(16 * MIB), 512 * MIB);
        assert_eq!(reserve_bytes(2048 * MIB), 512 * MIB);
        assert_eq!(reserve_bytes(2560 * MIB), 640 * MIB);
        assert_eq!(reserve_bytes(8 * GIB), 2 * GIB);
        assert_eq!(
            reserve_bytes(u64::MAX),
            u64::MAX / 4,
            "no overflow for absurd limits"
        );
    }

    #[test]
    fn diagnostic_and_verbose_lines_name_mode_and_samples() {
        let sample = host(1920 * MIB, 16 * GIB, 4000 * MIB, 4096 * MIB);
        let facts = evaluate(
            MemoryPreflight::Refuse,
            Some(&sample),
            Some(64 * MIB),
            64 * MIB,
            &HostThresholds::default(),
        );
        let text = diagnostic(&facts);
        assert!(text.contains("refused"));
        assert!(text.contains("mode=refuse"));
        assert!(text.contains("available host memory"));
        let line = verbose_line(&facts);
        assert!(line.contains("mode=refuse"));
        assert!(line.contains("decision=refuse"));
        assert!(line.contains("available_bytes=2013265920"));
        assert!(line.contains("total_bytes=17179869184"));
        assert!(line.contains("free_percent=11%"));
        assert!(line.contains("swap_used_bytes="));
        assert!(line.contains("reasons="));
        assert!(!line.contains("reasons=none"));

        let off = evaluate(
            MemoryPreflight::Off,
            None,
            None,
            64 * MIB,
            &HostThresholds::default(),
        );
        assert_eq!(
            diagnostic(&off),
            "host memory preflight passed (mode=off); no host-headroom condition triggered"
        );
        let line = verbose_line(&off);
        assert!(line.contains("mode=off decision=skipped"));
        assert!(line.contains("available_bytes=null"));
        assert!(line.contains("reasons=none"));
    }
}

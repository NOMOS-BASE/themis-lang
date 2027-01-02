// SPDX-License-Identifier: Apache-2.0

//! Small OS layer of the runtime resource manager: signal forwarding and
//! best-effort child sampling for the `themis-run` watchdog.
//!
//! All unsafe FFI is confined to this module. The policy, flag parsing and
//! scheduler-visible environment contract are safe Rust.

use std::sync::atomic::{AtomicI32, Ordering};

use crate::policy::MemoryMetric;

pub const SIGINT: i32 = 2;
pub const SIGKILL: i32 = 9;
pub const SIGTERM: i32 = 15;
pub const SIGHUP: i32 = 1;
pub const SIGXCPU: i32 = 24;

static RECEIVED: AtomicI32 = AtomicI32::new(0);

/// A watchdog sample of one direct child process.
///
/// On macOS `resident_bytes` is `ri_resident_size` and `footprint_bytes` is
/// `ri_phys_footprint` from `proc_pid_rusage(RUSAGE_INFO_V4)`. On Linux both
/// are `VmRSS` from `/proc/<pid>/status`. Other targets return `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChildSample {
    /// Resident size bytes, when the platform exposes a live sample.
    pub resident_bytes: Option<u64>,
    /// Physical footprint bytes (Linux: VmRSS), when exposed.
    pub footprint_bytes: Option<u64>,
    /// User + system CPU time in microseconds across the child's threads.
    pub cpu_us: Option<u64>,
}

impl ChildSample {
    /// Memory sample selected by the wrapper's `--memory-metric`.
    ///
    /// `rss` uses resident size only. `footprint` uses physical footprint and
    /// falls back to resident size when footprint is unavailable or zero,
    /// preserving the pre-metric watchdog behavior.
    pub fn memory_bytes(&self, metric: MemoryMetric) -> Option<u64> {
        match metric {
            MemoryMetric::Rss => self.resident_bytes,
            MemoryMetric::Footprint => self
                .footprint_bytes
                .filter(|bytes| *bytes > 0)
                .or(self.resident_bytes),
        }
    }
}

pub fn signal_name(signal: i32) -> &'static str {
    match signal {
        SIGINT => "SIGINT",
        SIGKILL => "SIGKILL",
        SIGTERM => "SIGTERM",
        SIGHUP => "SIGHUP",
        SIGXCPU => "SIGXCPU",
        6 => "SIGABRT",
        11 => "SIGSEGV",
        4 => "SIGILL",
        8 => "SIGFPE",
        _ => "signal",
    }
}

/// Record the first termination signal received by the wrapper. Returns the
/// signal that was already recorded, if any.
pub fn record_signal(signal: i32) {
    let _ = RECEIVED.compare_exchange(0, signal, Ordering::SeqCst, Ordering::SeqCst);
}

pub fn take_signal() -> Option<i32> {
    let signal = RECEIVED.swap(0, Ordering::SeqCst);
    if signal == 0 {
        None
    } else {
        Some(signal)
    }
}

pub fn reset_signal() {
    RECEIVED.store(0, Ordering::SeqCst);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::raw::c_int;

    extern "C" {
        fn signal(signum: c_int, handler: usize) -> usize;
        fn kill(pid: c_int, sig: c_int) -> c_int;
    }

    extern "C" fn on_signal(signum: c_int) {
        super::record_signal(signum as i32);
    }

    pub fn install_signal_handlers() {
        for signal_number in [SIGINT, SIGTERM, SIGHUP] {
            unsafe {
                signal(signal_number, on_signal as *const () as usize);
            }
        }
    }

    /// Send `signal` to the child process group `pid` (the child is started
    /// as its own group leader, so `-pid` addresses the whole tree it spawns).
    pub fn signal_group(pid: u32, signal_number: i32) {
        let target = -(pid as i32);
        unsafe {
            kill(target, signal_number);
        }
    }

    pub fn signal_process(pid: u32, signal_number: i32) {
        unsafe {
            kill(pid as i32, signal_number);
        }
    }

    #[repr(C)]
    struct Rlimit {
        rlim_cur: u64,
        rlim_max: u64,
    }

    extern "C" {
        fn setrlimit(resource: c_int, limit: *const Rlimit) -> c_int;
    }

    /// Set RLIMIT_CPU on the current process. Called from a `pre_exec` child
    /// hook so the limit applies to the application; the soft limit delivers
    /// SIGXCPU and the hard limit one second later is a backstop. RLIMIT_CPU
    /// is resource 0 on macOS and Linux and has one-second granularity.
    pub fn apply_cpu_rlimit(seconds: u64) {
        let soft = seconds.max(1);
        let limit = Rlimit {
            rlim_cur: soft,
            rlim_max: soft.saturating_add(1),
        };
        unsafe {
            setrlimit(0, &limit);
        }
    }

    /// Process-wide CPU time (user + system, all threads) of the calling
    /// process in microseconds, from in-process `getrusage(RUSAGE_SELF)`.
    /// Used by VM/post/dist runtimes that cannot use `unsafe` themselves.
    #[cfg(target_os = "macos")]
    pub fn process_cpu_us() -> Option<u64> {
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Timeval {
            tv_sec: i64,
            tv_usec: i32,
        }
        #[repr(C)]
        struct Rusage {
            ru_utime: Timeval,
            ru_stime: Timeval,
            opaque: [i64; 14],
        }
        extern "C" {
            fn getrusage(who: c_int, usage: *mut Rusage) -> c_int;
        }
        let mut usage: Rusage = unsafe { std::mem::zeroed() };
        if unsafe { getrusage(0, &mut usage) } != 0 {
            return None;
        }
        fn tv(sec: i64, usec: i32) -> u64 {
            ((sec.max(0) as u128) * 1_000_000 + usec.max(0) as u128).min(u64::MAX as u128) as u64
        }
        Some(
            tv(usage.ru_utime.tv_sec, usage.ru_utime.tv_usec)
                .saturating_add(tv(usage.ru_stime.tv_sec, usage.ru_stime.tv_usec)),
        )
    }

    #[cfg(target_os = "linux")]
    pub fn process_cpu_us() -> Option<u64> {
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Timeval {
            tv_sec: i64,
            tv_usec: i64,
        }
        #[repr(C)]
        struct Rusage {
            ru_utime: Timeval,
            ru_stime: Timeval,
            opaque: [i64; 14],
        }
        extern "C" {
            fn getrusage(who: c_int, usage: *mut Rusage) -> c_int;
        }
        let mut usage: Rusage = unsafe { std::mem::zeroed() };
        if unsafe { getrusage(0, &mut usage) } != 0 {
            return None;
        }
        fn tv(sec: i64, usec: i64) -> u64 {
            ((sec.max(0) as u128) * 1_000_000 + usec.max(0) as u128).min(u64::MAX as u128) as u64
        }
        Some(
            tv(usage.ru_utime.tv_sec, usage.ru_utime.tv_usec)
                .saturating_add(tv(usage.ru_stime.tv_sec, usage.ru_stime.tv_usec)),
        )
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    pub fn process_cpu_us() -> Option<u64> {
        None
    }
}

#[cfg(not(unix))]
mod unix {
    use super::*;

    pub fn install_signal_handlers() {}
    pub fn signal_group(_pid: u32, _signal_number: i32) {}
    pub fn signal_process(_pid: u32, _signal_number: i32) {}
    pub fn apply_cpu_rlimit(_seconds: u64) {}
    pub fn process_cpu_us() -> Option<u64> {
        None
    }
}

pub use unix::{
    apply_cpu_rlimit, install_signal_handlers, process_cpu_us, signal_group, signal_process,
};

#[cfg(target_os = "macos")]
mod sample {
    use super::ChildSample;

    extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u8) -> i32;
    }

    const RUSAGE_INFO_V4: i32 = 4;

    /// `struct rusage_info_v4` is 296 bytes; the read fields are user time at
    /// 16, system time at 24, resident size at 64 and physical footprint at
    /// 72 (all u64 nanoseconds or bytes).
    #[repr(C, align(8))]
    struct RusageInfoV4 {
        raw: [u8; 296],
    }

    fn read_u64(raw: &[u8; 296], offset: usize) -> u64 {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&raw[offset..offset + 8]);
        u64::from_ne_bytes(bytes)
    }

    pub fn sample_child(pid: u32) -> ChildSample {
        let mut info = RusageInfoV4 { raw: [0u8; 296] };
        let result = unsafe { proc_pid_rusage(pid as i32, RUSAGE_INFO_V4, info.raw.as_mut_ptr()) };
        if result != 0 {
            return ChildSample::default();
        }
        let user_ns = read_u64(&info.raw, 16);
        let system_ns = read_u64(&info.raw, 24);
        let resident = read_u64(&info.raw, 64);
        let footprint = read_u64(&info.raw, 72);
        ChildSample {
            resident_bytes: Some(resident),
            footprint_bytes: Some(footprint),
            cpu_us: Some(user_ns.saturating_add(system_ns) / 1_000),
        }
    }
}

#[cfg(target_os = "linux")]
mod sample {
    use super::ChildSample;

    fn read(path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    pub fn sample_child(pid: u32) -> ChildSample {
        let mut sample = ChildSample::default();
        if let Some(status) = read(&format!("/proc/{}/status", pid)) {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    if let Some(kib) = rest
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<u64>().ok())
                    {
                        let bytes = kib.saturating_mul(1024);
                        sample.resident_bytes = Some(bytes);
                        sample.footprint_bytes = Some(bytes);
                    }
                }
            }
        }
        if let Some(stat) = read(&format!("/proc/{}/stat", pid)) {
            if let Some(after) = stat.rsplit_once(')').map(|(_, rest)| rest) {
                let fields: Vec<&str> = after.split_whitespace().collect();
                // After the comm field: state is index 0 (field 3); utime and
                // stime are fields 14 and 15, indices 11 and 12.
                if fields.len() > 12 {
                    let utime = fields[11].parse::<u64>().unwrap_or(0);
                    let stime = fields[12].parse::<u64>().unwrap_or(0);
                    // Linux reports 100 Hz user time; convert to microseconds.
                    sample.cpu_us = Some(utime.saturating_add(stime).saturating_mul(10_000));
                }
            }
        }
        sample
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod sample {
    use super::ChildSample;

    pub fn sample_child(_pid: u32) -> ChildSample {
        ChildSample::default()
    }
}

pub use sample::sample_child;

/// Sample the current process's live memory in bytes for the compiler
/// watchdog. macOS uses `proc_pid_rusage(RUSAGE_INFO_V4)` physical footprint
/// with resident fallback (the pre-metric default); Linux reads `VmRSS` from
/// `/proc/self/status`. Other targets return `None`, so the compiler watchdog
/// is inactive there.
pub fn sample_self_rss() -> Option<u64> {
    let sample = sample_child(std::process::id());
    sample
        .footprint_bytes
        .filter(|bytes| *bytes > 0)
        .or(sample.resident_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_names_cover_the_forwarded_set() {
        assert_eq!(signal_name(SIGINT), "SIGINT");
        assert_eq!(signal_name(SIGTERM), "SIGTERM");
        assert_eq!(signal_name(SIGKILL), "SIGKILL");
        assert_eq!(signal_name(SIGXCPU), "SIGXCPU");
    }

    #[test]
    fn memory_metric_selects_resident_or_footprint_with_footprint_fallback() {
        let sample = ChildSample {
            resident_bytes: Some(100),
            footprint_bytes: Some(250),
            cpu_us: None,
        };
        assert_eq!(sample.memory_bytes(MemoryMetric::Rss), Some(100));
        assert_eq!(sample.memory_bytes(MemoryMetric::Footprint), Some(250));
        let zero_footprint = ChildSample {
            resident_bytes: Some(100),
            footprint_bytes: Some(0),
            cpu_us: None,
        };
        assert_eq!(
            zero_footprint.memory_bytes(MemoryMetric::Footprint),
            Some(100)
        );
        let rss_only = ChildSample {
            resident_bytes: Some(100),
            footprint_bytes: None,
            cpu_us: None,
        };
        assert_eq!(rss_only.memory_bytes(MemoryMetric::Footprint), Some(100));
        let none = ChildSample::default();
        assert_eq!(none.memory_bytes(MemoryMetric::Rss), None);
        assert_eq!(none.memory_bytes(MemoryMetric::Footprint), None);
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn live_sample_exposes_both_resident_and_footprint() {
        let sample = sample_child(std::process::id());
        assert!(sample.resident_bytes.is_some(), "resident sample missing");
        assert!(sample.footprint_bytes.is_some(), "footprint sample missing");
    }

    #[test]
    fn first_signal_wins_and_take_clears() {
        reset_signal();
        record_signal(SIGINT);
        record_signal(SIGTERM);
        assert_eq!(take_signal(), Some(SIGINT));
        assert_eq!(take_signal(), None);
    }
}

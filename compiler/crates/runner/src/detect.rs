// SPDX-License-Identifier: Apache-2.0

//! Hardware and free-capacity detection for the runtime resource manager.
//!
//! The formulas live in `policy`; this module only supplies the measured
//! inputs. macOS Apple Silicon uses `sysctlbyname`, `host_statistics64`,
//! `getloadavg` and `sysctlbyname("vm.swapusage")`; Linux reads `/proc` and
//! cgroup v1/v2 files. Any other target, or a failed probe, yields a
//! conservative fallback (1 core, 128 MiB) recorded as `detection`.
//!
//! Swap is never reported as available memory. `swap_used_bytes` is a health
//! signal only.

use crate::policy::FALLBACK_MEMORY;

#[derive(Clone, Debug, PartialEq)]
pub struct Detected {
    /// `os` when every required input was probed, `partial` when cores or
    /// memory fell back, `fallback` when neither could be probed.
    pub detection: &'static str,
    pub cores_total: u32,
    pub cores_usable: u32,
    pub cores_affinity: Option<u32>,
    pub cgroup_cpu_quota_milli: Option<u64>,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub page_size: u64,
    pub load_avg: Option<[f64; 3]>,
    pub swap_used_bytes: Option<u64>,
}

impl Detected {
    pub fn fallback() -> Detected {
        Detected {
            detection: "fallback",
            cores_total: 1,
            cores_usable: 1,
            cores_affinity: None,
            cgroup_cpu_quota_milli: None,
            total_ram_bytes: FALLBACK_MEMORY,
            available_ram_bytes: FALLBACK_MEMORY,
            page_size: 4096,
            load_avg: None,
            swap_used_bytes: None,
        }
    }

    /// Synthetic values for policy tests and for callers that inject probes.
    pub fn synthetic(
        cores_total: u32,
        cores_usable: u32,
        total_ram_bytes: u64,
        available_ram_bytes: u64,
    ) -> Detected {
        Detected {
            detection: "os",
            cores_total,
            cores_usable,
            cores_affinity: Some(cores_usable),
            cgroup_cpu_quota_milli: None,
            total_ram_bytes,
            available_ram_bytes,
            page_size: 4096,
            load_avg: None,
            swap_used_bytes: None,
        }
    }
}

/// Probe the current machine. Never panics and never runs an external command.
pub fn detect() -> Detected {
    #[cfg(target_os = "macos")]
    {
        macos::detect()
    }
    #[cfg(target_os = "linux")]
    {
        linux::detect()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Detected::fallback()
    }
}

// ---------------------------------------------------------------------------
// Pure parsers shared with tests
// ---------------------------------------------------------------------------

/// Parse a Linux CPU list such as `0-3,8-9` and return the number of CPUs.
pub fn parse_cpu_list(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut count: u32 = 0;
    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        if let Some((start, end)) = part.split_once('-') {
            let start: u32 = start.trim().parse().ok()?;
            let end: u32 = end.trim().parse().ok()?;
            if end < start {
                return None;
            }
            count = count.checked_add(end - start + 1)?;
        } else {
            let _: u32 = part.parse().ok()?;
            count = count.checked_add(1)?;
        }
    }
    Some(count)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuQuota {
    Unlimited,
    /// Quota in thousandths of a core (quota * 1000 / period, floored).
    Milli(u64),
}

/// Parse cgroup v2 `cpu.max`: `max <period>` or `<quota> <period>`.
pub fn parse_cpu_max(text: &str) -> Option<CpuQuota> {
    let mut fields = text.split_whitespace();
    let quota = fields.next()?;
    let period: u64 = fields.next()?.parse().ok()?;
    if period == 0 {
        return None;
    }
    if quota == "max" {
        return Some(CpuQuota::Unlimited);
    }
    let quota: u64 = quota.parse().ok()?;
    Some(CpuQuota::Milli(quota.saturating_mul(1000) / period))
}

/// Parse cgroup v1 `cpu.cfs_quota_us` / `cpu.cfs_period_us`. `-1` quota is
/// unlimited.
pub fn parse_cgroup_v1_cpu(quota: &str, period: &str) -> Option<CpuQuota> {
    let quota: i64 = quota.trim().parse().ok()?;
    let period: i64 = period.trim().parse().ok()?;
    if quota < 0 {
        return Some(CpuQuota::Unlimited);
    }
    if period <= 0 {
        return None;
    }
    Some(CpuQuota::Milli(
        (quota as u64).saturating_mul(1000) / (period as u64),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meminfo {
    pub total_bytes: u64,
    pub available_bytes: u64,
    /// Raw `MemFree` bytes. Used by the host-memory preflight to report the
    /// free/inactive split; the policy uses `available_bytes`.
    pub free_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_free_bytes: u64,
}

/// Parse the fields of `/proc/meminfo` that the policy uses. Values are KiB.
/// `MemAvailable` is preferred; when absent the conservative
/// `MemFree + Buffers + Cached + SReclaimable - Shmem` fallback is used.
pub fn parse_meminfo(text: &str) -> Option<Meminfo> {
    let mut total_kib: Option<u64> = None;
    let mut available_kib: Option<u64> = None;
    let mut free_kib = 0u64;
    let mut buffers_kib = 0u64;
    let mut cached_kib = 0u64;
    let mut sreclaimable_kib = 0u64;
    let mut shmem_kib = 0u64;
    let mut swap_total_kib = 0u64;
    let mut swap_free_kib = 0u64;
    for line in text.lines() {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let value = rest
            .split_whitespace()
            .next()
            .and_then(|token| token.parse::<u64>().ok());
        let Some(value) = value else {
            continue;
        };
        match name.trim() {
            "MemTotal" => total_kib = Some(value),
            "MemAvailable" => available_kib = Some(value),
            "MemFree" => free_kib = value,
            "Buffers" => buffers_kib = value,
            "Cached" => cached_kib = value,
            "SReclaimable" => sreclaimable_kib = value,
            "Shmem" => shmem_kib = value,
            "SwapTotal" => swap_total_kib = value,
            "SwapFree" => swap_free_kib = value,
            _ => {}
        }
    }
    let total_kib = total_kib?;
    let available_kib = available_kib.unwrap_or_else(|| {
        free_kib
            .saturating_add(buffers_kib)
            .saturating_add(cached_kib)
            .saturating_add(sreclaimable_kib)
            .saturating_sub(shmem_kib)
    });
    Some(Meminfo {
        total_bytes: total_kib.saturating_mul(1024),
        available_bytes: available_kib.saturating_mul(1024),
        free_bytes: free_kib.saturating_mul(1024),
        swap_total_bytes: swap_total_kib.saturating_mul(1024),
        swap_free_bytes: swap_free_kib.saturating_mul(1024),
    })
}

/// Parse a cgroup v2 memory.max value. `"max"`, absent or malformed means no
/// effective limit. The huge cgroup v1 "unlimited" sentinel is also treated as
/// no limit.
pub fn parse_memory_limit(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "max" {
        return None;
    }
    let value: u64 = trimmed.parse().ok()?;
    if value >= 1u64 << 60 {
        return None;
    }
    Some(value)
}

/// Parse `/proc/self/cgroup` and return the unified cgroup v2 path when the
/// process is in one (`0::/path`), else `None`.
pub fn parse_unified_cgroup_path(text: &str) -> Option<String> {
    for line in text.lines() {
        let mut fields = line.splitn(3, ':');
        let hierarchy = fields.next()?;
        let controllers = fields.next()?;
        let path = fields.next()?;
        if hierarchy == "0" && controllers.is_empty() {
            let path = path.trim();
            if path.starts_with('/') {
                return Some(path.to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    fn read(path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn cgroup_root() -> Option<String> {
        let text = read("/proc/self/cgroup")?;
        let relative = parse_unified_cgroup_path(&text)?;
        Some(format!("/sys/fs/cgroup{}", relative))
    }

    pub fn detect() -> Detected {
        let mut detected = Detected::fallback();
        let mut cores_ok = false;
        let mut memory_ok = false;

        let online = read("/sys/devices/system/cpu/online")
            .and_then(|text| parse_cpu_list(&text))
            .or_else(|| {
                std::thread::available_parallelism()
                    .ok()
                    .map(|count| count.get() as u32)
            });
        if let Some(total) = online {
            let affinity = std::thread::available_parallelism()
                .ok()
                .map(|count| count.get() as u32);
            detected.cores_total = total.max(1);
            detected.cores_affinity = affinity;
            detected.cores_usable = affinity.unwrap_or(total).min(total).max(1);
            cores_ok = true;
        }

        // cgroup v2.
        if let Some(root) = cgroup_root() {
            if let Some(text) = read(&format!("{}/cpu.max", root)) {
                if let Some(quota) = parse_cpu_max(&text) {
                    match quota {
                        CpuQuota::Unlimited => {}
                        CpuQuota::Milli(milli) => {
                            detected.cgroup_cpu_quota_milli = Some(milli);
                            let floor = (milli / 1000).max(1) as u32;
                            detected.cores_usable = detected.cores_usable.min(floor).max(1);
                        }
                    }
                }
            }
            if let Some(text) = read(&format!("{}/cpuset.cpus.effective", root)) {
                if let Some(count) = parse_cpu_list(&text) {
                    detected.cores_usable = detected.cores_usable.min(count).max(1);
                }
            }
            if let Some(text) = read(&format!("{}/memory.max", root)) {
                if let Some(limit) = parse_memory_limit(&text) {
                    let current = read(&format!("{}/memory.current", root))
                        .and_then(|value| value.trim().parse::<u64>().ok())
                        .unwrap_or(0);
                    let remaining = limit.saturating_sub(current);
                    if detected.total_ram_bytes == FALLBACK_MEMORY {
                        detected.total_ram_bytes = limit;
                    } else {
                        detected.total_ram_bytes = detected.total_ram_bytes.min(limit);
                    }
                    detected.available_ram_bytes = detected.available_ram_bytes.min(remaining);
                }
            }
        } else {
            // cgroup v1 best effort.
            for base in [
                "/sys/fs/cgroup/cpu,cpuacct",
                "/sys/fs/cgroup/cpuacct,cpu",
                "/sys/fs/cgroup/cpu",
            ] {
                let quota = read(&format!("{}/cpu.cfs_quota_us", base));
                let period = read(&format!("{}/cpu.cfs_period_us", base));
                if let (Some(quota), Some(period)) = (quota, period) {
                    if let Some(CpuQuota::Milli(milli)) = parse_cgroup_v1_cpu(&quota, &period) {
                        detected.cgroup_cpu_quota_milli = Some(milli);
                        let floor = (milli / 1000).max(1) as u32;
                        detected.cores_usable = detected.cores_usable.min(floor).max(1);
                    }
                    break;
                }
            }
            for base in ["/sys/fs/cgroup/memory", "/sys/fs/cgroup/memory,memory"] {
                let limit = read(&format!("{}/memory.limit_in_bytes", base));
                let usage = read(&format!("{}/memory.usage_in_bytes", base));
                if let Some(limit) = limit.and_then(|text| parse_memory_limit(&text)) {
                    let current = usage
                        .and_then(|value| value.trim().parse::<u64>().ok())
                        .unwrap_or(0);
                    detected.total_ram_bytes = detected.total_ram_bytes.min(limit);
                    detected.available_ram_bytes = detected
                        .available_ram_bytes
                        .min(limit.saturating_sub(current));
                    break;
                }
            }
        }

        if let Some(text) = read("/proc/meminfo") {
            if let Some(info) = parse_meminfo(&text) {
                if detected.total_ram_bytes == FALLBACK_MEMORY {
                    detected.total_ram_bytes = info.total_bytes;
                    detected.available_ram_bytes = info.available_bytes;
                } else {
                    detected.total_ram_bytes = detected.total_ram_bytes.min(info.total_bytes);
                    detected.available_ram_bytes =
                        detected.available_ram_bytes.min(info.available_bytes);
                }
                detected.page_size = 4096;
                if info.swap_total_bytes > info.swap_free_bytes {
                    detected.swap_used_bytes = Some(info.swap_total_bytes - info.swap_free_bytes);
                } else {
                    detected.swap_used_bytes = Some(0);
                }
                memory_ok = true;
            }
        }
        if let Some(text) = read("/proc/loadavg") {
            let values: Vec<f64> = text
                .split_whitespace()
                .take(3)
                .filter_map(|token| token.parse::<f64>().ok())
                .collect();
            if values.len() == 3 {
                detected.load_avg = Some([values[0], values[1], values[2]]);
            }
        }

        detected.detection = match (cores_ok, memory_ok) {
            (true, true) => "os",
            (false, false) => "fallback",
            _ => "partial",
        };
        if !cores_ok {
            detected.cores_total = 1;
            detected.cores_usable = 1;
            detected.cores_affinity = None;
        }
        if !memory_ok {
            detected.total_ram_bytes = FALLBACK_MEMORY;
            detected.available_ram_bytes = FALLBACK_MEMORY;
        }
        if detected.total_ram_bytes == 0 {
            detected.total_ram_bytes = FALLBACK_MEMORY;
        }
        if detected.available_ram_bytes > detected.total_ram_bytes {
            detected.available_ram_bytes = detected.total_ram_bytes;
        }
        detected
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};
    use std::sync::OnceLock;

    extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> c_int;
        fn host_statistics64(host: u32, flavor: i32, info: *mut u8, count: *mut u32) -> c_int;
        fn mach_host_self() -> u32;
        fn getloadavg(loadavg: *mut f64, nelem: c_int) -> c_int;
    }

    const HOST_VM_INFO64: i32 = 4;
    const HOST_VM_INFO64_COUNT: u32 = 104;

    fn sysctl_u32(name: &str) -> Option<u32> {
        let c_name = CString::new(name).ok()?;
        let mut value: u32 = 0;
        let mut len = std::mem::size_of::<u32>();
        let result = unsafe {
            sysctlbyname(
                c_name.as_ptr(),
                &mut value as *mut u32 as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if result == 0 && len == std::mem::size_of::<u32>() {
            Some(value)
        } else {
            None
        }
    }

    fn sysctl_u64(name: &str) -> Option<u64> {
        let c_name = CString::new(name).ok()?;
        let mut value: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        let result = unsafe {
            sysctlbyname(
                c_name.as_ptr(),
                &mut value as *mut u64 as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if result == 0 && len == std::mem::size_of::<u64>() {
            Some(value)
        } else {
            None
        }
    }

    /// `vm_statistics64` is 416 bytes on macOS; only the first 96 bytes carry
    /// the fields used here (free at 0, inactive at 8, purgeable at 88,
    /// speculative at 92). The buffer is opaque so a future struct growth does
    /// not shift the offsets read below.
    #[repr(C, align(8))]
    struct VmStats64 {
        raw: [u8; 416],
    }

    impl VmStats64 {
        fn new() -> VmStats64 {
            VmStats64 { raw: [0u8; 416] }
        }
        fn u32_at(&self, offset: usize) -> u32 {
            let mut bytes = [0u8; 4];
            bytes.copy_from_slice(&self.raw[offset..offset + 4]);
            u32::from_ne_bytes(bytes)
        }
    }

    fn vm_stats() -> Option<VmStats64> {
        let mut stats = VmStats64::new();
        let mut count = HOST_VM_INFO64_COUNT;
        let result = unsafe {
            host_statistics64(
                mach_host_self(),
                HOST_VM_INFO64,
                stats.raw.as_mut_ptr(),
                &mut count,
            )
        };
        if result == 0 {
            Some(stats)
        } else {
            None
        }
    }

    fn swap_used_bytes() -> Option<u64> {
        // struct xsw_usage: xsu_total, xsu_avail, xsu_used (u64 each), then
        // page size and an encrypted flag. A 32-byte buffer is enough for the
        // first three fields on every macOS version.
        let c_name = CString::new("vm.swapusage").ok()?;
        let mut raw = [0u8; 32];
        let mut len = raw.len();
        let result = unsafe {
            sysctlbyname(
                c_name.as_ptr(),
                raw.as_mut_ptr() as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if result != 0 || len < 24 {
            return None;
        }
        let mut used = [0u8; 8];
        used.copy_from_slice(&raw[16..24]);
        Some(u64::from_ne_bytes(used))
    }

    fn load_average() -> Option<[f64; 3]> {
        let mut values = [0.0f64; 3];
        let result = unsafe { getloadavg(values.as_mut_ptr(), 3) };
        if result >= 1 {
            Some(values)
        } else {
            None
        }
    }

    pub fn detect() -> Detected {
        static CACHED: OnceLock<Detected> = OnceLock::new();
        // Detection is a startup snapshot; a second call in the same process
        // (the library is also used by host runtime) returns the same values.
        CACHED.get_or_init(detect_uncached).clone()
    }

    fn detect_uncached() -> Detected {
        let mut detected = Detected::fallback();
        let mut cores_ok = false;
        let mut memory_ok = false;

        if let Some(total) = sysctl_u32("hw.logicalcpu").or_else(|| sysctl_u32("hw.ncpu")) {
            let total = total.max(1);
            detected.cores_total = total;
            let affinity = std::thread::available_parallelism()
                .ok()
                .map(|count| count.get() as u32);
            detected.cores_affinity = affinity;
            detected.cores_usable = affinity.unwrap_or(total).min(total).max(1);
            cores_ok = true;
        }
        if let Some(page_size) = sysctl_u64("hw.pagesize") {
            detected.page_size = page_size.max(1);
        }
        let total = sysctl_u64("hw.memsize");
        let stats = vm_stats();
        if let Some(total) = total {
            detected.total_ram_bytes = total;
            if let Some(stats) = &stats {
                let page_size = detected.page_size as u64;
                let pages = stats.u32_at(0) as u64
                    + stats.u32_at(8) as u64
                    + stats.u32_at(88) as u64
                    + stats.u32_at(92) as u64;
                let available = pages.saturating_mul(page_size);
                detected.available_ram_bytes = available.min(total);
                memory_ok = true;
            }
        }
        detected.swap_used_bytes = swap_used_bytes();
        detected.load_avg = load_average();

        detected.detection = match (cores_ok, memory_ok) {
            (true, true) => "os",
            (false, false) => "fallback",
            _ => "partial",
        };
        if !cores_ok {
            detected.cores_total = 1;
            detected.cores_usable = 1;
            detected.cores_affinity = None;
        }
        if !memory_ok {
            detected.total_ram_bytes = FALLBACK_MEMORY;
            detected.available_ram_bytes = FALLBACK_MEMORY;
        }
        if detected.total_ram_bytes == 0 {
            detected.total_ram_bytes = FALLBACK_MEMORY;
        }
        if detected.available_ram_bytes > detected.total_ram_bytes {
            detected.available_ram_bytes = detected.total_ram_bytes;
        }
        detected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_lists_parse_ranges_and_singletons() {
        assert_eq!(parse_cpu_list("0-7"), Some(8));
        assert_eq!(parse_cpu_list("0-3,8-9"), Some(6));
        assert_eq!(parse_cpu_list("0"), Some(1));
        assert_eq!(parse_cpu_list("0-2,4"), Some(4));
        assert_eq!(parse_cpu_list(""), None);
        assert_eq!(parse_cpu_list("3-1"), None);
        assert_eq!(parse_cpu_list("abc"), None);
    }

    #[test]
    fn cgroup_v2_cpu_max_quota() {
        assert_eq!(parse_cpu_max("max 100000"), Some(CpuQuota::Unlimited));
        assert_eq!(parse_cpu_max("200000 100000"), Some(CpuQuota::Milli(2000)));
        assert_eq!(parse_cpu_max("50000 100000"), Some(CpuQuota::Milli(500)));
        assert_eq!(parse_cpu_max("invalid"), None);
        assert_eq!(parse_cpu_max("100000 0"), None);
        assert_eq!(
            parse_cgroup_v1_cpu("-1", "100000"),
            Some(CpuQuota::Unlimited)
        );
        assert_eq!(
            parse_cgroup_v1_cpu("150000", "100000"),
            Some(CpuQuota::Milli(1500))
        );
    }

    #[test]
    fn meminfo_uses_memavailable_or_reclaimable_fallback() {
        let with_available = "MemTotal:       16000000 kB\nMemFree: 1000000 kB\nMemAvailable:    8000000 kB\nSwapTotal: 1000 kB\nSwapFree: 400 kB\n";
        let info = parse_meminfo(with_available).expect("meminfo");
        assert_eq!(info.total_bytes, 16_000_000 * 1024);
        assert_eq!(info.available_bytes, 8_000_000 * 1024);
        assert_eq!(info.free_bytes, 1_000_000 * 1024);
        assert_eq!(info.swap_total_bytes, 1000 * 1024);
        assert_eq!(info.swap_free_bytes, 400 * 1024);
        let without_available =
            "MemTotal: 100 kB\nMemFree: 10 kB\nBuffers: 5 kB\nCached: 20 kB\nSReclaimable: 5 kB\nShmem: 2 kB\n";
        let info = parse_meminfo(without_available).expect("meminfo fallback");
        assert_eq!(info.available_bytes, 38 * 1024);
        assert_eq!(info.free_bytes, 10 * 1024);
        assert_eq!(parse_meminfo("nothing"), None);
    }

    #[test]
    fn memory_limit_treats_max_and_sentinel_as_unlimited() {
        assert_eq!(parse_memory_limit("max"), None);
        assert_eq!(parse_memory_limit("2147483648"), Some(2_147_483_648));
        assert_eq!(parse_memory_limit("9223372036854771712"), None);
        assert_eq!(parse_memory_limit(""), None);
        assert_eq!(parse_memory_limit("not-a-number"), None);
    }

    #[test]
    fn unified_cgroup_path_detection() {
        assert_eq!(parse_unified_cgroup_path("0::/\n"), Some("/".to_string()));
        assert_eq!(
            parse_unified_cgroup_path("0::/system.slice/app.scope\n"),
            Some("/system.slice/app.scope".to_string())
        );
        assert_eq!(parse_unified_cgroup_path("4:cpu:/foo\n"), None);
    }

    #[test]
    fn live_detection_is_bounded_and_sane() {
        let detected = detect();
        assert!(detected.cores_total >= 1);
        assert!(detected.cores_usable >= 1);
        assert!(detected.cores_usable <= detected.cores_total);
        assert!(detected.total_ram_bytes > 0);
        assert!(detected.available_ram_bytes <= detected.total_ram_bytes);
        assert!(detected.page_size >= 1);
        assert!(["os", "partial", "fallback"].contains(&detected.detection));
    }
}

// SPDX-License-Identifier: Apache-2.0

//! Fresh host-memory samples for the `themis-run` preflight guard.
//!
//! This module is deliberately separate from `detect`: `detect()` is a cached
//! startup snapshot used to compute the resource limits, while the preflight
//! takes a fresh host sample immediately before spawning a child so a busy or
//! swapping host can be refused before another process is added to it.
//! Sampling never panics and never runs an external command. `sample()` returns
//! `None` when the platform or probe is unavailable; the preflight then records
//! the decision as `unavailable` and does not refuse.
//!
//! macOS: `sysctlbyname("hw.memsize")`, `sysctlbyname("hw.pagesize")`,
//! `host_statistics64(HOST_VM_INFO64)` for free/inactive/purgeable/compressor
//! page counts and `sysctlbyname("vm.swapusage")` for swap total/used.
//! Linux: `/proc/meminfo` `MemTotal`, `MemAvailable` (with the reclaimable
//! fallback of `detect::parse_meminfo`), `MemFree`, `SwapTotal` and `SwapFree`.

use crate::detect::Meminfo;

/// One fresh host-memory sample. Bytes; `None` means the platform probe did
/// not expose that value (for example swap is unavailable or the field does
/// not exist on the platform).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostMemory {
    pub total_bytes: u64,
    /// Operating-system available memory: Linux `MemAvailable`; macOS
    /// `free + inactive + purgeable` pages. (`free_count` on macOS already
    /// includes speculative pages per `vm_statistics.h`, so speculative is not
    /// added again; the compressor is in use and is not available.)
    pub available_bytes: u64,
    /// Raw free pages: Linux `MemFree`; macOS `free_count` pages.
    pub free_bytes: u64,
    /// macOS inactive pages. `None` on Linux, where `MemAvailable` already
    /// folds reclaimable page cache in.
    pub inactive_bytes: Option<u64>,
    /// macOS pages occupied by the compressor. `None` on Linux.
    pub compressor_bytes: Option<u64>,
    pub swap_total_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
}

impl HostMemory {
    /// Available host memory as an integer percentage of total RAM. `None`
    /// when the total is zero (or was not sampled).
    pub fn free_percent(&self) -> Option<u32> {
        percent(self.available_bytes, self.total_bytes)
    }

    /// Swap bytes still free (`total - used`, saturating). `None` when either
    /// swap value is unavailable.
    pub fn swap_free_bytes(&self) -> Option<u64> {
        match (self.swap_total_bytes, self.swap_used_bytes) {
            (Some(total), Some(used)) => Some(total.saturating_sub(used)),
            _ => None,
        }
    }

    /// Swap used as an integer percentage of swap total. `None` when swap is
    /// unavailable or the total is zero (no swap configured).
    pub fn swap_used_percent(&self) -> Option<u32> {
        match (self.swap_total_bytes, self.swap_used_bytes) {
            (Some(total), Some(used)) if total > 0 => percent(used.min(total), total),
            _ => None,
        }
    }
}

fn percent(part: u64, total: u64) -> Option<u32> {
    if total == 0 {
        None
    } else {
        Some(((part as u128 * 100) / total as u128).min(100) as u32)
    }
}

/// Build a Linux sample from parsed `/proc/meminfo` fields.
pub fn from_meminfo(info: &Meminfo) -> HostMemory {
    let swap_total = info.swap_total_bytes;
    HostMemory {
        total_bytes: info.total_bytes,
        available_bytes: info.available_bytes.min(info.total_bytes),
        free_bytes: info.free_bytes.min(info.total_bytes),
        inactive_bytes: None,
        compressor_bytes: None,
        swap_total_bytes: Some(swap_total),
        swap_used_bytes: Some(swap_total.saturating_sub(info.swap_free_bytes)),
    }
}

/// Build a macOS sample from `vm_statistics64` page counts and `vm.swapusage`
/// totals. Pure, so the page accounting is unit-tested on every platform.
#[allow(clippy::too_many_arguments)]
pub fn from_macos_counts(
    total_bytes: u64,
    page_size: u64,
    free_pages: u64,
    inactive_pages: u64,
    purgeable_pages: u64,
    compressor_pages: u64,
    swap_total_bytes: Option<u64>,
    swap_used_bytes: Option<u64>,
) -> HostMemory {
    let page_size = page_size.max(1);
    let pages = free_pages
        .saturating_add(inactive_pages)
        .saturating_add(purgeable_pages);
    let available = pages.saturating_mul(page_size).min(total_bytes);
    let free = free_pages.saturating_mul(page_size).min(total_bytes);
    let inactive = inactive_pages.saturating_mul(page_size).min(total_bytes);
    let compressor = compressor_pages.saturating_mul(page_size).min(total_bytes);
    HostMemory {
        total_bytes,
        available_bytes: available,
        free_bytes: free,
        inactive_bytes: Some(inactive),
        compressor_bytes: Some(compressor),
        swap_total_bytes,
        swap_used_bytes,
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    pub fn sample() -> Option<HostMemory> {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let info = crate::detect::parse_meminfo(&text)?;
        Some(from_meminfo(&info))
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};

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
    }

    const HOST_VM_INFO64: i32 = 4;
    const HOST_VM_INFO64_COUNT: u32 = 104;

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

    /// `vm_statistics64` is 416 bytes on macOS; the read fields are free at 0,
    /// inactive at 8, purgeable at 88 and compressor at 128 (all `natural_t`,
    /// 32-bit). The buffer is opaque so a future struct growth does not shift
    /// the offsets read below.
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

    /// Decode `struct xsw_usage`: `xsu_total` at 0, `xsu_avail` at 8 and
    /// `xsu_used` at 16 (u64 each). Returns `(total, used)`.
    fn swap_usage() -> Option<(u64, u64)> {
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
        fn read_u64(raw: &[u8; 32], offset: usize) -> u64 {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&raw[offset..offset + 8]);
            u64::from_ne_bytes(bytes)
        }
        Some((read_u64(&raw, 0), read_u64(&raw, 16)))
    }

    pub fn sample() -> Option<HostMemory> {
        let total = sysctl_u64("hw.memsize")?;
        if total == 0 {
            return None;
        }
        let page_size = sysctl_u64("hw.pagesize").unwrap_or(4096).max(1);
        let stats = vm_stats()?;
        let (swap_total, swap_used) = match swap_usage() {
            Some((total, used)) => (Some(total), Some(used)),
            None => (None, None),
        };
        Some(from_macos_counts(
            total,
            page_size,
            u64::from(stats.u32_at(0)),
            u64::from(stats.u32_at(8)),
            u64::from(stats.u32_at(88)),
            u64::from(stats.u32_at(128)),
            swap_total,
            swap_used,
        ))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod other {
    use super::*;

    pub fn sample() -> Option<HostMemory> {
        None
    }
}

/// Take one fresh host-memory sample, or `None` when it cannot be probed.
pub fn sample() -> Option<HostMemory> {
    #[cfg(target_os = "macos")]
    {
        macos::sample()
    }
    #[cfg(target_os = "linux")]
    {
        linux::sample()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        other::sample()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meminfo() -> Meminfo {
        Meminfo {
            total_bytes: 16_000_000 * 1024,
            available_bytes: 8_000_000 * 1024,
            free_bytes: 1_000_000 * 1024,
            swap_total_bytes: 2_000_000 * 1024,
            swap_free_bytes: 1_500_000 * 1024,
        }
    }

    #[test]
    fn macos_counts_sum_free_inactive_and_purgeable_only() {
        let sample = from_macos_counts(
            16 * 1024 * 1024 * 1024,
            16_384,
            100_000,
            200_000,
            50_000,
            300,
            Some(3 * 1024 * 1024 * 1024),
            Some(1024 * 1024 * 1024),
        );
        assert_eq!(sample.available_bytes, 350_000 * 16_384);
        assert_eq!(sample.free_bytes, 100_000 * 16_384);
        assert_eq!(sample.inactive_bytes, Some(200_000 * 16_384));
        // The compressor is in use: it is reported, never added to available.
        assert_eq!(sample.compressor_bytes, Some(300 * 16_384));
        assert!(sample.available_bytes < 16 * 1024 * 1024 * 1024);
        assert_eq!(sample.swap_total_bytes, Some(3 * 1024 * 1024 * 1024));
        assert_eq!(sample.swap_used_bytes, Some(1024 * 1024 * 1024));
        assert_eq!(sample.swap_free_bytes(), Some(2 * 1024 * 1024 * 1024));
        assert_eq!(sample.swap_used_percent(), Some(33));
        assert_eq!(sample.free_percent(), Some(33));
    }

    #[test]
    fn macos_available_is_clamped_to_total() {
        let sample = from_macos_counts(1024 * 1024, 16_384, 100, 100, 100, 0, None, None);
        assert_eq!(sample.available_bytes, 1024 * 1024);
        assert_eq!(sample.free_percent(), Some(100));
        assert_eq!(sample.swap_free_bytes(), None);
        assert_eq!(sample.swap_used_percent(), None);
    }

    #[test]
    fn linux_meminfo_maps_available_free_and_swap() {
        let sample = from_meminfo(&meminfo());
        assert_eq!(sample.total_bytes, 16_000_000 * 1024);
        assert_eq!(sample.available_bytes, 8_000_000 * 1024);
        assert_eq!(sample.free_bytes, 1_000_000 * 1024);
        assert_eq!(sample.inactive_bytes, None);
        assert_eq!(sample.compressor_bytes, None);
        assert_eq!(sample.swap_total_bytes, Some(2_000_000 * 1024));
        assert_eq!(sample.swap_used_bytes, Some(500_000 * 1024));
        assert_eq!(sample.swap_free_bytes(), Some(1_500_000 * 1024));
        assert_eq!(sample.swap_used_percent(), Some(25));
        assert_eq!(sample.free_percent(), Some(50));
    }

    #[test]
    fn zero_swap_total_has_no_swap_percentage() {
        let info = Meminfo {
            swap_total_bytes: 0,
            swap_free_bytes: 0,
            ..meminfo()
        };
        let sample = from_meminfo(&info);
        assert_eq!(sample.swap_free_bytes(), Some(0));
        assert_eq!(sample.swap_used_percent(), None);

        let zero_total = HostMemory {
            total_bytes: 0,
            available_bytes: 0,
            free_bytes: 0,
            inactive_bytes: None,
            compressor_bytes: None,
            swap_total_bytes: None,
            swap_used_bytes: None,
        };
        assert_eq!(zero_total.free_percent(), None);
    }

    #[test]
    fn percentage_rounds_down_and_clamps() {
        let sample = HostMemory {
            total_bytes: 3,
            available_bytes: 1,
            free_bytes: 1,
            inactive_bytes: None,
            compressor_bytes: None,
            swap_total_bytes: Some(3),
            swap_used_bytes: Some(5),
        };
        assert_eq!(sample.free_percent(), Some(33));
        // An over-reported used count is clamped to 100 percent.
        assert_eq!(sample.swap_used_percent(), Some(100));
        assert_eq!(sample.swap_free_bytes(), Some(0));
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn live_sample_is_sane_and_bounded() {
        let sample = sample().expect("host memory sample");
        assert!(sample.total_bytes > 0);
        assert!(sample.available_bytes <= sample.total_bytes);
        assert!(sample.free_bytes <= sample.total_bytes);
        if let Some(percent) = sample.free_percent() {
            assert!(percent <= 100);
        }
        if let Some(free) = sample.swap_free_bytes() {
            // `vm.swapusage` can report used above total under heavy pressure;
            // the saturating free count must never exceed the total.
            if let Some(total) = sample.swap_total_bytes {
                assert!(free <= total);
            }
        }
    }
}

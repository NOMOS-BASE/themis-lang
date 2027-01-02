// SPDX-License-Identifier: Apache-2.0

//! `themis.runtime_resources.v1` run record written by `themis-run`.
//!
//! This is run evidence, not application output and not build provenance. It
//! contains environment-dependent observations (free memory, sampled peaks,
//! timings) and is never part of an application artifact.

use std::path::Path;

use crate::detect::Detected;
use crate::error::RunnerError;
use crate::policy::{
    allocation_capacity_bytes, overhead_reserve_bytes, Effective, MemoryMetric, Requested,
    DEFAULT_CPU_RATE_PERCENT, FALLBACK_MEMORY, FIXED_THREADS, MAX_JOBS, MAX_TASKS_HARD,
    MAX_THREADS_HARD, MIN_RUNTIME_MEMORY, PERCENT,
};

pub const RECORD_SCHEMA_VERSION: &str = "1.0";
pub const RECORD_KIND: &str = "runtime_resources";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChildFacts {
    pub exit_code: Option<i32>,
    pub signal: Option<i32>,
    /// Peak of the selected watchdog memory metric (legacy `peak_rss_bytes`
    /// field; footprint by default on macOS, resident when rss is selected).
    pub peak_rss_bytes: Option<u64>,
    /// Peak resident size (`ri_resident_size` on macOS, `VmRSS` on Linux).
    pub resident_bytes: Option<u64>,
    /// Peak physical footprint (`ri_phys_footprint` on macOS; `VmRSS` on Linux).
    pub footprint_bytes: Option<u64>,
    pub cpu_us: Option<u64>,
    pub wall_us: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatchdogFacts {
    pub triggered: bool,
    pub kind: &'static str,
    /// Metric the wrapper used for the memory comparison and `observed_bytes`.
    pub memory_metric: MemoryMetric,
    /// Selected-metric sample at trigger (legacy `observed_bytes` field).
    pub observed_bytes: Option<u64>,
    /// Resident and footprint samples at trigger, when available.
    pub resident_bytes: Option<u64>,
    pub footprint_bytes: Option<u64>,
    pub observed_cpu_us: Option<u64>,
}

pub struct RunRecord<'a> {
    pub tool: &'a str,
    pub version: &'a str,
    pub policy: &'a str,
    pub requested: &'a Requested,
    pub effective: &'a Effective,
    pub detected: &'a Detected,
    pub program: String,
    pub argc: usize,
    pub events: &'a [(&'static str, String)],
    pub child: ChildFacts,
    pub watchdog: WatchdogFacts,
    pub exit_status: i32,
    pub code: Option<&'static str>,
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn opt_num(value: Option<u64>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "null".to_string(),
    }
}

fn opt_signed(value: Option<i64>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "null".to_string(),
    }
}

fn requested_number<T: std::fmt::Display>(value: Option<T>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "\"auto\"".to_string(),
    }
}

fn detected_json(detected: &Detected) -> String {
    let load = match detected.load_avg {
        Some([one, five, fifteen]) => format!("[{:.3}, {:.3}, {:.3}]", one, five, fifteen),
        None => "null".to_string(),
    };
    format!(
        "{{\n    \"detection\": {},\n    \"cores_total\": {},\n    \"cores_usable\": {},\n    \"cores_affinity\": {},\n    \"cgroup_cpu_quota_milli\": {},\n    \"total_ram_bytes\": {},\n    \"available_ram_bytes\": {},\n    \"page_size\": {},\n    \"load_avg\": {},\n    \"swap_used_bytes\": {}\n  }}",
        escape(detected.detection),
        detected.cores_total,
        detected.cores_usable,
        opt_num(detected.cores_affinity.map(|value| value as u64)),
        opt_num(detected.cgroup_cpu_quota_milli),
        detected.total_ram_bytes,
        detected.available_ram_bytes,
        detected.page_size,
        load,
        opt_num(detected.swap_used_bytes)
    )
}

/// Render the record as stable, pretty-printed JSON.
pub fn render(record: &RunRecord<'_>) -> String {
    let mut events = String::new();
    for (index, (code, message)) in record.events.iter().enumerate() {
        if index > 0 {
            events.push_str(",\n");
        }
        events.push_str(&format!(
            "    {{\"code\": {}, \"message\": {}}}",
            escape(code),
            escape(message)
        ));
    }
    let requested_metric = match record.requested.memory_metric {
        Some(metric) => escape(metric.as_str()),
        None => "\"auto\"".to_string(),
    };
    let effective_metric = escape(record.effective.memory_metric.as_str());
    let limits = format!(
        "{{\n    \"percent\": {},\n    \"max_jobs\": {},\n    \"max_tasks\": {},\n    \"max_threads\": {},\n    \"fixed_threads\": {},\n    \"min_runtime_memory_bytes\": {},\n    \"fallback_memory_bytes\": {},\n    \"cpu_rate_default_percent\": {},\n    \"overhead_reserve_bytes\": {},\n    \"allocation_capacity_bytes\": {}\n  }}",
        PERCENT,
        MAX_JOBS,
        MAX_TASKS_HARD,
        MAX_THREADS_HARD,
        FIXED_THREADS,
        MIN_RUNTIME_MEMORY,
        FALLBACK_MEMORY,
        DEFAULT_CPU_RATE_PERCENT,
        overhead_reserve_bytes(record.effective.memory_limit_bytes),
        allocation_capacity_bytes(record.effective.memory_limit_bytes)
    );
    format!(
        "{{\n  \"schema_version\": {},\n  \"record_kind\": {},\n  \"tool\": {},\n  \"version\": {},\n  \"policy\": {},\n  \"requested\": {{\n    \"jobs\": {},\n    \"max_tasks\": {},\n    \"max_threads\": {},\n    \"memory_limit_bytes\": {},\n    \"cpu_budget_us\": {},\n    \"cpu_rate_percent\": {},\n    \"memory_metric\": {}\n  }},\n  \"effective\": {{\n    \"jobs\": {},\n    \"max_tasks\": {},\n    \"max_threads\": {},\n    \"memory_limit_bytes\": {},\n    \"cpu_budget_us\": {},\n    \"cpu_rate_percent\": {},\n    \"memory_metric\": {}\n  }},\n  \"detected\": {},\n  \"limits\": {},\n  \"program\": {},\n  \"argc\": {},\n  \"events\": [\n{}\n  ],\n  \"child\": {{\n    \"exit_code\": {},\n    \"signal\": {},\n    \"peak_rss_bytes\": {},\n    \"resident_bytes\": {},\n    \"footprint_bytes\": {},\n    \"cpu_us\": {},\n    \"wall_us\": {}\n  }},\n  \"watchdog\": {{\n    \"triggered\": {},\n    \"kind\": {},\n    \"memory_metric\": {},\n    \"observed_bytes\": {},\n    \"resident_bytes\": {},\n    \"footprint_bytes\": {},\n    \"observed_cpu_us\": {}\n  }},\n  \"result\": {{\n    \"exit_status\": {},\n    \"code\": {}\n  }}\n}}\n",
        escape(RECORD_SCHEMA_VERSION),
        escape(RECORD_KIND),
        escape(record.tool),
        escape(record.version),
        escape(record.policy),
        requested_number(record.requested.jobs),
        requested_number(record.requested.max_tasks),
        requested_number(record.requested.max_threads),
        requested_number(record.requested.memory_limit_bytes),
        requested_number(record.requested.cpu_budget_us),
        requested_number(record.requested.cpu_rate_percent),
        requested_metric,
        record.effective.jobs,
        record.effective.max_tasks,
        record.effective.max_threads,
        record.effective.memory_limit_bytes,
        record.effective.cpu_budget_us,
        record.effective.cpu_rate_percent,
        effective_metric,
        detected_json(record.detected),
        limits,
        escape(&record.program),
        record.argc,
        events,
        opt_signed(record.child.exit_code.map(|value| value as i64)),
        opt_signed(record.child.signal.map(|value| value as i64)),
        opt_num(record.child.peak_rss_bytes),
        opt_num(record.child.resident_bytes),
        opt_num(record.child.footprint_bytes),
        opt_num(record.child.cpu_us),
        record.child.wall_us,
        record.watchdog.triggered,
        escape(record.watchdog.kind),
        escape(record.watchdog.memory_metric.as_str()),
        opt_num(record.watchdog.observed_bytes),
        opt_num(record.watchdog.resident_bytes),
        opt_num(record.watchdog.footprint_bytes),
        opt_num(record.watchdog.observed_cpu_us),
        record.exit_status,
        match record.code {
            Some(code) => escape(code),
            None => "null".to_string(),
        }
    )
}

/// Write a rendered record. `-` writes the JSON to standard error so the
/// application's standard output stays untouched.
pub fn write_record(path: &Path, json: &str) -> Result<(), RunnerError> {
    if path.as_os_str() == "-" {
        use std::io::Write;
        let mut err = std::io::stderr().lock();
        err.write_all(json.as_bytes())
            .and_then(|_| err.flush())
            .map_err(|error| {
                RunnerError::new(
                    "RES-E-IO",
                    format!("cannot write the resource record to stderr: {}", error),
                    crate::error::EXIT_IO,
                )
            })
    } else {
        std::fs::write(path, json).map_err(|error| {
            RunnerError::new(
                "RES-E-IO",
                format!(
                    "cannot write the resource record {}: {}",
                    path.display(),
                    error
                ),
                crate::error::EXIT_IO,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_stable_fields_and_escapes_strings() {
        let detected = Detected::synthetic(8, 6, 16 * 1024 * 1024 * 1024, 10 * 1024 * 1024 * 1024);
        let requested = Requested {
            jobs: Some(4),
            memory_limit_bytes: Some(1024 * 1024 * 1024),
            memory_metric: Some(MemoryMetric::Rss),
            ..Requested::default()
        };
        let effective = Effective {
            jobs: 4,
            max_tasks: 16,
            max_threads: 6,
            memory_limit_bytes: 1024 * 1024 * 1024,
            cpu_budget_us: 0,
            cpu_rate_percent: 85,
            memory_metric: MemoryMetric::Rss,
        };
        let events = vec![("RES-W-MEMORY-CLAMPED", "clamped \"message\"".to_string())];
        let record = RunRecord {
            tool: "themis-run",
            version: "0.0.1",
            policy: "explicit",
            requested: &requested,
            effective: &effective,
            detected: &detected,
            program: "prog".to_string(),
            argc: 2,
            events: &events,
            child: ChildFacts {
                exit_code: Some(0),
                signal: None,
                peak_rss_bytes: Some(1000),
                resident_bytes: Some(1000),
                footprint_bytes: Some(2500),
                cpu_us: Some(2000),
                wall_us: 3000,
            },
            watchdog: WatchdogFacts {
                memory_metric: MemoryMetric::Rss,
                ..WatchdogFacts::default()
            },
            exit_status: 0,
            code: None,
        };
        let json = render(&record);
        assert!(json.contains("\"record_kind\": \"runtime_resources\""));
        assert!(json.contains("\"schema_version\": \"1.0\""));
        assert!(json.contains("\"jobs\": 4"));
        assert!(json.contains("\"memory_limit_bytes\": 1073741824"));
        assert!(json.contains("\"memory_metric\": \"rss\""), "{}", json);
        assert!(json.contains("\"resident_bytes\": 1000"), "{}", json);
        assert!(json.contains("\"footprint_bytes\": 2500"), "{}", json);
        assert!(json.contains("clamped \\\"message\\\""));
        assert!(json.contains("\"exit_status\": 0"));
        assert!(!json.contains("not valid"));
    }
}

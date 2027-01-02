// SPDX-License-Identifier: Apache-2.0

//! Errors of the runtime resource manager and the `themis-run` wrapper.
//!
//! Codes are the resource family shared with `docs/design/runtime-resource-manager.md`.
//! Usage and configuration validation errors exit 2; resource refusals and
//! watchdog failures use the dedicated runtime resource statuses (70 memory,
//! 71 CPU, 72 task/thread admission, 73 host-memory preflight) or 1 for
//! runner I/O failures.

/// A finite resource status: the runtime's own fail-fast exits and the
/// wrapper's watchdog use the same values so a wrapper does not need to parse
/// the diagnostic to know what happened.
pub const EXIT_MEMORY_QUOTA: i32 = 70;
pub const EXIT_CPU_BUDGET: i32 = 71;
pub const EXIT_TASK_LIMIT: i32 = 72;
/// The host-memory preflight (`--memory-preflight refuse`) declined to launch
/// the child because the host's available memory or swap headroom was unsafe.
/// Dedicated so a preflight refusal is never confused with a child that was
/// killed or failed fast for memory (70).
pub const EXIT_HOST_MEMORY: i32 = 73;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_IO: i32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunnerError {
    pub code: &'static str,
    pub message: String,
    pub exit_code: i32,
}

impl RunnerError {
    pub fn new(code: &'static str, message: impl Into<String>, exit_code: i32) -> RunnerError {
        RunnerError {
            code,
            message: message.into(),
            exit_code,
        }
    }

    pub fn usage(code: &'static str, message: impl Into<String>) -> RunnerError {
        RunnerError::new(code, message, EXIT_USAGE)
    }

    pub fn memory_quota(message: impl Into<String>) -> RunnerError {
        RunnerError::new("RES-E-MEMORY-QUOTA", message, EXIT_MEMORY_QUOTA)
    }

    pub fn cpu_budget(message: impl Into<String>) -> RunnerError {
        RunnerError::new("RES-E-CPU-BUDGET", message, EXIT_CPU_BUDGET)
    }

    pub fn host_memory(message: impl Into<String>) -> RunnerError {
        RunnerError::new("RES-E-HOST-MEMORY", message, EXIT_HOST_MEMORY)
    }

    pub fn rendered(&self) -> String {
        format!("{}: {}", self.code, self.message)
    }
}

impl std::fmt::Display for RunnerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RunnerError {}

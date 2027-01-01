// SPDX-License-Identifier: Apache-2.0
//! Process-isolated native executable bridge (`kind: "exec"` exports).
//!
//! An `exec` export names an absolute host executable configured by the node
//! operator. The runtime spawns it directly (no shell), with null standard
//! input, output and error, and treats the process exit status as the integer
//! result. This mirrors the `themis-runtime` executable bridge of
//! THEMIS-REVEVO-001: a Themis executable produced by `themis-build`
//! executable mode carries the nullary `themis_main () -> i64` entry point,
//! the OS exposes the result as the exit status (0 to 255 on Unix), and a
//! process terminated without an exit status is an error.
//!
//! The adapter is a declared subprocess boundary, not an in-process loader:
//! the crate is `#![forbid(unsafe_code)]` and std-only and never loads native
//! code into its own address space. The child is a separate failure domain.
//! The invocation deadline and the cancellation flag are applied by polling
//! `try_wait` with an adaptive interval: 1 ms for the first few checks after
//! spawn, then the steady 5 ms bound. On cancellation or deadline expiry the
//! runtime kills and reaps the child before returning `DIST-ERR-CANCELLED` or
//! `DIST-ERR-TIMEOUT`. The runtime does not verify that the executable was
//! produced by the Themis toolchain; the node operator's configuration owns
//! that trust decision.
//!
//! Executable path validation (absolute, regular file, executable bit) happens
//! once at node configuration load, and the validated path is retained in the
//! config. The path is not canonicalized and no resolved symlink target or
//! metadata is cached for dispatch: every spawn resolves the current path
//! through the OS, so replacing a symlink target or removing/chmodding the file
//! after load is observed at spawn (and reported as `DIST-ERR-EXEC`). This
//! keeps the load-time cache bounded and avoids a stale-path/TOCTOU regression.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use themis_tir::Value;

/// Steady-state poll interval of the child-exit check.
pub const EXEC_POLL_MS: u64 = 5;
/// Fast poll interval used for the first checks after spawn.
pub const EXEC_POLL_FAST_MS: u64 = 1;
/// Number of initial child-exit checks (performed at the fast interval).
pub const EXEC_POLL_FAST_CHECKS: u32 = 4;

/// Interval to sleep after the child-exit check at `poll_index`.
fn poll_interval_ms(poll_index: u32) -> u64 {
    if poll_index < EXEC_POLL_FAST_CHECKS {
        EXEC_POLL_FAST_MS
    } else {
        EXEC_POLL_MS
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    Cancelled,
    TimedOut,
    Failed(String),
}

fn io_reason(error: &std::io::Error) -> &'static str {
    match error.kind() {
        std::io::ErrorKind::NotFound => "executable not found",
        std::io::ErrorKind::PermissionDenied => "permission denied",
        std::io::ErrorKind::Interrupted => "interrupted",
        _ => "I/O error",
    }
}

fn stop_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Run one executable and map its exit status to the integer result.
///
/// The child is observed in this order at each poll: cancellation flag, child
/// exit, invocation deadline. A child that has already terminated reports its
/// exit status; a still-running child is killed on cancellation or at the
/// deadline. The sleep between polls is 1 ms for the first few checks and the
/// steady 5 ms bound afterwards, clamped to the remaining deadline. A process
/// terminated by a signal has no exit status and is `ExecError::Failed`.
pub fn run_executable(
    path: &Path,
    deadline: Instant,
    cancel: &Arc<AtomicBool>,
) -> std::result::Result<Value, ExecError> {
    let mut child = Command::new(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| ExecError::Failed(format!("spawn failed: {}", io_reason(&error))))?;
    let mut poll_index: u32 = 0;
    loop {
        if cancel.load(Ordering::SeqCst) {
            stop_child(&mut child);
            return Err(ExecError::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                return match status.code() {
                    Some(code) => Ok(Value::Int(i64::from(code))),
                    None => Err(ExecError::Failed(
                        "terminated without an exit status".to_string(),
                    )),
                }
            }
            Ok(None) => {}
            Err(error) => {
                stop_child(&mut child);
                return Err(ExecError::Failed(format!(
                    "wait failed: {}",
                    io_reason(&error)
                )));
            }
        }
        if Instant::now() >= deadline {
            stop_child(&mut child);
            return Err(ExecError::TimedOut);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        let interval = Duration::from_millis(poll_interval_ms(poll_index));
        poll_index = poll_index.saturating_add(1);
        let wait = remaining.min(interval).max(Duration::from_millis(1));
        thread::sleep(wait);
    }
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn script(tag: &str, body: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "themis-dist-exec-test-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("probe.sh");
        fs::write(&path, format!("#!/bin/sh\n{}\n", body)).unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).unwrap();
        path
    }

    #[test]
    fn exit_status_is_the_integer_result() {
        let path = script("exit", "exit 7");
        let cancel = Arc::new(AtomicBool::new(false));
        let result =
            run_executable(&path, Instant::now() + Duration::from_secs(5), &cancel).unwrap();
        assert_eq!(result, Value::Int(7));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn poll_schedule_starts_fast_then_backs_off_to_the_bound() {
        for index in 0..EXEC_POLL_FAST_CHECKS {
            assert_eq!(
                poll_interval_ms(index),
                EXEC_POLL_FAST_MS,
                "index {}",
                index
            );
        }
        assert_eq!(poll_interval_ms(EXEC_POLL_FAST_CHECKS), EXEC_POLL_MS);
        assert_eq!(poll_interval_ms(EXEC_POLL_FAST_CHECKS + 1), EXEC_POLL_MS);
        assert_eq!(poll_interval_ms(u32::MAX), EXEC_POLL_MS);
    }

    #[test]
    fn immediate_exit_returns_its_status() {
        // The poll schedule itself is asserted deterministically by
        // `poll_schedule_starts_fast_then_backs_off_to_the_bound`; timing is
        // measured by tests/distributed/measure_exec_bridge.py, not asserted
        // with a wall-clock threshold in unit tests.
        let path = script("immediate", "exit 9");
        let cancel = Arc::new(AtomicBool::new(false));
        let result =
            run_executable(&path, Instant::now() + Duration::from_secs(5), &cancel).unwrap();
        assert_eq!(result, Value::Int(9));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_executable_is_a_deterministic_failure() {
        let path = Path::new("/nonexistent/themis-dist-probe");
        let cancel = Arc::new(AtomicBool::new(false));
        let error =
            run_executable(path, Instant::now() + Duration::from_secs(5), &cancel).unwrap_err();
        assert_eq!(
            error,
            ExecError::Failed("spawn failed: executable not found".to_string())
        );
    }

    #[test]
    fn timeout_and_cancel_kill_the_child() {
        let path = script("slow", "sleep 5\nexit 0");
        let cancel = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        let error =
            run_executable(&path, Instant::now() + Duration::from_millis(80), &cancel).unwrap_err();
        assert_eq!(error, ExecError::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(2));

        let flag = Arc::new(AtomicBool::new(true));
        let error =
            run_executable(&path, Instant::now() + Duration::from_secs(5), &flag).unwrap_err();
        assert_eq!(error, ExecError::Cancelled);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}

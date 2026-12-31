//! Worker process management and transport abstraction.
//!
//! The external supervisor talks to a worker process over newline-delimited
//! JSON on the worker's stdin/stdout. Fault injection uses only std:
//! `std::process::Child::kill()` sends SIGKILL on Unix.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// Parameters handed to the launcher each time a worker is (re)started.
#[derive(Debug, Clone)]
pub struct WorkerLaunch {
    pub generation: String,
    pub checkpoint: String,
    pub durable_dir: PathBuf,
}

pub trait WorkerTransport {
    fn pid(&self) -> u32;
    /// Sends one protocol line and waits up to `timeout_ms` for one reply
    /// line. Returns `None` on timeout, EOF or a broken pipe.
    fn request(&mut self, line: &str, timeout_ms: u64) -> Option<String>;
    /// Returns `Some(exit_code)` when the process has already exited.
    fn try_exit(&mut self) -> Option<i32>;
    /// Sends SIGKILL and reaps the process.
    fn kill(&mut self);
    /// Waits up to `timeout_ms` for a natural exit.
    fn wait_exit(&mut self, timeout_ms: u64) -> bool;
}

pub trait WorkerLauncher {
    fn spawn(&mut self, launch: &WorkerLaunch) -> std::io::Result<Box<dyn WorkerTransport>>;
}

/// Spawns a real child process from a program path plus argument template.
/// Placeholders `{generation}`, `{checkpoint}` and `{durable_dir}` are
/// substituted from the `WorkerLaunch`.
pub struct ProcessLauncher {
    pub program: PathBuf,
    pub args: Vec<String>,
}

impl ProcessLauncher {
    pub fn new(program: PathBuf, args: Vec<String>) -> ProcessLauncher {
        ProcessLauncher { program, args }
    }

    fn expand(&self, arg: &str, launch: &WorkerLaunch) -> String {
        arg.replace("{generation}", &launch.generation)
            .replace("{checkpoint}", &launch.checkpoint)
            .replace("{durable_dir}", &launch.durable_dir.to_string_lossy())
    }
}

impl WorkerLauncher for ProcessLauncher {
    fn spawn(&mut self, launch: &WorkerLaunch) -> std::io::Result<Box<dyn WorkerTransport>> {
        let args: Vec<String> = self.args.iter().map(|a| self.expand(a, launch)).collect();
        let worker = ProcessWorker::spawn(&self.program, &args)?;
        Ok(Box::new(worker))
    }
}

pub struct ProcessWorker {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
}

impl ProcessWorker {
    pub fn spawn(program: &std::path::Path, args: &[String]) -> std::io::Result<ProcessWorker> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| std::io::Error::other("worker stdin unavailable"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("worker stdout unavailable"))?;
        let (tx, rx) = mpsc::channel::<String>();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(ProcessWorker { child, stdin, rx })
    }
}

impl WorkerTransport for ProcessWorker {
    fn pid(&self) -> u32 {
        self.child.id()
    }

    fn request(&mut self, line: &str, timeout_ms: u64) -> Option<String> {
        if self.stdin.write_all(line.as_bytes()).is_err() {
            return None;
        }
        if self.stdin.write_all(b"\n").is_err() || self.stdin.flush().is_err() {
            return None;
        }
        match self
            .rx
            .recv_timeout(Duration::from_millis(timeout_ms.max(1)))
        {
            Ok(line) => Some(line),
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => None,
        }
    }

    fn try_exit(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(status.code().unwrap_or(-1)),
            Ok(None) => None,
            Err(_) => Some(-1),
        }
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn wait_exit(&mut self, timeout_ms: u64) -> bool {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        loop {
            if self.try_exit().is_some() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

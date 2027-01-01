// SPDX-License-Identifier: Apache-2.0

//! Run report types and JSON/text rendering for `themis-post-run`.
//!
//! The report is the conformance surface of the post-V1 runtime: apart from
//! the program result it records the runtime's own evidence that the
//! interpreter performed real handler dispatch/replay and real detached-task
//! thread execution (thread identity, start/finish timestamps, join state and
//! handler counters).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use themis_parser::{Json, Span};

use crate::value::Value;

pub const REPORT_SCHEMA_VERSION: &str = "0.1.0";

/// Declared runtime limits. Every bound below is enforced during execution and
/// reported in the run report so a run is reproducible against a declared
/// budget rather than against unbounded resources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Per-thread execution step budget (one step per evaluated expression or
    /// executed statement). Replay re-executes the handled body, and every
    /// re-execution spends steps from the same budget.
    pub max_steps: u64,
    /// Maximum number of detached tasks a single run may spawn in total.
    pub max_tasks: u64,
    /// Maximum interpreter call depth per thread.
    pub max_call_depth: usize,
    /// Maximum number of dynamically nested handler frames per thread.
    pub max_handler_depth: usize,
    /// Maximum number of operation entries recorded in one handler frame's
    /// trace (across all resumptions of that frame).
    pub max_trace: usize,
    /// Maximum number of `resume` executions in one run (all threads).
    pub max_resumes: u64,
    /// Maximum argument accepted by the `sleep_ms` builtin.
    pub max_sleep_ms: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_steps: 5_000_000,
            max_tasks: 64,
            max_call_depth: 256,
            max_handler_depth: 64,
            max_trace: 100_000,
            max_resumes: 65_536,
            max_sleep_ms: 10_000,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub limits: Limits,
    /// Entry function name; defaults to `main`.
    pub entry: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            limits: Limits::default(),
            entry: "main".to_string(),
        }
    }
}

/// A runtime or validation error with a stable `POST-RUN-*` code.
#[derive(Clone, Debug)]
pub struct RunError {
    pub code: &'static str,
    pub message: String,
    pub span: Option<Span>,
    pub panic_class: Option<String>,
}

impl RunError {
    pub fn new(code: &'static str, message: impl Into<String>) -> RunError {
        RunError {
            code,
            message: message.into(),
            span: None,
            panic_class: None,
        }
    }

    pub fn at(code: &'static str, message: impl Into<String>, span: &Span) -> RunError {
        RunError {
            code,
            message: message.into(),
            span: Some(span.clone()),
            panic_class: None,
        }
    }

    pub fn with_panic_class(mut self, class: &str) -> RunError {
        self.panic_class = Some(class.to_string());
        self
    }
}

/// Atomic handler/task counters shared by every thread of one run.
#[derive(Default, Debug)]
pub struct SharedStats {
    pub steps: AtomicU64,
    pub tasks_spawned: AtomicU64,
    pub tasks_joined: AtomicU64,
    pub handler_frames: AtomicU64,
    pub handler_dispatches: AtomicU64,
    pub handler_aborts: AtomicU64,
    pub resumes: AtomicU64,
    pub replay_runs: AtomicU64,
    pub replay_recorded_returns: AtomicU64,
    pub task_joins_called: AtomicU64,
}

impl SharedStats {
    pub fn snapshot(&self) -> Stats {
        Stats {
            steps: self.steps.load(Ordering::SeqCst),
            tasks_spawned: self.tasks_spawned.load(Ordering::SeqCst),
            tasks_joined: self.tasks_joined.load(Ordering::SeqCst),
            handler_frames: self.handler_frames.load(Ordering::SeqCst),
            handler_dispatches: self.handler_dispatches.load(Ordering::SeqCst),
            handler_aborts: self.handler_aborts.load(Ordering::SeqCst),
            resumes: self.resumes.load(Ordering::SeqCst),
            replay_runs: self.replay_runs.load(Ordering::SeqCst),
            replay_recorded_returns: self.replay_recorded_returns.load(Ordering::SeqCst),
            task_joins_called: self.task_joins_called.load(Ordering::SeqCst),
        }
    }

    pub fn inc(counter: &AtomicU64) {
        counter.fetch_add(1, Ordering::SeqCst);
    }
}

/// Snapshot of the handler/task evidence counters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub steps: u64,
    pub tasks_spawned: u64,
    pub tasks_joined: u64,
    pub handler_frames: u64,
    pub handler_dispatches: u64,
    pub handler_aborts: u64,
    pub resumes: u64,
    pub replay_runs: u64,
    pub replay_recorded_returns: u64,
    pub task_joins_called: u64,
}

impl Stats {
    pub fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("steps".into(), Json::Num(self.steps.to_string())),
            (
                "tasks_spawned".into(),
                Json::Num(self.tasks_spawned.to_string()),
            ),
            (
                "tasks_joined".into(),
                Json::Num(self.tasks_joined.to_string()),
            ),
            (
                "handler_frames".into(),
                Json::Num(self.handler_frames.to_string()),
            ),
            (
                "handler_dispatches".into(),
                Json::Num(self.handler_dispatches.to_string()),
            ),
            (
                "handler_aborts".into(),
                Json::Num(self.handler_aborts.to_string()),
            ),
            ("resumes".into(), Json::Num(self.resumes.to_string())),
            (
                "replay_runs".into(),
                Json::Num(self.replay_runs.to_string()),
            ),
            (
                "replay_recorded_returns".into(),
                Json::Num(self.replay_recorded_returns.to_string()),
            ),
            (
                "task_joins_called".into(),
                Json::Num(self.task_joins_called.to_string()),
            ),
        ])
    }
}

impl Limits {
    pub fn to_json(&self) -> Json {
        Json::Obj(vec![
            ("max_steps".into(), Json::Num(self.max_steps.to_string())),
            ("max_tasks".into(), Json::Num(self.max_tasks.to_string())),
            (
                "max_call_depth".into(),
                Json::Num(self.max_call_depth.to_string()),
            ),
            (
                "max_handler_depth".into(),
                Json::Num(self.max_handler_depth.to_string()),
            ),
            ("max_trace".into(), Json::Num(self.max_trace.to_string())),
            (
                "max_resumes".into(),
                Json::Num(self.max_resumes.to_string()),
            ),
            (
                "max_sleep_ms".into(),
                Json::Num(self.max_sleep_ms.to_string()),
            ),
        ])
    }
}

/// One detached task's recorded lifecycle.
#[derive(Clone, Debug)]
pub struct TaskSnapshot {
    pub seq: u64,
    pub name: String,
    pub parent: String,
    /// Runtime-assigned logical thread id (main is 1, spawned threads follow).
    pub logical_thread: u64,
    /// Real OS thread identity from `std::thread::ThreadId`'s `Debug` form.
    pub thread: String,
    pub state: String,
    pub result: Option<Value>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub joined: bool,
    /// Microseconds since run start when the task body began / finished.
    pub started_us: u64,
    pub finished_us: u64,
}

impl TaskSnapshot {
    pub fn to_json(&self) -> Json {
        let mut entries = vec![
            ("seq".to_string(), Json::Num(self.seq.to_string())),
            ("name".to_string(), Json::Str(self.name.clone())),
            ("parent".to_string(), Json::Str(self.parent.clone())),
            (
                "logical_thread".to_string(),
                Json::Num(self.logical_thread.to_string()),
            ),
            ("thread".to_string(), Json::Str(self.thread.clone())),
            ("state".to_string(), Json::Str(self.state.clone())),
            ("joined".to_string(), Json::Bool(self.joined)),
            (
                "started_us".to_string(),
                Json::Num(self.started_us.to_string()),
            ),
            (
                "finished_us".to_string(),
                Json::Num(self.finished_us.to_string()),
            ),
        ];
        entries.push((
            "result".to_string(),
            match &self.result {
                Some(v) => v.to_json(),
                None => Json::Null,
            },
        ));
        entries.push((
            "error".to_string(),
            match (&self.error_code, &self.error_message) {
                (Some(code), Some(message)) => Json::Obj(vec![
                    ("code".into(), Json::Str(code.clone())),
                    ("message".into(), Json::Str(message.clone())),
                ]),
                _ => Json::Null,
            },
        ));
        Json::Obj(entries)
    }
}

/// The complete result of one `themis-post-run` invocation.
#[derive(Clone, Debug)]
pub struct RunReport {
    pub ok: bool,
    pub phase: String,
    pub module_name: Option<String>,
    pub module_id: Option<String>,
    pub entry: String,
    pub result: Option<Value>,
    pub error: Option<RunError>,
    pub parse_diagnostics: Vec<Json>,
    pub tasks: Vec<TaskSnapshot>,
    pub main_thread: String,
    pub stats: Stats,
    pub elapsed_us: u64,
    pub limits: Limits,
}

impl RunReport {
    pub fn error_message(&self) -> Option<String> {
        self.error.as_ref().map(|error| error.message.clone())
    }

    pub fn diagnostics_json(&self) -> Vec<Json> {
        self.error
            .iter()
            .map(|error| {
                let mut entries = vec![
                    ("code".to_string(), Json::Str(error.code.to_string())),
                    ("message".to_string(), Json::Str(error.message.clone())),
                    ("phase".to_string(), Json::Str(self.phase.clone())),
                ];
                if let Some(span) = &error.span {
                    entries.push(("span".to_string(), span_to_json(span)));
                }
                if let Some(class) = &error.panic_class {
                    entries.push(("panic_class".to_string(), Json::Str(class.clone())));
                }
                Json::Obj(entries)
            })
            .collect()
    }

    pub fn to_json(&self) -> Json {
        let error_json = match &self.error {
            Some(error) => {
                let mut entries = vec![
                    ("code".to_string(), Json::Str(error.code.to_string())),
                    ("message".to_string(), Json::Str(error.message.clone())),
                ];
                if let Some(span) = &error.span {
                    entries.push(("span".to_string(), span_to_json(span)));
                }
                if let Some(class) = &error.panic_class {
                    entries.push(("panic_class".to_string(), Json::Str(class.clone())));
                }
                Json::Obj(entries)
            }
            None => Json::Null,
        };
        let module_json = match (&self.module_name, &self.module_id) {
            (Some(name), Some(id)) => Json::Obj(vec![
                ("name".into(), Json::Str(name.clone())),
                ("id".into(), Json::Str(id.clone())),
            ]),
            _ => Json::Null,
        };
        Json::Obj(vec![
            ("ok".into(), Json::Bool(self.ok)),
            ("phase".into(), Json::Str(self.phase.clone())),
            (
                "schema_version".into(),
                Json::Str(REPORT_SCHEMA_VERSION.to_string()),
            ),
            ("runtime".into(), Json::Str("themis-post-run".to_string())),
            ("module".into(), module_json),
            ("entry".into(), Json::Str(self.entry.clone())),
            (
                "result".into(),
                match &self.result {
                    Some(value) => value.to_json(),
                    None => Json::Null,
                },
            ),
            ("error".into(), error_json),
            ("diagnostics".into(), Json::Arr(self.diagnostics_json())),
            (
                "parse_diagnostics".into(),
                Json::Arr(self.parse_diagnostics.clone()),
            ),
            ("main_thread".into(), Json::Str(self.main_thread.clone())),
            (
                "tasks".into(),
                Json::Arr(self.tasks.iter().map(TaskSnapshot::to_json).collect()),
            ),
            ("stats".into(), self.stats.to_json()),
            ("limits".into(), self.limits.to_json()),
            ("elapsed_us".into(), Json::Num(self.elapsed_us.to_string())),
        ])
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        if self.ok {
            out.push_str(&format!(
                "ok {}",
                self.result
                    .as_ref()
                    .map(Value::display)
                    .unwrap_or_else(|| "unit".to_string())
            ));
        } else if let Some(error) = &self.error {
            out.push_str(&format!("error {}: {}", error.code, error.message));
            if let Some(span) = &error.span {
                out.push_str(&format!(
                    " ({}:{}:{})",
                    span.file, span.start_line, span.start_col
                ));
            }
        } else {
            out.push_str("error: parse failed");
            for diagnostic in &self.parse_diagnostics {
                out.push('\n');
                out.push_str(&themis_parser::stringify_json(diagnostic));
            }
        }
        out.push_str(&format!(
            "\ntasks spawned={} joined={} | handlers frames={} dispatches={} resumes={} replays={}",
            self.stats.tasks_spawned,
            self.stats.tasks_joined,
            self.stats.handler_frames,
            self.stats.handler_dispatches,
            self.stats.resumes,
            self.stats.replay_runs
        ));
        out
    }
}

pub fn span_to_json(span: &Span) -> Json {
    Json::Obj(vec![
        ("file".into(), Json::Str(span.file.clone())),
        ("start_byte".into(), Json::Num(span.start_byte.to_string())),
        ("end_byte".into(), Json::Num(span.end_byte.to_string())),
        ("start_line".into(), Json::Num(span.start_line.to_string())),
        ("start_col".into(), Json::Num(span.start_col.to_string())),
        ("end_line".into(), Json::Num(span.end_line.to_string())),
        ("end_col".into(), Json::Num(span.end_col.to_string())),
    ])
}

/// Format a run start-relative timestamp in microseconds.
pub fn micros_since(start: Instant) -> u64 {
    start.elapsed().as_micros().min(u128::from(u64::MAX)) as u64
}

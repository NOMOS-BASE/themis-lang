// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-post` — the post-V1 runtime for user-defined effect handlers and
//! detached tasks.
//!
//! The crate consumes the extended `themis-parser` AST and executes a declared
//! pure/structured subset of Themis:
//!
//! - module-level `fn` items (plus exported functions), `let`, `let mut`,
//!   assignment, `ret`, expression statements and `detached task NAME do ... end`;
//! - expressions over `Int`, `Bool`, `Text`, `Unit`, tuples, function values,
//!   calls, `if`, `match` over literal/wildcard/identifier patterns, checked
//!   integer arithmetic, and the post-V1 `effect` / `perform` / `handler` /
//!   `resume` forms;
//! - the runtime builtins `join_tasks()`, `sleep_ms(Int)`, `thread_id()` and
//!   `yield_now()`.
//!
//! Anything outside that subset is reported with `POST-RUN-UNSUPPORTED` when
//! execution reaches it; nothing is silently approximated. The post-V1 static
//! semantics (typing, IFC, refinement, specialization) live in `themis-typeck`,
//! whose checks for the effect/handler/detached forms are conservative and
//! partial; the runtime does not call the typechecker and does not require a
//! module to be `themis-check`-clean. This interpreter validates effect
//! declarations and handler shape, checks dynamic types, enforces block-scope
//! and Unit-task-return rules that match the static tier, and enforces the
//! replay-purity precondition required by its handler implementation.
//!
//! See `docs/design/post-v1-runtime-semantics.md` for the design and declared
//! limitations.

pub mod report;
pub mod resource;
pub mod value;

mod eval;
mod syntax;

pub use report::{
    Limits, Options, RunError, RunReport, Stats, TaskSnapshot, REPORT_SCHEMA_VERSION,
};
pub use value::Value;

use themis_parser::Module;

/// Run an already parsed module through the runtime.
pub fn run_module(module: &Module, options: &Options) -> RunReport {
    eval::run_module(module, options)
}

/// Parse `source` with `themis-parser` and, when parsing succeeds, run it.
pub fn run_source(source: &str, options: &Options, file: &str) -> RunReport {
    eval::run_source(source, options, file)
}

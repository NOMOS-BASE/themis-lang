#![forbid(unsafe_code)]

//! `themis-supervisor`: external supervisor process for the Themis runtime
//! evolution profile (THEMIS-REVEVO-001, DR-ARCH-D13 / D-29 / D-30, Stage F).
//!
//! The supervisor is a process external to the runtime it supervises and has
//! a separate failure domain from the worker it manages. It:
//!
//! - spawns and supervises a worker process over a newline-delimited JSON
//!   protocol (health probe request/response plus control ops
//!   `replace`, `rollback`, `health`, `shutdown`, `status`);
//! - applies a policy-declared restart policy with bounded exponential
//!   backoff and max-attempt fail-closed escalation;
//! - retains generation archives for rollback under the durable directory and
//!   verifies them fail-closed before a rollback;
//! - persists durable metadata, evidence and pending-replacement state so that
//!   both worker SIGKILL and supervisor SIGKILL recover with no lost commit;
//! - writes a `themis.runtime_evidence.v1` record (`--evidence-out`).
//!
//! Rollback limitation: rollback restores the previous process generation and
//! the reverse-migrated durable state only. Side effects external to the
//! worker process are NOT rolled back; the `themis.deployment_record.v1`
//! record must declare the side-effect classes and document the limitation,
//! and rollback fails closed with `REVO-ERR-DEPLOYMENT` when it does not.
//!
//! The worker is a separate binary speaking the protocol (the crate ships the
//! stub `themis-supervisor-stub` for tests and probes). The F1 runtime host
//! plugs into the same protocol through a stub adapter until it is
//! integrated. Rust std-only: no external crates, no `unsafe`, no libc.

pub mod archive;
pub mod error;
pub mod json;
pub mod policy;
pub mod protocol;
pub mod records;
pub mod sha256;
pub mod state;
pub mod supervisor;
pub mod worker;

pub use error::{codes, Result, SupervisorError};
pub use policy::{Escalation, FailureCondition, RestartPolicy};
pub use records::{ArchiveSpec, DeploymentRecord, HashRecord, RuntimeEvidence, SupervisorState};
pub use supervisor::{Clock, ManualClock, RecoveryOutcome, Supervisor, SupervisorConfig, Timing};
pub use worker::{ProcessLauncher, WorkerLaunch, WorkerLauncher, WorkerTransport};

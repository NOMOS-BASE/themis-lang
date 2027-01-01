// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Distributed runtime node and remote dispatch protocol for Themis Lang.
//!
//! This crate implements the post-V1 deferred capability "distributed runtime"
//! as loopback HTTP/1.1 nodes and a dispatch client. It adds:
//!
//! - a node server (`themis-dist serve`) that loads a closed
//!   `themis.dist_node_config.v1` file of exports, typed parameters,
//!   capability policies and a capability grant table;
//! - a remote dispatch protocol (`/v1/dispatch`, `/v1/cancel`, `/v1/exports`,
//!   `/v1/health`, `/v1/shutdown`) with closed `themis.dist_*` records;
//! - capability and authority checks: allowlisted callers, caller-bound
//!   capability tokens, class and rights policy satisfaction, audited
//!   non-attenuable root grants and subset-only attenuation;
//! - deterministic failures: stable `DIST-ERR-*` codes, a checked expression
//!   evaluator, an invocation deadline (`DIST-ERR-TIMEOUT`) and a cooperative
//!   cancellation flag (`DIST-ERR-CANCELLED`) observed at every step and
//!   during `sleep`;
//! - a CLI (`call`, `cluster`, `cancel`, `health`, `exports`, `shutdown`,
//!   `check-config`) and deterministic client-side cluster routing.
//!
//! The crate is std-only (plus the in-repository `themis-tir` path dependency
//! for the JSON value model, canonical JSON and SHA-256), forbids unsafe code
//! and binds and dials loopback addresses only. See
//! `spec/distributed/themis-distributed-runtime.md` for the normative
//! contract.

pub mod cli;
pub mod client;
pub mod config;
pub mod error;
pub mod eval;
pub mod exec;
pub mod http;
pub mod json;
pub mod protocol;
pub mod resource;
pub mod server;

pub use client::DistClient;
pub use error::{DistError, Result};

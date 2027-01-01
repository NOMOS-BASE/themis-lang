// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Remote content-addressed package registry for Themis Lang packages.
//!
//! This crate implements the post-V1 deferred capability "remote package
//! registry" as a loopback HTTP/1.1 server and client. It reuses the package
//! manifest, digest record, content hash and yank index semantics of
//! `themis-pkg` (THEMIS-PKG-001) and adds:
//!
//! - content-addressed package blobs keyed by the SHA-256 digest of their
//!   canonical JSON bytes, with a content hash computed under the
//!   THEMIS-PKG-001 content hash rule;
//! - publish, fetch, verify, yank, list, info, health and shutdown commands;
//! - deterministic `REG-ERR-*` error codes and a closed record set;
//! - a token gate for mutations and an optional read-only mode.
//!
//! The crate is std-only (plus the in-repository `themis-tir` and `themis-pkg`
//! path dependencies), forbids unsafe code and binds loopback addresses only.
//! See `spec/registry/themis-registry.md` for the normative contract.

pub mod blob;
pub mod cli;
pub mod client;
pub mod digest;
pub mod error;
pub mod http;
pub mod index;
pub mod json;
pub mod records;
pub mod server;
pub mod store;

pub use blob::PackageBlob;
pub use error::{RegistryError, Result};
pub use store::{PublishOutcome, RegistryStore, YankOutcome};

// SPDX-License-Identifier: Apache-2.0
#![deny(unsafe_op_in_unsafe_fn)]

//! Runtime resource manager for executed Themis programs and the `themis-run`
//! wrapper.
//!
//! The crate is std-only. `detect` probes hardware and free capacity (macOS
//! Apple Silicon via sysctl/host_statistics64/getloadavg, Linux via
//! `/proc`/cgroup v1/v2); `policy` is a pure function implementing the owner
//! default `jobs = min(usable cores, floor(85% total online cores))` and
//! `memory = min(available RAM, floor(85% total RAM))` with the runtime
//! minimums and clamps; `env` is the `THEMIS_RESOURCE_*` contract between the
//! wrapper and the runtime; `flags`/`config` parse user limits; `sys` confines
//! the small amount of Unix FFI used for signal forwarding and watchdog
//! sampling. `host_memory` takes a fresh host-memory sample (macOS
//! `sysctl`/`host_statistics64`/`vm.swapusage`, Linux `/proc/meminfo`) and
//! `preflight` turns it into the launch-time `--memory-preflight` decision
//! (default off; `warn`; `refuse`) that guards against launching a large child
//! on a host that is already short of free memory or swap.
//!
//! The design is `docs/design/runtime-resource-manager.md`. Enforcement inside
//! the native host runtime (memory quota accounting, explicit allocator error
//! paths, implicit fail-fast) is a later step that requires the host-runtime
//! changes described there; this crate computes and exports the policy now.

pub mod compiler_resource;
pub mod config;
pub mod detect;
pub mod env;
pub mod error;
pub mod flags;
pub mod host_memory;
pub mod policy;
pub mod preflight;
pub mod record;
pub mod run;
pub mod runtime_contract;
pub mod sys;

pub use detect::Detected;
pub use error::RunnerError;
pub use policy::{compute, Effective, Requested};

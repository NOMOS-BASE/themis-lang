#![forbid(unsafe_code)]

//! `themis-policy`: fail-closed promotion policy engine for THEMIS-POLICY-001.
//!
//! The crate is separate from the compiler and the translator. It consumes the
//! policy record, the evaluation input bundle, the TCB manifest and optional
//! recognized-profile declarations, validates the policy against the floor
//! table (no weakening), evaluates the default V1 rule set and emits the
//! `themis.promotion_decision_record.v1` record plus its append-only audit
//! store entry.
//!
//! Reused from the sibling `themis-assurance` crate (E1, same repository,
//! std-only): strict JSON parsing, JCS canonicalization, SHA-256, package hash
//! recomputation and effective assurance status computation. There is no
//! dependency on the compiler, the translator or the TCB implementation.

pub mod decision;
pub mod evaluate;
pub mod policy;
pub mod store;
pub mod util;

pub use decision::{
    signature_failures, validate_decision_record, DecisionValidation, SigningContext,
};
pub use evaluate::{evaluate, EvaluationOptions, EvaluationResult};
pub use policy::{validate_policy, FloorContext, PolicyError};
pub use store::{audit_path_for, write_decision_store, StoreError};
pub use util::{canonical_json, parse_json_strict, Value};

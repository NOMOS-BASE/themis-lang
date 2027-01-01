#![forbid(unsafe_code)]

pub mod diff;
pub mod eval;
pub mod generator;
pub mod parallel;
pub mod pass;

#[cfg(test)]
mod tests;

pub const PASS_ID: &str = "tir-opt";
pub const PASS_VERSION: &str = "0.1.0";
pub const PRESERVATION_CONTRACT: &str = "themis.preservation_contract.v1";
pub const CONTRACT_ID: &str = "PRES-CONTRACT-TIR-OPT-01";
pub const DEFINED_BEHAVIOUR_SUBSET: &str = "DB-1.0";

/// The older, narrower subset identifier; DB-1.0 is a strict superset.
pub const DB01_SUBSET: &str = "DB-0.1";
pub const TIR_SCHEMA_VERSION: &str = "0.0.9";

pub use pass::{
    function_supported_db10, inject_defect, optimize_bytes, optimize_document, OptMetadata,
    OptOutput,
};

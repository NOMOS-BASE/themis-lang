#![forbid(unsafe_code)]

pub mod diff;
pub mod eval;
pub mod generator;
pub mod pass;

#[cfg(test)]
mod tests;

pub const PASS_ID: &str = "tir-opt";
pub const PASS_VERSION: &str = "0.1.0";
pub const PRESERVATION_CONTRACT: &str = "themis.preservation_contract.v1";
pub const CONTRACT_ID: &str = "PRES-CONTRACT-TIR-OPT-01";
pub const DEFINED_BEHAVIOUR_SUBSET: &str = "DB-0.1";
pub const TIR_SCHEMA_VERSION: &str = "0.0.7";

pub use pass::{inject_defect, optimize_bytes, optimize_document, OptMetadata, OptOutput};

#![forbid(unsafe_code)]

use std::fmt;

use themis_tir::Value;

pub mod abi;
pub mod build;
pub mod debug;
mod debug_line;
pub mod host_bindings;
pub mod parallel_admission;
pub mod sourcemap;

mod emit;
mod metadata;
mod span;

#[cfg(test)]
mod prim_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod build_tests;

pub use abi::{
    classify, classify_in_module, field_offsets, layout, layout_in_module, tuple_offsets, AbiClass,
    Layout,
};
pub use host_bindings::{HostBinding, HostType, HOST_SYMBOLS};

pub const PASS_ID: &str = "themis-llvm";
pub const PASS_VERSION: &str = "0.0.1";
pub const ABI_PROFILE_VERSION: &str = "0.0.1";
pub const TIR_SCHEMA_VERSION: &str = "0.0.9";
pub const TARGET_TRIPLE: &str = "arm64-apple-macosx14.0.0";
pub const DATA_LAYOUT: &str =
    "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-n32:64-S128-Fn32";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowerError {
    pub code: String,
    pub message: String,
}

impl LowerError {
    pub(crate) fn new(code: &str, message: impl Into<String>) -> Self {
        LowerError {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl fmt::Display for LowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for LowerError {}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Options {
    pub driver_version: Option<String>,
    pub span_table: Option<Value>,
    /// Emit DWARF 5 debug metadata (`!dbg`) projected from the span table.
    pub debug_info: bool,
    /// Canonical `themis.build_provenance.v1` record bytes to embed in the
    /// module metadata record (provenance_symbol / provenance_len).
    pub provenance: Option<String>,
    pub host_bindings: Vec<crate::HostBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lowered {
    pub ir: String,
    pub span_table: String,
    pub span_table_sha256: String,
    pub module_meta: String,
    pub transform_record: String,
    pub runtime_check_records: Vec<String>,
}

pub fn lower_document(document: &Value) -> Result<Lowered, LowerError> {
    lower_document_with(document, &Options::default())
}

pub fn lower_document_with(document: &Value, options: &Options) -> Result<Lowered, LowerError> {
    let errors = themis_tir::validate_document(document);
    if let Some(first) = errors.first() {
        return Err(LowerError::new(
            "LLVM-E-VALIDATION",
            format!("{}: {}", first.path, first.message),
        ));
    }
    emit::lower_validated(document, options)
}

pub fn lower_tir_bytes(bytes: &[u8]) -> Result<Lowered, LowerError> {
    let document = themis_tir::parse_json_strict(bytes)
        .map_err(|error| LowerError::new("LLVM-E-INPUT", error.to_string()))?;
    lower_document(&document)
}

/// Compute the canonical `themis.span_table.v1` JSON and its SHA-256 without
/// lowering the module. `external` is the optional companion table.
pub fn span_table_for(
    document: &Value,
    external: &Option<Value>,
) -> Result<(String, String), LowerError> {
    let errors = themis_tir::validate_document(document);
    if let Some(first) = errors.first() {
        return Err(LowerError::new(
            "LLVM-E-VALIDATION",
            format!("{}: {}", first.path, first.message),
        ));
    }
    let options = Options {
        span_table: external.clone(),
        ..Options::default()
    };
    span::build_span_table(document, &options)
}

pub(crate) fn req<'a>(value: &'a Value, key: &str) -> Result<&'a Value, LowerError> {
    value
        .get(key)
        .ok_or_else(|| LowerError::new("LLVM-E-INPUT", format!("missing field {}", key)))
}

pub(crate) fn req_str<'a>(value: &'a Value, key: &str) -> Result<&'a str, LowerError> {
    req(value, key)?
        .as_str()
        .ok_or_else(|| LowerError::new("LLVM-E-INPUT", format!("field {} is not a string", key)))
}

pub(crate) fn req_array<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, LowerError> {
    req(value, key)?
        .as_array()
        .ok_or_else(|| LowerError::new("LLVM-E-INPUT", format!("field {} is not an array", key)))
}

pub(crate) fn round_up(value: u64, align: u64) -> u64 {
    if align <= 1 || value % align == 0 {
        value
    } else {
        value + (align - value % align)
    }
}

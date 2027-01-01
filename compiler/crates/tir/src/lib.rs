#![forbid(unsafe_code)]

pub mod cbor;
pub mod error;
pub mod hash;
pub mod jcs;
pub mod json;
pub mod pipeline;
pub mod sha256;
pub mod validate;

pub use cbor::{cbor_decode, cbor_encode};
pub use error::{CanonicalizationError, CborError, HashError, ValidationError};
pub use hash::{
    digest_for_algorithm, length_prefix, tir_hash_preimage, tir_hash_record,
    tir_hash_record_with_algorithm, DigestRecord, HashAlgorithm, DEFAULT_HASH_ALGORITHM,
    DOMAIN_TAG,
};
pub use jcs::{canonical_json, utf16_cmp};
pub use json::{parse_json_strict, Value};
pub use pipeline::{
    check_bytes, is_negative_fixture_name, verify_expected_record, whole_file_range,
    CheckedDocument,
};
pub use sha256::{sha256, sha256_hex};
pub use validate::{
    validate_document, ScalarKind, CANONICAL_FORM_VERSION, EXTERNAL_CANONICAL_FORM_VERSION,
    EXTERNAL_TIR_SCHEMA_VERSION, I64_MAX, I64_MIN, TIR_SCHEMA_VERSION,
};

#[cfg(test)]
mod tests;

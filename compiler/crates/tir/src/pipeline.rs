use themis_diag::{Diagnostic, DiagnosticCode, Span};

use crate::cbor::{cbor_decode, cbor_encode};
use crate::error::CanonicalizationError;
use crate::hash::{tir_hash_record, DigestRecord};
use crate::jcs::canonical_json;
use crate::json::{parse_json_strict, Value};
use crate::validate::validate_document;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedDocument {
    pub document: Value,
    pub canonical_bytes: Vec<u8>,
    pub cbor_bytes: Vec<u8>,
    pub digest_record: DigestRecord,
}

pub fn is_negative_fixture_name(name: &str) -> bool {
    name.starts_with("TIR-N") || name.starts_with("TIR-EXT-N")
}

pub fn whole_file_range(file: &str, bytes: &[u8]) -> Span {
    let mut line = 1u64;
    let mut column = 1u64;
    for byte in bytes {
        if *byte == b'\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    Span {
        file: file.to_string(),
        start_byte: 0,
        end_byte: bytes.len() as u64,
        start_line: 1,
        start_col: 1,
        end_line: line,
        end_col: column,
    }
}

fn canonicalization_diagnostic(file: &str, bytes: &[u8], actual: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::Tir18, whole_file_range(file, bytes))
        .with_expected("canonical JCS bytes")
        .with_actual(actual)
        .with_constraint("no insignificant whitespace")
        .with_constraint("object keys sorted by UTF-16 code units")
        .with_constraint("no trailing bytes")
}

pub fn check_bytes(file: &str, bytes: &[u8]) -> Result<CheckedDocument, Diagnostic> {
    let document = match parse_json_strict(bytes) {
        Ok(document) => document,
        Err(error) => return Err(canonicalization_diagnostic(file, bytes, error.to_string())),
    };
    let canonical = match canonical_json(&document) {
        Ok(canonical) => canonical,
        Err(CanonicalizationError(message)) => {
            return Err(canonicalization_diagnostic(file, bytes, message))
        }
    };
    if canonical != bytes {
        return Err(canonicalization_diagnostic(
            file,
            bytes,
            format!(
                "file is not in canonical JCS form ({} bytes, expected {} canonical bytes)",
                bytes.len(),
                canonical.len()
            ),
        ));
    }
    let validation_errors = validate_document(&document);
    if let Some(first) = validation_errors.first() {
        return Err(Diagnostic::new(first.code, whole_file_range(file, bytes))
            .with_expected(first.path.clone())
            .with_actual(first.message.clone()));
    }
    let cbor_bytes = match cbor_encode(&document) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(
                Diagnostic::new(DiagnosticCode::TirCbor01, whole_file_range(file, bytes))
                    .with_actual(error.to_string()),
            )
        }
    };
    let decoded = match cbor_decode(&cbor_bytes) {
        Ok(decoded) => decoded,
        Err(error) => {
            return Err(
                Diagnostic::new(DiagnosticCode::TirCbor01, whole_file_range(file, bytes))
                    .with_actual(error.to_string()),
            )
        }
    };
    let reencoded = match cbor_encode(&decoded) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(
                Diagnostic::new(DiagnosticCode::TirCbor01, whole_file_range(file, bytes))
                    .with_actual(error.to_string()),
            )
        }
    };
    if reencoded != cbor_bytes {
        return Err(
            Diagnostic::new(DiagnosticCode::TirCbor01, whole_file_range(file, bytes))
                .with_actual("CBOR decode and re-encode changed the bytes"),
        );
    }
    let digest_record = match tir_hash_record(&document) {
        Ok(record) => record,
        Err(error) => {
            return Err(
                Diagnostic::new(DiagnosticCode::Tir23, whole_file_range(file, bytes))
                    .with_actual(error.to_string()),
            )
        }
    };
    Ok(CheckedDocument {
        document,
        canonical_bytes: canonical,
        cbor_bytes,
        digest_record,
    })
}

pub fn verify_expected_record(
    actual: &DigestRecord,
    expected: &Value,
    file: &str,
    bytes: &[u8],
) -> Result<(), Diagnostic> {
    let actual_value = actual.to_value();
    if &actual_value == expected {
        return Ok(());
    }
    let expected_text = canonical_json(expected)
        .map(|raw| String::from_utf8_lossy(&raw).into_owned())
        .unwrap_or_else(|error| error.to_string());
    let actual_text = canonical_json(&actual_value)
        .map(|raw| String::from_utf8_lossy(&raw).into_owned())
        .unwrap_or_else(|error| error.to_string());
    Err(
        Diagnostic::new(DiagnosticCode::TirHash01, whole_file_range(file, bytes))
            .with_expected(expected_text)
            .with_actual(actual_text),
    )
}

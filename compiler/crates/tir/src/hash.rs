use crate::cbor::cbor_encode;
use crate::error::HashError;
use crate::json::Value;
use crate::sha256::sha256_hex;

pub const DEFAULT_HASH_ALGORITHM: &str = "sha-256";
pub const DOMAIN_TAG: &[u8] = b"themis-tir-hash-v0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha256,
    Blake3,
}

impl HashAlgorithm {
    pub fn parse(name: &str) -> Result<Self, HashError> {
        match name {
            "sha-256" => Ok(HashAlgorithm::Sha256),
            "blake3" => Ok(HashAlgorithm::Blake3),
            _ => Err(HashError(format!("unsupported hash_algorithm {:?}", name))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            HashAlgorithm::Sha256 => "sha-256",
            HashAlgorithm::Blake3 => "blake3",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestRecord {
    pub canonicalization_version: String,
    pub hash_algorithm: HashAlgorithm,
    pub digest: String,
}

impl DigestRecord {
    pub fn to_value(&self) -> Value {
        let mut map = std::collections::BTreeMap::new();
        map.insert(
            "canonicalization_version".to_string(),
            Value::String(self.canonicalization_version.clone()),
        );
        map.insert("digest".to_string(), Value::String(self.digest.clone()));
        map.insert(
            "hash_algorithm".to_string(),
            Value::String(self.hash_algorithm.as_str().to_string()),
        );
        Value::Object(map)
    }
}

pub fn length_prefix(value: &str) -> Result<Vec<u8>, HashError> {
    let raw = value.as_bytes();
    if raw.len() > u32::MAX as usize {
        return Err(HashError("length-prefixed field is too long".to_string()));
    }
    let mut out = Vec::with_capacity(4 + raw.len());
    out.extend_from_slice(&(raw.len() as u32).to_be_bytes());
    out.extend_from_slice(raw);
    Ok(out)
}

fn document_string<'a>(document: &'a Value, field: &str) -> Result<&'a str, HashError> {
    document
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| HashError(format!("document.{}: expected string", field)))
}

pub fn tir_hash_preimage(document: &Value) -> Result<Vec<u8>, HashError> {
    let schema_version = document_string(document, "tir_schema_version")?;
    let canonical_version = document_string(document, "canonical_form_version")?;
    let source_revision = document_string(document, "source_revision")?;
    let cbor_bytes = cbor_encode(document)
        .map_err(|error| HashError(format!("CBOR encoding failed: {}", error)))?;
    let mut out = Vec::new();
    out.extend_from_slice(DOMAIN_TAG);
    out.extend_from_slice(&length_prefix(schema_version)?);
    out.extend_from_slice(&length_prefix(canonical_version)?);
    out.extend_from_slice(&length_prefix(source_revision)?);
    out.extend_from_slice(&cbor_bytes);
    Ok(out)
}

pub fn digest_for_algorithm(
    preimage: &[u8],
    algorithm: HashAlgorithm,
) -> Result<String, HashError> {
    match algorithm {
        HashAlgorithm::Sha256 => Ok(sha256_hex(preimage)),
        HashAlgorithm::Blake3 => Err(HashError(
            "hash_algorithm 'blake3' is allowed by the schema but is not implemented by this standard-library implementation"
                .to_string(),
        )),
    }
}

pub fn tir_hash_record_with_algorithm(
    document: &Value,
    algorithm_name: &str,
) -> Result<DigestRecord, HashError> {
    let algorithm = HashAlgorithm::parse(algorithm_name)?;
    let preimage = tir_hash_preimage(document)?;
    let digest = digest_for_algorithm(&preimage, algorithm)?;
    Ok(DigestRecord {
        canonicalization_version: document_string(document, "canonical_form_version")?.to_string(),
        hash_algorithm: algorithm,
        digest,
    })
}

pub fn tir_hash_record(document: &Value) -> Result<DigestRecord, HashError> {
    tir_hash_record_with_algorithm(document, DEFAULT_HASH_ALGORITHM)
}

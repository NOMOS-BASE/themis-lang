// SPDX-License-Identifier: Apache-2.0
//! Digest record helpers for the registry.
//!
//! The registry reuses the digest record `{canonicalization_version,
//! hash_algorithm, digest}` of DR-ARCH-D01 through THEMIS-PKG-001. This
//! module adds lowercase hex transport encoding for file content and the
//! SHA-256-only rule of registry version 0.1.0.

use themis_pkg::digest::Digest;

use crate::error::{RegistryError, Result, REG_ERR_ALGORITHM, REG_ERR_SCHEMA};
use crate::json::is_lower_hex_64;

pub const HASH_SHA256: &str = "sha-256";

pub use themis_pkg::digest::CANONICALIZATION_VERSION;

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn hex_decode(text: &str, ctx: &str) -> Result<Vec<u8>> {
    if text.len() % 2 != 0 {
        return Err(RegistryError::new(
            REG_ERR_SCHEMA,
            format!("{}: hex content has an odd number of characters", ctx),
        ));
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let hi = hex_nibble(bytes[index]);
        let lo = hex_nibble(bytes[index + 1]);
        match (hi, lo) {
            (Some(hi), Some(lo)) => out.push((hi << 4) | lo),
            _ => {
                return Err(RegistryError::new(
                    REG_ERR_SCHEMA,
                    format!("{}: hex content has a non-lowercase-hex character", ctx),
                ))
            }
        }
        index += 2;
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

pub fn sha256_digest(bytes: &[u8]) -> Digest {
    Digest::sha256(bytes)
}

/// Registry version 0.1.0 computes and accepts `sha-256` content hashes only.
/// A `blake3` digest record is well-formed under THEMIS-PKG-001 but is not
/// computed by this implementation; the registry refuses it deterministically.
pub fn require_sha256(digest: &Digest, ctx: &str) -> Result<()> {
    if digest.hash_algorithm != HASH_SHA256 {
        return Err(RegistryError::new(
            REG_ERR_ALGORITHM,
            format!(
                "{}: hash_algorithm '{}' is not supported by the registry (only '{}')",
                ctx, digest.hash_algorithm, HASH_SHA256
            ),
        ));
    }
    Ok(())
}

/// Parse a content locator `sha-256:<64 hex>` used by CLI options.
pub fn parse_locator(text: &str, ctx: &str) -> Result<Digest> {
    let (algo, hex) = text
        .split_once(':')
        .ok_or_else(|| RegistryError::new(REG_ERR_SCHEMA, format!("{}: invalid locator", ctx)))?;
    if !is_lower_hex_64(hex) {
        return Err(RegistryError::new(
            REG_ERR_SCHEMA,
            format!(
                "{}: locator digest must be 64 lowercase hex characters",
                ctx
            ),
        ));
    }
    if algo != HASH_SHA256 {
        return Err(RegistryError::new(
            REG_ERR_ALGORITHM,
            format!(
                "{}: locator algorithm '{}' is not supported (only '{}')",
                ctx, algo, HASH_SHA256
            ),
        ));
    }
    Ok(Digest {
        canonicalization_version: CANONICALIZATION_VERSION.to_string(),
        hash_algorithm: algo.to_string(),
        digest: hex.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let data = b"\x00\x01\x0f\x10\xffhello";
        let encoded = hex_encode(data);
        assert_eq!(encoded, "00010f10ff68656c6c6f");
        assert_eq!(hex_decode(&encoded, "test").unwrap(), data);
    }

    #[test]
    fn hex_rejects_uppercase_and_odd_length() {
        assert!(hex_decode("AB", "test").is_err());
        assert!(hex_decode("abc", "test").is_err());
    }

    #[test]
    fn locator_requires_sha256() {
        let locator = format!("sha-256:{}", "a".repeat(64));
        let digest = parse_locator(&locator, "test").unwrap();
        assert_eq!(digest.digest, "a".repeat(64));
        let bash = format!("blake3:{}", "a".repeat(64));
        let error = parse_locator(&bash, "test").unwrap_err();
        assert_eq!(error.code, REG_ERR_ALGORITHM);
    }
}

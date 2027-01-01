#![forbid(unsafe_code)]

//! Container encoder and strict decoder for THEMIS-BYTECODE-001 (version 0.0.2,
//! DB-1.0: adds the DB-1.0 type tokens `text`, `bytes` and `fn` and the
//! `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref` and
//! `call_indirect` op records on top of 0.0.1).
//!
//! Spec §8 leaves the binary wire encoding unfixed and publishes only the JSON
//! framing projection of §2, so this crate's container wire encoding is that
//! canonical JSON framing projection (RFC 8785 JCS: sorted keys, no whitespace,
//! no trailing newline), exactly as the fixtures under `spec/bytecode/fixtures/`.

mod json;
pub mod validate;
pub use validate::*;

use std::collections::BTreeMap;
use std::fmt;

use crate::json::Json;

pub const MAGIC: &str = "THEMISVM";
pub const FORMAT_VERSION: &str = "0.0.2";
pub const SCHEMA_VERSION: &str = "0.0.2";
pub const REQUIRED_TAG: u16 = 0x0001;
pub const CODE_TAG: u16 = 0x0002;
pub const DEBUG_TAG: u16 = 0x0003;
pub const REQUIRED_BIT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub module_id: String,
    pub generation_id: String,
    pub tir_hash: TirHash,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TirHash {
    pub canonicalization_version: String,
    pub hash_algorithm: String,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    pub compiler_version: String,
    pub toolchain_pin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub tag: u16,
    pub flags: u32,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    pub magic: String,
    pub format_version: String,
    pub schema_version: String,
    pub header: Header,
    pub sections: Vec<Section>,
}

impl Container {
    pub fn section(&self, tag: u16) -> Option<&Section> {
        self.sections.iter().find(|section| section.tag == tag)
    }

    pub fn strip_debug(&self) -> Container {
        let mut stripped = self.clone();
        stripped.sections.retain(|section| section.tag != DEBUG_TAG);
        stripped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    Magic,
    FormatVersion,
    SchemaVersion,
    SchemaField,
    HeaderField,
    TirHashTuple,
    GenIdentity,
    SectionTagReserved,
    SectionFlags,
    SectionLength,
    SectionUnknownRequired,
    SectionOrder,
    SectionMissingRequired,
    SectionDuplicateRequired,
    SectionCardinality,
    GenThirdLoad,
}

impl ErrorCode {
    pub const ALL: [ErrorCode; 16] = [
        ErrorCode::Magic,
        ErrorCode::FormatVersion,
        ErrorCode::SchemaVersion,
        ErrorCode::SchemaField,
        ErrorCode::HeaderField,
        ErrorCode::TirHashTuple,
        ErrorCode::GenIdentity,
        ErrorCode::SectionTagReserved,
        ErrorCode::SectionFlags,
        ErrorCode::SectionLength,
        ErrorCode::SectionUnknownRequired,
        ErrorCode::SectionOrder,
        ErrorCode::SectionMissingRequired,
        ErrorCode::SectionDuplicateRequired,
        ErrorCode::SectionCardinality,
        ErrorCode::GenThirdLoad,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::Magic => "BC-MAGIC",
            ErrorCode::FormatVersion => "BC-FORMAT-VERSION",
            ErrorCode::SchemaVersion => "BC-SCHEMA-VERSION",
            ErrorCode::SchemaField => "BC-SCHEMA-FIELD",
            ErrorCode::HeaderField => "BC-HEADER-FIELD",
            ErrorCode::TirHashTuple => "BC-TIR-HASH-TUPLE",
            ErrorCode::GenIdentity => "BC-GEN-IDENTITY",
            ErrorCode::SectionTagReserved => "BC-SECTION-TAG-RESERVED",
            ErrorCode::SectionFlags => "BC-SECTION-FLAGS",
            ErrorCode::SectionLength => "BC-SECTION-LENGTH",
            ErrorCode::SectionUnknownRequired => "BC-SECTION-UNKNOWN-REQUIRED",
            ErrorCode::SectionOrder => "BC-SECTION-ORDER",
            ErrorCode::SectionMissingRequired => "BC-SECTION-MISSING-REQUIRED",
            ErrorCode::SectionDuplicateRequired => "BC-SECTION-DUPLICATE-REQUIRED",
            ErrorCode::SectionCardinality => "BC-SECTION-CARDINALITY",
            ErrorCode::GenThirdLoad => "BC-GEN-THIRD-LOAD",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeError {
    pub code: ErrorCode,
}

impl DecodeError {
    pub fn error_code(&self) -> ErrorCode {
        self.code
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code.as_str())
    }
}

impl std::error::Error for DecodeError {}

fn reject(code: ErrorCode) -> DecodeError {
    DecodeError { code }
}

struct ParsedSection {
    tag: u16,
    flags: u32,
    length: u32,
    payload: Vec<u8>,
}

fn non_empty(value: &str) -> bool {
    !value.trim().is_empty()
}

fn exact_keys(map: &BTreeMap<String, Json>, keys: &[&str]) -> bool {
    map.len() == keys.len() && keys.iter().all(|key| map.contains_key(*key))
}

fn subset_keys(map: &BTreeMap<String, Json>, keys: &[&str]) -> bool {
    map.keys().all(|key| keys.contains(&key.as_str()))
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        out.push((hex_digit(pair[0])? << 4) | hex_digit(pair[1])?);
    }
    Some(out)
}

fn encode_hex(payload: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(payload.len() * 2);
    for byte in payload {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

fn is_canonicalization_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| hex_digit(b).is_some())
}

pub fn decode(bytes: &[u8]) -> Result<Container, DecodeError> {
    let doc = json::parse(bytes).map_err(|_| reject(ErrorCode::SchemaField))?;
    let doc = doc.as_obj().ok_or_else(|| reject(ErrorCode::SchemaField))?;

    if doc.get("magic").and_then(Json::as_str) != Some(MAGIC) {
        return Err(reject(ErrorCode::Magic));
    }
    if doc.get("format_version").and_then(Json::as_str) != Some(FORMAT_VERSION) {
        return Err(reject(ErrorCode::FormatVersion));
    }
    if doc.get("schema_version").and_then(Json::as_str) != Some(SCHEMA_VERSION) {
        return Err(reject(ErrorCode::SchemaVersion));
    }

    if !exact_keys(
        doc,
        &[
            "magic",
            "format_version",
            "schema_version",
            "header",
            "sections",
        ],
    ) {
        return Err(reject(ErrorCode::SchemaField));
    }
    let sections_json = doc
        .get("sections")
        .and_then(Json::as_arr)
        .ok_or_else(|| reject(ErrorCode::SchemaField))?;
    let mut sections = Vec::with_capacity(sections_json.len());
    for item in sections_json {
        let entry = item
            .as_obj()
            .ok_or_else(|| reject(ErrorCode::SchemaField))?;
        if !exact_keys(entry, &["tag", "flags", "length", "payload_hex"]) {
            return Err(reject(ErrorCode::SchemaField));
        }
        let tag = entry
            .get("tag")
            .and_then(Json::as_u64)
            .filter(|value| *value <= u16::MAX as u64)
            .ok_or_else(|| reject(ErrorCode::SchemaField))? as u16;
        let flags = entry
            .get("flags")
            .and_then(Json::as_u64)
            .filter(|value| *value <= u32::MAX as u64)
            .ok_or_else(|| reject(ErrorCode::SchemaField))? as u32;
        let length = entry
            .get("length")
            .and_then(Json::as_u64)
            .filter(|value| *value <= u32::MAX as u64)
            .ok_or_else(|| reject(ErrorCode::SchemaField))? as u32;
        let payload_hex = entry
            .get("payload_hex")
            .and_then(Json::as_str)
            .ok_or_else(|| reject(ErrorCode::SchemaField))?;
        let payload = decode_hex(payload_hex).ok_or_else(|| reject(ErrorCode::SchemaField))?;
        sections.push(ParsedSection {
            tag,
            flags,
            length,
            payload,
        });
    }

    let header = doc
        .get("header")
        .and_then(Json::as_obj)
        .ok_or_else(|| reject(ErrorCode::HeaderField))?;
    if !subset_keys(
        header,
        &["module_id", "generation_id", "tir_hash", "provenance"],
    ) {
        return Err(reject(ErrorCode::HeaderField));
    }
    let module_id = header
        .get("module_id")
        .and_then(Json::as_str)
        .filter(|value| non_empty(value))
        .ok_or_else(|| reject(ErrorCode::HeaderField))?;
    let provenance = header
        .get("provenance")
        .and_then(Json::as_obj)
        .ok_or_else(|| reject(ErrorCode::HeaderField))?;
    if !subset_keys(provenance, &["compiler_version", "toolchain_pin"]) {
        return Err(reject(ErrorCode::HeaderField));
    }
    let compiler_version = provenance
        .get("compiler_version")
        .and_then(Json::as_str)
        .filter(|value| non_empty(value))
        .ok_or_else(|| reject(ErrorCode::HeaderField))?;
    let toolchain_pin = match provenance.get("toolchain_pin") {
        None => None,
        Some(value) => Some(
            value
                .as_str()
                .filter(|pin| non_empty(pin))
                .ok_or_else(|| reject(ErrorCode::HeaderField))?
                .to_string(),
        ),
    };

    let tir_hash_json = header
        .get("tir_hash")
        .and_then(Json::as_obj)
        .ok_or_else(|| reject(ErrorCode::TirHashTuple))?;
    if !exact_keys(
        tir_hash_json,
        &["canonicalization_version", "hash_algorithm", "digest"],
    ) {
        return Err(reject(ErrorCode::TirHashTuple));
    }
    let canonicalization_version = tir_hash_json
        .get("canonicalization_version")
        .and_then(Json::as_str)
        .filter(|value| is_canonicalization_version(value))
        .ok_or_else(|| reject(ErrorCode::TirHashTuple))?;
    let hash_algorithm = tir_hash_json
        .get("hash_algorithm")
        .and_then(Json::as_str)
        .filter(|value| matches!(*value, "sha-256" | "blake3"))
        .ok_or_else(|| reject(ErrorCode::TirHashTuple))?;
    let digest = tir_hash_json
        .get("digest")
        .and_then(Json::as_str)
        .filter(|value| is_digest(value))
        .ok_or_else(|| reject(ErrorCode::TirHashTuple))?;

    let generation_id = header
        .get("generation_id")
        .and_then(Json::as_str)
        .filter(|value| non_empty(value))
        .ok_or_else(|| reject(ErrorCode::GenIdentity))?;

    let header = Header {
        module_id: module_id.to_string(),
        generation_id: generation_id.to_string(),
        tir_hash: TirHash {
            canonicalization_version: canonicalization_version.to_string(),
            hash_algorithm: hash_algorithm.to_string(),
            digest: digest.to_string(),
        },
        provenance: Provenance {
            compiler_version: compiler_version.to_string(),
            toolchain_pin,
        },
    };

    if sections.iter().any(|section| section.tag == 0) {
        return Err(reject(ErrorCode::SectionTagReserved));
    }
    for section in &sections {
        if section.flags & !REQUIRED_BIT != 0 {
            return Err(reject(ErrorCode::SectionFlags));
        }
        if section.tag == REQUIRED_TAG && section.flags != REQUIRED_BIT {
            return Err(reject(ErrorCode::SectionFlags));
        }
        if matches!(section.tag, CODE_TAG | DEBUG_TAG) && section.flags != 0 {
            return Err(reject(ErrorCode::SectionFlags));
        }
    }
    if sections
        .iter()
        .any(|section| u64::from(section.length) != section.payload.len() as u64)
    {
        return Err(reject(ErrorCode::SectionLength));
    }
    if sections.iter().any(|section| {
        !matches!(section.tag, REQUIRED_TAG | CODE_TAG | DEBUG_TAG)
            && section.flags & REQUIRED_BIT != 0
    }) {
        return Err(reject(ErrorCode::SectionUnknownRequired));
    }
    if sections.windows(2).any(|pair| pair[1].tag < pair[0].tag) {
        return Err(reject(ErrorCode::SectionOrder));
    }
    if !sections.iter().any(|section| section.tag == REQUIRED_TAG) {
        return Err(reject(ErrorCode::SectionMissingRequired));
    }
    if sections
        .iter()
        .filter(|section| section.tag == REQUIRED_TAG)
        .count()
        > 1
    {
        return Err(reject(ErrorCode::SectionDuplicateRequired));
    }
    for tag in [CODE_TAG, DEBUG_TAG] {
        if sections.iter().filter(|section| section.tag == tag).count() > 1 {
            return Err(reject(ErrorCode::SectionCardinality));
        }
    }

    Ok(Container {
        magic: MAGIC.to_string(),
        format_version: FORMAT_VERSION.to_string(),
        schema_version: SCHEMA_VERSION.to_string(),
        header,
        sections: sections
            .into_iter()
            .map(|section| Section {
                tag: section.tag,
                flags: section.flags,
                payload: section.payload,
            })
            .collect(),
    })
}

pub fn encode(container: &Container) -> Vec<u8> {
    let mut tir_hash = BTreeMap::new();
    tir_hash.insert(
        "canonicalization_version".to_string(),
        Json::Str(container.header.tir_hash.canonicalization_version.clone()),
    );
    tir_hash.insert(
        "hash_algorithm".to_string(),
        Json::Str(container.header.tir_hash.hash_algorithm.clone()),
    );
    tir_hash.insert(
        "digest".to_string(),
        Json::Str(container.header.tir_hash.digest.clone()),
    );

    let mut provenance = BTreeMap::new();
    provenance.insert(
        "compiler_version".to_string(),
        Json::Str(container.header.provenance.compiler_version.clone()),
    );
    if let Some(pin) = &container.header.provenance.toolchain_pin {
        provenance.insert("toolchain_pin".to_string(), Json::Str(pin.clone()));
    }

    let mut header = BTreeMap::new();
    header.insert(
        "module_id".to_string(),
        Json::Str(container.header.module_id.clone()),
    );
    header.insert(
        "generation_id".to_string(),
        Json::Str(container.header.generation_id.clone()),
    );
    header.insert("tir_hash".to_string(), Json::Obj(tir_hash));
    header.insert("provenance".to_string(), Json::Obj(provenance));

    let sections = container
        .sections
        .iter()
        .map(|section| {
            let mut entry = BTreeMap::new();
            entry.insert("tag".to_string(), Json::Num(section.tag.to_string()));
            entry.insert("flags".to_string(), Json::Num(section.flags.to_string()));
            entry.insert(
                "length".to_string(),
                Json::Num(section.payload.len().to_string()),
            );
            entry.insert(
                "payload_hex".to_string(),
                Json::Str(encode_hex(&section.payload)),
            );
            Json::Obj(entry)
        })
        .collect();

    let mut root = BTreeMap::new();
    root.insert("magic".to_string(), Json::Str(container.magic.clone()));
    root.insert(
        "format_version".to_string(),
        Json::Str(container.format_version.clone()),
    );
    root.insert(
        "schema_version".to_string(),
        Json::Str(container.schema_version.clone()),
    );
    root.insert("header".to_string(), Json::Obj(header));
    root.insert("sections".to_string(), Json::Arr(sections));

    json::canonical_bytes(&Json::Obj(root))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinimalModule {
    pub module_id: String,
    pub generation_id: String,
    pub tir_hash: TirHash,
    pub provenance: Provenance,
    pub module_payload: Vec<u8>,
    pub code_payload: Option<Vec<u8>>,
    pub debug_payload: Option<Vec<u8>>,
}

impl MinimalModule {
    pub fn into_container(&self) -> Container {
        let mut sections = vec![Section {
            tag: REQUIRED_TAG,
            flags: REQUIRED_BIT,
            payload: self.module_payload.clone(),
        }];
        if let Some(payload) = &self.code_payload {
            sections.push(Section {
                tag: CODE_TAG,
                flags: 0,
                payload: payload.clone(),
            });
        }
        if let Some(payload) = &self.debug_payload {
            sections.push(Section {
                tag: DEBUG_TAG,
                flags: 0,
                payload: payload.clone(),
            });
        }
        Container {
            magic: MAGIC.to_string(),
            format_version: FORMAT_VERSION.to_string(),
            schema_version: SCHEMA_VERSION.to_string(),
            header: Header {
                module_id: self.module_id.clone(),
                generation_id: self.generation_id.clone(),
                tir_hash: self.tir_hash.clone(),
                provenance: self.provenance.clone(),
            },
            sections,
        }
    }
}

pub fn encode_module(module: &MinimalModule) -> Vec<u8> {
    encode(&module.into_container())
}

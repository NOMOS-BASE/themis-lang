//! Stage F runtime-evolution engine: reloadable unit manifests, generation
//! dispatch with two active generations, the reachability registry, state
//! migration contracts, quiescence, rollback and deterministic runtime
//! evidence. Standard library only; no threads, no clock.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use themis_bytecode::{Container, TypeToken, FORMAT_VERSION};
use themis_vm::Value;

use crate::sha256::sha256_hex;

/// Record `schema_version` emitted by every record kind of this artifact
/// version. THEMIS-REVEVO-001 0.1.0 carries record schema version 1.1: the
/// additive optional `field_layout` member of the reloadable-unit manifest
/// (THEMIS-REVEVO-001 section 9.1).
pub const RECORD_SCHEMA_VERSION: &str = "1.1";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvolutionErrorCode {
    UnknownModule,
    UnknownExport,
    UnknownGeneration,
    InvalidHandle,
    InvalidContainer,
    Manifest,
    Tier,
    Abi,
    HandleCategory,
    Report,
    Quiesce,
    Migration,
    MigrationValidation,
    ThirdLoad,
    ChangeClass,
    Reachable,
    RollbackUnavailable,
    IrreversibleRollback,
    InvalidState,
    VmError,
}

impl EvolutionErrorCode {
    pub const ALL: [EvolutionErrorCode; 20] = [
        EvolutionErrorCode::UnknownModule,
        EvolutionErrorCode::UnknownExport,
        EvolutionErrorCode::UnknownGeneration,
        EvolutionErrorCode::InvalidHandle,
        EvolutionErrorCode::InvalidContainer,
        EvolutionErrorCode::Manifest,
        EvolutionErrorCode::Tier,
        EvolutionErrorCode::Abi,
        EvolutionErrorCode::HandleCategory,
        EvolutionErrorCode::Report,
        EvolutionErrorCode::Quiesce,
        EvolutionErrorCode::Migration,
        EvolutionErrorCode::MigrationValidation,
        EvolutionErrorCode::ThirdLoad,
        EvolutionErrorCode::ChangeClass,
        EvolutionErrorCode::Reachable,
        EvolutionErrorCode::RollbackUnavailable,
        EvolutionErrorCode::IrreversibleRollback,
        EvolutionErrorCode::InvalidState,
        EvolutionErrorCode::VmError,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            EvolutionErrorCode::Manifest => "REVO-ERR-MANIFEST",
            EvolutionErrorCode::Tier => "REVO-ERR-TIER",
            EvolutionErrorCode::Abi => "REVO-ERR-ABI",
            EvolutionErrorCode::HandleCategory => "REVO-ERR-HANDLE-CATEGORY",
            EvolutionErrorCode::Report => "REVO-ERR-REPORT",
            EvolutionErrorCode::Quiesce => "REVO-ERR-QUIESCE",
            EvolutionErrorCode::Migration => "REVO-ERR-MIGRATION",
            EvolutionErrorCode::MigrationValidation => "REVO-ERR-MIGRATION-VALIDATION",
            EvolutionErrorCode::ThirdLoad => "BC-GEN-THIRD-LOAD",
            EvolutionErrorCode::ChangeClass => "TIR-CHANGE-CLASS-01",
            EvolutionErrorCode::Reachable => "REV-E-REACHABLE",
            EvolutionErrorCode::UnknownModule => "REVO-ERR-UNKNOWN-MODULE",
            EvolutionErrorCode::UnknownExport => "REVO-ERR-UNKNOWN-EXPORT",
            EvolutionErrorCode::UnknownGeneration => "REVO-ERR-UNKNOWN-GENERATION",
            EvolutionErrorCode::InvalidHandle => "REVO-ERR-INVALID-HANDLE",
            EvolutionErrorCode::InvalidContainer => "REVO-ERR-INVALID-CONTAINER",
            EvolutionErrorCode::RollbackUnavailable => "REVO-ERR-ROLLBACK-UNAVAILABLE",
            EvolutionErrorCode::IrreversibleRollback => "REVO-ERR-ROLLBACK-IRREVERSIBLE",
            EvolutionErrorCode::InvalidState => "REVO-ERR-INVALID-STATE",
            EvolutionErrorCode::VmError => "REVO-ERR-VM",
        }
    }
}

impl fmt::Display for EvolutionErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvolutionError {
    pub code: EvolutionErrorCode,
    pub message: String,
    pub resources: Vec<ReachableResource>,
}

impl EvolutionError {
    pub fn new(code: EvolutionErrorCode, message: impl Into<String>) -> EvolutionError {
        EvolutionError {
            code,
            message: message.into(),
            resources: Vec::new(),
        }
    }

    pub fn with_resources(
        code: EvolutionErrorCode,
        message: impl Into<String>,
        resources: Vec<ReachableResource>,
    ) -> EvolutionError {
        EvolutionError {
            code,
            message: message.into(),
            resources,
        }
    }
}

fn migration_err(message: impl Into<String>) -> EvolutionError {
    EvolutionError::new(
        EvolutionErrorCode::Migration,
        format!("REV-E-MIGRATION: {}", message.into()),
    )
}

fn migration_validation_err(message: impl Into<String>) -> EvolutionError {
    EvolutionError::new(
        EvolutionErrorCode::MigrationValidation,
        format!("REV-E-MIGRATION: {}", message.into()),
    )
}

fn format_resources(resources: &[ReachableResource]) -> String {
    resources
        .iter()
        .map(|r| format!("{}:{}", r.handle_id, r.category.as_str()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_resource_details(resources: &[ReachableResource]) -> String {
    resources
        .iter()
        .map(|r| format!("handle_id={},category={}", r.handle_id, r.category.as_str()))
        .collect::<Vec<_>>()
        .join("; ")
}

impl fmt::Display for EvolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)?;
        if !self.resources.is_empty() && !self.message.contains("reachable_resources=") {
            write!(
                f,
                "; reachable_resources=[{}]",
                format_resources(&self.resources)
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for EvolutionError {}

// ---------------------------------------------------------------------------
// Tiny deterministic JSON writer
// ---------------------------------------------------------------------------

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn jstr(s: &str) -> String {
    format!("\"{}\"", json_escape(s))
}

fn jopt_str(value: &Option<String>) -> String {
    match value {
        Some(s) => jstr(s),
        None => "null".to_string(),
    }
}

fn jbool(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn jobj(fields: &[(&str, String)]) -> String {
    let body = fields
        .iter()
        .map(|(key, value)| format!("{}:{}", jstr(key), value))
        .collect::<Vec<_>>()
        .join(",");
    format!("{{{}}}", body)
}

fn jarr(items: &[String]) -> String {
    format!("[{}]", items.join(","))
}

fn non_empty(s: &str) -> bool {
    !s.trim().is_empty()
}

// ---------------------------------------------------------------------------
// Identity helpers
// ---------------------------------------------------------------------------

pub fn is_valid_module_id(s: &str) -> bool {
    let mut bytes = s.bytes();
    let first = match bytes.next() {
        Some(byte) => byte,
        None => return false,
    };
    if !(first.is_ascii_alphanumeric()) {
        return false;
    }
    bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

pub fn generation_name(module_id: &str, n: u64) -> String {
    format!("{}@g{}", module_id, n)
}

pub fn parse_generation_name(module_id: &str, name: &str) -> Option<u64> {
    let prefix = format!("{}@g", module_id);
    let digits = name.strip_prefix(&prefix)?;
    let bytes = digits.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_digit() || bytes[0] == b'0' {
        return None;
    }
    if !bytes.iter().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let n = digits.parse::<u64>().ok()?;
    if n == 0 {
        return None;
    }
    if name != format!("{}@g{}", module_id, n) {
        return None;
    }
    Some(n)
}

fn parse_generation_prefix(name: &str) -> Option<String> {
    let (module, number) = name.rsplit_once("@g")?;
    if module.is_empty()
        || !module
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return None;
    }
    let bytes = number.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_digit() || bytes[0] == b'0' {
        return None;
    }
    if !bytes.iter().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let n = number.parse::<u64>().ok()?;
    if n == 0 {
        return None;
    }
    Some(module.to_string())
}

// ---------------------------------------------------------------------------
// Hash and ABI records
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaRecord {
    pub canonicalization_version: String,
    pub hash_algorithm: String,
    pub digest: String,
}

impl ShaRecord {
    pub fn validate(&self) -> Result<(), EvolutionErrorCode> {
        if !non_empty(&self.canonicalization_version) {
            return Err(EvolutionErrorCode::Manifest);
        }
        if !matches!(self.hash_algorithm.as_str(), "sha-256" | "blake3") {
            return Err(EvolutionErrorCode::Manifest);
        }
        if self.digest.len() != 64
            || !self
                .digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(EvolutionErrorCode::Manifest);
        }
        Ok(())
    }

    pub fn sha256_of(data: &[u8]) -> ShaRecord {
        ShaRecord {
            canonicalization_version: "jcs-rfc8785-1".to_string(),
            hash_algorithm: "sha-256".to_string(),
            digest: sha256_hex(data),
        }
    }

    pub fn to_json(&self) -> String {
        jobj(&[
            (
                "canonicalization_version",
                jstr(&self.canonicalization_version),
            ),
            ("hash_algorithm", jstr(&self.hash_algorithm)),
            ("digest", jstr(&self.digest)),
        ])
    }
}

fn abi_structure_kind(kind: &str) -> bool {
    matches!(
        kind,
        "scalar"
            | "fat_value"
            | "handle"
            | "record"
            | "tuple"
            | "array"
            | "sum"
            | "slice"
            | "linear"
            | "atomic"
            | "borrow"
            | "fn"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbiProfile {
    pub abi_profile_version: String,
    pub target_triple: String,
    pub structures: Vec<String>,
}

impl AbiProfile {
    pub fn validate(&self) -> Result<(), EvolutionError> {
        if self.abi_profile_version != "0.0.1" {
            return Err(EvolutionError::new(
                EvolutionErrorCode::Abi,
                format!(
                    "unsupported abi_profile_version `{}`",
                    self.abi_profile_version
                ),
            ));
        }
        if !non_empty(&self.target_triple) {
            return Err(EvolutionError::new(
                EvolutionErrorCode::Abi,
                "target_triple must not be empty",
            ));
        }
        for structure in &self.structures {
            if !abi_structure_kind(structure) {
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Abi,
                    format!("unknown ABI structure class `{}`", structure),
                ));
            }
        }
        if self.structures.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(EvolutionError::new(
                EvolutionErrorCode::Abi,
                "abi_profile.structures must be strictly sorted and unique",
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        jobj(&[
            ("abi_profile_version", jstr(&self.abi_profile_version)),
            ("target_triple", jstr(&self.target_triple)),
            (
                "structures",
                jarr(&self.structures.iter().map(|s| jstr(s)).collect::<Vec<_>>()),
            ),
        ])
    }
}

// ---------------------------------------------------------------------------
// Field-level record layout (LOAD-05)
// ---------------------------------------------------------------------------

/// One field of one record in the ABI layout of a generation.
///
/// The entry carries the field name, its byte offset within the record, the
/// field byte size and the closed TIR kind name that fixes the field type.
/// The layout is carried by the optional `field_layout` member of
/// `themis.reloadable_unit_manifest.v1` and is compared field by field by the
/// ABI compatibility check of THEMIS-REVEVO-001 section 1.4 step 6.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FieldLayoutEntry {
    pub record: String,
    pub field: String,
    pub offset: u64,
    pub size: u64,
    pub field_type: String,
}

impl FieldLayoutEntry {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("record", jstr(&self.record)),
            ("field", jstr(&self.field)),
            ("offset", self.offset.to_string()),
            ("size", self.size.to_string()),
            ("type", jstr(&self.field_type)),
        ])
    }
}

/// Closed set of per-field ABI type names accepted in `field_layout[].type`:
/// the 21 non-`param` kinds of THEMIS-ABI-001 section 2.1.
fn abi_field_type(kind: &str) -> bool {
    matches!(
        kind,
        "i64"
            | "f64"
            | "bool"
            | "unit"
            | "text"
            | "bytes"
            | "allocator"
            | "region"
            | "arena"
            | "capability"
            | "result"
            | "option"
            | "record"
            | "enum"
            | "tuple"
            | "array"
            | "slice"
            | "linear"
            | "atomic"
            | "borrow"
            | "fn"
    )
}

fn validate_field_layout(layout: &[FieldLayoutEntry]) -> Result<(), EvolutionError> {
    let manifest_err = |message: String| EvolutionError::new(EvolutionErrorCode::Manifest, message);
    for entry in layout {
        if !non_empty(&entry.record) || !non_empty(&entry.field) {
            return Err(manifest_err(
                "field_layout entries require non-empty record and field names".to_string(),
            ));
        }
        if !abi_field_type(&entry.field_type) {
            return Err(manifest_err(format!(
                "unknown field_layout type `{}` for `{}.{}`",
                entry.field_type, entry.record, entry.field
            )));
        }
    }
    if layout
        .windows(2)
        .any(|pair| (&pair[0].record, &pair[0].field) >= (&pair[1].record, &pair[1].field))
    {
        return Err(manifest_err(
            "field_layout must be strictly sorted by record then field and unique".to_string(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchSlot {
    pub export_name: String,
    pub slot_symbol: String,
    pub target_symbol: String,
}

impl DispatchSlot {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("export_name", jstr(&self.export_name)),
            ("slot_symbol", jstr(&self.slot_symbol)),
            ("target_symbol", jstr(&self.target_symbol)),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    L0,
    L1,
    L2,
    L3,
    L4,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::L0 => "L0",
            Tier::L1 => "L1",
            Tier::L2 => "L2",
            Tier::L3 => "L3",
            Tier::L4 => "L4",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrier {
    AotNative,
    Bytecode,
}

impl Carrier {
    pub fn as_str(self) -> &'static str {
        match self {
            Carrier::AotNative => "aot_native",
            Carrier::Bytecode => "bytecode",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReloadableUnitManifest {
    pub record_kind: String,
    pub schema_version: String,
    pub module_id: String,
    pub generation: String,
    pub tier: Tier,
    pub carrier: Carrier,
    pub tir_hash: ShaRecord,
    pub bytecode_version: Option<String>,
    pub abi_profile: AbiProfile,
    /// Optional per-record field layout (LOAD-05). When present it is the
    /// authoritative field-level layout of the generation and is compared by
    /// the ABI compatibility check; when absent the loader falls back to the
    /// structure-class, export and signature checks.
    pub field_layout: Option<Vec<FieldLayoutEntry>>,
    pub dispatch_slots: Vec<DispatchSlot>,
}

impl ReloadableUnitManifest {
    pub fn validate(&self) -> Result<(), EvolutionError> {
        let manifest_err =
            |message: String| EvolutionError::new(EvolutionErrorCode::Manifest, message);
        if self.record_kind != "themis.reloadable_unit_manifest.v1" {
            return Err(manifest_err(format!(
                "unexpected record_kind `{}`",
                self.record_kind
            )));
        }
        if self.schema_version != RECORD_SCHEMA_VERSION {
            return Err(manifest_err(format!(
                "unsupported schema_version `{}`",
                self.schema_version
            )));
        }
        if !is_valid_module_id(&self.module_id) {
            return Err(manifest_err(format!(
                "invalid module_id `{}`",
                self.module_id
            )));
        }
        if parse_generation_name(&self.module_id, &self.generation).is_none() {
            return Err(manifest_err(format!(
                "invalid generation `{}` for module `{}`",
                self.generation, self.module_id
            )));
        }
        match (self.tier, self.carrier) {
            (Tier::L4, Carrier::Bytecode) => {}
            (Tier::L0 | Tier::L1 | Tier::L2 | Tier::L3, Carrier::AotNative) => {}
            (Tier::L4, Carrier::AotNative) => {
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Tier,
                    "L4 unit must be carried as bytecode",
                ));
            }
            (_, Carrier::Bytecode) => {
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Tier,
                    "L0-L3 unit must be carried as aot_native",
                ));
            }
        }
        if let Err(code) = self.tir_hash.validate() {
            return Err(manifest_err(format!(
                "invalid tir_hash ({})",
                code.as_str()
            )));
        }
        match self.carrier {
            Carrier::Bytecode => {
                if self.bytecode_version.as_deref() != Some(FORMAT_VERSION) {
                    return Err(manifest_err(format!(
                        "bytecode carrier requires bytecode_version `{}`, got {:?}",
                        FORMAT_VERSION, self.bytecode_version
                    )));
                }
            }
            Carrier::AotNative => {
                if self.bytecode_version.is_some() {
                    return Err(manifest_err(
                        "aot_native carrier requires bytecode_version null".to_string(),
                    ));
                }
            }
        }
        if let Err(error) = self.abi_profile.validate() {
            return Err(manifest_err(format!(
                "invalid abi_profile: {}",
                error.message
            )));
        }
        if let Some(layout) = &self.field_layout {
            validate_field_layout(layout)?;
        }
        for slot in &self.dispatch_slots {
            if !non_empty(&slot.export_name)
                || !non_empty(&slot.slot_symbol)
                || !non_empty(&slot.target_symbol)
            {
                return Err(manifest_err(
                    "dispatch_slots entries require non-empty export_name, slot_symbol and target_symbol"
                        .to_string(),
                ));
            }
        }
        if self
            .dispatch_slots
            .windows(2)
            .any(|pair| pair[0].export_name >= pair[1].export_name)
        {
            return Err(manifest_err(
                "dispatch_slots must be strictly sorted by export_name and unique".to_string(),
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        let mut fields: Vec<(&str, String)> = vec![
            ("record_kind", jstr("themis.reloadable_unit_manifest.v1")),
            ("schema_version", jstr(RECORD_SCHEMA_VERSION)),
            ("module_id", jstr(&self.module_id)),
            ("generation", jstr(&self.generation)),
            ("tier", jstr(self.tier.as_str())),
            ("carrier", jstr(self.carrier.as_str())),
            ("tir_hash", self.tir_hash.to_json()),
            ("bytecode_version", jopt_str(&self.bytecode_version)),
            ("abi_profile", self.abi_profile.to_json()),
        ];
        if let Some(layout) = &self.field_layout {
            fields.push((
                "field_layout",
                jarr(
                    &layout
                        .iter()
                        .map(|entry| entry.to_json())
                        .collect::<Vec<_>>(),
                ),
            ));
        }
        fields.push((
            "dispatch_slots",
            jarr(
                &self
                    .dispatch_slots
                    .iter()
                    .map(|slot| slot.to_json())
                    .collect::<Vec<_>>(),
            ),
        ));
        jobj(&fields)
    }
}

// ---------------------------------------------------------------------------
// Reachability records
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandleCategory {
    StackFrame,
    Callback,
    Thread,
    Task,
    FunctionReference,
    ExternalHandle,
}

impl HandleCategory {
    pub const ALL: [HandleCategory; 6] = [
        HandleCategory::StackFrame,
        HandleCategory::Callback,
        HandleCategory::Thread,
        HandleCategory::Task,
        HandleCategory::FunctionReference,
        HandleCategory::ExternalHandle,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            HandleCategory::StackFrame => "stack_frame",
            HandleCategory::Callback => "callback",
            HandleCategory::Thread => "thread",
            HandleCategory::Task => "task",
            HandleCategory::FunctionReference => "function_reference",
            HandleCategory::ExternalHandle => "external_handle",
        }
    }

    pub fn from_str(text: &str) -> Option<HandleCategory> {
        match text {
            "stack_frame" => Some(HandleCategory::StackFrame),
            "callback" => Some(HandleCategory::Callback),
            "thread" => Some(HandleCategory::Thread),
            "task" => Some(HandleCategory::Task),
            "function_reference" => Some(HandleCategory::FunctionReference),
            "external_handle" => Some(HandleCategory::ExternalHandle),
            _ => None,
        }
    }

    pub fn handle_prefix(self) -> &'static str {
        match self {
            HandleCategory::StackFrame => "frame",
            HandleCategory::Callback => "callback",
            HandleCategory::Thread => "thread",
            HandleCategory::Task => "task",
            HandleCategory::FunctionReference => "fnref",
            HandleCategory::ExternalHandle => "ext",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachableResource {
    pub handle_id: String,
    pub category: HandleCategory,
}

impl ReachableResource {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("handle_id", jstr(&self.handle_id)),
            ("category", jstr(self.category.as_str())),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleState {
    Held,
    Released,
}

impl HandleState {
    pub fn as_str(self) -> &'static str {
        match self {
            HandleState::Held => "held",
            HandleState::Released => "released",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachabilityHandle {
    pub handle_id: String,
    pub module_id: String,
    pub generation: String,
    pub category: HandleCategory,
    pub owner: String,
    pub state: HandleState,
    pub registration_seq: u64,
    pub released_seq: Option<u64>,
}

impl ReachabilityHandle {
    pub fn to_json(&self) -> String {
        let released = match self.released_seq {
            Some(seq) => seq.to_string(),
            None => "null".to_string(),
        };
        jobj(&[
            ("record_kind", jstr("themis.reachability_handle.v1")),
            ("schema_version", jstr(RECORD_SCHEMA_VERSION)),
            ("handle_id", jstr(&self.handle_id)),
            ("module_id", jstr(&self.module_id)),
            ("generation", jstr(&self.generation)),
            ("category", jstr(self.category.as_str())),
            ("owner", jstr(&self.owner)),
            ("state", jstr(self.state.as_str())),
            ("registration_seq", self.registration_seq.to_string()),
            ("released_seq", released),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachabilityReport {
    pub module_id: String,
    pub generation: String,
    pub query_seq: u64,
    pub reachable_resources: Vec<ReachableResource>,
    pub reclaimable: bool,
}

impl ReachabilityReport {
    pub fn validate(&self) -> Result<(), EvolutionError> {
        if self.query_seq == 0 {
            return Err(EvolutionError::new(
                EvolutionErrorCode::Report,
                "query_seq must be at least 1",
            ));
        }
        if self.reclaimable && !self.reachable_resources.is_empty() {
            return Err(EvolutionError::new(
                EvolutionErrorCode::Report,
                "reclaimable report must have an empty reachable_resources array",
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        jobj(&[
            ("record_kind", jstr("themis.reachability_report.v1")),
            ("schema_version", jstr(RECORD_SCHEMA_VERSION)),
            ("module_id", jstr(&self.module_id)),
            ("generation", jstr(&self.generation)),
            ("query_seq", self.query_seq.to_string()),
            (
                "reachable_resources",
                jarr(
                    &self
                        .reachable_resources
                        .iter()
                        .map(|r| r.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
            ("reclaimable", jbool(self.reclaimable).to_string()),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuiescenceLevel {
    Process,
    Version,
    Generation,
}

impl QuiescenceLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            QuiescenceLevel::Process => "process",
            QuiescenceLevel::Version => "version",
            QuiescenceLevel::Generation => "generation",
        }
    }
}

pub fn quiescence_level_for_tier(tier: Tier) -> QuiescenceLevel {
    match tier {
        Tier::L0 | Tier::L1 => QuiescenceLevel::Process,
        Tier::L2 | Tier::L3 => QuiescenceLevel::Version,
        Tier::L4 => QuiescenceLevel::Generation,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuiescenceRecord {
    pub module_id: String,
    pub generation: String,
    pub tier: Tier,
    pub quiescence_level: QuiescenceLevel,
    pub accepted: bool,
    pub reachable_resources: Vec<ReachableResource>,
    pub accepted_after_seq: Option<u64>,
}

impl QuiescenceRecord {
    pub fn validate(&self) -> Result<(), EvolutionError> {
        let quiesce_err = |message: &str| {
            EvolutionError::new(
                EvolutionErrorCode::Quiesce,
                format!("REVO-ERR-QUIESCE: {}", message),
            )
        };
        if self.accepted && !self.reachable_resources.is_empty() {
            return Err(quiesce_err(
                "accepted quiescence record must have an empty reachable_resources array",
            ));
        }
        if self.accepted && self.accepted_after_seq.is_none() {
            return Err(quiesce_err(
                "accepted quiescence record requires accepted_after_seq",
            ));
        }
        if self.accepted && self.accepted_after_seq == Some(0) {
            return Err(quiesce_err("accepted_after_seq must be at least 1"));
        }
        if !self.accepted && self.accepted_after_seq.is_some() {
            return Err(quiesce_err(
                "non-accepted quiescence record must have accepted_after_seq null",
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        jobj(&[
            ("record_kind", jstr("themis.quiescence_record.v1")),
            ("schema_version", jstr(RECORD_SCHEMA_VERSION)),
            ("module_id", jstr(&self.module_id)),
            ("generation", jstr(&self.generation)),
            ("tier", jstr(self.tier.as_str())),
            ("quiescence_level", jstr(self.quiescence_level.as_str())),
            ("accepted", jbool(self.accepted).to_string()),
            (
                "reachable_resources",
                jarr(
                    &self
                        .reachable_resources
                        .iter()
                        .map(|r| r.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "accepted_after_seq",
                match self.accepted_after_seq {
                    Some(seq) => seq.to_string(),
                    None => "null".to_string(),
                },
            ),
        ])
    }
}

// ---------------------------------------------------------------------------
// State migration records
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationDirection {
    Forward,
    Reverse,
    Irreversible,
}

impl MigrationDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            MigrationDirection::Forward => "forward",
            MigrationDirection::Reverse => "reverse",
            MigrationDirection::Irreversible => "irreversible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOutcome {
    Pass,
    Fail,
    Skipped,
}

impl CheckOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            CheckOutcome::Pass => "pass",
            CheckOutcome::Fail => "fail",
            CheckOutcome::Skipped => "skipped",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationAction {
    Proceed,
    AbortKeepOldGeneration,
    RejectSwitchRollback,
}

impl MigrationAction {
    pub fn as_str(self) -> &'static str {
        match self {
            MigrationAction::Proceed => "proceed",
            MigrationAction::AbortKeepOldGeneration => "abort_keep_old_generation",
            MigrationAction::RejectSwitchRollback => "reject_switch_rollback",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationCheck {
    pub check_id: String,
    pub description: String,
}

impl ValidationCheck {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("check_id", jstr(&self.check_id)),
            ("description", jstr(&self.description)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationCheckResult {
    pub check_id: String,
    pub outcome: CheckOutcome,
}

impl MigrationCheckResult {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("check_id", jstr(&self.check_id)),
            ("outcome", jstr(self.outcome.as_str())),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateMigrationContract {
    pub record_kind: String,
    pub schema_version: String,
    pub migration_id: String,
    pub from_generation: String,
    pub to_generation: String,
    pub state_schema_before: String,
    pub state_schema_after: String,
    pub direction: MigrationDirection,
    pub transform_rules: Vec<String>,
    pub validation_checks: Vec<ValidationCheck>,
    pub incompatible_fields: Vec<String>,
}

impl StateMigrationContract {
    pub fn validate_shape(&self) -> Result<(), EvolutionError> {
        if self.record_kind != "themis.state_migration_contract.v1" {
            return Err(migration_err(format!(
                "unexpected record_kind `{}`",
                self.record_kind
            )));
        }
        if self.schema_version != RECORD_SCHEMA_VERSION {
            return Err(migration_err(format!(
                "unsupported schema_version `{}`",
                self.schema_version
            )));
        }
        for (name, value) in [
            ("migration_id", &self.migration_id),
            ("state_schema_before", &self.state_schema_before),
            ("state_schema_after", &self.state_schema_after),
        ] {
            if !non_empty(value) {
                return Err(migration_err(format!("{} must not be empty", name)));
            }
        }
        for (name, value) in [
            ("from_generation", &self.from_generation),
            ("to_generation", &self.to_generation),
        ] {
            if parse_generation_prefix(value).is_none() {
                return Err(migration_err(format!(
                    "{} `{}` is not a canonical generation id",
                    name, value
                )));
            }
        }
        if self.from_generation == self.to_generation {
            return Err(migration_err(
                "from_generation and to_generation must differ",
            ));
        }
        if self.transform_rules.is_empty() {
            return Err(migration_err("transform_rules must not be empty"));
        }
        for rule in &self.transform_rules {
            if !non_empty(rule) {
                return Err(migration_err("transform_rules entries must not be empty"));
            }
        }
        if self.validation_checks.is_empty() {
            return Err(migration_err("validation_checks must not be empty"));
        }
        let mut check_ids = BTreeSet::new();
        for check in &self.validation_checks {
            if !non_empty(&check.check_id) || !non_empty(&check.description) {
                return Err(migration_err(
                    "validation_checks require non-empty check_id and description",
                ));
            }
            if !check_ids.insert(check.check_id.clone()) {
                return Err(migration_err(format!(
                    "duplicate validation check id `{}`",
                    check.check_id
                )));
            }
        }
        let mut incompatible = BTreeSet::new();
        for field in &self.incompatible_fields {
            if !non_empty(field) {
                return Err(migration_err(
                    "incompatible_fields entries must not be empty",
                ));
            }
            if !incompatible.insert(field.clone()) {
                return Err(migration_err(format!(
                    "duplicate incompatible field `{}`",
                    field
                )));
            }
        }
        if self.direction == MigrationDirection::Forward && !self.incompatible_fields.is_empty() {
            return Err(migration_err(
                "forward migration with non-empty incompatible_fields is rejected",
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        jobj(&[
            ("record_kind", jstr("themis.state_migration_contract.v1")),
            ("schema_version", jstr(RECORD_SCHEMA_VERSION)),
            ("migration_id", jstr(&self.migration_id)),
            ("from_generation", jstr(&self.from_generation)),
            ("to_generation", jstr(&self.to_generation)),
            ("state_schema_before", jstr(&self.state_schema_before)),
            ("state_schema_after", jstr(&self.state_schema_after)),
            ("direction", jstr(self.direction.as_str())),
            (
                "transform_rules",
                jarr(
                    &self
                        .transform_rules
                        .iter()
                        .map(|rule| jstr(rule))
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "validation_checks",
                jarr(
                    &self
                        .validation_checks
                        .iter()
                        .map(|check| check.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "incompatible_fields",
                jarr(
                    &self
                        .incompatible_fields
                        .iter()
                        .map(|field| jstr(field))
                        .collect::<Vec<_>>(),
                ),
            ),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationValidation {
    pub migration_id: String,
    pub validated: bool,
    pub checks: Vec<MigrationCheckResult>,
    pub failing_check_ids: Vec<String>,
    pub action: MigrationAction,
}

impl MigrationValidation {
    pub fn validate_shape(&self) -> Result<(), EvolutionError> {
        let err = |message: &str| {
            EvolutionError::new(
                EvolutionErrorCode::MigrationValidation,
                format!("REV-E-MIGRATION: {}", message),
            )
        };
        if !non_empty(&self.migration_id) {
            return Err(err("migration_id must not be empty"));
        }
        if !self.validated && self.action == MigrationAction::Proceed {
            return Err(err("validated false cannot have action proceed"));
        }
        if self.validated && !self.failing_check_ids.is_empty() {
            return Err(err("validated true cannot have failing_check_ids"));
        }
        if self.validated && self.action != MigrationAction::Proceed {
            return Err(err("validated true requires action proceed"));
        }
        Ok(())
    }

    pub fn to_json(&self) -> String {
        jobj(&[
            ("record_kind", jstr("themis.migration_validation.v1")),
            ("schema_version", jstr(RECORD_SCHEMA_VERSION)),
            ("migration_id", jstr(&self.migration_id)),
            ("validated", jbool(self.validated).to_string()),
            (
                "checks",
                jarr(
                    &self
                        .checks
                        .iter()
                        .map(|check| check.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "failing_check_ids",
                jarr(
                    &self
                        .failing_check_ids
                        .iter()
                        .map(|id| jstr(id))
                        .collect::<Vec<_>>(),
                ),
            ),
            ("action", jstr(self.action.as_str())),
        ])
    }
}

pub type StateMap = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StateTransform {
    pub field_map: BTreeMap<String, String>,
    pub defaults: BTreeMap<String, String>,
}

pub fn apply_state_transform(
    contract: &StateMigrationContract,
    transform: &StateTransform,
    state: &StateMap,
) -> Result<StateMap, EvolutionError> {
    let err = |message: String| EvolutionError::new(EvolutionErrorCode::InvalidState, message);
    let mut out = BTreeMap::new();
    for (field, value) in state {
        if contract.incompatible_fields.iter().any(|f| f == field) {
            continue;
        }
        let target = match transform.field_map.get(field) {
            Some(target) => target,
            None => {
                return Err(err(format!(
                    "state field `{}` is not covered by field_map or incompatible_fields",
                    field
                )));
            }
        };
        if !contract
            .transform_rules
            .iter()
            .any(|rule| rule.contains(field.as_str()))
        {
            return Err(err(format!(
                "state field `{}` is not covered by any transform rule",
                field
            )));
        }
        if out.contains_key(target) {
            return Err(err(format!(
                "target field `{}` collides during state transform",
                target
            )));
        }
        out.insert(target.clone(), value.clone());
    }
    for (target, value) in &transform.defaults {
        if !out.contains_key(target) {
            out.insert(target.clone(), value.clone());
        }
    }
    Ok(out)
}

fn run_migration_validation(
    contract: &StateMigrationContract,
    state: &StateMap,
    transform: &StateTransform,
) -> MigrationValidation {
    let mut before_fields = BTreeSet::new();
    for field in transform.field_map.keys() {
        before_fields.insert(field.clone());
    }
    for field in &contract.incompatible_fields {
        before_fields.insert(field.clone());
    }
    let before_covered = |field: &str| {
        contract.incompatible_fields.iter().any(|f| f == field)
            || contract
                .transform_rules
                .iter()
                .any(|rule| rule.contains(field))
    };

    let mut checks = Vec::with_capacity(contract.validation_checks.len());
    let mut failing = Vec::new();
    for check in &contract.validation_checks {
        let outcome = match check.check_id.as_str() {
            "STATE_FIELDS_PRESENT" => {
                if before_fields.iter().all(|field| state.contains_key(field)) {
                    CheckOutcome::Pass
                } else {
                    CheckOutcome::Fail
                }
            }
            "TRANSFORM_COVERAGE" => {
                let state_covered = state.keys().all(|field| {
                    transform.field_map.contains_key(field)
                        || contract.incompatible_fields.iter().any(|f| f == field)
                });
                let rules_cover = before_fields.iter().all(|field| before_covered(field));
                if state_covered && rules_cover {
                    CheckOutcome::Pass
                } else {
                    CheckOutcome::Fail
                }
            }
            "STATE_SCHEMA_MATCH" => {
                let subset = state.keys().all(|field| before_fields.contains(field));
                let rules_cover = before_fields.iter().all(|field| before_covered(field));
                if subset && rules_cover {
                    CheckOutcome::Pass
                } else {
                    CheckOutcome::Fail
                }
            }
            _ => CheckOutcome::Fail,
        };
        if outcome == CheckOutcome::Fail {
            failing.push(check.check_id.clone());
        }
        checks.push(MigrationCheckResult {
            check_id: check.check_id.clone(),
            outcome,
        });
    }
    let validated = !checks.iter().any(|c| c.outcome == CheckOutcome::Fail);
    let action = if validated {
        MigrationAction::Proceed
    } else {
        MigrationAction::AbortKeepOldGeneration
    };
    MigrationValidation {
        migration_id: contract.migration_id.clone(),
        validated,
        checks,
        failing_check_ids: failing,
        action,
    }
}

// ---------------------------------------------------------------------------
// Runtime evidence records
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationState {
    Current,
    Old,
    Reclaimed,
    Quarantined,
}

impl GenerationState {
    pub fn as_str(self) -> &'static str {
        match self {
            GenerationState::Current => "current",
            GenerationState::Old => "old",
            GenerationState::Reclaimed => "reclaimed",
            GenerationState::Quarantined => "quarantined",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleGenerationEvidence {
    pub module_id: String,
    pub generation: String,
    pub tier: Tier,
    pub carrier: Carrier,
    pub state: GenerationState,
    pub tir_hash: ShaRecord,
}

impl ModuleGenerationEvidence {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("module_id", jstr(&self.module_id)),
            ("generation", jstr(&self.generation)),
            ("tier", jstr(self.tier.as_str())),
            ("carrier", jstr(self.carrier.as_str())),
            ("state", jstr(self.state.as_str())),
            ("tir_hash", self.tir_hash.to_json()),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplacementOutcome {
    Committed,
    Aborted,
    RolledBack,
    RejectedThirdGeneration,
}

impl ReplacementOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            ReplacementOutcome::Committed => "committed",
            ReplacementOutcome::Aborted => "aborted",
            ReplacementOutcome::RolledBack => "rolled_back",
            ReplacementOutcome::RejectedThirdGeneration => "rejected_third_generation",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementEvent {
    pub event_id: String,
    pub module_id: String,
    pub from_generation: String,
    pub to_generation: String,
    pub migration_id: Option<String>,
    pub outcome: ReplacementOutcome,
    pub rejection_code: Option<String>,
}

impl ReplacementEvent {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("event_id", jstr(&self.event_id)),
            ("module_id", jstr(&self.module_id)),
            ("from_generation", jstr(&self.from_generation)),
            ("to_generation", jstr(&self.to_generation)),
            ("migration_id", jopt_str(&self.migration_id)),
            ("outcome", jstr(self.outcome.as_str())),
            ("rejection_code", jopt_str(&self.rejection_code)),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackResultKind {
    Succeeded,
    FailedNotAvailable,
    FailedValidation,
}

impl RollbackResultKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RollbackResultKind::Succeeded => "succeeded",
            RollbackResultKind::FailedNotAvailable => "failed_not_available",
            RollbackResultKind::FailedValidation => "failed_validation",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackStateMigration {
    None,
    ReverseApplied,
    IrreversibleNoReverse,
}

impl RollbackStateMigration {
    pub fn as_str(self) -> &'static str {
        match self {
            RollbackStateMigration::None => "none",
            RollbackStateMigration::ReverseApplied => "reverse_applied",
            RollbackStateMigration::IrreversibleNoReverse => "irreversible_no_reverse",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackEvent {
    pub event_id: String,
    pub module_id: String,
    pub from_generation: String,
    pub to_generation: String,
    pub result: RollbackResultKind,
    pub state_migration: RollbackStateMigration,
}

impl RollbackEvent {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("event_id", jstr(&self.event_id)),
            ("module_id", jstr(&self.module_id)),
            ("from_generation", jstr(&self.from_generation)),
            ("to_generation", jstr(&self.to_generation)),
            ("result", jstr(self.result.as_str())),
            ("state_migration", jstr(self.state_migration.as_str())),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisorEventKind {
    HealthProbe,
    Restart,
    Escalation,
    FaultInjection,
    Recovery,
    GenerationArchiveRetained,
    DurableStateRestored,
}

impl SupervisorEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SupervisorEventKind::HealthProbe => "health_probe",
            SupervisorEventKind::Restart => "restart",
            SupervisorEventKind::Escalation => "escalation",
            SupervisorEventKind::FaultInjection => "fault_injection",
            SupervisorEventKind::Recovery => "recovery",
            SupervisorEventKind::GenerationArchiveRetained => "generation_archive_retained",
            SupervisorEventKind::DurableStateRestored => "durable_state_restored",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorEvent {
    pub event_id: String,
    pub supervisor_id: String,
    pub event: SupervisorEventKind,
    pub detail: String,
}

impl SupervisorEvent {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("event_id", jstr(&self.event_id)),
            ("supervisor_id", jstr(&self.supervisor_id)),
            ("event", jstr(self.event.as_str())),
            ("detail", jstr(&self.detail)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeEvidence {
    pub runtime_evidence_version: String,
    pub evidence_class: String,
    pub build_artifact_hash: ShaRecord,
    pub module_generations: Vec<ModuleGenerationEvidence>,
    pub replacement_events: Vec<ReplacementEvent>,
    pub rollback_events: Vec<RollbackEvent>,
    pub supervisor_events: Vec<SupervisorEvent>,
}

impl RuntimeEvidence {
    pub fn to_json(&self) -> String {
        jobj(&[
            ("record_kind", jstr("themis.runtime_evidence.v1")),
            ("schema_version", jstr(RECORD_SCHEMA_VERSION)),
            (
                "runtime_evidence_version",
                jstr(&self.runtime_evidence_version),
            ),
            ("evidence_class", jstr(&self.evidence_class)),
            ("build_artifact_hash", self.build_artifact_hash.to_json()),
            (
                "module_generations",
                jarr(
                    &self
                        .module_generations
                        .iter()
                        .map(|g| g.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "replacement_events",
                jarr(
                    &self
                        .replacement_events
                        .iter()
                        .map(|e| e.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "rollback_events",
                jarr(
                    &self
                        .rollback_events
                        .iter()
                        .map(|e| e.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "supervisor_events",
                jarr(
                    &self
                        .supervisor_events
                        .iter()
                        .map(|e| e.to_json())
                        .collect::<Vec<_>>(),
                ),
            ),
        ])
    }

    pub fn hash_hex(&self) -> String {
        sha256_hex(self.to_json().as_bytes())
    }

    pub fn validate_shape(&self) -> Result<(), EvolutionError> {
        let err = |message: String| EvolutionError::new(EvolutionErrorCode::InvalidState, message);
        if self.runtime_evidence_version != "0.0.1" {
            return Err(err(format!(
                "unsupported runtime_evidence_version `{}`",
                self.runtime_evidence_version
            )));
        }
        if self.evidence_class != "test" {
            return Err(err(format!(
                "unsupported evidence_class `{}`",
                self.evidence_class
            )));
        }
        if let Err(code) = self.build_artifact_hash.validate() {
            return Err(err(format!(
                "invalid build_artifact_hash ({})",
                code.as_str()
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Runtime engine types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generation {
    pub number: u64,
    pub name: String,
    pub module_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitArtifact {
    Bytes(Vec<u8>),
    Container(Container),
    /// A decoded AOT native object for an L0-L3 `aot_native` unit.
    Native(NativeObject),
}

/// One callable native symbol of an AOT native object.
///
/// The runtime does not load Mach-O code into its own address space: the crate
/// is `#![forbid(unsafe_code)]` and std-only, so in-process `dlopen`/FFI is
/// outside its boundary. `themis-runtime` resolves dispatch slots against a
/// decoded native object and executes them in one of three ways:
///
/// - `Constant`: the deterministic fixture result.
/// - `Host`: a host-provided function pointer supplied through the native
///   symbol table (for example by a test or a safe host adapter).
/// - `Executable`: a native executable produced from the unit by the native
///   toolchain (for example `themis-build` executable mode). The runtime runs
///   the program as a child process and takes its exit status as the symbol
///   result; this is the process-isolated machine-code bridge.
#[derive(Clone)]
pub enum NativeFunction {
    Constant(Value),
    Host(fn(&[Value]) -> Result<Value, String>),
    Executable(NativeExecutable),
}

/// The process-isolated machine-code bridge: a native executable built from
/// the unit by the native toolchain.
///
/// The executable entry point takes no arguments and returns an `i64` exit
/// status (`themis_main () -> i64` in `themis-build` executable mode). The
/// runtime spawns the program directly (no shell), waits for it and maps the
/// exit status to `Value::I64`. The OS truncates the exit status to its
/// platform range (0..=255 on Unix); the bridge exposes that status verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeExecutable {
    pub program: PathBuf,
    pub working_dir: Option<PathBuf>,
}

impl fmt::Debug for NativeFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NativeFunction::Constant(value) => write!(f, "Constant({:?})", value),
            NativeFunction::Host(_) => f.write_str("Host(<fn>)"),
            NativeFunction::Executable(executable) => {
                write!(f, "Executable({})", executable.program.display())
            }
        }
    }
}

impl PartialEq for NativeFunction {
    fn eq(&self, other: &NativeFunction) -> bool {
        match (self, other) {
            (NativeFunction::Constant(left), NativeFunction::Constant(right)) => left == right,
            (NativeFunction::Host(left), NativeFunction::Host(right)) => {
                *left as usize == *right as usize
            }
            (NativeFunction::Executable(left), NativeFunction::Executable(right)) => left == right,
            _ => false,
        }
    }
}

impl Eq for NativeFunction {}

/// One entry of a native object's symbol table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeSymbol {
    pub params: Vec<TypeToken>,
    pub result: TypeToken,
    pub implementation: NativeFunction,
}

/// The runtime-side carrier of an L0-L3 `aot_native` unit: the decoded
/// identity of a `themis.module_meta.v1`-bearing native object plus its native
/// symbol table and ABI profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeObject {
    /// Native carrier format version. `"0.0.1"` is the supported format; any
    /// other value is an unsupported native asset (`REVO-ERR-TIER`).
    pub format_version: String,
    pub module_id: String,
    pub generation_id: String,
    pub tir_hash: ShaRecord,
    pub abi_profile: AbiProfile,
    /// Native symbols by assembler symbol name (the `target_symbol` of a
    /// dispatch slot).
    pub symbols: BTreeMap<String, NativeSymbol>,
}

/// The supported `aot_native` object format version.
pub const NATIVE_OBJECT_FORMAT_VERSION: &str = "0.0.1";

fn value_type_token(token: TypeToken) -> themis_vm::ValueType {
    match token {
        TypeToken::I64 => themis_vm::ValueType::I64,
        TypeToken::Bool => themis_vm::ValueType::Bool,
        TypeToken::Unit => themis_vm::ValueType::Unit,
        TypeToken::Text => themis_vm::ValueType::Text,
        TypeToken::Bytes => themis_vm::ValueType::Bytes,
        TypeToken::Fn => themis_vm::ValueType::Fn,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationRequest {
    pub contract: StateMigrationContract,
    pub transform: StateTransform,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceResult {
    pub generation: Generation,
    pub previous: Option<Generation>,
    pub migration_validation: Option<MigrationValidation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchTarget {
    pub export_name: String,
    pub slot_symbol: String,
    pub target_symbol: String,
    pub generation: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HandleId(u64);

impl HandleId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for HandleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnloadedGeneration {
    pub module_id: String,
    pub generation: Generation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackResult {
    pub current: Generation,
    pub previous: Generation,
    pub state_migration: RollbackStateMigration,
    pub event: RollbackEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ExportSignature {
    params: Vec<TypeToken>,
    result: TypeToken,
}

#[derive(Debug)]
struct GenerationData {
    generation: Generation,
    manifest: ReloadableUnitManifest,
    signatures: BTreeMap<String, ExportSignature>,
    body: GenerationBody,
}

#[derive(Debug)]
enum GenerationBody {
    Bytecode(Arc<Container>),
    Native(Arc<NativeObject>),
}

#[derive(Debug)]
struct GenerationHistory {
    generation: String,
    tier: Tier,
    carrier: Carrier,
    tir_hash: ShaRecord,
    state: GenerationState,
}

#[derive(Debug, Clone)]
struct StoredMigration {
    contract: StateMigrationContract,
    transform: StateTransform,
}

#[derive(Debug)]
struct ModuleState {
    next_number: u64,
    current: Option<Arc<GenerationData>>,
    old: Option<Arc<GenerationData>>,
    state: StateMap,
    last_migration: Option<StoredMigration>,
    generations: BTreeMap<u64, GenerationHistory>,
    quiescence: BTreeMap<String, QuiescenceRecord>,
}

impl ModuleState {
    fn new() -> ModuleState {
        ModuleState {
            next_number: 1,
            current: None,
            old: None,
            state: BTreeMap::new(),
            last_migration: None,
            generations: BTreeMap::new(),
            quiescence: BTreeMap::new(),
        }
    }
}

/// A frame pinned to the generation snapshot it entered.
#[derive(Debug)]
pub struct Frame {
    generation_data: Arc<GenerationData>,
    handle_id: HandleId,
    function_id: String,
}

impl Frame {
    pub fn generation(&self) -> Generation {
        self.generation_data.generation.clone()
    }

    pub fn handle_id(&self) -> HandleId {
        self.handle_id
    }

    pub fn invoke(&self, args: &[Value]) -> Result<Value, EvolutionError> {
        invoke_body(&self.generation_data.body, &self.function_id, args)
    }
}

fn invoke_body(
    body: &GenerationBody,
    function_id: &str,
    args: &[Value],
) -> Result<Value, EvolutionError> {
    match body {
        GenerationBody::Bytecode(container) => {
            themis_vm::execute_container(container.as_ref(), function_id, args).map_err(|error| {
                EvolutionError::new(
                    EvolutionErrorCode::VmError,
                    format!("{}: {}", error.code(), error),
                )
            })
        }
        GenerationBody::Native(native) => execute_native_symbol(native, function_id, args),
    }
}

/// Execute one native symbol through the runtime-side native symbol table.
///
/// The host boundary (or the native executable bridge) is responsible for
/// providing the code; the runtime enforces the declared arity and types and
/// maps a host or process failure to `REVO-ERR-VM` so a native symbol cannot
/// return a value outside the declared signature.
fn execute_native_symbol(
    native: &NativeObject,
    symbol_name: &str,
    args: &[Value],
) -> Result<Value, EvolutionError> {
    let symbol = native.symbols.get(symbol_name).ok_or_else(|| {
        EvolutionError::new(
            EvolutionErrorCode::Manifest,
            format!(
                "native symbol `{}` is not present in the native object of `{}`",
                symbol_name, native.module_id
            ),
        )
    })?;
    if args.len() != symbol.params.len() {
        return Err(EvolutionError::new(
            EvolutionErrorCode::VmError,
            format!(
                "native symbol `{}` expects {} argument(s), got {}",
                symbol_name,
                symbol.params.len(),
                args.len()
            ),
        ));
    }
    for (index, (arg, token)) in args.iter().zip(symbol.params.iter()).enumerate() {
        if arg.value_type() != value_type_token(*token) {
            return Err(EvolutionError::new(
                EvolutionErrorCode::VmError,
                format!(
                    "native symbol `{}` argument {} type disagreement",
                    symbol_name, index
                ),
            ));
        }
    }
    let result = match &symbol.implementation {
        NativeFunction::Constant(value) => value.clone(),
        NativeFunction::Host(function) => function(args).map_err(|message| {
            EvolutionError::new(
                EvolutionErrorCode::VmError,
                format!("native symbol `{}` failed: {}", symbol_name, message),
            )
        })?,
        NativeFunction::Executable(executable) => {
            execute_native_executable(executable, symbol_name, args)?
        }
    };
    if result.value_type() != value_type_token(symbol.result) {
        return Err(EvolutionError::new(
            EvolutionErrorCode::VmError,
            format!(
                "native symbol `{}` returned a value that disagrees with its declared result type",
                symbol_name
            ),
        ));
    }
    Ok(result)
}

fn stderr_tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(200);
    let tail: String = chars[start..].iter().collect();
    let tail = tail.replace('\n', " ").replace('\r', " ");
    format!("; stderr: {}", tail)
}

/// Run a native executable produced from the unit by the native toolchain and
/// map its exit status to the `i64` result of the bound symbol.
///
/// The executable is spawned directly (no shell) with captured stdout/stderr
/// and a null stdin. A spawn failure or termination by signal is
/// `REVO-ERR-VM`; a normal exit status is the result.
fn execute_native_executable(
    executable: &NativeExecutable,
    symbol_name: &str,
    args: &[Value],
) -> Result<Value, EvolutionError> {
    if !args.is_empty() {
        return Err(EvolutionError::new(
            EvolutionErrorCode::VmError,
            format!(
                "native executable symbol `{}` takes no arguments; the process entry point is nullary",
                symbol_name
            ),
        ));
    }
    let mut command = Command::new(&executable.program);
    if let Some(directory) = &executable.working_dir {
        command.current_dir(directory);
    }
    command.stdin(std::process::Stdio::null());
    let output = command.output().map_err(|error| {
        EvolutionError::new(
            EvolutionErrorCode::VmError,
            format!(
                "native executable `{}` for symbol `{}` could not run: {}",
                executable.program.display(),
                symbol_name,
                error
            ),
        )
    })?;
    match output.status.code() {
        Some(code) => Ok(Value::I64(code as i64)),
        None => Err(EvolutionError::new(
            EvolutionErrorCode::VmError,
            format!(
                "native executable `{}` for symbol `{}` terminated without an exit status{}",
                executable.program.display(),
                symbol_name,
                stderr_tail(&output.stderr)
            ),
        )),
    }
}

fn resolve_dispatch_slots(
    manifest: &ReloadableUnitManifest,
    validated: &themis_bytecode::ValidatedModule,
) -> Result<BTreeMap<String, ExportSignature>, EvolutionError> {
    if manifest.dispatch_slots.is_empty() {
        return Err(EvolutionError::new(
            EvolutionErrorCode::Manifest,
            "dispatch_slots must not be empty",
        ));
    }
    let mut signatures = BTreeMap::new();
    for slot in &manifest.dispatch_slots {
        let function = validated
            .functions()
            .iter()
            .find(|function| function.function_id == slot.target_symbol)
            .ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::Manifest,
                    format!(
                        "dispatch slot `{}` targets unknown function `{}`",
                        slot.export_name, slot.target_symbol
                    ),
                )
            })?;
        let signature = ExportSignature {
            params: function.params.iter().map(|(_, ty)| *ty).collect(),
            result: function.result,
        };
        signatures.insert(slot.export_name.clone(), signature);
    }
    Ok(signatures)
}

fn resolve_native_dispatch_slots(
    manifest: &ReloadableUnitManifest,
    native: &NativeObject,
) -> Result<BTreeMap<String, ExportSignature>, EvolutionError> {
    if manifest.dispatch_slots.is_empty() {
        return Err(EvolutionError::new(
            EvolutionErrorCode::Manifest,
            "dispatch_slots must not be empty",
        ));
    }
    let mut signatures = BTreeMap::new();
    for slot in &manifest.dispatch_slots {
        let symbol = native.symbols.get(&slot.target_symbol).ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::Manifest,
                format!(
                    "dispatch slot `{}` targets native symbol `{}` absent from the native object",
                    slot.export_name, slot.target_symbol
                ),
            )
        })?;
        if let NativeFunction::Constant(value) = &symbol.implementation {
            if value.value_type() != value_type_token(symbol.result) {
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Manifest,
                    format!(
                        "native symbol `{}` carries a constant that disagrees with its declared result type",
                        slot.target_symbol
                    ),
                ));
            }
        }
        if matches!(symbol.implementation, NativeFunction::Executable(_))
            && (!symbol.params.is_empty() || symbol.result != TypeToken::I64)
        {
            return Err(EvolutionError::new(
                EvolutionErrorCode::Tier,
                format!(
                    "native executable symbol `{}` must be a nullary i64 entry point; the executable bridge maps the process exit status to i64",
                    slot.target_symbol
                ),
            ));
        }
        signatures.insert(
            slot.export_name.clone(),
            ExportSignature {
                params: symbol.params.clone(),
                result: symbol.result,
            },
        );
    }
    Ok(signatures)
}

fn resolve_bytecode_artifact(
    manifest: &ReloadableUnitManifest,
    container: Container,
) -> Result<(Container, BTreeMap<String, ExportSignature>), EvolutionError> {
    let validated = themis_bytecode::validate(&container).map_err(|error| {
        EvolutionError::new(
            EvolutionErrorCode::InvalidContainer,
            format!("container validation rejected with {}", error),
        )
    })?;
    let header = &container.header;
    let manifest_err = |message: String| EvolutionError::new(EvolutionErrorCode::Manifest, message);
    if manifest.module_id != header.module_id || manifest.module_id != validated.module_id() {
        return Err(manifest_err(format!(
            "manifest module_id `{}` disagrees with container module_id `{}`",
            manifest.module_id, header.module_id
        )));
    }
    if manifest.generation != header.generation_id {
        return Err(manifest_err(format!(
            "manifest generation `{}` disagrees with container generation `{}`",
            manifest.generation, header.generation_id
        )));
    }
    if manifest.tir_hash.canonicalization_version != header.tir_hash.canonicalization_version
        || manifest.tir_hash.hash_algorithm != header.tir_hash.hash_algorithm
        || manifest.tir_hash.digest != header.tir_hash.digest
    {
        return Err(manifest_err(
            "manifest tir_hash disagrees with container tir_hash".to_string(),
        ));
    }
    if manifest.bytecode_version.as_deref() != Some(container.format_version.as_str()) {
        return Err(manifest_err(format!(
            "manifest bytecode_version {:?} disagrees with container format_version `{}`",
            manifest.bytecode_version, container.format_version
        )));
    }
    if parse_generation_name(&header.module_id, &header.generation_id).is_none() {
        return Err(manifest_err(format!(
            "container generation `{}` is not canonical for module `{}`",
            header.generation_id, header.module_id
        )));
    }
    let signatures = resolve_dispatch_slots(manifest, &validated)?;
    Ok((container, signatures))
}

fn resolve_native_artifact(
    manifest: &ReloadableUnitManifest,
    native: NativeObject,
) -> Result<(NativeObject, BTreeMap<String, ExportSignature>), EvolutionError> {
    if native.format_version != NATIVE_OBJECT_FORMAT_VERSION {
        return Err(EvolutionError::new(
            EvolutionErrorCode::Tier,
            format!(
                "unsupported aot_native object format version `{}`; supported format is `{}`",
                native.format_version, NATIVE_OBJECT_FORMAT_VERSION
            ),
        ));
    }
    let manifest_err = |message: String| EvolutionError::new(EvolutionErrorCode::Manifest, message);
    if !is_valid_module_id(&native.module_id)
        || parse_generation_name(&native.module_id, &native.generation_id).is_none()
    {
        return Err(manifest_err(
            "native object identity is not a canonical module/generation pair".to_string(),
        ));
    }
    if manifest.module_id != native.module_id {
        return Err(manifest_err(format!(
            "manifest module_id `{}` disagrees with native object module_id `{}`",
            manifest.module_id, native.module_id
        )));
    }
    if manifest.generation != native.generation_id {
        return Err(manifest_err(format!(
            "manifest generation `{}` disagrees with native object generation_id `{}`",
            manifest.generation, native.generation_id
        )));
    }
    if manifest.tir_hash != native.tir_hash {
        return Err(manifest_err(
            "manifest tir_hash disagrees with native object tir_hash".to_string(),
        ));
    }
    let signatures = resolve_native_dispatch_slots(manifest, &native)?;
    Ok((native, signatures))
}

pub struct EvolutionRuntime {
    build_artifact_hash: ShaRecord,
    modules: BTreeMap<String, ModuleState>,
    handles: BTreeMap<HandleId, ReachabilityHandle>,
    next_handle_id: u64,
    next_sequence: u64,
    query_seq: u64,
    migration_validations: Vec<MigrationValidation>,
    replacement_events: Vec<ReplacementEvent>,
    rollback_events: Vec<RollbackEvent>,
    supervisor_events: Vec<SupervisorEvent>,
    next_replacement_id: u64,
    next_rollback_id: u64,
    next_supervisor_id: u64,
}

impl EvolutionRuntime {
    pub fn new(build_artifact_hash: ShaRecord) -> EvolutionRuntime {
        EvolutionRuntime {
            build_artifact_hash,
            modules: BTreeMap::new(),
            handles: BTreeMap::new(),
            next_handle_id: 1,
            next_sequence: 1,
            query_seq: 1,
            migration_validations: Vec::new(),
            replacement_events: Vec::new(),
            rollback_events: Vec::new(),
            supervisor_events: Vec::new(),
            next_replacement_id: 1,
            next_rollback_id: 1,
            next_supervisor_id: 1,
        }
    }

    pub fn build_artifact_hash(&self) -> &ShaRecord {
        &self.build_artifact_hash
    }

    fn push_replacement_event(
        &mut self,
        module_id: &str,
        from_generation: &str,
        to_generation: &str,
        migration_id: Option<String>,
        outcome: ReplacementOutcome,
        rejection_code: Option<&str>,
    ) -> ReplacementEvent {
        let event = ReplacementEvent {
            event_id: format!("repl-{:04}", self.next_replacement_id),
            module_id: module_id.to_string(),
            from_generation: from_generation.to_string(),
            to_generation: to_generation.to_string(),
            migration_id,
            outcome,
            rejection_code: rejection_code.map(|code| code.to_string()),
        };
        self.next_replacement_id += 1;
        self.replacement_events.push(event.clone());
        event
    }

    fn push_rollback_event(
        &mut self,
        module_id: &str,
        from_generation: &str,
        to_generation: &str,
        result: RollbackResultKind,
        state_migration: RollbackStateMigration,
    ) -> RollbackEvent {
        let event = RollbackEvent {
            event_id: format!("rb-{:04}", self.next_rollback_id),
            module_id: module_id.to_string(),
            from_generation: from_generation.to_string(),
            to_generation: to_generation.to_string(),
            result,
            state_migration,
        };
        self.next_rollback_id += 1;
        self.rollback_events.push(event.clone());
        event
    }

    pub fn load_unit(
        &mut self,
        manifest: &ReloadableUnitManifest,
        artifact: UnitArtifact,
    ) -> Result<Generation, EvolutionError> {
        self.replace_unit(manifest, artifact, None)
            .map(|result| result.generation)
    }

    pub fn replace_unit(
        &mut self,
        manifest: &ReloadableUnitManifest,
        artifact: UnitArtifact,
        migration: Option<MigrationRequest>,
    ) -> Result<ReplaceResult, EvolutionError> {
        // Step 1: manifest shape and tier/carrier discipline.
        manifest.validate()?;

        // Step 2 and step 3: decode and validate the artifact for the
        // manifest's carrier. A bytecode unit requires a bytecode artifact and
        // an L0-L3 unit requires an aot_native object; any other mapping is a
        // carrier discipline violation of section 1.1 (REVO-ERR-TIER). The
        // decoded artifact yields the generation body and the export
        // signatures used by the step 5 change-class check.
        let (body, new_signatures) = match (manifest.carrier, artifact) {
            (Carrier::Bytecode, UnitArtifact::Bytes(bytes)) => {
                let container = themis_bytecode::decode(&bytes).map_err(|error| {
                    EvolutionError::new(
                        EvolutionErrorCode::InvalidContainer,
                        format!("container decode rejected with {}", error),
                    )
                })?;
                let (container, signatures) = resolve_bytecode_artifact(manifest, container)?;
                (GenerationBody::Bytecode(Arc::new(container)), signatures)
            }
            (Carrier::Bytecode, UnitArtifact::Container(container)) => {
                let (container, signatures) = resolve_bytecode_artifact(manifest, container)?;
                (GenerationBody::Bytecode(Arc::new(container)), signatures)
            }
            (Carrier::Bytecode, UnitArtifact::Native(_)) => {
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Tier,
                    "a bytecode unit requires a bytecode artifact; an aot_native object is outside its carrier discipline",
                ));
            }
            (Carrier::AotNative, UnitArtifact::Native(native)) => {
                let (native, signatures) = resolve_native_artifact(manifest, native)?;
                (GenerationBody::Native(Arc::new(native)), signatures)
            }
            (Carrier::AotNative, UnitArtifact::Bytes(_) | UnitArtifact::Container(_)) => {
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Tier,
                    "an aot_native unit requires an aot_native object artifact; a bytecode artifact is outside its carrier discipline",
                ));
            }
        };
        let manifest_err =
            |message: String| EvolutionError::new(EvolutionErrorCode::Manifest, message);
        let incoming_number = parse_generation_name(&manifest.module_id, &manifest.generation)
            .ok_or_else(|| manifest_err("invalid manifest generation".to_string()))?;

        // Step 4: generation monotonicity and the two-generation bound.
        let existing = self.modules.get(&manifest.module_id);
        let next_number = existing.map(|m| m.next_number).unwrap_or(1);
        if incoming_number < next_number {
            return Err(EvolutionError::new(
                EvolutionErrorCode::InvalidState,
                "generation id is stale or reused",
            ));
        }
        if incoming_number > next_number {
            return Err(EvolutionError::new(
                EvolutionErrorCode::InvalidState,
                "generation id skips",
            ));
        }
        if incoming_number.checked_add(1).is_none() {
            return Err(EvolutionError::new(
                EvolutionErrorCode::InvalidState,
                "generation id space exhausted",
            ));
        }
        if let Some(module) = existing {
            if module.old.is_some() {
                let from_name = module
                    .current
                    .as_ref()
                    .map(|current| current.generation.name.clone())
                    .unwrap_or_else(|| manifest.generation.clone());
                let old_name = module
                    .old
                    .as_ref()
                    .map(|old| old.generation.name.clone())
                    .unwrap_or_default();
                self.push_replacement_event(
                    &manifest.module_id,
                    &from_name,
                    &manifest.generation,
                    None,
                    ReplacementOutcome::RejectedThirdGeneration,
                    Some("BC-GEN-THIRD-LOAD"),
                );
                return Err(EvolutionError::new(
                    EvolutionErrorCode::ThirdLoad,
                    format!(
                        "BC-GEN-THIRD-LOAD: module `{}` cannot load `{}` while old generation `{}` is retained; reclaim old before loading a third generation",
                        manifest.module_id, manifest.generation, old_name
                    ),
                ));
            }
        }

        let current_snapshot = self
            .modules
            .get(&manifest.module_id)
            .and_then(|module| module.current.as_ref())
            .map(Arc::clone);

        // A reload keeps the change-frequency tier and the carrier of the
        // module's current generation. Changing tier or carrier is not a
        // reloadable change of the same unit; it fails closed with
        // REVO-ERR-TIER before any layout or export comparison.
        if let Some(current) = &current_snapshot {
            if current.manifest.tier != manifest.tier
                || current.manifest.carrier != manifest.carrier
            {
                self.push_replacement_event(
                    &manifest.module_id,
                    &current.generation.name,
                    &manifest.generation,
                    None,
                    ReplacementOutcome::Aborted,
                    Some("REVO-ERR-TIER"),
                );
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Tier,
                    format!(
                        "generation `{}` changes the tier/carrier of module `{}` from {} {} to {} {}; a reload keeps the unit's tier and carrier",
                        manifest.generation,
                        manifest.module_id,
                        current.manifest.tier.as_str(),
                        current.manifest.carrier.as_str(),
                        manifest.tier.as_str(),
                        manifest.carrier.as_str()
                    ),
                ));
            }
        }

        // Step 5: change class. Compares export names and function signatures
        // (TIR-CHANGE-CLASS-01).
        if let Some(current) = &current_snapshot {
            let same_exports = current.signatures.len() == new_signatures.len()
                && current.signatures.iter().all(|(export_name, signature)| {
                    new_signatures.get(export_name) == Some(signature)
                });
            if !same_exports {
                self.push_replacement_event(
                    &manifest.module_id,
                    &current.generation.name,
                    &manifest.generation,
                    None,
                    ReplacementOutcome::Aborted,
                    Some("TIR-CHANGE-CLASS-01"),
                );
                return Err(EvolutionError::new(
                    EvolutionErrorCode::ChangeClass,
                    "TIR-CHANGE-CLASS-01: export set or export signature changed; only body-only changes are reloadable",
                ));
            }
            // Step 6: ABI compatibility. `abi_profile` (version, target
            // triple, structure classes) and the per-record `field_layout`
            // (record, field, offset, size, type) are compared. A layout
            // change that leaves the total size unchanged is still rejected
            // with REVO-ERR-ABI (LOAD-05); so is an incoming generation that
            // omits `field_layout` while the current generation carries it.
            if manifest.abi_profile != current.manifest.abi_profile {
                self.push_replacement_event(
                    &manifest.module_id,
                    &current.generation.name,
                    &manifest.generation,
                    None,
                    ReplacementOutcome::Aborted,
                    Some("REVO-ERR-ABI"),
                );
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Abi,
                    "abi_profile disagrees with the current generation",
                ));
            }
            if manifest.field_layout != current.manifest.field_layout {
                self.push_replacement_event(
                    &manifest.module_id,
                    &current.generation.name,
                    &manifest.generation,
                    None,
                    ReplacementOutcome::Aborted,
                    Some("REVO-ERR-ABI"),
                );
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Abi,
                    "field_layout disagrees with the current generation: a record field offset, size or type changed",
                ));
            }
        }

        // The ABI profile carried by a native object must agree with the
        // manifest that describes it; a disagreement is an ABI compatibility
        // failure even on the first load of a module.
        if let GenerationBody::Native(native) = &body {
            if native.abi_profile != manifest.abi_profile {
                let from_name = current_snapshot
                    .as_ref()
                    .map(|current| current.generation.name.clone())
                    .unwrap_or_else(|| manifest.generation.clone());
                self.push_replacement_event(
                    &manifest.module_id,
                    &from_name,
                    &manifest.generation,
                    None,
                    ReplacementOutcome::Aborted,
                    Some("REVO-ERR-ABI"),
                );
                return Err(EvolutionError::new(
                    EvolutionErrorCode::Abi,
                    "native object abi_profile disagrees with the manifest abi_profile",
                ));
            }
        }

        // Step 7: state migration and validation.
        let existing_state = self
            .modules
            .get(&manifest.module_id)
            .map(|module| module.state.clone())
            .unwrap_or_default();
        let current_generation = current_snapshot
            .as_ref()
            .map(|current| current.generation.clone());
        let mut transformed_state: Option<StateMap> = None;
        let mut committed_validation: Option<MigrationValidation> = None;
        let mut stored_migration: Option<StoredMigration> = None;
        let mut committed_migration_id: Option<String> = None;

        match migration {
            None => {
                if !existing_state.is_empty() {
                    let from_name = current_generation
                        .as_ref()
                        .map(|generation| generation.name.clone())
                        .unwrap_or_else(|| manifest.generation.clone());
                    self.push_replacement_event(
                        &manifest.module_id,
                        &from_name,
                        &manifest.generation,
                        None,
                        ReplacementOutcome::Aborted,
                        Some("REVO-ERR-MIGRATION"),
                    );
                    return Err(migration_err(
                        "module state is non-empty and no migration contract was supplied",
                    ));
                }
            }
            Some(request) => {
                let current = current_generation.as_ref().ok_or_else(|| {
                    migration_err("a migration contract requires an existing current generation")
                })?;
                request.contract.validate_shape()?;
                if request.contract.from_generation != current.name {
                    return Err(migration_err(format!(
                        "contract from_generation `{}` does not match current generation `{}`",
                        request.contract.from_generation, current.name
                    )));
                }
                if request.contract.to_generation != manifest.generation {
                    return Err(migration_err(format!(
                        "contract to_generation `{}` does not match incoming generation `{}`",
                        request.contract.to_generation, manifest.generation
                    )));
                }
                let validation = run_migration_validation(
                    &request.contract,
                    &existing_state,
                    &request.transform,
                );
                validation.validate_shape()?;
                self.migration_validations.push(validation.clone());
                if !validation.validated {
                    self.push_replacement_event(
                        &manifest.module_id,
                        &current.name,
                        &manifest.generation,
                        Some(request.contract.migration_id.clone()),
                        ReplacementOutcome::Aborted,
                        Some("REVO-ERR-MIGRATION-VALIDATION"),
                    );
                    return Err(migration_validation_err(format!(
                        "migration `{}` validation failed with failing checks {:?}",
                        request.contract.migration_id, validation.failing_check_ids
                    )));
                }
                match apply_state_transform(&request.contract, &request.transform, &existing_state)
                {
                    Ok(next_state) => {
                        transformed_state = Some(next_state);
                        committed_validation = Some(validation.clone());
                        committed_migration_id = Some(request.contract.migration_id.clone());
                        stored_migration = Some(StoredMigration {
                            contract: request.contract.clone(),
                            transform: request.transform.clone(),
                        });
                    }
                    Err(error) => {
                        let mut checks = validation.checks.clone();
                        checks.push(MigrationCheckResult {
                            check_id: "STATE_APPLICATION".to_string(),
                            outcome: CheckOutcome::Fail,
                        });
                        let mut failing = validation.failing_check_ids.clone();
                        if !failing.iter().any(|id| id == "STATE_APPLICATION") {
                            failing.push("STATE_APPLICATION".to_string());
                        }
                        let rollback_validation = MigrationValidation {
                            migration_id: request.contract.migration_id.clone(),
                            validated: false,
                            checks,
                            failing_check_ids: failing,
                            action: MigrationAction::RejectSwitchRollback,
                        };
                        self.migration_validations.push(rollback_validation);
                        self.push_replacement_event(
                            &manifest.module_id,
                            &current.name,
                            &manifest.generation,
                            Some(request.contract.migration_id.clone()),
                            ReplacementOutcome::RolledBack,
                            Some("REVO-ERR-MIGRATION"),
                        );
                        self.push_rollback_event(
                            &manifest.module_id,
                            &manifest.generation,
                            &current.name,
                            RollbackResultKind::FailedValidation,
                            RollbackStateMigration::None,
                        );
                        return Err(migration_err(format!(
                            "state incompatibility rejected switch: {}",
                            error.message
                        )));
                    }
                }
            }
        }

        // Step 8: single atomic commit.
        let new_generation = Generation {
            number: incoming_number,
            name: manifest.generation.clone(),
            module_id: manifest.module_id.clone(),
        };
        let generation_data = Arc::new(GenerationData {
            generation: new_generation.clone(),
            manifest: manifest.clone(),
            signatures: new_signatures,
            body,
        });
        let previous = current_snapshot
            .as_ref()
            .map(|current| current.generation.clone());
        {
            let module = self
                .modules
                .entry(manifest.module_id.clone())
                .or_insert_with(ModuleState::new);
            if let Some(prev) = &previous {
                if let Some(history) = module.generations.get_mut(&prev.number) {
                    history.state = GenerationState::Old;
                }
            }
            module.old = module.current.take();
            module.current = Some(generation_data);
            module.next_number = incoming_number + 1;
            if let Some(state) = transformed_state {
                module.state = state;
            }
            module.last_migration = stored_migration;
            module.generations.insert(
                incoming_number,
                GenerationHistory {
                    generation: manifest.generation.clone(),
                    tier: manifest.tier,
                    carrier: manifest.carrier,
                    tir_hash: manifest.tir_hash.clone(),
                    state: GenerationState::Current,
                },
            );
        }
        let from_name = previous
            .as_ref()
            .map(|generation| generation.name.clone())
            .unwrap_or_else(|| manifest.generation.clone());
        self.push_replacement_event(
            &manifest.module_id,
            &from_name,
            &manifest.generation,
            committed_migration_id,
            ReplacementOutcome::Committed,
            None,
        );
        Ok(ReplaceResult {
            generation: new_generation,
            previous,
            migration_validation: committed_validation,
        })
    }

    pub fn current_generation(&self, module_id: &str) -> Option<Generation> {
        self.modules
            .get(module_id)
            .and_then(|module| module.current.as_ref())
            .map(|current| current.generation.clone())
    }

    pub fn old_generation(&self, module_id: &str) -> Option<Generation> {
        self.modules
            .get(module_id)
            .and_then(|module| module.old.as_ref())
            .map(|old| old.generation.clone())
    }

    fn locate_active(
        &self,
        module_id: &str,
        generation_name: &str,
    ) -> Result<Arc<GenerationData>, EvolutionError> {
        let module = self.modules.get(module_id).ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::UnknownModule,
                format!("unknown module `{}`", module_id),
            )
        })?;
        if let Some(current) = &module.current {
            if current.generation.name == generation_name {
                return Ok(Arc::clone(current));
            }
        }
        if let Some(old) = &module.old {
            if old.generation.name == generation_name {
                return Ok(Arc::clone(old));
            }
        }
        Err(EvolutionError::new(
            EvolutionErrorCode::UnknownGeneration,
            format!(
                "generation `{}` is not active for module `{}`",
                generation_name, module_id
            ),
        ))
    }

    pub fn dispatch_target(&self, module_id: &str, export_name: &str) -> Option<DispatchTarget> {
        let current = self.modules.get(module_id)?.current.as_ref()?;
        let slot = current
            .manifest
            .dispatch_slots
            .iter()
            .find(|slot| slot.export_name == export_name)?;
        Some(DispatchTarget {
            export_name: slot.export_name.clone(),
            slot_symbol: slot.slot_symbol.clone(),
            target_symbol: slot.target_symbol.clone(),
            generation: current.generation.name.clone(),
        })
    }

    pub fn export_table(&self, module_id: &str) -> Vec<DispatchTarget> {
        let current = match self
            .modules
            .get(module_id)
            .and_then(|module| module.current.as_ref())
        {
            Some(current) => current,
            None => return Vec::new(),
        };
        let mut targets: Vec<DispatchTarget> = current
            .manifest
            .dispatch_slots
            .iter()
            .map(|slot| DispatchTarget {
                export_name: slot.export_name.clone(),
                slot_symbol: slot.slot_symbol.clone(),
                target_symbol: slot.target_symbol.clone(),
                generation: current.generation.name.clone(),
            })
            .collect();
        targets.sort_by(|a, b| a.export_name.cmp(&b.export_name));
        targets
    }

    fn execute_generation(
        generation: &GenerationData,
        module_id: &str,
        export_name: &str,
        args: &[Value],
    ) -> Result<Value, EvolutionError> {
        let slot = generation
            .manifest
            .dispatch_slots
            .iter()
            .find(|slot| slot.export_name == export_name)
            .ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::UnknownExport,
                    format!("unknown export `{}` in module `{}`", export_name, module_id),
                )
            })?;
        invoke_body(&generation.body, &slot.target_symbol, args)
    }

    pub fn call(
        &self,
        module_id: &str,
        export_name: &str,
        args: &[Value],
    ) -> Result<Value, EvolutionError> {
        let module = self.modules.get(module_id).ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::UnknownModule,
                format!("unknown module `{}`", module_id),
            )
        })?;
        let current = module.current.as_ref().ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::UnknownGeneration,
                format!("module `{}` has no current generation", module_id),
            )
        })?;
        Self::execute_generation(current, module_id, export_name, args)
    }

    pub fn call_generation(
        &self,
        module_id: &str,
        generation_name: &str,
        export_name: &str,
        args: &[Value],
    ) -> Result<Value, EvolutionError> {
        let generation = self.locate_active(module_id, generation_name)?;
        Self::execute_generation(&generation, module_id, export_name, args)
    }

    pub fn enter(&mut self, module_id: &str, export_name: &str) -> Result<Frame, EvolutionError> {
        let current = self
            .modules
            .get(module_id)
            .and_then(|module| module.current.as_ref())
            .map(|current| current.generation.name.clone())
            .ok_or_else(|| {
                if self.modules.contains_key(module_id) {
                    EvolutionError::new(
                        EvolutionErrorCode::UnknownGeneration,
                        format!("module `{}` has no current generation", module_id),
                    )
                } else {
                    EvolutionError::new(
                        EvolutionErrorCode::UnknownModule,
                        format!("unknown module `{}`", module_id),
                    )
                }
            })?;
        self.enter_generation(module_id, &current, export_name, "frame")
    }

    pub fn enter_generation(
        &mut self,
        module_id: &str,
        generation_name: &str,
        export_name: &str,
        owner: &str,
    ) -> Result<Frame, EvolutionError> {
        if !non_empty(owner) {
            return Err(EvolutionError::new(
                EvolutionErrorCode::InvalidState,
                "owner must not be empty",
            ));
        }
        let generation = self.locate_active(module_id, generation_name)?;
        let slot = generation
            .manifest
            .dispatch_slots
            .iter()
            .find(|slot| slot.export_name == export_name)
            .ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::UnknownExport,
                    format!("unknown export `{}` in module `{}`", export_name, module_id),
                )
            })?;
        let function_id = slot.target_symbol.clone();
        let handle_id = self.register_handle(
            module_id,
            generation_name,
            HandleCategory::StackFrame,
            owner,
        )?;
        Ok(Frame {
            generation_data: generation,
            handle_id,
            function_id,
        })
    }

    pub fn register_handle(
        &mut self,
        module_id: &str,
        generation_name: &str,
        category: HandleCategory,
        owner: &str,
    ) -> Result<HandleId, EvolutionError> {
        if !non_empty(owner) {
            return Err(EvolutionError::new(
                EvolutionErrorCode::InvalidState,
                "owner must not be empty",
            ));
        }
        // Fail closed on an active-generation miss before allocating anything.
        self.locate_active(module_id, generation_name)?;
        let id = self.next_handle_id;
        self.next_handle_id = id.checked_add(1).ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::InvalidHandle,
                "handle id space exhausted",
            )
        })?;
        let handle_id = HandleId(id);
        let registration_seq = self.next_sequence;
        self.next_sequence = registration_seq.checked_add(1).ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::InvalidHandle,
                "sequence space exhausted",
            )
        })?;
        let record = ReachabilityHandle {
            handle_id: format!("{}-{:04}", category.handle_prefix(), id),
            module_id: module_id.to_string(),
            generation: generation_name.to_string(),
            category,
            owner: owner.to_string(),
            state: HandleState::Held,
            registration_seq,
            released_seq: None,
        };
        self.handles.insert(handle_id, record);
        Ok(handle_id)
    }

    pub fn release_handle(&mut self, handle: HandleId) -> Result<(), EvolutionError> {
        let record = self.handles.get_mut(&handle).ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::InvalidHandle,
                format!("unknown handle {}", handle.as_u64()),
            )
        })?;
        if record.state != HandleState::Held {
            return Err(EvolutionError::new(
                EvolutionErrorCode::InvalidHandle,
                format!("handle {} is already released", handle.as_u64()),
            ));
        }
        let released_seq = self.next_sequence;
        self.next_sequence = released_seq.checked_add(1).ok_or_else(|| {
            EvolutionError::new(
                EvolutionErrorCode::InvalidHandle,
                "sequence space exhausted",
            )
        })?;
        record.state = HandleState::Released;
        record.released_seq = Some(released_seq);
        Ok(())
    }

    pub fn handle_record(&self, handle: HandleId) -> Option<ReachabilityHandle> {
        self.handles.get(&handle).cloned()
    }

    fn held_resources_filtered<F>(&self, filter: F) -> Vec<ReachableResource>
    where
        F: Fn(&ReachabilityHandle) -> bool,
    {
        let mut held: Vec<&ReachabilityHandle> = self
            .handles
            .values()
            .filter(|handle| handle.state == HandleState::Held && filter(handle))
            .collect();
        held.sort_by_key(|handle| handle.registration_seq);
        held.into_iter()
            .map(|handle| ReachableResource {
                handle_id: handle.handle_id.clone(),
                category: handle.category,
            })
            .collect()
    }

    pub fn reachable(&self, module_id: &str) -> Vec<ReachableResource> {
        let module = match self.modules.get(module_id) {
            Some(module) => module,
            None => return Vec::new(),
        };
        let mut active_names = Vec::new();
        if let Some(current) = &module.current {
            active_names.push(current.generation.name.clone());
        }
        if let Some(old) = &module.old {
            active_names.push(old.generation.name.clone());
        }
        self.held_resources_filtered(|handle| {
            handle.module_id == module_id
                && active_names.iter().any(|name| name == &handle.generation)
        })
    }

    pub fn reachable_resources(
        &self,
        module_id: &str,
        generation_name: &str,
    ) -> Vec<ReachableResource> {
        self.held_resources_filtered(|handle| {
            handle.module_id == module_id && handle.generation == generation_name
        })
    }

    pub fn reachability_report(
        &mut self,
        module_id: &str,
        generation_name: &str,
    ) -> Result<ReachabilityReport, EvolutionError> {
        self.locate_active(module_id, generation_name)?;
        let query_seq = self.query_seq;
        self.query_seq += 1;
        let resources = self.reachable_resources(module_id, generation_name);
        let report = ReachabilityReport {
            module_id: module_id.to_string(),
            generation: generation_name.to_string(),
            query_seq,
            reclaimable: resources.is_empty(),
            reachable_resources: resources,
        };
        report.validate()?;
        Ok(report)
    }

    pub fn quiesce(
        &mut self,
        module_id: &str,
        generation_name: &str,
    ) -> Result<QuiescenceRecord, EvolutionError> {
        let generation = self.locate_active(module_id, generation_name)?;
        let report = self.reachability_report(module_id, generation_name)?;
        let accepted = report.reachable_resources.is_empty();
        let record = QuiescenceRecord {
            module_id: module_id.to_string(),
            generation: generation_name.to_string(),
            tier: generation.manifest.tier,
            quiescence_level: quiescence_level_for_tier(generation.manifest.tier),
            accepted,
            reachable_resources: report.reachable_resources.clone(),
            accepted_after_seq: if accepted {
                Some(report.query_seq)
            } else {
                None
            },
        };
        record.validate()?;
        if let Some(module) = self.modules.get_mut(module_id) {
            module
                .quiescence
                .insert(generation_name.to_string(), record.clone());
        }
        Ok(record)
    }

    pub fn unload(
        &mut self,
        module_id: &str,
        generation_name: &str,
    ) -> Result<UnloadedGeneration, EvolutionError> {
        let old_generation = {
            let module = self.modules.get(module_id).ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::UnknownModule,
                    format!("unknown module `{}`", module_id),
                )
            })?;
            let current_matches = module
                .current
                .as_ref()
                .map(|current| current.generation.name == generation_name)
                .unwrap_or(false);
            if current_matches {
                return Err(EvolutionError::new(
                    EvolutionErrorCode::InvalidState,
                    "cannot unload the current generation",
                ));
            }
            let old = match &module.old {
                Some(old) if old.generation.name == generation_name => old.generation.clone(),
                _ => {
                    return Err(EvolutionError::new(
                        EvolutionErrorCode::UnknownGeneration,
                        format!(
                            "generation `{}` is not an old generation of module `{}`",
                            generation_name, module_id
                        ),
                    ));
                }
            };
            old
        };
        let resources = self.reachable_resources(module_id, generation_name);
        if !resources.is_empty() {
            let message = format!(
                "REV-E-REACHABLE: cannot unload module `{}` generation `{}`; reachable_resources=[{}]; resource_details=[{}]",
                module_id,
                generation_name,
                format_resources(&resources),
                format_resource_details(&resources)
            );
            return Err(EvolutionError::with_resources(
                EvolutionErrorCode::Reachable,
                message,
                resources,
            ));
        }
        let accepted_quiescence = {
            let module = self.modules.get(module_id).ok_or_else(|| {
                EvolutionError::new(EvolutionErrorCode::UnknownModule, "unknown module")
            })?;
            module
                .quiescence
                .get(generation_name)
                .map(|record| {
                    record.accepted
                        && record.reachable_resources.is_empty()
                        && record.accepted_after_seq.is_some()
                })
                .unwrap_or(false)
        };
        if !accepted_quiescence {
            return Err(EvolutionError::new(
                EvolutionErrorCode::Quiesce,
                format!(
                    "REVO-ERR-QUIESCE: generation `{}` has no accepted quiescence record with an empty reachable set",
                    generation_name
                ),
            ));
        }
        // Reclamation of the generation record (its code/metadata cache) goes
        // only through the registry report and accepted quiescence gate; the
        // per-generation arena itself is not separately modelled in F1.
        {
            let module = self.modules.get_mut(module_id).ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::UnknownModule,
                    format!("unknown module `{}`", module_id),
                )
            })?;
            module.old = None;
            if let Some(history) = module.generations.get_mut(&old_generation.number) {
                history.state = GenerationState::Reclaimed;
            }
        }
        Ok(UnloadedGeneration {
            module_id: module_id.to_string(),
            generation: old_generation,
        })
    }

    pub fn rollback(&mut self, module_id: &str) -> Result<RollbackResult, EvolutionError> {
        let (current, old, last_migration) = {
            let module = self.modules.get(module_id).ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::UnknownModule,
                    format!("unknown module `{}`", module_id),
                )
            })?;
            let old = module.old.as_ref().ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::RollbackUnavailable,
                    format!("module `{}` has no old generation", module_id),
                )
            })?;
            let current = module.current.as_ref().ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::RollbackUnavailable,
                    format!("module `{}` has no current generation", module_id),
                )
            })?;
            (
                Arc::clone(current),
                Arc::clone(old),
                module.last_migration.clone(),
            )
        };

        let mut state_migration = RollbackStateMigration::None;
        let mut new_state: Option<StateMap> = None;

        if let Some(stored) = &last_migration {
            match stored.contract.direction {
                MigrationDirection::Irreversible => {
                    self.push_rollback_event(
                        module_id,
                        &current.generation.name,
                        &old.generation.name,
                        RollbackResultKind::FailedNotAvailable,
                        RollbackStateMigration::IrreversibleNoReverse,
                    );
                    return Err(EvolutionError::new(
                        EvolutionErrorCode::IrreversibleRollback,
                        "failed_not_available: irreversible_no_reverse; rollback after an irreversible migration is not available",
                    ));
                }
                MigrationDirection::Reverse => {
                    let mut inverse_map = BTreeMap::new();
                    let mut collision = false;
                    for (before, after) in &stored.transform.field_map {
                        if inverse_map.insert(after.clone(), before.clone()).is_some() {
                            collision = true;
                            break;
                        }
                    }
                    if collision {
                        self.push_rollback_event(
                            module_id,
                            &current.generation.name,
                            &old.generation.name,
                            RollbackResultKind::FailedValidation,
                            RollbackStateMigration::None,
                        );
                        return Err(migration_err(
                            "reverse transform cannot be derived: target field collision in field_map",
                        ));
                    }
                    let inverse = StateTransform {
                        field_map: inverse_map,
                        defaults: BTreeMap::new(),
                    };
                    let current_state = self
                        .modules
                        .get(module_id)
                        .map(|module| module.state.clone())
                        .unwrap_or_default();
                    match apply_state_transform(&stored.contract, &inverse, &current_state) {
                        Ok(reversed) => {
                            new_state = Some(reversed);
                            state_migration = RollbackStateMigration::ReverseApplied;
                        }
                        Err(error) => {
                            self.push_rollback_event(
                                module_id,
                                &current.generation.name,
                                &old.generation.name,
                                RollbackResultKind::FailedValidation,
                                RollbackStateMigration::None,
                            );
                            return Err(migration_err(format!(
                                "reverse state transform failed: {}",
                                error.message
                            )));
                        }
                    }
                }
                MigrationDirection::Forward => {
                    state_migration = RollbackStateMigration::None;
                }
            }
        }

        {
            let module = self.modules.get_mut(module_id).ok_or_else(|| {
                EvolutionError::new(
                    EvolutionErrorCode::UnknownModule,
                    format!("unknown module `{}`", module_id),
                )
            })?;
            module.current = Some(Arc::clone(&old));
            module.old = Some(Arc::clone(&current));
            module.last_migration = None;
            if let Some(reversed) = new_state {
                module.state = reversed;
            }
            if let Some(history) = module.generations.get_mut(&old.generation.number) {
                history.state = GenerationState::Current;
            }
            if let Some(history) = module.generations.get_mut(&current.generation.number) {
                history.state = GenerationState::Old;
            }
        }
        let event = self.push_rollback_event(
            module_id,
            &current.generation.name,
            &old.generation.name,
            RollbackResultKind::Succeeded,
            state_migration,
        );
        Ok(RollbackResult {
            current: old.generation.clone(),
            previous: current.generation.clone(),
            state_migration,
            event,
        })
    }

    pub fn state_map(&self, module_id: &str) -> StateMap {
        self.modules
            .get(module_id)
            .map(|module| module.state.clone())
            .unwrap_or_default()
    }

    pub fn seed_state(&mut self, module_id: &str, state: StateMap) {
        self.modules
            .entry(module_id.to_string())
            .or_insert_with(ModuleState::new)
            .state = state;
    }

    pub fn migration_validations(&self) -> &[MigrationValidation] {
        &self.migration_validations
    }

    pub fn record_supervisor_event(
        &mut self,
        supervisor_id: &str,
        event: SupervisorEventKind,
        detail: &str,
    ) -> String {
        let event_id = format!("sup-{:04}", self.next_supervisor_id);
        self.next_supervisor_id += 1;
        self.supervisor_events.push(SupervisorEvent {
            event_id: event_id.clone(),
            supervisor_id: supervisor_id.to_string(),
            event,
            detail: detail.to_string(),
        });
        event_id
    }

    pub fn runtime_evidence(&self) -> RuntimeEvidence {
        let mut module_generations = Vec::new();
        for (module_id, module) in &self.modules {
            for history in module.generations.values() {
                module_generations.push(ModuleGenerationEvidence {
                    module_id: module_id.clone(),
                    generation: history.generation.clone(),
                    tier: history.tier,
                    carrier: history.carrier,
                    state: history.state,
                    tir_hash: history.tir_hash.clone(),
                });
            }
        }
        RuntimeEvidence {
            runtime_evidence_version: "0.0.1".to_string(),
            evidence_class: "test".to_string(),
            build_artifact_hash: self.build_artifact_hash.clone(),
            module_generations,
            replacement_events: self.replacement_events.clone(),
            rollback_events: self.rollback_events.clone(),
            supervisor_events: self.supervisor_events.clone(),
        }
    }

    pub fn runtime_evidence_json(&self) -> String {
        self.runtime_evidence().to_json()
    }

    pub fn runtime_evidence_hash(&self) -> String {
        self.runtime_evidence().hash_hex()
    }

    pub fn is_generation_reclaimed(&self, module_id: &str, generation_name: &str) -> bool {
        self.modules
            .get(module_id)
            .map(|module| {
                module.generations.values().any(|history| {
                    history.generation == generation_name
                        && history.state == GenerationState::Reclaimed
                })
            })
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use themis_bytecode::{
        encode, Container, Header, Provenance, Section, TirHash, CODE_TAG, FORMAT_VERSION, MAGIC,
        REQUIRED_BIT, REQUIRED_TAG, SCHEMA_VERSION,
    };

    fn container(module_id: &str, generation: &str, function_id: &str, result: i64) -> Container {
        let module_payload = format!(
            "{{\"exports\":[{{\"function_id\":\"{function_id}\",\"symbol\":\"run\"}}],\"facts\":[{{\"analysis\":\"complete\",\"coverage\":\"absent\",\"fragment\":\"in\",\"obligation\":\"ownership\",\"subject\":\"{function_id}\"}},{{\"analysis\":\"complete\",\"coverage\":\"absent\",\"fragment\":\"in\",\"obligation\":\"lifetime\",\"subject\":\"{function_id}\"}},{{\"analysis\":\"complete\",\"coverage\":\"absent\",\"fragment\":\"in\",\"obligation\":\"effect\",\"subject\":\"{function_id}\"}},{{\"analysis\":\"complete\",\"coverage\":\"absent\",\"fragment\":\"in\",\"obligation\":\"capability\",\"subject\":\"{function_id}\"}}],\"functions\":[{{\"function_id\":\"{function_id}\",\"params\":[],\"result\":\"i64\"}}],\"generation_id\":\"{generation}\",\"kind\":\"module\",\"module_id\":\"{module_id}\"}}"
        )
        .into_bytes();
        let code_payload = format!(
            "{{\"functions\":[{{\"body\":{{\"items\":[{{\"id\":\"v0\",\"literal\":{result},\"op\":\"const\",\"type\":\"i64\"}}],\"term\":{{\"op\":\"return\",\"value\":\"v0\"}}}},\"function_id\":\"{function_id}\"}}],\"kind\":\"code\"}}"
        )
        .into_bytes();
        Container {
            magic: MAGIC.to_string(),
            format_version: FORMAT_VERSION.to_string(),
            schema_version: SCHEMA_VERSION.to_string(),
            header: Header {
                module_id: module_id.to_string(),
                generation_id: generation.to_string(),
                tir_hash: TirHash {
                    canonicalization_version: "0.0.5".to_string(),
                    hash_algorithm: "sha-256".to_string(),
                    digest: "a".repeat(64),
                },
                provenance: Provenance {
                    compiler_version: "0.0.1".to_string(),
                    toolchain_pin: None,
                },
            },
            sections: vec![
                Section {
                    tag: REQUIRED_TAG,
                    flags: REQUIRED_BIT,
                    payload: module_payload,
                },
                Section {
                    tag: CODE_TAG,
                    flags: 0,
                    payload: code_payload,
                },
            ],
        }
    }

    fn manifest(module_id: &str, generation: &str) -> ReloadableUnitManifest {
        ReloadableUnitManifest {
            record_kind: "themis.reloadable_unit_manifest.v1".to_string(),
            schema_version: RECORD_SCHEMA_VERSION.to_string(),
            module_id: module_id.to_string(),
            generation: generation.to_string(),
            tier: Tier::L4,
            carrier: Carrier::Bytecode,
            tir_hash: ShaRecord {
                canonicalization_version: "0.0.5".to_string(),
                hash_algorithm: "sha-256".to_string(),
                digest: "a".repeat(64),
            },
            bytecode_version: Some(FORMAT_VERSION.to_string()),
            abi_profile: AbiProfile {
                abi_profile_version: "0.0.1".to_string(),
                target_triple: "arm64-apple-macosx14.0.0".to_string(),
                structures: vec!["scalar".to_string()],
            },
            field_layout: None,
            dispatch_slots: vec![DispatchSlot {
                export_name: "run".to_string(),
                slot_symbol: "slot.run".to_string(),
                target_symbol: "f0".to_string(),
            }],
        }
    }

    #[test]
    fn evolution_hot_load_replace_and_reclaim() {
        let mut rt = EvolutionRuntime::new(ShaRecord::sha256_of(b"build"));
        let bytes1 = encode(&container("m.evo", "m.evo@g1", "f0", 1));
        let g1 = rt
            .load_unit(&manifest("m.evo", "m.evo@g1"), UnitArtifact::Bytes(bytes1))
            .expect("hot load gen1");
        assert_eq!(g1.number, 1);
        assert_eq!(rt.call("m.evo", "run", &[]), Ok(Value::I64(1)));
        let frame = rt.enter("m.evo", "run").expect("enter frame");
        assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));

        let bytes2 = encode(&container("m.evo", "m.evo@g2", "f0", 2));
        let replaced = rt
            .replace_unit(
                &manifest("m.evo", "m.evo@g2"),
                UnitArtifact::Bytes(bytes2),
                None,
            )
            .expect("replace gen2");
        assert_eq!(replaced.previous.map(|g| g.number), Some(1));
        assert_eq!(rt.call("m.evo", "run", &[]), Ok(Value::I64(2)));
        assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));

        let bytes3 = encode(&container("m.evo", "m.evo@g3", "f0", 3));
        let third = rt
            .load_unit(&manifest("m.evo", "m.evo@g3"), UnitArtifact::Bytes(bytes3))
            .expect_err("third load rejected");
        assert_eq!(third.code, EvolutionErrorCode::ThirdLoad);
        assert!(third.message.contains("BC-GEN-THIRD-LOAD"));

        let report = rt
            .reachability_report("m.evo", "m.evo@g1")
            .expect("report old");
        assert!(!report.reclaimable);
        assert_eq!(report.reachable_resources.len(), 1);

        rt.release_handle(frame.handle_id()).expect("release frame");
        let record = rt.quiesce("m.evo", "m.evo@g1").expect("quiesce old");
        assert!(record.accepted);
        let unloaded = rt.unload("m.evo", "m.evo@g1").expect("unload old");
        assert_eq!(unloaded.generation.number, 1);
        assert!(rt.is_generation_reclaimed("m.evo", "m.evo@g1"));
        assert!(rt.rollback("m.evo").is_err());

        let evidence = rt.runtime_evidence();
        evidence.validate_shape().expect("evidence shape");
        assert_eq!(evidence.replacement_events.len(), 3);
    }

    #[test]
    fn evolution_state_transform_checks_coverage_and_collisions() {
        let contract = StateMigrationContract {
            record_kind: "themis.state_migration_contract.v1".to_string(),
            schema_version: RECORD_SCHEMA_VERSION.to_string(),
            migration_id: "mig.1".to_string(),
            from_generation: "m@g1".to_string(),
            to_generation: "m@g2".to_string(),
            state_schema_before: "s1".to_string(),
            state_schema_after: "s2".to_string(),
            direction: MigrationDirection::Forward,
            transform_rules: vec!["a -> b".to_string()],
            validation_checks: vec![ValidationCheck {
                check_id: "STATE_FIELDS_PRESENT".to_string(),
                description: "fields".to_string(),
            }],
            incompatible_fields: vec![],
        };
        contract.validate_shape().expect("contract shape");
        let transform = StateTransform {
            field_map: BTreeMap::from([("a".to_string(), "b".to_string())]),
            defaults: BTreeMap::from([("c".to_string(), "d".to_string())]),
        };
        let state = BTreeMap::from([("a".to_string(), "x".to_string())]);
        let out = apply_state_transform(&contract, &transform, &state).expect("transform");
        assert_eq!(
            out,
            BTreeMap::from([
                ("b".to_string(), "x".to_string()),
                ("c".to_string(), "d".to_string())
            ])
        );
        let validation = run_migration_validation(&contract, &state, &transform);
        assert!(validation.validated);

        let uncovered = BTreeMap::from([("z".to_string(), "x".to_string())]);
        assert!(apply_state_transform(&contract, &transform, &uncovered).is_err());
    }
}

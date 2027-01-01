// SPDX-License-Identifier: Apache-2.0

//! Module interface extraction and canonical `themis.module_interface.v1`
//! records (stage 2a prototype of `docs/design/module-import-resolution.md`).
//!
//! The interface of a module is its exported surface only:
//!
//! - exported functions with their signatures, effect sets, grant requires
//!   rights and generic/lifetime parameter counts;
//! - exported constants with type and literal value;
//! - exported capabilities with their class;
//! - exported records and enums with their public definitions;
//! - the sorted direct imports with the provider interface hash each import
//!   was checked against.
//!
//! Private declarations and private bodies are never read by the extractor, so
//! a body-only change leaves the interface hash unchanged. Display names of
//! parameters and generic/lifetime parameters are alpha-normalized out of the
//! hash: generic parameters serialize as positional `generic` indices and
//! borrow regions as `region_param` indices when declared.
//!
//! The hash is the SHA-256 digest of the JCS (RFC 8785) canonical JSON of the
//! interface body, recorded as a digest record
//! `{canonicalization_version: "jcs-rfc8785-1", hash_algorithm: "sha-256",
//! digest}`. `package` and `compiler` metadata are outside the hash.
//!
//! Prototype limits (documented in `docs/module-imports.md`): refinement
//! predicates and non-literal exported constant expressions are rejected with
//! `MOD-ERR-UNSUPPORTED`; exported traits are not implementable in the parser
//! yet; only local private-type leaks are checked here (imported declarations
//! are checked by the linker against the provider interface); ABI/target pins
//! mirror `themis-llvm` constants until the ABI stage shares them.

use std::collections::BTreeMap;

use themis_parser::{
    Diagnostic, Expr, ExprKind, Exportable, GenericParam, Item, Module, ParamMod, Prim, Span, Type,
};
use themis_tir::Value;

use crate::diag::{diagnostic, file_span, sort_diagnostics};

pub const MODULE_INTERFACE_SCHEMA_VERSION: &str = "themis.module_interface.v1";
pub const INTERFACE_CANONICALIZATION_VERSION: &str = "jcs-rfc8785-1";
pub const INTERFACE_HASH_ALGORITHM: &str = "sha-256";
/// Mirrors `themis_llvm::ABI_PROFILE_VERSION`; the interface hash binds the ABI
/// profile it was extracted for. The ABI stage should re-export one constant.
pub const ABI_PROFILE_VERSION: &str = "0.0.1";
/// Mirrors `themis_llvm::TARGET_TRIPLE`; see the note on `ABI_PROFILE_VERSION`.
pub const TARGET_TRIPLE: &str = "arm64-apple-macosx14.0.0";

/// Digest record of the interface hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceHash {
    pub canonicalization_version: String,
    pub hash_algorithm: String,
    pub digest: String,
}

impl InterfaceHash {
    pub fn to_value(&self) -> Value {
        object(vec![
            (
                "canonicalization_version",
                string(&self.canonicalization_version),
            ),
            ("digest", string(&self.digest)),
            ("hash_algorithm", string(&self.hash_algorithm)),
        ])
    }

    /// Parse and validate a digest record. Any unsupported version, algorithm,
    /// malformed digest or unexpected field is rejected; callers report
    /// `MOD-ERR-INTERFACE-VERSION`.
    pub fn from_value(value: &Value) -> Result<InterfaceHash, String> {
        let Some(map) = value.as_object() else {
            return Err("interface hash must be a JSON object".to_string());
        };
        for key in map.keys() {
            if !matches!(
                key.as_str(),
                "canonicalization_version" | "hash_algorithm" | "digest"
            ) {
                return Err(format!("unexpected interface hash field `{}`", key));
            }
        }
        let canonicalization_version = map
            .get("canonicalization_version")
            .and_then(Value::as_str)
            .ok_or_else(|| "interface hash is missing `canonicalization_version`".to_string())?;
        if canonicalization_version != INTERFACE_CANONICALIZATION_VERSION {
            return Err(format!(
                "unsupported canonicalization_version `{}` (expected `{}`)",
                canonicalization_version, INTERFACE_CANONICALIZATION_VERSION
            ));
        }
        let hash_algorithm = map
            .get("hash_algorithm")
            .and_then(Value::as_str)
            .ok_or_else(|| "interface hash is missing `hash_algorithm`".to_string())?;
        if hash_algorithm != INTERFACE_HASH_ALGORITHM {
            return Err(format!(
                "unsupported hash_algorithm `{}` (expected `{}`)",
                hash_algorithm, INTERFACE_HASH_ALGORITHM
            ));
        }
        let digest = map
            .get("digest")
            .and_then(Value::as_str)
            .ok_or_else(|| "interface hash is missing `digest`".to_string())?;
        if digest.len() != 64
            || !digest
                .chars()
                .all(|ch| ch.is_ascii_digit() || ('a'..='f').contains(&ch))
        {
            return Err(format!(
                "interface digest must be 64 lowercase hexadecimal characters, got `{}`",
                digest
            ));
        }
        Ok(InterfaceHash {
            canonicalization_version: canonicalization_version.to_string(),
            hash_algorithm: hash_algorithm.to_string(),
            digest: digest.to_string(),
        })
    }

    pub fn digest_hex(&self) -> &str {
        &self.digest
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    Fn,
    Const,
    Capability,
}

impl ExportKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ExportKind::Fn => "fn",
            ExportKind::Const => "const",
            ExportKind::Capability => "capability",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueExport {
    pub name: String,
    pub version: i64,
    pub kind: ExportKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeExport {
    pub name: String,
    pub version: i64,
    /// `record` or `enum`.
    pub kind: &'static str,
    pub variants: Vec<String>,
}

/// The extracted public surface of one module.
#[derive(Debug, Clone)]
pub struct ModuleInterface {
    pub module_id: String,
    pub hash: InterfaceHash,
    /// The full `themis.module_interface.v1` record as a TIR value.
    pub record: Value,
    /// JCS canonical JSON of `record` (single line, no trailing newline).
    pub record_json: String,
    /// Sorted direct imports with the provider hash they were checked against.
    pub imports: Vec<(String, InterfaceHash)>,
    value_exports: BTreeMap<String, ValueExport>,
    type_exports: BTreeMap<String, TypeExport>,
}

impl ModuleInterface {
    /// Value-namespace export (function, constant or capability) by name.
    pub fn export_value(&self, name: &str) -> Option<&ValueExport> {
        self.value_exports.get(name)
    }

    /// Exported capability by name.
    pub fn export_capability(&self, name: &str) -> Option<&ValueExport> {
        self.value_exports
            .get(name)
            .filter(|entry| entry.kind == ExportKind::Capability)
    }

    /// Exported record or enum by name.
    pub fn export_type(&self, name: &str) -> Option<&TypeExport> {
        self.type_exports.get(name)
    }

    /// Variant names of an exported enum, or `None` when the enum is not
    /// exported (or the exported type is a record).
    pub fn exported_enum_variants(&self, name: &str) -> Option<&[String]> {
        self.type_exports
            .get(name)
            .filter(|entry| entry.kind == "enum")
            .map(|entry| entry.variants.as_slice())
    }

    /// All value-namespace exports (functions, constants, capabilities) in
    /// deterministic export-name order.
    pub fn value_exports(&self) -> impl Iterator<Item = &ValueExport> {
        self.value_exports.values()
    }

    /// All exported record/enum types in deterministic export-name order.
    pub fn type_exports(&self) -> impl Iterator<Item = &TypeExport> {
        self.type_exports.values()
    }

    pub fn import_hash(&self, module_id: &str) -> Option<&InterfaceHash> {
        self.imports
            .iter()
            .find(|(id, _)| id == module_id)
            .map(|(_, hash)| hash)
    }
}

/// A verified interface record (self-hash checked).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedInterface {
    pub module_id: String,
    pub hash: InterfaceHash,
}

#[derive(Debug, Clone)]
struct LocalType {
    exported: bool,
    is_trait: bool,
}

struct Extractor<'a> {
    module: &'a Module,
    module_id: String,
    provider_hashes: &'a BTreeMap<String, InterfaceHash>,
    alias_targets: BTreeMap<String, String>,
    local_types: BTreeMap<String, LocalType>,
    local_capabilities: BTreeMap<String, bool>,
    diags: Vec<Diagnostic>,
}

struct TypeScope<'a> {
    owner: &'a str,
    generics: &'a BTreeMap<String, usize>,
    regions: &'a BTreeMap<String, usize>,
}

// ---------------------------------------------------------------------------
// Small TIR value helpers
// ---------------------------------------------------------------------------

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn string(value: &str) -> Value {
    Value::String(value.to_string())
}

fn integer(value: i64) -> Value {
    Value::Int(value)
}

fn boolean(value: bool) -> Value {
    Value::Bool(value)
}

fn optional_string(value: Option<&str>) -> Value {
    match value {
        Some(value) => Value::String(value.to_string()),
        None => Value::Null,
    }
}

fn prim_name(kind: &Prim) -> &'static str {
    match kind {
        Prim::Int => "Int",
        Prim::Float => "Float",
        Prim::Bool => "Bool",
        Prim::Text => "Text",
        Prim::Bytes => "Bytes",
        Prim::Unit => "Unit",
        Prim::Allocator => "Allocator",
    }
}

fn modifier_name(modifier: &ParamMod) -> &'static str {
    match modifier {
        ParamMod::Move => "move",
        ParamMod::Allocator => "allocator",
        ParamMod::Grant => "grant",
        ParamMod::Region => "region",
        ParamMod::Cancel => "cancel",
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Extract the canonical interface of one module.
///
/// `provider_hashes` maps imported module IDs to the interface hashes of the
/// provider interfaces the module is checked against. The extractor never
/// reads provider bodies or private declarations; provider hashes are bound
/// into this module's interface through the sorted `imports` table.
pub fn extract_module_interface(
    module: &Module,
    provider_hashes: &BTreeMap<String, InterfaceHash>,
) -> Result<ModuleInterface, Vec<Diagnostic>> {
    let module_id = themis_parser::string_literal_value(&module.id.name);
    let mut extractor = Extractor {
        module,
        module_id,
        provider_hashes,
        alias_targets: BTreeMap::new(),
        local_types: BTreeMap::new(),
        local_capabilities: BTreeMap::new(),
        diags: Vec::new(),
    };
    extractor.collect_local_surface();
    let interface = extractor.run();
    if !extractor.diags.is_empty() {
        let mut diags = extractor.diags;
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    Ok(interface)
}

/// Parse and self-verify a `themis.module_interface.v1` record. The recorded
/// `interface_hash` is recomputed from the record body; a mismatch or an
/// unsupported schema/hash version is reported with the module diagnostic codes.
pub fn verify_interface_record(
    record: &Value,
    file: &str,
) -> Result<VerifiedInterface, Vec<Diagnostic>> {
    let mut diags: Vec<Diagnostic> = Vec::new();
    let span = file_span(file);
    let Some(map) = record.as_object() else {
        return Err(vec![diagnostic(
            "MOD-ERR-INTERFACE-VERSION",
            &span,
            vec!["a themis.module_interface.v1 JSON object".to_string()],
            "non-object interface record".to_string(),
            vec!["an interface record is a closed JSON object".to_string()],
            Vec::new(),
        )]);
    };
    let schema_version = map.get("schema_version").and_then(Value::as_str);
    if schema_version != Some(MODULE_INTERFACE_SCHEMA_VERSION) {
        let actual = match schema_version {
            Some(value) => format!("\"{}\"", value),
            None => "missing".to_string(),
        };
        return Err(vec![diagnostic(
            "MOD-ERR-INTERFACE-VERSION",
            &span,
            vec![format!("schema_version \"{}\"", MODULE_INTERFACE_SCHEMA_VERSION)],
            format!("schema_version {}", actual),
            vec!["only the themis.module_interface.v1 record shape is supported in this increment".to_string()],
            Vec::new(),
        )]);
    }
    let required = [
        "module_id",
        "abi_profile_version",
        "target_triple",
        "tir_schema_version",
        "exports",
        "types",
        "imports",
        "interface_hash",
    ];
    for key in required {
        if !map.contains_key(key) {
            diags.push(diagnostic(
                "MOD-ERR-INTERFACE-VERSION",
                &span,
                vec![format!("interface record field `{}`", key)],
                format!("missing interface record field `{}`", key),
                vec!["a themis.module_interface.v1 record carries the closed fields of the interface stage".to_string()],
                Vec::new(),
            ));
        }
    }
    if !diags.is_empty() {
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    let module_id = map
        .get("module_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    for key in ["abi_profile_version", "target_triple", "tir_schema_version"] {
        if map.get(key).and_then(Value::as_str).is_none() {
            diags.push(diagnostic(
                "MOD-ERR-INTERFACE-VERSION",
                &span,
                vec![format!("string interface record field `{}`", key)],
                format!("non-string interface record field `{}`", key),
                vec!["a themis.module_interface.v1 record carries the closed fields of the interface stage".to_string()],
                Vec::new(),
            ));
        }
    }
    for key in ["exports", "types", "imports"] {
        if map.get(key).and_then(Value::as_array).is_none() {
            diags.push(diagnostic(
                "MOD-ERR-INTERFACE-VERSION",
                &span,
                vec![format!("array interface record field `{}`", key)],
                format!("non-array interface record field `{}`", key),
                vec!["a themis.module_interface.v1 record carries the closed fields of the interface stage".to_string()],
                Vec::new(),
            ));
        }
    }
    // The record is closed for this increment: unknown fields are rejected
    // rather than silently ignored, and each table must be in canonical order.
    let allowed = [
        "schema_version",
        "module_id",
        "abi_profile_version",
        "target_triple",
        "tir_schema_version",
        "exports",
        "types",
        "imports",
        "package",
        "interface_hash",
        "compiler",
    ];
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            diags.push(diagnostic(
                "MOD-ERR-INTERFACE-VERSION",
                &span,
                vec!["only the closed themis.module_interface.v1 fields".to_string()],
                format!("unexpected interface record field `{}`", key),
                vec!["an interface record is closed for its record version".to_string()],
                Vec::new(),
            ));
        }
    }
    for (field, key) in [("exports", "name"), ("types", "name"), ("imports", "module_id")] {
        if let Some(entries) = map.get(field).and_then(Value::as_array) {
            let mut previous: Option<String> = None;
            for entry in entries {
                let Some(name) = entry.get(key).and_then(Value::as_str) else {
                    diags.push(diagnostic(
                        "MOD-ERR-INTERFACE-VERSION",
                        &span,
                        vec![format!("`{}` entries with string `{}`", field, key)],
                        format!("`{}` entry without string `{}`", field, key),
                        vec!["the interface tables are canonical and sorted".to_string()],
                        Vec::new(),
                    ));
                    continue;
                };
                if let Some(previous) = &previous {
                    if name <= previous.as_str() {
                        diags.push(diagnostic(
                            "MOD-ERR-INTERFACE-VERSION",
                            &span,
                            vec![format!("`{}` entries sorted by `{}` without duplicates", field, key)],
                            format!(
                                "`{}` entry `{}` follows `{}`",
                                field, name, previous
                            ),
                            vec!["the interface tables are canonical and sorted".to_string()],
                            Vec::new(),
                        ));
                    }
                }
                previous = Some(name.to_string());
            }
        }
    }
    if !diags.is_empty() {
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    let recorded_hash = match map.get("interface_hash") {
        Some(value) => match InterfaceHash::from_value(value) {
            Ok(hash) => hash,
            Err(reason) => {
                diags.push(diagnostic(
                    "MOD-ERR-INTERFACE-VERSION",
                    &span,
                    vec!["a supported interface hash digest record".to_string()],
                    reason,
                    vec!["the interface hash record is {canonicalization_version, hash_algorithm, digest} with jcs-rfc8785-1 and sha-256".to_string()],
                    Vec::new(),
                ));
                return Err(diags);
            }
        },
        None => return Err(diags),
    };
    if !diags.is_empty() {
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    let body = interface_body(
        record.get("module_id").unwrap_or(&Value::Null),
        record.get("exports").unwrap_or(&Value::Null),
        record.get("types").unwrap_or(&Value::Null),
        record.get("imports").unwrap_or(&Value::Null),
        record.get("abi_profile_version").and_then(Value::as_str).unwrap_or(""),
        record.get("target_triple").and_then(Value::as_str).unwrap_or(""),
        record.get("tir_schema_version").and_then(Value::as_str).unwrap_or(""),
    );
    let computed = match compute_hash(&body) {
        Ok(hash) => hash,
        Err(reason) => {
            return Err(vec![diagnostic(
                "MOD-ERR-INTERFACE-VERSION",
                &span,
                vec!["a hashable interface body".to_string()],
                reason,
                vec!["the interface body must be canonical JSON".to_string()],
                Vec::new(),
            )])
        }
    };
    if computed.digest != recorded_hash.digest {
        return Err(vec![diagnostic(
            "MOD-ERR-INTERFACE-MISMATCH",
            &span,
            vec![format!("interface hash {}", recorded_hash.digest)],
            format!("computed interface hash {}", computed.digest),
            vec!["the recorded interface hash must equal the hash recomputed from the record body; a tampered or stale record fails closed".to_string()],
            Vec::new(),
        )]);
    }
    Ok(VerifiedInterface {
        module_id,
        hash: recorded_hash,
    })
}

/// Read a provider interface record from JSON text and verify its self-hash.
pub fn verify_interface_json(text: &str, file: &str) -> Result<VerifiedInterface, Vec<Diagnostic>> {
    let value = themis_tir::parse_json_strict(text.as_bytes()).map_err(|error| {
        vec![diagnostic(
            "MOD-ERR-INTERFACE-VERSION",
            &file_span(file),
            vec!["valid JSON for an interface record".to_string()],
            format!("invalid JSON: {}", error.0),
            vec!["an interface record is a JSON object".to_string()],
            Vec::new(),
        )]
    })?;
    verify_interface_record(&value, file)
}

fn interface_body(
    module_id: &Value,
    exports: &Value,
    types: &Value,
    imports: &Value,
    abi_profile_version: &str,
    target_triple: &str,
    tir_schema_version: &str,
) -> Value {
    object(vec![
        ("schema_version", string(MODULE_INTERFACE_SCHEMA_VERSION)),
        ("module_id", module_id.clone()),
        (
            "abi_profile_version",
            string(abi_profile_version),
        ),
        ("target_triple", string(target_triple)),
        ("tir_schema_version", string(tir_schema_version)),
        ("exports", exports.clone()),
        ("types", types.clone()),
        ("imports", imports.clone()),
    ])
}

fn compute_hash(body: &Value) -> Result<InterfaceHash, String> {
    let bytes = themis_tir::canonical_json(body)
        .map_err(|error| format!("canonical JSON failed: {}", error))?;
    Ok(InterfaceHash {
        canonicalization_version: INTERFACE_CANONICALIZATION_VERSION.to_string(),
        hash_algorithm: INTERFACE_HASH_ALGORITHM.to_string(),
        digest: themis_tir::sha256_hex(&bytes),
    })
}

// ---------------------------------------------------------------------------
// Extractor
// ---------------------------------------------------------------------------

impl<'a> Extractor<'a> {
    fn collect_local_surface(&mut self) {
        for item in &self.module.items {
            match item {
                Item::Record(r) => {
                    self.local_types.entry(r.name.name.clone()).or_insert(LocalType {
                        exported: false,
                        is_trait: false,
                    });
                }
                Item::Enum(e) => {
                    self.local_types.entry(e.name.name.clone()).or_insert(LocalType {
                        exported: false,
                        is_trait: false,
                    });
                }
                Item::Trait(t) => {
                    self.local_types.entry(t.name.name.clone()).or_insert(LocalType {
                        exported: false,
                        is_trait: true,
                    });
                }
                Item::Capability(c) => {
                    self.local_capabilities
                        .entry(c.name.name.clone())
                        .or_insert(false);
                }
                Item::Export(export) => match &export.declaration {
                    Exportable::Record(r) => {
                        self.local_types.insert(
                            r.name.name.clone(),
                            LocalType {
                                exported: true,
                                is_trait: false,
                            },
                        );
                    }
                    Exportable::Enum(e) => {
                        self.local_types.insert(
                            e.name.name.clone(),
                            LocalType {
                                exported: true,
                                is_trait: false,
                            },
                        );
                    }
                    Exportable::Capability(c) => {
                        self.local_capabilities
                            .insert(c.name.name.clone(), true);
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        for import in &self.module.imports {
            let target = themis_parser::string_literal_value(&import.module_id.name);
            self.alias_targets
                .insert(import.alias.name.clone(), target);
        }
    }

    fn diag_private(&mut self, span: &Span, actual: String, constraint: &str) {
        self.diags.push(diagnostic(
            "MOD-ERR-PRIVATE",
            span,
            vec!["a built-in, locally exported or imported exported declaration".to_string()],
            actual,
            vec![constraint.to_string()],
            Vec::new(),
        ));
    }

    fn diag_unsupported(&mut self, span: &Span, actual: String) {
        self.diags.push(diagnostic(
            "MOD-ERR-UNSUPPORTED",
            span,
            vec!["a construct representable in themis.module_interface.v1".to_string()],
            actual,
            vec!["this construct is not yet represented in the interface record; Stage 2a fails closed instead of hashing an incomplete surface".to_string()],
            Vec::new(),
        ));
    }

    fn imports_value(&mut self) -> Value {
        let mut pairs: BTreeMap<String, InterfaceHash> = BTreeMap::new();
        for import in &self.module.imports {
            let target = themis_parser::string_literal_value(&import.module_id.name);
            match self.provider_hashes.get(&target) {
                Some(hash) => {
                    pairs.insert(target, hash.clone());
                }
                None => {
                    self.diags.push(diagnostic(
                        "MOD-ERR-MISSING",
                        &import.module_id.span,
                        vec![format!(
                            "a provider interface hash for imported module \"{}\"",
                            target
                        )],
                        format!("\"{}\"", target),
                        vec!["interface extraction binds every direct import to the provider interface hash it was checked against".to_string()],
                        Vec::new(),
                    ));
                }
            }
        }
        Value::Array(
            pairs
                .into_iter()
                .map(|(module_id, hash)| {
                    object(vec![
                        ("module_id", string(&module_id)),
                        ("interface_hash", hash.to_value()),
                    ])
                })
                .collect(),
        )
    }

    fn run(&mut self) -> ModuleInterface {
        let imports_value = self.imports_value();
        let mut value_exports: Vec<(String, Value)> = Vec::new();
        let mut type_exports: Vec<(String, Value)> = Vec::new();
        let mut value_map: BTreeMap<String, ValueExport> = BTreeMap::new();
        let mut type_map: BTreeMap<String, TypeExport> = BTreeMap::new();

        let items: Vec<Item> = self.module.items.clone();
        for item in &items {
            let Item::Export(export) = item else {
                continue;
            };
            let version = match export.version.name.parse::<i64>() {
                Ok(version) if version >= 1 => version,
                _ => {
                    self.diag_unsupported(
                        &export.version.span,
                        format!("export version `{}`", export.version.name),
                    );
                    continue;
                }
            };
            match &export.declaration {
                Exportable::Fn(function) => {
                    let signature = self.fn_signature(function);
                    let entry = object(vec![
                        ("name", string(&function.name.name)),
                        ("version", integer(version)),
                        ("kind", string("fn")),
                        ("signature", signature),
                    ]);
                    value_exports.push((function.name.name.clone(), entry));
                    value_map.entry(function.name.name.clone()).or_insert(ValueExport {
                        name: function.name.name.clone(),
                        version,
                        kind: ExportKind::Fn,
                    });
                }
                Exportable::Const(konst) => {
                    let owner = format!("const `{}`", konst.name.name);
                    let generic = BTreeMap::new();
                    let regions = BTreeMap::new();
                    let scope = TypeScope {
                        owner: &owner,
                        generics: &generic,
                        regions: &regions,
                    };
                    let ty = self.type_value(&konst.ty, &scope);
                    let value = self.const_value(&konst.value);
                    let entry = object(vec![
                        ("name", string(&konst.name.name)),
                        ("version", integer(version)),
                        ("kind", string("const")),
                        ("type", ty),
                        ("value", value),
                    ]);
                    value_exports.push((konst.name.name.clone(), entry));
                    value_map.entry(konst.name.name.clone()).or_insert(ValueExport {
                        name: konst.name.name.clone(),
                        version,
                        kind: ExportKind::Const,
                    });
                }
                Exportable::Capability(capability) => {
                    let entry = object(vec![
                        ("name", string(&capability.name.name)),
                        ("version", integer(version)),
                        ("kind", string("capability")),
                        (
                            "class",
                            optional_string(capability.class.map(|class| class.as_str())),
                        ),
                    ]);
                    value_exports.push((capability.name.name.clone(), entry));
                    value_map
                        .entry(capability.name.name.clone())
                        .or_insert(ValueExport {
                            name: capability.name.name.clone(),
                            version,
                            kind: ExportKind::Capability,
                        });
                }
                Exportable::Record(record) => {
                    let owner = format!("record `{}`", record.name.name);
                    let (generic_values, generic_names) =
                        self.generic_params(&record.generic_params, &owner);
                    let (lifetime_count, region_names) =
                        lifetime_scope(&record.lifetime_params);
                    let scope = TypeScope {
                        owner: &owner,
                        generics: &generic_names,
                        regions: &region_names,
                    };
                    let fields: Vec<Value> = record
                        .fields
                        .iter()
                        .map(|field| {
                            object(vec![
                                ("name", string(&field.name.name)),
                                ("type", self.type_value(&field.ty, &scope)),
                            ])
                        })
                        .collect();
                    let entry = object(vec![
                        ("name", string(&record.name.name)),
                        ("version", integer(version)),
                        ("kind", string("record")),
                        ("generic_params", Value::Array(generic_values)),
                        ("lifetime_params", integer(lifetime_count)),
                        ("fields", Value::Array(fields)),
                    ]);
                    type_exports.push((record.name.name.clone(), entry));
                    type_map.entry(record.name.name.clone()).or_insert(TypeExport {
                        name: record.name.name.clone(),
                        version,
                        kind: "record",
                        variants: Vec::new(),
                    });
                }
                Exportable::Enum(enumeration) => {
                    let owner = format!("enum `{}`", enumeration.name.name);
                    let (generic_values, generic_names) =
                        self.generic_params(&enumeration.generic_params, &owner);
                    let (lifetime_count, region_names) =
                        lifetime_scope(&enumeration.lifetime_params);
                    let scope = TypeScope {
                        owner: &owner,
                        generics: &generic_names,
                        regions: &region_names,
                    };
                    let variants: Vec<Value> = enumeration
                        .variants
                        .iter()
                        .map(|variant| {
                            let payload: Vec<Value> = variant
                                .payload
                                .iter()
                                .map(|payload| self.type_value(payload, &scope))
                                .collect();
                            object(vec![
                                ("name", string(&variant.name.name)),
                                ("payload", Value::Array(payload)),
                            ])
                        })
                        .collect();
                    let entry = object(vec![
                        ("name", string(&enumeration.name.name)),
                        ("version", integer(version)),
                        ("kind", string("enum")),
                        ("generic_params", Value::Array(generic_values)),
                        ("lifetime_params", integer(lifetime_count)),
                        ("variants", Value::Array(variants)),
                    ]);
                    type_exports.push((enumeration.name.name.clone(), entry));
                    type_map
                        .entry(enumeration.name.name.clone())
                        .or_insert(TypeExport {
                            name: enumeration.name.name.clone(),
                            version,
                            kind: "enum",
                            variants: enumeration
                                .variants
                                .iter()
                                .map(|variant| variant.name.name.clone())
                                .collect(),
                        });
                }
            }
        }

        value_exports.sort_by(|left, right| left.0.cmp(&right.0));
        type_exports.sort_by(|left, right| left.0.cmp(&right.0));
        let exports_value = Value::Array(value_exports.into_iter().map(|(_, value)| value).collect());
        let types_value = Value::Array(type_exports.into_iter().map(|(_, value)| value).collect());
        let module_id_value = string(&self.module_id);
        let body = interface_body(
            &module_id_value,
            &exports_value,
            &types_value,
            &imports_value,
            ABI_PROFILE_VERSION,
            TARGET_TRIPLE,
            themis_tir::TIR_SCHEMA_VERSION,
        );
        // `tests/imports` exercises the hash; a canonicalization failure here
        // would be an internal defect, so fall back to a deterministic empty
        // digest and let verification report the mismatch.
        let hash = compute_hash(&body).unwrap_or(InterfaceHash {
            canonicalization_version: INTERFACE_CANONICALIZATION_VERSION.to_string(),
            hash_algorithm: INTERFACE_HASH_ALGORITHM.to_string(),
            digest: "0".repeat(64),
        });
        let record = object(vec![
            ("schema_version", string(MODULE_INTERFACE_SCHEMA_VERSION)),
            ("module_id", module_id_value),
            ("abi_profile_version", string(ABI_PROFILE_VERSION)),
            ("target_triple", string(TARGET_TRIPLE)),
            ("tir_schema_version", string(themis_tir::TIR_SCHEMA_VERSION)),
            ("exports", exports_value),
            ("types", types_value),
            ("imports", imports_value),
            ("package", Value::Null),
            ("interface_hash", hash.to_value()),
            (
                "compiler",
                object(vec![
                    ("generator", string("themis-modules")),
                    ("version", string(env!("CARGO_PKG_VERSION"))),
                ]),
            ),
        ]);
        let record_json = themis_tir::canonical_json(&record)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_default();
        let imports: Vec<(String, InterfaceHash)> = provider_imports(&self.module, self.provider_hashes);
        ModuleInterface {
            module_id: self.module_id.clone(),
            hash,
            record,
            record_json,
            imports,
            value_exports: value_map,
            type_exports: type_map,
        }
    }

    fn fn_signature(&mut self, function: &themis_parser::FnDecl) -> Value {
        let owner = format!("fn `{}`", function.name.name);
        let (generic_values, generic_names) = self.generic_params(&function.generic_params, &owner);
        let (lifetime_count, region_names) = lifetime_scope(&function.lifetime_params);
        let scope = TypeScope {
            owner: &owner,
            generics: &generic_names,
            regions: &region_names,
        };
        let params: Vec<Value> = function
            .params
            .iter()
            .map(|param| {
                let mut requires: Vec<&str> = param.requires.iter().map(|right| right.as_str()).collect();
                requires.sort_unstable();
                object(vec![
                    ("type", self.type_value(&param.ty, &scope)),
                    (
                        "modifier",
                        optional_string(param.modifier.as_ref().map(modifier_name)),
                    ),
                    (
                        "requires",
                        Value::Array(requires.into_iter().map(string).collect()),
                    ),
                ])
            })
            .collect();
        let mut effects: Vec<String> = match &function.effects {
            themis_parser::Effects::None { .. } => Vec::new(),
            themis_parser::Effects::Set { refs, .. } => {
                refs.iter().map(|reference| reference.name.clone()).collect()
            }
        };
        effects.sort();
        effects.dedup();
        object(vec![
            ("generic_params", Value::Array(generic_values)),
            ("lifetime_params", integer(lifetime_count)),
            ("params", Value::Array(params)),
            ("result", self.type_value(&function.ret, &scope)),
            (
                "effects",
                Value::Array(effects.into_iter().map(|effect| string(&effect)).collect()),
            ),
            ("dependent", boolean(function.dependent)),
        ])
    }

    fn generic_params(
        &mut self,
        params: &[GenericParam],
        owner: &str,
    ) -> (Vec<Value>, BTreeMap<String, usize>) {
        let mut names = BTreeMap::new();
        let mut values = Vec::new();
        for (index, param) in params.iter().enumerate() {
            names.insert(param.name.name.clone(), index);
            let bound = match &param.bound {
                None => Value::Null,
                Some(bound) => {
                    if let Some(local) = self.local_types.get(&bound.name) {
                        if local.is_trait && !local.exported {
                            self.diag_private(
                                &bound.span,
                                format!(
                                    "private trait `{}` used as a generic bound in exported declaration `{}`",
                                    bound.name, owner
                                ),
                                "a trait named in an exported signature must itself be exported; export the trait or keep the declaration private",
                            );
                        }
                    }
                    object(vec![
                        ("kind", string("trait")),
                        ("name", string(&bound.name)),
                    ])
                }
            };
            values.push(object(vec![
                ("index", integer(index as i64)),
                ("bound", bound),
            ]));
        }
        (values, names)
    }

    fn const_value(&mut self, expr: &Expr) -> Value {
        if expr.ext.is_some() {
            self.diag_unsupported(&expr.span, "const expression with a postfix form".to_string());
            return Value::Null;
        }
        match &expr.kind {
            ExprKind::Int { text } => {
                let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
                match cleaned.parse::<i64>() {
                    Ok(value) => object(vec![
                        ("kind", string("int")),
                        ("value", integer(value)),
                    ]),
                    Err(_) => {
                        self.diag_unsupported(
                            &expr.span,
                            format!("integer constant `{}` outside i64 range", text),
                        );
                        Value::Null
                    }
                }
            }
            ExprKind::Float { text } => object(vec![
                ("kind", string("float")),
                ("text", string(text)),
            ]),
            ExprKind::String { text } => object(vec![
                ("kind", string("string")),
                ("value", string(&themis_parser::string_literal_value(text))),
            ]),
            ExprKind::Bool(value) => {
                object(vec![("kind", string("bool")), ("value", boolean(*value))])
            }
            ExprKind::Unit => object(vec![("kind", string("unit"))]),
            _ => {
                self.diag_unsupported(
                    &expr.span,
                    "non-literal exported constant expression".to_string(),
                );
                Value::Null
            }
        }
    }

    fn type_value(&mut self, ty: &Type, scope: &TypeScope) -> Value {
        match ty {
            Type::Prim { kind, .. } => object(vec![
                ("kind", string("prim")),
                ("name", string(prim_name(kind))),
            ]),
            Type::Named { name, args, span } => {
                if name.name == "capability" && args.len() == 1 {
                    if let Type::Named {
                        name: cap_name,
                        args: cap_args,
                        ..
                    } = &args[0]
                    {
                        if cap_args.is_empty() {
                            return self.capability_type_value(cap_name, scope);
                        }
                    }
                }
                if let Some(index) = scope.generics.get(&name.name) {
                    return object(vec![
                        ("kind", string("generic")),
                        ("index", integer(*index as i64)),
                    ]);
                }
                let value_args: Vec<Value> = args
                    .iter()
                    .map(|arg| self.type_value(arg, scope))
                    .collect();
                if let Some((alias, rest)) = name.name.split_once('.') {
                    if rest.contains('.') {
                        return object(vec![
                            ("kind", string("named")),
                            ("module_id", Value::Null),
                            ("name", string(&name.name)),
                            ("args", Value::Array(value_args)),
                        ]);
                    }
                    if let Some(target) = self.alias_targets.get(alias).cloned() {
                        return object(vec![
                            ("kind", string("named")),
                            ("module_id", string(&target)),
                            ("name", string(rest)),
                            ("args", Value::Array(value_args)),
                        ]);
                    }
                    // Unknown alias: the linker reports MOD-ERR-UNKNOWN-ALIAS;
                    // keep the spelling here so the hash is still deterministic.
                    return object(vec![
                        ("kind", string("named")),
                        ("module_id", Value::Null),
                        ("name", string(&name.name)),
                        ("args", Value::Array(value_args)),
                    ]);
                }
                if let Some(local) = self.local_types.get(&name.name) {
                    if !local.exported && !local.is_trait {
                        self.diag_private(
                            span,
                            format!(
                                "private type `{}` in the exported signature of {}",
                                name.name, scope.owner
                            ),
                            "the public-type rule requires every named type in an exported signature or exported type definition to be built-in, locally exported or imported and exported",
                        );
                    }
                }
                object(vec![
                    ("kind", string("named")),
                    ("name", string(&name.name)),
                    ("args", Value::Array(value_args)),
                ])
            }
            Type::Tuple { elems, .. } => object(vec![
                ("kind", string("tuple")),
                (
                    "elements",
                    Value::Array(elems.iter().map(|elem| self.type_value(elem, scope)).collect()),
                ),
            ]),
            Type::Record { fields, .. } => object(vec![
                ("kind", string("record")),
                (
                    "fields",
                    Value::Array(
                        fields
                            .iter()
                            .map(|field| {
                                object(vec![
                                    ("name", string(&field.name.name)),
                                    ("type", self.type_value(&field.ty, scope)),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]),
            Type::Array { elem, size, .. } => object(vec![
                ("kind", string("array")),
                ("element", self.type_value(elem, scope)),
                ("size", string(&size.name)),
            ]),
            Type::Slice { elem, .. } => object(vec![
                ("kind", string("slice")),
                ("element", self.type_value(elem, scope)),
            ]),
            Type::Linear { inner, .. } => object(vec![
                ("kind", string("linear")),
                ("inner", self.type_value(inner, scope)),
            ]),
            Type::Atomic { inner, .. } => object(vec![
                ("kind", string("atomic")),
                ("inner", self.type_value(inner, scope)),
            ]),
            Type::Borrow {
                region,
                mutable,
                target,
                ..
            } => {
                let region_value = match scope.regions.get(&region.name) {
                    Some(index) => object(vec![
                        ("kind", string("region_param")),
                        ("index", integer(*index as i64)),
                    ]),
                    None => object(vec![
                        ("kind", string("region")),
                        ("name", string(&region.name)),
                    ]),
                };
                object(vec![
                    ("kind", string("borrow")),
                    ("region", region_value),
                    ("mutable", boolean(*mutable)),
                    ("target", self.type_value(target, scope)),
                ])
            }
            Type::Fn {
                params,
                ret,
                dependent,
                ..
            } => object(vec![
                ("kind", string("fn")),
                (
                    "params",
                    Value::Array(params.iter().map(|param| self.type_value(param, scope)).collect()),
                ),
                ("result", self.type_value(ret, scope)),
                ("dependent", boolean(*dependent)),
            ]),
            Type::Secret { inner, .. } => object(vec![
                ("kind", string("secret")),
                ("inner", self.type_value(inner, scope)),
            ]),
            Type::Refined { span, .. } => {
                self.diag_unsupported(
                    span,
                    "refinement type in an exported interface".to_string(),
                );
                Value::Null
            }
        }
    }

    fn capability_type_value(&mut self, cap_name: &themis_parser::Ident, scope: &TypeScope) -> Value {
        if let Some((alias, rest)) = cap_name.name.split_once('.') {
            if let Some(target) = self.alias_targets.get(alias).cloned() {
                return object(vec![
                    ("kind", string("capability")),
                    ("module_id", string(&target)),
                    ("name", string(rest)),
                ]);
            }
            return object(vec![
                ("kind", string("capability")),
                ("module_id", Value::Null),
                ("name", string(&cap_name.name)),
            ]);
        }
        if let Some(exported) = self.local_capabilities.get(&cap_name.name) {
            if !exported {
                self.diag_private(
                    &cap_name.span,
                    format!(
                        "private capability `{}` in the exported signature of {}",
                        cap_name.name, scope.owner
                    ),
                    "a capability named in an exported signature must be exported; export the capability or keep the declaration private",
                );
            }
        }
        object(vec![
            ("kind", string("capability")),
            ("module_id", string(&self.module_id)),
            ("name", string(&cap_name.name)),
        ])
    }
}

fn lifetime_scope(
    params: &[themis_parser::LifetimeParam],
) -> (i64, BTreeMap<String, usize>) {
    let mut names = BTreeMap::new();
    for (index, param) in params.iter().enumerate() {
        names.insert(param.name.name.clone(), index);
    }
    (params.len() as i64, names)
}

fn provider_imports(
    module: &Module,
    provider_hashes: &BTreeMap<String, InterfaceHash>,
) -> Vec<(String, InterfaceHash)> {
    let mut pairs: BTreeMap<String, InterfaceHash> = BTreeMap::new();
    for import in &module.imports {
        let target = themis_parser::string_literal_value(&import.module_id.name);
        if let Some(hash) = provider_hashes.get(&target) {
            pairs.insert(target, hash.clone());
        }
    }
    pairs.into_iter().collect()
}

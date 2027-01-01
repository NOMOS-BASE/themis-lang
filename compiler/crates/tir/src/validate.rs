use std::collections::{BTreeMap, BTreeSet};

use themis_diag::DiagnosticCode;

use crate::error::ValidationError;
use crate::json::Value;

// Dual acceptance is an intentional ponytail compatibility window for
// out-of-scope producer/consumer crates (themis-llvm, tir-opt, native and
// diagnostics fixtures) that still emit and consume an older tuple. The
// constants are the 0.0.9 tuple since themis-tir-lower migrated to the 0.0.9
// schema (requires on grant capability arguments, bytes conversion
// primitives, bytes equality, function references and indirect calls).
pub const TIR_SCHEMA_VERSION: &str = "0.0.9";
pub const CANONICAL_FORM_VERSION: &str = "0.0.9";
/// Additive TIR schema version for documents that carry `module.imports`,
/// external named type identity and `dispatch_external` (stage 2b prototype).
/// V1 documents without imports keep emitting the 0.0.9 tuple unchanged.
pub const EXTERNAL_TIR_SCHEMA_VERSION: &str = "0.0.10";
pub const EXTERNAL_CANONICAL_FORM_VERSION: &str = "0.0.10";
const ACCEPTED_SCHEMA_VERSIONS: [&str; 4] = ["0.0.7", "0.0.8", "0.0.9", "0.0.10"];
pub const I64_MIN: i64 = i64::MIN;
pub const I64_MAX: i64 = i64::MAX;

// The schema bounds several integer fields by [0, 2^64 - 1]. `Value::Int`
// stores an i64, so values above i64::MAX are rejected by the strict JSON
// parser before validation; this implementation therefore enforces the
// non-negative part of the range only. Intentional ponytail omission.

const SCALAR_TYPE_KINDS: [&str; 9] = [
    "i64",
    "bool",
    "unit",
    "f64",
    "text",
    "bytes",
    "allocator",
    "region",
    "arena",
];
const TYPE_KINDS: [&str; 22] = [
    "i64",
    "bool",
    "unit",
    "f64",
    "text",
    "bytes",
    "allocator",
    "region",
    "arena",
    "capability",
    "result",
    "option",
    "record",
    "enum",
    "tuple",
    "array",
    "slice",
    "linear",
    "atomic",
    "borrow",
    "fn",
    "param",
];
const INSTRUCTION_KINDS: [&str; 54] = [
    "const",
    "let",
    "binop",
    "call",
    "const_ref",
    "unary",
    "tuple",
    "record_literal",
    "variant",
    "field",
    "array_literal",
    "borrow",
    "atomic",
    "move",
    "load_atomic",
    "store_atomic",
    "cas",
    "dispatch",
    "region_alloc",
    "variant_payload",
    "scrutinee_field",
    "payload",
    "unsupported_construct",
    "alloc",
    "task_spawn",
    "task_join",
    "scope_join",
    "cancel",
    "propagate",
    "convert",
    "ok",
    "err",
    "some",
    "none",
    "capability_grant",
    "capability_derive",
    "capability_revoke",
    "panic",
    "text_len",
    "text_byte_at",
    "text_slice",
    "text_concat",
    "bytes_len",
    "bytes_get",
    "bytes_slice",
    "bytes_concat",
    "int_bitwise",
    "bytes_from_text",
    "text_from_bytes",
    "bytes_eq",
    "fn_ref",
    "call_indirect",
    "byte_text",
    "dispatch_external",
];
const INT_BITWISE_OPS: [&str; 6] = ["xor", "and", "or", "not", "shl", "shr"];
const TERMINATOR_KINDS: [&str; 5] = ["return", "br", "cond_br", "switch", "unreachable"];
const REGION_KINDS: [&str; 7] = [
    "function_body",
    "loop_body",
    "branch",
    "scope",
    "region_alloc",
    "arena",
    "task",
];
const DECLARATION_KINDS: [&str; 8] = [
    "record",
    "enum",
    "trait",
    "impl",
    "capability",
    "grant",
    "const",
    "fn",
];
const EXPORT_KINDS: [&str; 3] = ["fn", "capability", "const"];
const SOURCE_KINDS: [&str; 2] = ["default", "build_profile"];
const BUDGET_KINDS: [&str; 3] = ["recursion_depth", "type_length", "const_eval_fuel"];
const CAP_KINDS: [&str; 4] = [
    "instantiation_depth",
    "specializations_per_item",
    "code_size_bytes",
    "build_time_seconds",
];
const PATTERN_KINDS: [&str; 11] = [
    "variant", "int", "text", "bool", "wildcard", "ident", "record", "ok", "err", "some", "none",
];
const NESTED_PATTERN_KINDS: [&str; 11] = [
    "wildcard", "ident", "int", "text", "bool", "variant", "record", "ok", "err", "some", "none",
];
const PAYLOAD_CASES: [&str; 3] = ["ok", "err", "some"];
const FAILURE_ARM_PATTERN_KINDS: [&str; 2] = ["err", "none"];
const TIERS: [&str; 2] = ["seq", "relaxed"];
const UNSUPPORTED_CONSTRUCTS: [&str; 2] = ["load", "unload"];
const BINOP_OPS: [&str; 13] = [
    "add", "sub", "mul", "div", "rem", "eq", "ne", "lt", "le", "gt", "ge", "and", "or",
];
const EFFECT_NAMES: [&str; 11] = [
    "memory_mutate",
    "filesystem",
    "network",
    "process_control",
    "clock",
    "random",
    "logging",
    "device",
    "environment",
    "task_control",
    "cancel",
];
const CAPABILITY_CLASSES: [&str; 5] = ["filesystem", "network", "process_control", "ffi", "device"];
const NON_ATTENUABLE_CLASSES: [&str; 3] = ["process_control", "ffi", "device"];
const CAPABILITY_RIGHTS: [&str; 4] = ["read", "write", "call", "attenuate"];
const PANIC_CLASSES: [&str; 3] = [
    "invariant_violation",
    "resource_exhaustion",
    "explicit_abort",
];
const TERMINATION_BEHAVIORS: [&str; 2] = ["abort", "unwind"];
const SCOPE_POLICIES: [&str; 2] = ["fail_fast", "collect_all"];
const TIMEOUT_UNITS: [&str; 2] = ["milliseconds", "seconds"];
const FAILURE_PATH_CATEGORIES: [&str; 6] = [
    "result_failure_return",
    "cancellation_checkpoint",
    "sibling_cancellation",
    "timeout_failure",
    "cleanup_failure",
    "abnormal_termination",
];
const FAILURE_PATH_EXIT_KINDS: [&str; 5] = [
    "return_error",
    "cancel_return",
    "cleanup_failure",
    "panic_abort",
    "panic_unwind",
];
const CHECK_KINDS: [&str; 10] = [
    "bounds",
    "range",
    "divide_by_zero",
    "overflow",
    "atomic_alignment",
    "region_escape",
    "generation_reachability",
    "capability_rights",
    "external_condition",
    "resource_quota",
];
const CHECK_INPUT_ROLES: [&str; 8] = [
    "operand",
    "index",
    "extent",
    "divisor",
    "base",
    "capacity",
    "generation",
    "handle",
];
const CHECK_FAILURE_BEHAVIORS: [&str; 4] = ["trap", "panic_record", "return_error", "abort"];
const ARGUMENT_MODIFIERS: [&str; 5] = ["move", "allocator", "grant", "region", "cancel"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarKind {
    I64,
    Bool,
    Unit,
    F64,
    Text,
    Bytes,
    Allocator,
    Region,
    Arena,
}

impl ScalarKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ScalarKind::I64 => "i64",
            ScalarKind::Bool => "bool",
            ScalarKind::Unit => "unit",
            ScalarKind::F64 => "f64",
            ScalarKind::Text => "text",
            ScalarKind::Bytes => "bytes",
            ScalarKind::Allocator => "allocator",
            ScalarKind::Region => "region",
            ScalarKind::Arena => "arena",
        }
    }

    pub fn parse(kind: &str) -> Option<Self> {
        match kind {
            "i64" => Some(ScalarKind::I64),
            "bool" => Some(ScalarKind::Bool),
            "unit" => Some(ScalarKind::Unit),
            "f64" => Some(ScalarKind::F64),
            "text" => Some(ScalarKind::Text),
            "bytes" => Some(ScalarKind::Bytes),
            "allocator" => Some(ScalarKind::Allocator),
            "region" => Some(ScalarKind::Region),
            "arena" => Some(ScalarKind::Arena),
            _ => None,
        }
    }
}

fn issue(
    errors: &mut Vec<ValidationError>,
    code: DiagnosticCode,
    path: &str,
    message: impl Into<String>,
) {
    errors.push(ValidationError {
        code,
        path: path.to_string(),
        message: message.into(),
    });
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

fn is_prefixed_digits(value: &str, prefix: u8) -> bool {
    value.as_bytes().first() == Some(&prefix) && is_digits(&value[1..])
}

fn is_check_id(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("rc.") else {
        return false;
    };
    let mut parts = rest.split('.');
    let (Some(function), Some(block), Some(ordinal), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let segment_ok = |segment: &str| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    segment_ok(function) && segment_ok(block) && is_digits(ordinal)
}

fn is_path_id(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("p.") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    parts.iter().all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

fn is_ident(value: &str) -> bool {
    let mut bytes = value.bytes();
    match bytes.next() {
        Some(b) if b.is_ascii_alphabetic() || b == b'_' => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_module_id(value: &str) -> bool {
    let mut bytes = value.bytes();
    match bytes.next() {
        Some(b) if b.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

const IMPORT_EXPORT_KINDS: [&str; 5] = ["fn", "const", "capability", "record", "enum"];
const INTERFACE_CANONICALIZATION_VERSION: &str = "jcs-rfc8785-1";
const INTERFACE_HASH_ALGORITHM: &str = "sha-256";

#[derive(Debug, Clone, Default)]
struct ImportExport {
    kind: String,
    export_name: String,
    export_version: i64,
    /// `(params, result)` for `kind == "fn"`.
    signature: Option<(Vec<Value>, Value)>,
}

#[derive(Debug, Clone, Default)]
struct ImportModule {
    #[allow(dead_code)]
    abi_profile_version: String,
    exports: Vec<ImportExport>,
}

type ImportTable = BTreeMap<String, ImportModule>;

fn validate_interface_hash(value: &Value, path: &str, errors: &mut Vec<ValidationError>) -> bool {
    if !check_keys(
        value,
        &["canonicalization_version", "hash_algorithm", "digest"],
        path,
        errors,
    ) {
        return false;
    }
    let canonical = value.get("canonicalization_version").and_then(Value::as_str);
    if canonical != Some(INTERFACE_CANONICALIZATION_VERSION) {
        issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.canonicalization_version", path),
            format!("expected {}", INTERFACE_CANONICALIZATION_VERSION),
        );
    }
    let algorithm = value.get("hash_algorithm").and_then(Value::as_str);
    if algorithm != Some(INTERFACE_HASH_ALGORITHM) {
        issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.hash_algorithm", path),
            format!("expected {}", INTERFACE_HASH_ALGORITHM),
        );
    }
    match value.get("digest").and_then(Value::as_str) {
        Some(digest)
            if digest.len() == 64
                && digest
                    .chars()
                    .all(|ch| ch.is_ascii_digit() || ('a'..='f').contains(&ch)) => {}
        _ => issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.digest", path),
            "expected 64 lowercase hexadecimal characters",
        ),
    }
    canonical == Some(INTERFACE_CANONICALIZATION_VERSION)
        && algorithm == Some(INTERFACE_HASH_ALGORITHM)
}

fn validate_imports(
    module: &Value,
    allow_external: bool,
    errors: &mut Vec<ValidationError>,
) -> ImportTable {
    let mut table: ImportTable = BTreeMap::new();
    let Some(value) = module.get("imports") else {
        return table;
    };
    if !allow_external {
        issue(
            errors,
            DiagnosticCode::Tir21,
            "document.module.imports",
            "module.imports requires tir_schema_version 0.0.10",
        );
    }
    let Some(entries) = value.as_array() else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            "document.module.imports",
            "expected array",
        );
        return table;
    };
    // Contract signatures are validated before the declaration pass. A
    // materialized per-module build may copy the provider's record
    // definitions into this module's declarations, so record aliases in an
    // import contract resolve against the raw declaration list here; the main
    // declaration pass validates those declarations afterwards.
    let mut empty_records: BTreeMap<String, &Value> = BTreeMap::new();
    if let Some(declarations) = module.get("declarations").and_then(Value::as_array) {
        for declaration in declarations {
            if declaration.get("kind").and_then(Value::as_str) == Some("record") {
                if let Some(name) = declaration.get("name").and_then(Value::as_str) {
                    empty_records.entry(name.to_string()).or_insert(declaration);
                }
            }
        }
    }
    let mut previous_module: Option<String> = None;
    for (index, entry) in entries.iter().enumerate() {
        let path = format!("document.module.imports[{}]", index);
        if !check_keys(
            entry,
            &["module_id", "interface_hash", "abi_profile_version", "exports"],
            &path,
            errors,
        ) {
            continue;
        }
        let module_id = entry.get("module_id").and_then(Value::as_str);
        let Some(module_id) = module_id.filter(|id| is_module_id(id)) else {
            issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.module_id", path),
                "expected module ID",
            );
            continue;
        };
        if let Some(previous) = &previous_module {
            if module_id <= previous.as_str() {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.module_id", path),
                    "module.imports must be sorted by module_id without duplicates",
                );
            }
        }
        previous_module = Some(module_id.to_string());
        validate_interface_hash(
            entry.get("interface_hash").unwrap_or(&Value::Null),
            &format!("{}.interface_hash", path),
            errors,
        );
        match entry.get("abi_profile_version").and_then(Value::as_str) {
            Some(value) if !value.is_empty() => {}
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.abi_profile_version", path),
                "expected non-empty string",
            ),
        }
        let Some(exports) = entry.get("exports").and_then(Value::as_array) else {
            issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.exports", path),
                "expected array",
            );
            continue;
        };
        let mut import_module = ImportModule {
            abi_profile_version: entry
                .get("abi_profile_version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            exports: Vec::new(),
        };
        let mut previous_export: Option<(String, String)> = None;
        for (export_index, export) in exports.iter().enumerate() {
            let epath = format!("{}.exports[{}]", path, export_index);
            let kind = export.get("kind").and_then(Value::as_str);
            let Some(kind) = kind.filter(|kind| IMPORT_EXPORT_KINDS.contains(kind)) else {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.kind", epath),
                    "value is not in the closed set",
                );
                continue;
            };
            let keys_ok = match kind {
                "fn" => check_optional_keys(
                    export,
                    &["kind", "export_name", "export_version", "signature"],
                    &["effects"],
                    &epath,
                    errors,
                ),
                "const" => check_keys(
                    export,
                    &["kind", "export_name", "export_version", "type"],
                    &epath,
                    errors,
                ),
                "capability" => check_optional_keys(
                    export,
                    &["kind", "export_name", "export_version"],
                    &["class"],
                    &epath,
                    errors,
                ),
                _ => check_keys(
                    export,
                    &["kind", "export_name", "export_version"],
                    &epath,
                    errors,
                ),
            };
            if !keys_ok {
                continue;
            }
            let export_name = export.get("export_name").and_then(Value::as_str);
            let Some(export_name) = export_name.filter(|name| is_ident(name)) else {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.export_name", epath),
                    "expected identifier",
                );
                continue;
            };
            let export_version = export.get("export_version").and_then(Value::as_i64);
            let Some(export_version) = export_version.filter(|version| *version >= 1) else {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.export_version", epath),
                    "expected integer >= 1",
                );
                continue;
            };
            if let Some(previous) = &previous_export {
                if (export_name, kind) <= (previous.0.as_str(), previous.1.as_str()) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.export_name", epath),
                        "exports must be sorted by export_name and kind without duplicates",
                    );
                }
            }
            previous_export = Some((export_name.to_string(), kind.to_string()));
            let mut signature = None;
            match kind {
                "fn" => {
                    let sig = export.get("signature").unwrap_or(&Value::Null);
                    if check_keys(
                        sig,
                        &["params", "result"],
                        &format!("{}.signature", epath),
                        errors,
                    ) {
                        let params: Option<Vec<Value>> = sig
                            .get("params")
                            .and_then(Value::as_array)
                            .map(|items| {
                                for (param_index, param) in items.iter().enumerate() {
                                    validate_type(
                                        Some(param),
                                        &format!("{}.signature.params[{}]", epath, param_index),
                                        errors,
                                        &empty_records,
                                    );
                                }
                                items.clone()
                            });
                        if params.is_none() {
                            issue(
                                errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.signature.params", epath),
                                "expected array",
                            );
                        }
                        let result = validate_type(
                            sig.get("result"),
                            &format!("{}.signature.result", epath),
                            errors,
                            &empty_records,
                        );
                        if let (Some(params), Some(result)) = (params, result) {
                            signature = Some((params, result));
                        }
                    }
                    if let Some(effects_value) = export.get("effects") {
                        effects(effects_value, &format!("{}.effects", epath), errors);
                    }
                }
                "const" => {
                    validate_type(
                        export.get("type"),
                        &format!("{}.type", epath),
                        errors,
                        &empty_records,
                    );
                }
                "capability" => {
                    if let Some(class) = export.get("class") {
                        match class.as_str() {
                            Some(value) if CAPABILITY_CLASSES.contains(&value) => {}
                            _ => issue(
                                errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.class", epath),
                                "value is not in the closed set",
                            ),
                        }
                    }
                }
                _ => {}
            }
            import_module.exports.push(ImportExport {
                kind: kind.to_string(),
                export_name: export_name.to_string(),
                export_version,
                signature,
            });
        }
        table.entry(module_id.to_string()).or_insert(import_module);
    }
    table
}

fn check_external_type_reference(
    value: &Value,
    path: &str,
    current_module_id: &str,
    allow_external: bool,
    imports: &ImportTable,
    errors: &mut Vec<ValidationError>,
) {
    if let Some(items) = value.as_array() {
        for (index, item) in items.iter().enumerate() {
            let child_path = format!("{}[{}]", path, index);
            check_external_type_reference(
                item,
                &child_path,
                current_module_id,
                allow_external,
                imports,
                errors,
            );
        }
        return;
    }
    let Some(map) = value.as_object() else {
        return;
    };
    let kind = map.get("kind").and_then(Value::as_str);
    if let Some(kind) = kind {
        if matches!(kind, "enum" | "record" | "capability") {
            if let Some(module_id) = map.get("module_id") {
                if !allow_external {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        path,
                        "external type module_id requires tir_schema_version 0.0.10",
                    );
                }
                let module_text = module_id.as_str();
                let name = map.get("name").and_then(Value::as_str);
                let Some(module_text) = module_text.filter(|id| is_module_id(id)) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.module_id", path),
                        "expected module ID",
                    );
                    return;
                };
                if module_text == current_module_id {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.module_id", path),
                        "external type must name an imported module, not the current module",
                    );
                    return;
                }
                let Some(import_module) = imports.get(module_text) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.module_id", path),
                        format!("external type names undeclared import {}", module_text),
                    );
                    return;
                };
                let Some(name) = name else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", path),
                        "external named type requires name",
                    );
                    return;
                };
                if !import_module
                    .exports
                    .iter()
                    .any(|entry| entry.kind == kind && entry.export_name == name)
                {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.name", path),
                        format!(
                            "external {} {} is not in the export contract of import {}",
                            kind, name, module_text
                        ),
                    );
                }
            }
        }
    }
    for (key, child) in map {
        let child_path = format!("{}.{}", path, key);
        check_external_type_reference(
            child,
            &child_path,
            current_module_id,
            allow_external,
            imports,
            errors,
        );
    }
}

fn validate_external_references(
    module: &Value,
    current_module_id: &str,
    allow_external: bool,
    imports: &ImportTable,
    errors: &mut Vec<ValidationError>,
) {
    check_external_type_reference(
        module,
        "document.module",
        current_module_id,
        allow_external,
        imports,
        errors,
    );
}

fn is_f64_text(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    if bytes.first() == Some(&b'-') {
        index += 1;
    }
    if index >= bytes.len() {
        return false;
    }
    if bytes[index] == b'0' {
        index += 1;
        if index < bytes.len() && bytes[index].is_ascii_digit() {
            return false;
        }
    } else if bytes[index].is_ascii_digit() {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
    } else {
        return false;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        let start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == start {
            return false;
        }
    }
    index == bytes.len()
}

fn is_lowercase_hex(value: &str) -> bool {
    value.len() % 2 == 0
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_load_source_text(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("load \"") else {
        return false;
    };
    let Some(path) = rest.strip_suffix('"') else {
        return false;
    };
    !path.is_empty() && !path.contains('"') && !path.contains('\n')
}

fn is_unload_source_text(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("unload ") else {
        return false;
    };
    is_ident(rest)
}

fn check_keys_special(
    value: &Value,
    expected: &[&str],
    path: &str,
    errors: &mut Vec<ValidationError>,
    special: Option<(&str, DiagnosticCode)>,
) -> bool {
    let Some(map) = value.as_object() else {
        issue(errors, DiagnosticCode::Tir21, path, "expected object");
        return false;
    };
    let mut missing: Vec<String> = expected
        .iter()
        .filter(|key| !map.contains_key(**key))
        .map(|key| key.to_string())
        .collect();
    missing.sort();
    let mut extra: Vec<String> = map
        .keys()
        .filter(|key| !expected.contains(&key.as_str()))
        .cloned()
        .collect();
    extra.sort();
    for field in &missing {
        let code = match special {
            Some((name, code)) if name == field => code,
            _ => DiagnosticCode::Tir21,
        };
        issue(
            errors,
            code,
            path,
            format!("missing required field {}", field),
        );
    }
    for field in &extra {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            format!("unknown field {}", field),
        );
    }
    missing.is_empty() && extra.is_empty()
}

fn check_keys(
    value: &Value,
    expected: &[&str],
    path: &str,
    errors: &mut Vec<ValidationError>,
) -> bool {
    check_keys_special(value, expected, path, errors, None)
}

fn check_optional_keys(
    value: &Value,
    required: &[&str],
    optional: &[&str],
    path: &str,
    errors: &mut Vec<ValidationError>,
) -> bool {
    check_optional_keys_special(value, required, optional, path, errors, None)
}

fn check_optional_keys_special(
    value: &Value,
    required: &[&str],
    optional: &[&str],
    path: &str,
    errors: &mut Vec<ValidationError>,
    special: Option<(&str, DiagnosticCode)>,
) -> bool {
    let Some(map) = value.as_object() else {
        issue(errors, DiagnosticCode::Tir21, path, "expected object");
        return false;
    };
    let mut missing: Vec<String> = required
        .iter()
        .filter(|key| !map.contains_key(**key))
        .map(|key| key.to_string())
        .collect();
    missing.sort();
    let mut extra: Vec<String> = map
        .keys()
        .filter(|key| !required.contains(&key.as_str()) && !optional.contains(&key.as_str()))
        .cloned()
        .collect();
    extra.sort();
    for field in &missing {
        let code = match special {
            Some((name, code)) if name == field => code,
            _ => DiagnosticCode::Tir21,
        };
        issue(
            errors,
            code,
            path,
            format!("missing required field {}", field),
        );
    }
    for field in &extra {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            format!("unknown field {}", field),
        );
    }
    missing.is_empty() && extra.is_empty()
}

fn validate_type(
    value: Option<&Value>,
    path: &str,
    errors: &mut Vec<ValidationError>,
    records: &BTreeMap<String, &Value>,
) -> Option<Value> {
    let Some(value) = value else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            "type must be an object",
        );
        return None;
    };
    let Some(map) = value.as_object() else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            "type must be an object",
        );
        return None;
    };
    let kind = map.get("kind").and_then(Value::as_str);
    let Some(kind) = kind.filter(|kind| TYPE_KINDS.contains(kind)) else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            format!("type kind {:?} is not in the closed set", kind),
        );
        return None;
    };
    if SCALAR_TYPE_KINDS.contains(&kind) {
        check_keys(value, &["kind"], path, errors);
        return Some(value.clone());
    }
    match kind {
        "record" => {
            if !check_optional_keys(
                value,
                &["kind", "fields"],
                &["name", "args", "module_id"],
                path,
                errors,
            ) {
                return Some(value.clone());
            }
            if let Some(module_id) = map.get("module_id") {
                match module_id.as_str() {
                    Some(value) if is_module_id(value) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.module_id", path),
                        "expected module ID",
                    ),
                }
            }
            let has_name = map.contains_key("name");
            let has_args = map.contains_key("args");
            if has_name != has_args {
                if has_name {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.args", path),
                        "name and args must be present together",
                    );
                } else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", path),
                        "name and args must be present together",
                    );
                }
            }
            let mut alias_name: Option<String> = if has_name {
                map.get("name")
                    .and_then(Value::as_str)
                    .map(|name| name.to_string())
            } else {
                None
            };
            if has_name && !alias_name.as_deref().map(is_ident).unwrap_or(false) {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.name", path),
                    "expected identifier",
                );
                alias_name = None;
            }
            let mut alias_args: Option<Vec<Value>> = None;
            if has_args {
                match map.get("args").and_then(Value::as_array) {
                    Some(args) => {
                        for (index, arg) in args.iter().enumerate() {
                            validate_type(
                                Some(arg),
                                &format!("{}.args[{}]", path, index),
                                errors,
                                records,
                            );
                        }
                        alias_args = Some(args.clone());
                    }
                    None => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.args", path),
                        "expected array",
                    ),
                }
            }
            let mut fields_ok = true;
            let fields: Vec<Value> = match map.get("fields").and_then(Value::as_array) {
                Some(items) if !items.is_empty() => items.clone(),
                _ => {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.fields", path),
                        "expected non-empty array",
                    );
                    fields_ok = false;
                    Vec::new()
                }
            };
            let mut names = BTreeSet::new();
            for (index, field) in fields.iter().enumerate() {
                let fpath = format!("{}.fields[{}]", path, index);
                if !check_keys(field, &["name", "type"], &fpath, errors) {
                    fields_ok = false;
                    continue;
                }
                match field.get("name").and_then(Value::as_str) {
                    Some(name) if is_ident(name) => {
                        if !names.insert(name.to_string()) {
                            issue(
                                errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.name", fpath),
                                format!("duplicate field name {}", name),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", fpath),
                        "expected identifier",
                    ),
                }
                validate_type(
                    field.get("type"),
                    &format!("{}.type", fpath),
                    errors,
                    records,
                );
            }
            if let (Some(alias_name), Some(alias_args)) = (&alias_name, &alias_args) {
                if map.contains_key("module_id") {
                    // External named record: identity and existence are checked
                    // against module.imports after the document is validated;
                    // the local record declaration table does not apply.
                    return Some(value.clone());
                }
                match records.get(alias_name.as_str()) {
                    None => issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.name", path),
                        format!("unresolved record declaration {:?}", alias_name),
                    ),
                    Some(decl) => {
                        let generic_names = enum_generic_names(decl);
                        if generic_names.len() != alias_args.len() {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.args", path),
                                "record alias argument count does not match record generic parameters",
                            );
                        } else if fields_ok {
                            let mut mapping = BTreeMap::new();
                            for (name, arg) in generic_names.iter().zip(alias_args.iter()) {
                                mapping.insert(name.clone(), arg.clone());
                            }
                            let expected_fields =
                                decl.get("fields")
                                    .and_then(Value::as_array)
                                    .map(|decl_fields| {
                                        decl_fields
                                            .iter()
                                            .filter(|field| field.as_object().is_some())
                                            .map(|field| {
                                                let mut out = BTreeMap::new();
                                                out.insert(
                                                    "name".to_string(),
                                                    field
                                                        .get("name")
                                                        .cloned()
                                                        .unwrap_or(Value::Null),
                                                );
                                                out.insert(
                                                    "type".to_string(),
                                                    substitute_type(
                                                        field.get("type").unwrap_or(&Value::Null),
                                                        &mapping,
                                                    ),
                                                );
                                                Value::Object(out)
                                            })
                                            .collect::<Vec<Value>>()
                                    });
                            let matches = expected_fields
                                .map(|expected| record_fields_equal(&fields, &expected))
                                .unwrap_or(false);
                            if !matches {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.fields", path),
                                    format!(
                                        "record alias structural fields do not match record declaration {}",
                                        alias_name
                                    ),
                                );
                            }
                        }
                    }
                }
            }
            Some(value.clone())
        }
        "enum" => {
            if !check_optional_keys(value, &["kind", "name", "args"], &["module_id"], path, errors) {
                return Some(value.clone());
            }
            if let Some(module_id) = map.get("module_id") {
                match module_id.as_str() {
                    Some(value) if is_module_id(value) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.module_id", path),
                        "expected module ID",
                    ),
                }
            }
            match map.get("name").and_then(Value::as_str) {
                Some(name) if is_ident(name) => {}
                _ => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.name", path),
                    "expected identifier",
                ),
            }
            match map.get("args").and_then(Value::as_array) {
                Some(args) => {
                    for (index, arg) in args.iter().enumerate() {
                        validate_type(
                            Some(arg),
                            &format!("{}.args[{}]", path, index),
                            errors,
                            records,
                        );
                    }
                }
                None => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.args", path),
                    "expected array",
                ),
            }
            Some(value.clone())
        }
        "tuple" => {
            if !check_keys(value, &["kind", "elements"], path, errors) {
                return Some(value.clone());
            }
            let elements = match map.get("elements").and_then(Value::as_array) {
                Some(items) if !items.is_empty() => items,
                _ => {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.elements", path),
                        "expected non-empty array",
                    );
                    return Some(value.clone());
                }
            };
            for (index, element) in elements.iter().enumerate() {
                validate_type(
                    Some(element),
                    &format!("{}.elements[{}]", path, index),
                    errors,
                    records,
                );
            }
            Some(value.clone())
        }
        "array" => {
            if !check_keys(value, &["kind", "element", "size"], path, errors) {
                return Some(value.clone());
            }
            validate_type(
                map.get("element"),
                &format!("{}.element", path),
                errors,
                records,
            );
            match map.get("size").and_then(Value::as_i64) {
                Some(size) if size >= 1 => {}
                _ => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.size", path),
                    "expected integer in [1, 2^64 - 1]",
                ),
            }
            Some(value.clone())
        }
        "slice" | "linear" | "atomic" => {
            if !check_keys(value, &["kind", "element"], path, errors) {
                return Some(value.clone());
            }
            validate_type(
                map.get("element"),
                &format!("{}.element", path),
                errors,
                records,
            );
            Some(value.clone())
        }
        "borrow" => {
            if !check_keys(
                value,
                &["kind", "region", "mutable", "target"],
                path,
                errors,
            ) {
                return Some(value.clone());
            }
            match map.get("region").and_then(Value::as_str) {
                Some(region) if is_ident(region) => {}
                _ => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.region", path),
                    "expected identifier",
                ),
            }
            if !matches!(map.get("mutable"), Some(Value::Bool(_))) {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.mutable", path),
                    "expected boolean",
                );
            }
            validate_type(
                map.get("target"),
                &format!("{}.target", path),
                errors,
                records,
            );
            Some(value.clone())
        }
        "fn" => {
            if !check_keys(value, &["kind", "params", "result"], path, errors) {
                return Some(value.clone());
            }
            match map.get("params").and_then(Value::as_array) {
                Some(params) => {
                    for (index, param) in params.iter().enumerate() {
                        validate_type(
                            Some(param),
                            &format!("{}.params[{}]", path, index),
                            errors,
                            records,
                        );
                    }
                }
                None => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.params", path),
                    "expected array",
                ),
            }
            validate_type(
                map.get("result"),
                &format!("{}.result", path),
                errors,
                records,
            );
            Some(value.clone())
        }
        "param" => {
            if !check_keys(value, &["kind", "name"], path, errors) {
                return Some(value.clone());
            }
            match map.get("name").and_then(Value::as_str) {
                Some(name) if is_ident(name) => {}
                _ => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.name", path),
                    "expected identifier",
                ),
            }
            Some(value.clone())
        }
        "capability" => {
            if !check_optional_keys(value, &["kind", "name"], &["module_id"], path, errors) {
                return Some(value.clone());
            }
            if let Some(module_id) = map.get("module_id") {
                match module_id.as_str() {
                    Some(value) if is_module_id(value) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.module_id", path),
                        "expected module ID",
                    ),
                }
            }
            match map.get("name").and_then(Value::as_str) {
                Some(name) if is_ident(name) => {}
                _ => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.name", path),
                    "expected identifier",
                ),
            }
            Some(value.clone())
        }
        "result" => {
            if !check_keys(value, &["kind", "ok", "error"], path, errors) {
                return Some(value.clone());
            }
            validate_type(map.get("ok"), &format!("{}.ok", path), errors, records);
            validate_type(
                map.get("error"),
                &format!("{}.error", path),
                errors,
                records,
            );
            Some(value.clone())
        }
        "option" => {
            if !check_keys(value, &["kind", "element"], path, errors) {
                return Some(value.clone());
            }
            validate_type(
                map.get("element"),
                &format!("{}.element", path),
                errors,
                records,
            );
            Some(value.clone())
        }
        _ => {
            // Unreachable because `kind` was checked against `TYPE_KINDS`.
            issue(
                errors,
                DiagnosticCode::Tir21,
                path,
                format!("unhandled type kind {}", kind),
            );
            None
        }
    }
}

fn strip_record_alias(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let omit_alias = map.get("kind").and_then(Value::as_str) == Some("record");
            let mut out = BTreeMap::new();
            for (key, item) in map {
                if omit_alias && (key == "name" || key == "args") {
                    continue;
                }
                out.insert(key.clone(), strip_record_alias(item));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(strip_record_alias).collect()),
        _ => value.clone(),
    }
}

fn types_equal(a: &Value, b: &Value) -> bool {
    strip_record_alias(a) == strip_record_alias(b)
}

fn record_fields_equal(a: &[Value], b: &[Value]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for (left, right) in a.iter().zip(b.iter()) {
        if left.as_object().is_none() || right.as_object().is_none() {
            return false;
        }
        if left.get("name") != right.get("name") {
            return false;
        }
        let (Some(left_type), Some(right_type)) = (left.get("type"), right.get("type")) else {
            return false;
        };
        if !types_equal(left_type, right_type) {
            return false;
        }
    }
    true
}

fn signatures_equal(a: &(Vec<Value>, Value), b: &(Vec<Value>, Value)) -> bool {
    let (params_a, result_a) = a;
    let (params_b, result_b) = b;
    if params_a.len() != params_b.len() {
        return false;
    }
    for (left, right) in params_a.iter().zip(params_b.iter()) {
        if !types_equal(left, right) {
            return false;
        }
    }
    types_equal(result_a, result_b)
}

fn substitute_type(value: &Value, mapping: &BTreeMap<String, Value>) -> Value {
    let Some(map) = value.as_object() else {
        return value.clone();
    };
    let kind = map.get("kind").and_then(Value::as_str);
    match kind {
        Some("param") => map
            .get("name")
            .and_then(Value::as_str)
            .and_then(|name| mapping.get(name).cloned())
            .unwrap_or_else(|| value.clone()),
        Some("record") => {
            let fields = map
                .get("fields")
                .and_then(Value::as_array)
                .map(|fields| {
                    fields
                        .iter()
                        .map(|field| {
                            let mut out = BTreeMap::new();
                            if let Some(name) = field.get("name") {
                                out.insert("name".to_string(), name.clone());
                            }
                            if let Some(field_type) = field.get("type") {
                                out.insert(
                                    "type".to_string(),
                                    substitute_type(field_type, mapping),
                                );
                            }
                            Value::Object(out)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("record".to_string()));
            out.insert("fields".to_string(), Value::Array(fields));
            if map.contains_key("name") && map.contains_key("args") {
                if let Some(name) = map.get("name") {
                    out.insert("name".to_string(), name.clone());
                }
                let args = map
                    .get("args")
                    .and_then(Value::as_array)
                    .map(|args| {
                        args.iter()
                            .map(|arg| substitute_type(arg, mapping))
                            .collect()
                    })
                    .unwrap_or_default();
                out.insert("args".to_string(), Value::Array(args));
            }
            if let Some(module_id) = map.get("module_id") {
                out.insert("module_id".to_string(), module_id.clone());
            }
            Value::Object(out)
        }
        Some("enum") => {
            let args = map
                .get("args")
                .and_then(Value::as_array)
                .map(|args| {
                    args.iter()
                        .map(|arg| substitute_type(arg, mapping))
                        .collect()
                })
                .unwrap_or_default();
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("enum".to_string()));
            if let Some(name) = map.get("name") {
                out.insert("name".to_string(), name.clone());
            }
            out.insert("args".to_string(), Value::Array(args));
            if let Some(module_id) = map.get("module_id") {
                out.insert("module_id".to_string(), module_id.clone());
            }
            Value::Object(out)
        }
        Some("tuple") => {
            let elements = map
                .get("elements")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|item| substitute_type(item, mapping))
                        .collect()
                })
                .unwrap_or_default();
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("tuple".to_string()));
            out.insert("elements".to_string(), Value::Array(elements));
            Value::Object(out)
        }
        Some("array") => {
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("array".to_string()));
            out.insert(
                "element".to_string(),
                map.get("element")
                    .map(|element| substitute_type(element, mapping))
                    .unwrap_or(Value::Null),
            );
            if let Some(size) = map.get("size") {
                out.insert("size".to_string(), size.clone());
            }
            Value::Object(out)
        }
        Some(kind @ ("slice" | "linear" | "atomic")) => {
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String(kind.to_string()));
            out.insert(
                "element".to_string(),
                map.get("element")
                    .map(|element| substitute_type(element, mapping))
                    .unwrap_or(Value::Null),
            );
            Value::Object(out)
        }
        Some("borrow") => {
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("borrow".to_string()));
            if let Some(region) = map.get("region") {
                out.insert("region".to_string(), region.clone());
            }
            if let Some(mutable) = map.get("mutable") {
                out.insert("mutable".to_string(), mutable.clone());
            }
            out.insert(
                "target".to_string(),
                map.get("target")
                    .map(|target| substitute_type(target, mapping))
                    .unwrap_or(Value::Null),
            );
            Value::Object(out)
        }
        Some("fn") => {
            let params = map
                .get("params")
                .and_then(Value::as_array)
                .map(|params| {
                    params
                        .iter()
                        .map(|param| substitute_type(param, mapping))
                        .collect()
                })
                .unwrap_or_default();
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("fn".to_string()));
            out.insert("params".to_string(), Value::Array(params));
            out.insert(
                "result".to_string(),
                map.get("result")
                    .map(|result| substitute_type(result, mapping))
                    .unwrap_or(Value::Null),
            );
            Value::Object(out)
        }
        Some("result") => {
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("result".to_string()));
            out.insert(
                "ok".to_string(),
                map.get("ok")
                    .map(|ok| substitute_type(ok, mapping))
                    .unwrap_or(Value::Null),
            );
            out.insert(
                "error".to_string(),
                map.get("error")
                    .map(|error| substitute_type(error, mapping))
                    .unwrap_or(Value::Null),
            );
            Value::Object(out)
        }
        Some("option") => {
            let mut out = BTreeMap::new();
            out.insert("kind".to_string(), Value::String("option".to_string()));
            out.insert(
                "element".to_string(),
                map.get("element")
                    .map(|element| substitute_type(element, mapping))
                    .unwrap_or(Value::Null),
            );
            Value::Object(out)
        }
        _ => value.clone(),
    }
}

fn render_type(value: &Value) -> Option<String> {
    let kind = value.get("kind")?.as_str()?;
    if SCALAR_TYPE_KINDS.contains(&kind) {
        return Some(match kind {
            "region" => "Region".to_string(),
            "arena" => "Arena".to_string(),
            _ => kind.to_string(),
        });
    }
    match kind {
        "capability" => Some(format!("capability<{}>", value.get("name")?.as_str()?)),
        "result" => Some(format!(
            "Result<{},{}>",
            render_type(value.get("ok")?)?,
            render_type(value.get("error")?)?
        )),
        "option" => Some(format!("Option<{}>", render_type(value.get("element")?)?)),
        "record" => {
            if let (Some(name), Some(args)) = (
                value.get("name").and_then(Value::as_str),
                value.get("args").and_then(Value::as_array),
            ) {
                if args.is_empty() {
                    return Some(name.to_string());
                }
                let mut parts = Vec::new();
                for arg in args {
                    parts.push(render_type(arg)?);
                }
                return Some(format!("{}<{}>", name, parts.join(",")));
            }
            let fields = value.get("fields")?.as_array()?;
            let mut parts = Vec::new();
            for field in fields {
                let name = field.get("name")?.as_str()?;
                let field_type = field.get("type")?;
                parts.push(format!("{}:{}", name, render_type(field_type)?));
            }
            Some(format!("record{{{}}}", parts.join(",")))
        }
        "enum" => {
            let name = value.get("name")?.as_str()?;
            let args = value.get("args").and_then(Value::as_array);
            match args {
                Some(args) if !args.is_empty() => {
                    let mut parts = Vec::new();
                    for arg in args {
                        parts.push(render_type(arg)?);
                    }
                    Some(format!("{}<{}>", name, parts.join(",")))
                }
                _ => Some(name.to_string()),
            }
        }
        "tuple" => {
            let elements = value.get("elements")?.as_array()?;
            let mut parts = Vec::new();
            for element in elements {
                parts.push(render_type(element)?);
            }
            Some(format!("({})", parts.join(",")))
        }
        "array" => {
            let element = render_type(value.get("element")?)?;
            let size = value.get("size")?.as_i64()?;
            Some(format!("[{};{}]", element, size))
        }
        "slice" => Some(format!("[{}]", render_type(value.get("element")?)?)),
        "linear" => Some(format!("linear<{}>", render_type(value.get("element")?)?)),
        "atomic" => Some(format!("atomic<{}>", render_type(value.get("element")?)?)),
        "borrow" => {
            let region = value.get("region")?.as_str()?;
            let mutable = value.get("mutable")?.as_bool()?;
            let prefix = if mutable { "&mut " } else { "&" };
            Some(format!(
                "{}{} {}",
                prefix,
                region,
                render_type(value.get("target")?)?
            ))
        }
        "fn" => {
            let params = value.get("params")?.as_array()?;
            let mut parts = Vec::new();
            for param in params {
                parts.push(render_type(param)?);
            }
            Some(format!(
                "fn({})->{}",
                parts.join(","),
                render_type(value.get("result")?)?
            ))
        }
        "param" => Some(value.get("name")?.as_str()?.to_string()),
        _ => None,
    }
}

fn collect_param_names(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("param") {
                if let Some(name) = map.get("name").and_then(Value::as_str) {
                    out.insert(name.to_string());
                }
            }
            for item in map.values() {
                collect_param_names(item, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_param_names(item, out);
            }
        }
        _ => {}
    }
}

fn collect_borrow_regions(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("borrow")
                && map.contains_key("target")
            {
                if let Some(region) = map.get("region").and_then(Value::as_str) {
                    out.insert(region.to_string());
                }
            }
            for item in map.values() {
                collect_borrow_regions(item, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_borrow_regions(item, out);
            }
        }
        _ => {}
    }
}

fn check_lifetimes(
    value: &Value,
    allowed: &BTreeSet<String>,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let mut seen = BTreeSet::new();
    collect_borrow_regions(value, &mut seen);
    for region in seen {
        if region != "static" && !allowed.contains(&region) {
            issue(
                errors,
                DiagnosticCode::Tir22,
                path,
                format!(
                    "borrow region {:?} is not a declared lifetime parameter",
                    region
                ),
            );
        }
    }
}

fn collect_capability_type_names(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("capability")
                && !map.contains_key("module_id")
            {
                if let Some(name) = map.get("name").and_then(Value::as_str) {
                    out.insert(name.to_string());
                }
            }
            for item in map.values() {
                collect_capability_type_names(item, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_capability_type_names(item, out);
            }
        }
        _ => {}
    }
}

fn lifetime_params(value: &Value, path: &str, errors: &mut Vec<ValidationError>) -> Vec<String> {
    let Some(items) = value.as_array() else {
        issue(errors, DiagnosticCode::Tir21, path, "expected array");
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{}[{}]", path, index);
        match item.as_str() {
            Some(name) if is_ident(name) => {
                if names.iter().any(|existing| existing == name) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &item_path,
                        format!("duplicate lifetime parameter {}", name),
                    );
                } else {
                    names.push(name.to_string());
                }
            }
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &item_path,
                "expected identifier",
            ),
        }
    }
    names
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PathIdOwner {
    kind: &'static str,
    value_id: Option<String>,
    paired: bool,
}

fn register_path_id(
    path_ids: &mut BTreeMap<String, PathIdOwner>,
    pid: Option<&Value>,
    path: &str,
    kind: &'static str,
    value_id: Option<&str>,
    errors: &mut Vec<ValidationError>,
) {
    let ppath = format!("{}.path_id", path);
    let valid = pid.and_then(Value::as_str).filter(|id| is_path_id(id));
    let Some(id) = valid else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            &ppath,
            "expected p.<segment>.<segment>...",
        );
        return;
    };
    if path_ids.contains_key(id) {
        issue(
            errors,
            DiagnosticCode::Tir21,
            &ppath,
            format!("duplicate path id {}", id),
        );
    } else {
        path_ids.insert(
            id.to_string(),
            PathIdOwner {
                kind,
                value_id: value_id.map(|id| id.to_string()),
                paired: false,
            },
        );
    }
}

fn coverage(value: &Value, path: &str, require_regions: bool, errors: &mut Vec<ValidationError>) {
    let Some(map) = value.as_object() else {
        issue(
            errors,
            DiagnosticCode::Tir20,
            path,
            "coverage marker pair must be an object",
        );
        return;
    };
    let mut failed = false;
    let required: &[&str] = if require_regions {
        &["capabilities", "effects", "regions"]
    } else {
        &["capabilities", "effects"]
    };
    for field in required {
        if !map.contains_key(*field) {
            issue(
                errors,
                DiagnosticCode::Tir20,
                path,
                format!("missing required coverage marker {}", field),
            );
            failed = true;
        }
    }
    for key in map.keys() {
        if key != "capabilities"
            && key != "effects"
            && key != "obligations"
            && !(require_regions && key == "regions")
        {
            issue(
                errors,
                DiagnosticCode::Tir21,
                path,
                format!("unknown field {}", key),
            );
            failed = true;
        }
    }
    if failed {
        return;
    }
    for field in required {
        let item = map.get(*field).and_then(Value::as_str);
        let valid = matches!(item, Some("absent" | "present" | "incomplete"));
        if !valid {
            issue(
                errors,
                DiagnosticCode::Tir20,
                &format!("{}.{}", path, field),
                format!("coverage value {:?} is not in the closed set", item),
            );
        }
    }
    if let Some(obligations) = map.get("obligations") {
        let item = obligations.as_str();
        let valid = matches!(item, Some("proven" | "absent" | "partial"));
        if !valid {
            issue(
                errors,
                DiagnosticCode::Tir20,
                &format!("{}.obligations", path),
                format!("coverage value {:?} is not in the closed set", item),
            );
        }
    }
}

fn generic_params(value: &Value, path: &str, errors: &mut Vec<ValidationError>) -> Vec<String> {
    let Some(params) = value.as_array() else {
        issue(errors, DiagnosticCode::Tir21, path, "expected array");
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    for (index, param) in params.iter().enumerate() {
        let ppath = format!("{}[{}]", path, index);
        if !check_optional_keys(param, &["name"], &["bound"], &ppath, errors) {
            continue;
        }
        match param.get("name").and_then(Value::as_str) {
            Some(name) if is_ident(name) => {
                if names.iter().any(|existing| existing == name) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", ppath),
                        format!("duplicate generic parameter {}", name),
                    );
                } else {
                    names.push(name.to_string());
                }
            }
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.name", ppath),
                "expected identifier",
            ),
        }
        if let Some(bound) = param.get("bound") {
            if !bound.as_str().map(is_ident).unwrap_or(false) {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.bound", ppath),
                    "expected identifier",
                );
            }
        }
    }
    names
}

fn signature_types(
    value: &Value,
    path: &str,
    errors: &mut Vec<ValidationError>,
    records: &BTreeMap<String, &Value>,
) -> Option<(Vec<Value>, Value)> {
    if !check_keys(value, &["params", "result"], path, errors) {
        return None;
    }
    let Some(params) = value.get("params").and_then(Value::as_array) else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.params", path),
            "expected array",
        );
        return None;
    };
    let mut param_types = Vec::new();
    let mut valid = true;
    for (index, param) in params.iter().enumerate() {
        match validate_type(
            Some(param),
            &format!("{}.params[{}]", path, index),
            errors,
            records,
        ) {
            Some(t) => param_types.push(t),
            None => valid = false,
        }
    }
    let result = validate_type(
        value.get("result"),
        &format!("{}.result", path),
        errors,
        records,
    )?;
    if !valid {
        return None;
    }
    Some((param_types, result))
}

fn trait_signature(
    value: &Value,
    path: &str,
    errors: &mut Vec<ValidationError>,
    records: &BTreeMap<String, &Value>,
) -> Option<()> {
    if !check_keys(value, &["params", "result"], path, errors) {
        return None;
    }
    let Some(params) = value.get("params").and_then(Value::as_array) else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.params", path),
            "expected array",
        );
        return None;
    };
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut valid = true;
    for (index, param) in params.iter().enumerate() {
        let ppath = format!("{}.params[{}]", path, index);
        if !check_keys(param, &["name", "type"], &ppath, errors) {
            valid = false;
            continue;
        }
        match param.get("name").and_then(Value::as_str) {
            Some(name) if is_ident(name) => {
                if !names.insert(name.to_string()) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", ppath),
                        format!("duplicate trait method parameter name {}", name),
                    );
                }
            }
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.name", ppath),
                "expected identifier",
            ),
        }
        validate_type(
            param.get("type"),
            &format!("{}.type", ppath),
            errors,
            records,
        );
    }
    validate_type(
        value.get("result"),
        &format!("{}.result", path),
        errors,
        records,
    );
    if !valid {
        return None;
    }
    Some(())
}

fn const_value(
    value: Option<&Value>,
    type_value: Option<&Value>,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Some(type_value) = type_value else {
        return;
    };
    let Some(kind) = type_value.get("kind").and_then(Value::as_str) else {
        return;
    };
    match kind {
        "i64" => {
            if !matches!(value, Some(Value::Int(_))) {
                issue(errors, DiagnosticCode::Tir22, path, "expected i64 integer");
            }
        }
        "bool" => {
            if !matches!(value, Some(Value::Bool(_))) {
                issue(errors, DiagnosticCode::Tir22, path, "expected bool");
            }
        }
        "unit" => {
            if !matches!(value, Some(Value::Null)) {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    path,
                    "unit const value must be null",
                );
            }
        }
        "f64" => {
            let valid = value
                .and_then(Value::as_str)
                .map(|text| {
                    is_f64_text(text)
                        && text
                            .parse::<f64>()
                            .map(|number| number.is_finite())
                            .unwrap_or(false)
                })
                .unwrap_or(false);
            if !valid {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    path,
                    "f64 const value must be a canonical decimal string",
                );
            }
        }
        "text" => {
            if !matches!(value, Some(Value::String(_))) {
                issue(errors, DiagnosticCode::Tir22, path, "expected text string");
            }
        }
        "bytes" => {
            let valid = value
                .and_then(Value::as_str)
                .map(is_lowercase_hex)
                .unwrap_or(false);
            if !valid {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    path,
                    "bytes const value must be a lowercase hex string",
                );
            }
        }
        other if TYPE_KINDS.contains(&other) => {
            issue(
                errors,
                DiagnosticCode::Tir21,
                path,
                "const values carry only i64, bool, unit, f64, text and bytes types",
            );
        }
        _ => {}
    }
}

fn effects(value: &Value, path: &str, errors: &mut Vec<ValidationError>) {
    let Some(items) = value.as_array() else {
        issue(errors, DiagnosticCode::Tir21, path, "expected array");
        return;
    };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        match item.as_str() {
            Some(name) if is_ident(name) => {
                if !EFFECT_NAMES.contains(&name) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}[{}]", path, index),
                        format!("effect {:?} is not in the closed effect keyword set", name),
                    );
                } else if !seen.insert(name.to_string()) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}[{}]", path, index),
                        format!("duplicate effect {}", name),
                    );
                }
            }
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}[{}]", path, index),
                "expected identifier",
            ),
        }
    }
}

struct Header {
    symbol_id: Option<String>,
    display_name: Option<String>,
    signature: Option<(Vec<Value>, Value)>,
    generic_params: Vec<String>,
    lifetime_params: Vec<String>,
    path: String,
}

struct ConversionRelation {
    from: Option<Value>,
    to: Option<Value>,
}

struct Context<'a> {
    headers: BTreeMap<String, Header>,
    headers_by_symbol: BTreeMap<String, String>,
    decl_symbols: BTreeMap<String, String>,
    decl_by_symbol: BTreeMap<String, &'a Value>,
    enums_by_name: BTreeMap<String, &'a Value>,
    records_by_name: BTreeMap<String, &'a Value>,
    specializations: BTreeMap<String, &'a Value>,
    exports_by_name: BTreeMap<String, &'a Value>,
    impl_generic_params: BTreeMap<String, Vec<String>>,
    impl_lifetime_params: BTreeMap<String, Vec<String>>,
    capabilities_by_name: BTreeMap<String, &'a Value>,
    conversion_relations: BTreeMap<String, ConversionRelation>,
    runtime_checks: BTreeMap<String, &'a Value>,
    termination: String,
    module_low_level: bool,
    /// Parsed `module.imports` contract table keyed by provider module ID.
    imports: ImportTable,
    /// True only for the additive 0.0.10 external-reference schema.
    allow_external: bool,
}

fn check_relation<'a>(
    rel_id: Option<&Value>,
    ipath: &str,
    context: &'a Context,
    errors: &mut Vec<ValidationError>,
) -> Option<&'a ConversionRelation> {
    let path = format!("{}.conversion_relation_id", ipath);
    let Some(rel_id) = rel_id.and_then(Value::as_str) else {
        issue(errors, DiagnosticCode::Tir21, &path, "expected identifier");
        return None;
    };
    if !is_ident(rel_id) {
        issue(errors, DiagnosticCode::Tir21, &path, "expected identifier");
        return None;
    }
    match context.conversion_relations.get(rel_id) {
        Some(relation) => Some(relation),
        None => {
            issue(
                errors,
                DiagnosticCode::Tir22,
                &path,
                format!("unresolved conversion relation {}", rel_id),
            );
            None
        }
    }
}

fn check_allocator_and_region(
    instruction: &Value,
    instr_path: &str,
    region_alloc_regions: &BTreeMap<(String, String), &Value>,
    errors: &mut Vec<ValidationError>,
) {
    match instruction.get("allocator").and_then(Value::as_str) {
        Some(allocator) if is_ident(allocator) => {}
        _ => issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.allocator", instr_path),
            "expected identifier",
        ),
    }
    let region = instruction.get("region").and_then(Value::as_str);
    match region {
        Some(region) if is_ident(region) => {
            let known = region_alloc_regions.keys().any(|(name, _)| name == region);
            if !known {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.region", instr_path),
                    format!("no region_alloc or arena region named {:?}", region),
                );
            }
        }
        _ => issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.region", instr_path),
            "expected identifier",
        ),
    }
}

fn get_value(
    id_value: Option<&Value>,
    path: &str,
    expected: Option<&Value>,
    value_types: &BTreeMap<String, Value>,
    errors: &mut Vec<ValidationError>,
) -> Option<Value> {
    let Some(id) = id_value.and_then(Value::as_str) else {
        issue(errors, DiagnosticCode::Tir22, path, "expected v<digits>");
        return None;
    };
    if !is_prefixed_digits(id, b'v') {
        issue(errors, DiagnosticCode::Tir22, path, "expected v<digits>");
        return None;
    }
    let Some(actual) = value_types.get(id) else {
        issue(
            errors,
            DiagnosticCode::Tir22,
            path,
            format!("unresolved value {}", id),
        );
        return None;
    };
    if let Some(expected) = expected {
        if !types_equal(actual, expected) {
            issue(
                errors,
                DiagnosticCode::Tir22,
                path,
                format!("value {} type does not match expected type", id),
            );
            return None;
        }
    }
    Some(actual.clone())
}

fn check_edge(
    edge: &Value,
    edge_path: &str,
    value_types: &BTreeMap<String, Value>,
    blocks_by_id: &BTreeSet<String>,
    block_params: &BTreeMap<String, Vec<Option<Value>>>,
    errors: &mut Vec<ValidationError>,
) {
    let Some(target) = edge.get("target").and_then(Value::as_str) else {
        issue(
            errors,
            DiagnosticCode::Tir22,
            &format!("{}.target", edge_path),
            "unresolved block",
        );
        return;
    };
    if !blocks_by_id.contains(target) {
        issue(
            errors,
            DiagnosticCode::Tir22,
            &format!("{}.target", edge_path),
            format!("unresolved block {}", target),
        );
        return;
    }
    let Some(args) = edge.get("args").and_then(Value::as_array) else {
        issue(
            errors,
            DiagnosticCode::Tir22,
            &format!("{}.args", edge_path),
            "expected array",
        );
        return;
    };
    let empty: Vec<Option<Value>> = Vec::new();
    let params = block_params.get(target).unwrap_or(&empty);
    if args.len() != params.len() {
        issue(
            errors,
            DiagnosticCode::Tir22,
            &format!("{}.args", edge_path),
            format!(
                "{} argument(s) but target {} declares {} parameter(s)",
                args.len(),
                target,
                params.len()
            ),
        );
    }
    for (index, arg) in args.iter().enumerate() {
        let expected = params.get(index).and_then(|entry| entry.as_ref());
        get_value(
            Some(arg),
            &format!("{}.args[{}]", edge_path, index),
            expected,
            value_types,
            errors,
        );
    }
}

pub fn validate_document(document: &Value) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    if !check_keys(
        document,
        &[
            "tir_schema_version",
            "canonical_form_version",
            "source_revision",
            "module",
        ],
        "document",
        &mut errors,
    ) {
        return errors;
    }
    if !document
        .get("tir_schema_version")
        .and_then(Value::as_str)
        .map(|version| ACCEPTED_SCHEMA_VERSIONS.contains(&version))
        .unwrap_or(false)
    {
        issue(
            &mut errors,
            DiagnosticCode::Tir21,
            "document.tir_schema_version",
            "unsupported version",
        );
    }
    if !document
        .get("canonical_form_version")
        .and_then(Value::as_str)
        .map(|version| ACCEPTED_SCHEMA_VERSIONS.contains(&version))
        .unwrap_or(false)
    {
        issue(
            &mut errors,
            DiagnosticCode::Tir21,
            "document.canonical_form_version",
            "unsupported version",
        );
    }
    match document.get("source_revision").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => {}
        _ => issue(
            &mut errors,
            DiagnosticCode::Tir21,
            "document.source_revision",
            "expected non-empty string",
        ),
    }

    let module = document.get("module").expect("document keys checked");
    if !check_optional_keys(
        module,
        &[
            "module_id",
            "generation_id",
            "module_name",
            "aliasing",
            "export_table",
            "declarations",
            "metadata",
            "functions",
        ],
        &[
            "termination",
            "low_level",
            "runtime_checks",
            "conversion_relations",
            "imports",
        ],
        "document.module",
        &mut errors,
    ) {
        return errors;
    }
    for field in ["module_id", "generation_id", "module_name", "aliasing"] {
        match module.get(field).and_then(Value::as_str) {
            Some(value) if !value.is_empty() => {}
            _ => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("document.module.{}", field),
                "expected non-empty string",
            ),
        }
    }

    let module_id_text = module
        .get("module_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let allow_external = document
        .get("tir_schema_version")
        .and_then(Value::as_str)
        == Some(EXTERNAL_TIR_SCHEMA_VERSION);
    let import_table = validate_imports(module, allow_external, &mut errors);

    let termination = match module.get("termination") {
        None => "abort".to_string(),
        Some(value) => {
            let text = value.as_str().unwrap_or("");
            if !TERMINATION_BEHAVIORS.contains(&text) {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    "document.module.termination",
                    "value is not in the closed set",
                );
            }
            text.to_string()
        }
    };
    if let Some(low_level) = module.get("low_level") {
        if !matches!(low_level, Value::Bool(_)) {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                "document.module.low_level",
                "expected boolean",
            );
        }
    }

    let empty_records: BTreeMap<String, &Value> = BTreeMap::new();
    let mut conversion_relations: BTreeMap<String, ConversionRelation> = BTreeMap::new();
    if let Some(entries_value) = module.get("conversion_relations") {
        match entries_value.as_array() {
            None => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                "document.module.conversion_relations",
                "expected array",
            ),
            Some(entries) => {
                for (index, entry) in entries.iter().enumerate() {
                    let cpath = format!("document.module.conversion_relations[{}]", index);
                    if !check_keys(entry, &["id", "from", "to"], &cpath, &mut errors) {
                        continue;
                    }
                    let rel_id = entry.get("id").and_then(Value::as_str);
                    let rel_id_valid = rel_id.map(is_ident).unwrap_or(false);
                    if !rel_id_valid {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.id", cpath),
                            "expected identifier",
                        );
                    } else if conversion_relations.contains_key(rel_id.unwrap()) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.id", cpath),
                            format!("duplicate conversion relation {}", rel_id.unwrap()),
                        );
                    }
                    let from_type = validate_type(
                        entry.get("from"),
                        &format!("{}.from", cpath),
                        &mut errors,
                        &empty_records,
                    );
                    let to_type = validate_type(
                        entry.get("to"),
                        &format!("{}.to", cpath),
                        &mut errors,
                        &empty_records,
                    );
                    if rel_id_valid
                        && rel_id
                            .map(|id| !conversion_relations.contains_key(id))
                            .unwrap_or(false)
                    {
                        conversion_relations.insert(
                            rel_id.unwrap().to_string(),
                            ConversionRelation {
                                from: from_type,
                                to: to_type,
                            },
                        );
                    }
                }
            }
        }
    }

    let mut runtime_checks: BTreeMap<String, &Value> = BTreeMap::new();
    if let Some(entries_value) = module.get("runtime_checks") {
        match entries_value.as_array() {
            None => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                "document.module.runtime_checks",
                "expected array",
            ),
            Some(entries) => {
                for (index, entry) in entries.iter().enumerate() {
                    let rpath = format!("document.module.runtime_checks[{}]", index);
                    if !check_keys(
                        entry,
                        &[
                            "check_id",
                            "check_kind",
                            "condition",
                            "program_point",
                            "inputs",
                            "failure_behavior",
                            "mandatory",
                            "policy_selected",
                            "removable_under",
                            "evidence_ref",
                        ],
                        &rpath,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let check_id = entry.get("check_id").and_then(Value::as_str);
                    match check_id {
                        Some(id) if is_check_id(id) => {
                            if runtime_checks.contains_key(id) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.check_id", rpath),
                                    format!("duplicate runtime check {}", id),
                                );
                            } else {
                                runtime_checks.insert(id.to_string(), entry);
                            }
                        }
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.check_id", rpath),
                            "expected rc.<function>.<block>.<ordinal>",
                        ),
                    }
                    let check_kind = entry.get("check_kind").and_then(Value::as_str);
                    if !check_kind
                        .map(|kind| CHECK_KINDS.contains(&kind))
                        .unwrap_or(false)
                    {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.check_kind", rpath),
                            "value is not in the closed set",
                        );
                    }
                    match entry.get("condition").and_then(Value::as_str) {
                        Some(condition) if !condition.is_empty() => {}
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.condition", rpath),
                            "expected non-empty string",
                        ),
                    }
                    if let Some(point) = entry.get("program_point") {
                        let ppath = format!("{}.program_point", rpath);
                        if check_optional_keys(
                            point,
                            &["function", "block"],
                            &["instruction"],
                            &ppath,
                            &mut errors,
                        ) {
                            match point.get("function").and_then(Value::as_str) {
                                Some(function) if is_prefixed_digits(function, b'f') => {}
                                _ => issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.function", ppath),
                                    "expected f<digits>",
                                ),
                            }
                            match point.get("block").and_then(Value::as_str) {
                                Some(block) if is_prefixed_digits(block, b'b') => {}
                                _ => issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.block", ppath),
                                    "expected b<digits>",
                                ),
                            }
                            if let Some(instruction) = point.get("instruction") {
                                let valid = instruction
                                    .as_str()
                                    .map(|id| is_prefixed_digits(id, b'v'))
                                    .unwrap_or(false);
                                if !valid {
                                    issue(
                                        &mut errors,
                                        DiagnosticCode::Tir21,
                                        &format!("{}.instruction", ppath),
                                        "expected v<digits>",
                                    );
                                }
                            }
                        }
                    } else {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &rpath,
                            "missing required field program_point",
                        );
                    }
                    if let Some(inputs_value) = entry.get("inputs") {
                        match inputs_value.as_array() {
                            None => issue(
                                &mut errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.inputs", rpath),
                                "expected array",
                            ),
                            Some(inputs) => {
                                for (i_index, item) in inputs.iter().enumerate() {
                                    let ipath = format!("{}.inputs[{}]", rpath, i_index);
                                    if !check_keys(item, &["value", "role"], &ipath, &mut errors) {
                                        continue;
                                    }
                                    let value_valid = item
                                        .get("value")
                                        .and_then(Value::as_str)
                                        .map(|id| is_prefixed_digits(id, b'v'))
                                        .unwrap_or(false);
                                    if !value_valid {
                                        issue(
                                            &mut errors,
                                            DiagnosticCode::Tir21,
                                            &format!("{}.value", ipath),
                                            "expected v<digits>",
                                        );
                                    }
                                    let role = item.get("role").and_then(Value::as_str);
                                    if !role
                                        .map(|role| CHECK_INPUT_ROLES.contains(&role))
                                        .unwrap_or(false)
                                    {
                                        issue(
                                            &mut errors,
                                            DiagnosticCode::Tir21,
                                            &format!("{}.role", ipath),
                                            "value is not in the closed set",
                                        );
                                    }
                                }
                            }
                        }
                    } else {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &rpath,
                            "missing required field inputs",
                        );
                    }
                    let behavior = entry.get("failure_behavior").and_then(Value::as_str);
                    if !behavior
                        .map(|behavior| CHECK_FAILURE_BEHAVIORS.contains(&behavior))
                        .unwrap_or(false)
                    {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.failure_behavior", rpath),
                            "value is not in the closed set",
                        );
                    }
                    let mandatory = entry.get("mandatory");
                    let policy_selected = entry.get("policy_selected");
                    match (mandatory, policy_selected) {
                        (Some(Value::Bool(mandatory)), Some(Value::Bool(policy_selected))) => {
                            if mandatory == policy_selected {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &rpath,
                                    "exactly one of mandatory and policy_selected must be true",
                                );
                            }
                        }
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &rpath,
                            "mandatory/policy_selected: expected booleans",
                        ),
                    }
                    if let Some(removable) = entry.get("removable_under") {
                        let valid = matches!(removable, Value::Null)
                            || removable
                                .as_str()
                                .map(|text| !text.is_empty())
                                .unwrap_or(false);
                        if !valid {
                            issue(
                                &mut errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.removable_under", rpath),
                                "expected null or non-empty string",
                            );
                        }
                    }
                    if let Some(evidence) = entry.get("evidence_ref") {
                        let epath = format!("{}.evidence_ref", rpath);
                        if check_keys(evidence, &["artifact", "section"], &epath, &mut errors) {
                            for field in ["artifact", "section"] {
                                match evidence.get(field).and_then(Value::as_str) {
                                    Some(text) if !text.is_empty() => {}
                                    _ => issue(
                                        &mut errors,
                                        DiagnosticCode::Tir21,
                                        &format!("{}.{}", epath, field),
                                        "expected non-empty string",
                                    ),
                                }
                            }
                        }
                    } else {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &rpath,
                            "missing required field evidence_ref",
                        );
                    }
                }
            }
        }
    }

    let mut records_by_name: BTreeMap<String, &Value> = BTreeMap::new();
    if let Some(Value::Array(items)) = module.get("declarations") {
        for decl in items {
            if decl.get("kind").and_then(Value::as_str) != Some("record") {
                continue;
            }
            if let Some(name) = decl.get("name").and_then(Value::as_str) {
                if is_ident(name) && !records_by_name.contains_key(name) {
                    records_by_name.insert(name.to_string(), decl);
                }
            }
        }
    }

    // -- metadata structure -------------------------------------------------
    let metadata = module.get("metadata").expect("module keys checked");
    if check_optional_keys(
        metadata,
        &[
            "compile_time_budgets",
            "monomorphization_caps",
            "specializations",
        ],
        &["recursion_budget"],
        "document.module.metadata",
        &mut errors,
    ) {
        for (group_name, kinds) in [
            ("compile_time_budgets", BUDGET_KINDS.as_slice()),
            ("monomorphization_caps", CAP_KINDS.as_slice()),
        ] {
            let gpath = format!("document.module.metadata.{}", group_name);
            let Some(group) = metadata.get(group_name) else {
                continue;
            };
            if !check_keys(group, kinds, &gpath, &mut errors) {
                continue;
            }
            for kind_name in kinds {
                let epath = format!("{}.{}", gpath, kind_name);
                let Some(entry) = group.get(kind_name) else {
                    continue;
                };
                if !check_keys(entry, &["limit", "source"], &epath, &mut errors) {
                    continue;
                }
                match entry.get("limit").and_then(Value::as_i64) {
                    Some(limit) if limit >= 0 => {}
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.limit", epath),
                        "expected integer in [0, 2^64 - 1]",
                    ),
                }
                match entry.get("source").and_then(Value::as_str) {
                    Some(source) if SOURCE_KINDS.contains(&source) => {}
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.source", epath),
                        "value is not in the closed set",
                    ),
                }
            }
        }
        if let Some(entry) = metadata.get("recursion_budget") {
            let epath = "document.module.metadata.recursion_budget";
            if check_keys(entry, &["limit", "source"], epath, &mut errors) {
                match entry.get("limit").and_then(Value::as_i64) {
                    Some(limit) if limit >= 0 => {}
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.limit", epath),
                        "expected integer in [0, 2^64 - 1]",
                    ),
                }
                match entry.get("source").and_then(Value::as_str) {
                    Some(source) if SOURCE_KINDS.contains(&source) => {}
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.source", epath),
                        "value is not in the closed set",
                    ),
                }
            }
        }
        if metadata
            .get("specializations")
            .and_then(Value::as_array)
            .is_none()
        {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                "document.module.metadata.specializations",
                "expected array",
            );
        }
    }

    // -- function headers pass ---------------------------------------------
    let functions: &[Value] = match module.get("functions") {
        Some(Value::Array(items)) if !items.is_empty() => items,
        _ => {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                "document.module.functions",
                "expected non-empty array",
            );
            &[]
        }
    };
    let mut headers: BTreeMap<String, Header> = BTreeMap::new();
    let mut headers_by_symbol: BTreeMap<String, String> = BTreeMap::new();
    for (index, function) in functions.iter().enumerate() {
        let path = format!("document.module.functions[{}]", index);
        if function.as_object().is_none() {
            issue(&mut errors, DiagnosticCode::Tir21, &path, "expected object");
            continue;
        }
        let function_id = function.get("id").and_then(Value::as_str);
        let Some(function_id) = function_id.filter(|id| is_prefixed_digits(id, b'f')) else {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.id", path),
                "expected f<digits>",
            );
            continue;
        };
        if headers.contains_key(function_id) {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.id", path),
                format!("duplicate function id {}", function_id),
            );
            continue;
        }
        let mut symbol_id = None;
        match function.get("symbol_id").and_then(Value::as_str) {
            Some(symbol) if !symbol.is_empty() => {
                if headers_by_symbol.contains_key(symbol) {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.symbol_id", path),
                        format!("duplicate symbol id {}", symbol),
                    );
                }
                symbol_id = Some(symbol.to_string());
            }
            _ => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.symbol_id", path),
                "expected non-empty string",
            ),
        }
        match function.get("display_name").and_then(Value::as_str) {
            Some(name) if !name.is_empty() => {}
            _ => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.display_name", path),
                "expected non-empty string",
            ),
        }
        let signature = match function.get("signature") {
            Some(value) => signature_types(
                value,
                &format!("{}.signature", path),
                &mut errors,
                &records_by_name,
            ),
            None => {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &path,
                    "missing required field signature",
                );
                None
            }
        };
        let generic_params = match function.get("generic_params") {
            Some(value) => generic_params(value, &format!("{}.generic_params", path), &mut errors),
            None => {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &path,
                    "missing required field generic_params",
                );
                Vec::new()
            }
        };
        let function_lifetimes = match function.get("lifetime_params") {
            Some(value) => {
                lifetime_params(value, &format!("{}.lifetime_params", path), &mut errors)
            }
            None => Vec::new(),
        };
        headers.insert(
            function_id.to_string(),
            Header {
                symbol_id: symbol_id.clone(),
                display_name: function
                    .get("display_name")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string()),
                signature,
                generic_params,
                lifetime_params: function_lifetimes,
                path,
            },
        );
        if let Some(symbol) = symbol_id {
            headers_by_symbol
                .entry(symbol)
                .or_insert_with(|| function_id.to_string());
        }
    }

    // -- declarations -------------------------------------------------------
    let declarations: &[Value] = match module.get("declarations") {
        Some(Value::Array(items)) => items,
        _ => {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                "document.module.declarations",
                "expected array",
            );
            &[]
        }
    };
    let mut decl_symbols: BTreeMap<String, String> = BTreeMap::new();
    let mut decl_by_symbol: BTreeMap<String, &Value> = BTreeMap::new();
    let mut enums_by_name: BTreeMap<String, &Value> = BTreeMap::new();
    let mut traits_by_name: BTreeSet<String> = BTreeSet::new();
    let mut capabilities_by_name: BTreeMap<String, &Value> = BTreeMap::new();
    let mut fn_decl_function_ids: BTreeSet<String> = BTreeSet::new();
    let mut impl_generic_params: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut impl_lifetime_params: BTreeMap<String, Vec<String>> = BTreeMap::new();
    const DECL_COMMON: [&str; 3] = ["kind", "symbol_id", "name"];

    for (index, decl) in declarations.iter().enumerate() {
        let path = format!("document.module.declarations[{}]", index);
        if decl.as_object().is_none() {
            issue(&mut errors, DiagnosticCode::Tir21, &path, "expected object");
            continue;
        }
        let kind = decl.get("kind").and_then(Value::as_str);
        let Some(kind) = kind.filter(|kind| DECLARATION_KINDS.contains(kind)) else {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.kind", path),
                "value is not in the closed set",
            );
            continue;
        };
        let mut symbol_id = None;
        match decl.get("symbol_id").and_then(Value::as_str) {
            Some(symbol) if !symbol.is_empty() => {
                if decl_symbols.contains_key(symbol) {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.symbol_id", path),
                        format!("duplicate declaration symbol {}", symbol),
                    );
                }
                symbol_id = Some(symbol.to_string());
            }
            _ => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.symbol_id", path),
                "expected non-empty string",
            ),
        }
        let name = decl.get("name").and_then(Value::as_str);
        if !name.map(is_ident).unwrap_or(false) {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.name", path),
                "expected identifier",
            );
        }
        let keys_ok = match kind {
            "record" => {
                let keys = ["kind", "symbol_id", "name", "generic_params", "fields"];
                if !check_optional_keys(decl, &keys, &["lifetime_params"], &path, &mut errors) {
                    continue;
                }
                if let Some(value) = decl.get("generic_params") {
                    generic_params(value, &format!("{}.generic_params", path), &mut errors);
                }
                let lifetimes = match decl.get("lifetime_params") {
                    Some(value) => {
                        lifetime_params(value, &format!("{}.lifetime_params", path), &mut errors)
                    }
                    None => Vec::new(),
                };
                let mut allowed_lifetimes: BTreeSet<String> = lifetimes.iter().cloned().collect();
                allowed_lifetimes.insert("static".to_string());
                let fields: &[Value] = match decl.get("fields").and_then(Value::as_array) {
                    Some(items) if !items.is_empty() => items,
                    _ => {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.fields", path),
                            "expected non-empty array",
                        );
                        &[]
                    }
                };
                let mut names = BTreeSet::new();
                for (f_index, field) in fields.iter().enumerate() {
                    let fpath = format!("{}.fields[{}]", path, f_index);
                    if !check_keys(field, &["name", "type"], &fpath, &mut errors) {
                        continue;
                    }
                    match field.get("name").and_then(Value::as_str) {
                        Some(field_name) if is_ident(field_name) => {
                            if !names.insert(field_name.to_string()) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.name", fpath),
                                    "duplicate field name",
                                );
                            }
                        }
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.name", fpath),
                            "expected identifier",
                        ),
                    }
                    validate_type(
                        field.get("type"),
                        &format!("{}.type", fpath),
                        &mut errors,
                        &records_by_name,
                    );
                    check_lifetimes(
                        field.get("type").unwrap_or(&Value::Null),
                        &allowed_lifetimes,
                        &format!("{}.type", fpath),
                        &mut errors,
                    );
                }
                true
            }
            "enum" => {
                let keys = ["kind", "symbol_id", "name", "generic_params", "variants"];
                if !check_optional_keys(decl, &keys, &["lifetime_params"], &path, &mut errors) {
                    continue;
                }
                if let Some(value) = decl.get("generic_params") {
                    generic_params(value, &format!("{}.generic_params", path), &mut errors);
                }
                let lifetimes = match decl.get("lifetime_params") {
                    Some(value) => {
                        lifetime_params(value, &format!("{}.lifetime_params", path), &mut errors)
                    }
                    None => Vec::new(),
                };
                let mut allowed_lifetimes: BTreeSet<String> = lifetimes.iter().cloned().collect();
                allowed_lifetimes.insert("static".to_string());
                let variants: &[Value] = match decl.get("variants").and_then(Value::as_array) {
                    Some(items) if !items.is_empty() => items,
                    _ => {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.variants", path),
                            "expected non-empty array",
                        );
                        &[]
                    }
                };
                let mut names = BTreeSet::new();
                for (v_index, variant) in variants.iter().enumerate() {
                    let vpath = format!("{}.variants[{}]", path, v_index);
                    if !check_keys(variant, &["name", "payload"], &vpath, &mut errors) {
                        continue;
                    }
                    match variant.get("name").and_then(Value::as_str) {
                        Some(variant_name) if is_ident(variant_name) => {
                            if !names.insert(variant_name.to_string()) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.name", vpath),
                                    "duplicate variant name",
                                );
                            }
                        }
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.name", vpath),
                            "expected identifier",
                        ),
                    }
                    match variant.get("payload").and_then(Value::as_array) {
                        Some(payload) => {
                            for (p_index, p_type) in payload.iter().enumerate() {
                                validate_type(
                                    Some(p_type),
                                    &format!("{}.payload[{}]", vpath, p_index),
                                    &mut errors,
                                    &records_by_name,
                                );
                                check_lifetimes(
                                    p_type,
                                    &allowed_lifetimes,
                                    &format!("{}.payload[{}]", vpath, p_index),
                                    &mut errors,
                                );
                            }
                        }
                        None => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.payload", vpath),
                            "expected array",
                        ),
                    }
                }
                if let Some(name) = name {
                    if is_ident(name) && !enums_by_name.contains_key(name) {
                        enums_by_name.insert(name.to_string(), decl);
                    }
                }
                true
            }
            "trait" => {
                let keys = ["kind", "symbol_id", "name", "generic_params", "methods"];
                if !check_optional_keys(decl, &keys, &["lifetime_params"], &path, &mut errors) {
                    continue;
                }
                if let Some(value) = decl.get("generic_params") {
                    generic_params(value, &format!("{}.generic_params", path), &mut errors);
                }
                let trait_lifetimes = match decl.get("lifetime_params") {
                    Some(value) => {
                        lifetime_params(value, &format!("{}.lifetime_params", path), &mut errors)
                    }
                    None => Vec::new(),
                };
                let methods: &[Value] = match decl.get("methods").and_then(Value::as_array) {
                    Some(items) => items,
                    None => {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.methods", path),
                            "expected array",
                        );
                        &[]
                    }
                };
                let mut names = BTreeSet::new();
                for (m_index, method) in methods.iter().enumerate() {
                    let mpath = format!("{}.methods[{}]", path, m_index);
                    if !check_optional_keys(
                        method,
                        &["name", "signature", "effects"],
                        &["lifetime_params"],
                        &mpath,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let method_lifetimes = match method.get("lifetime_params") {
                        Some(value) => lifetime_params(
                            value,
                            &format!("{}.lifetime_params", mpath),
                            &mut errors,
                        ),
                        None => Vec::new(),
                    };
                    match method.get("name").and_then(Value::as_str) {
                        Some(method_name) if is_ident(method_name) => {
                            if !names.insert(method_name.to_string()) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.name", mpath),
                                    "duplicate method name",
                                );
                            }
                        }
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.name", mpath),
                            "expected identifier",
                        ),
                    }
                    if let Some(signature) = method.get("signature") {
                        trait_signature(
                            signature,
                            &format!("{}.signature", mpath),
                            &mut errors,
                            &records_by_name,
                        );
                        let mut allowed_lifetimes: BTreeSet<String> =
                            trait_lifetimes.iter().cloned().collect();
                        for name in &method_lifetimes {
                            allowed_lifetimes.insert(name.clone());
                        }
                        allowed_lifetimes.insert("static".to_string());
                        check_lifetimes(
                            signature,
                            &allowed_lifetimes,
                            &format!("{}.signature", mpath),
                            &mut errors,
                        );
                    }
                    if let Some(effects_value) = method.get("effects") {
                        effects(effects_value, &format!("{}.effects", mpath), &mut errors);
                    }
                }
                if let Some(name) = name {
                    if is_ident(name) {
                        traits_by_name.insert(name.to_string());
                    }
                }
                true
            }
            "impl" => {
                let keys = [
                    "kind",
                    "symbol_id",
                    "name",
                    "generic_params",
                    "trait_name",
                    "for_type",
                    "methods",
                ];
                if !check_optional_keys(decl, &keys, &["lifetime_params"], &path, &mut errors) {
                    continue;
                }
                let impl_param_names = match decl.get("generic_params") {
                    Some(value) => {
                        generic_params(value, &format!("{}.generic_params", path), &mut errors)
                    }
                    None => Vec::new(),
                };
                let impl_lifetimes = match decl.get("lifetime_params") {
                    Some(value) => {
                        lifetime_params(value, &format!("{}.lifetime_params", path), &mut errors)
                    }
                    None => Vec::new(),
                };
                match decl.get("trait_name").and_then(Value::as_str) {
                    Some(trait_name) if is_ident(trait_name) => {}
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.trait_name", path),
                        "expected identifier",
                    ),
                }
                validate_type(
                    decl.get("for_type"),
                    &format!("{}.for_type", path),
                    &mut errors,
                    &records_by_name,
                );
                match decl.get("methods").and_then(Value::as_array) {
                    Some(methods) => {
                        for (m_index, method_id) in methods.iter().enumerate() {
                            let mpath = format!("{}.methods[{}]", path, m_index);
                            match method_id.as_str() {
                                Some(id) if is_prefixed_digits(id, b'f') => match headers.get(id) {
                                    None => {
                                        issue(
                                            &mut errors,
                                            DiagnosticCode::Tir22,
                                            &mpath,
                                            format!("unresolved function {}", id),
                                        );
                                    }
                                    Some(header) => {
                                        let names =
                                            impl_generic_params.entry(id.to_string()).or_default();
                                        for name in &impl_param_names {
                                            if !names.contains(name) {
                                                names.push(name.clone());
                                            }
                                        }
                                        let lifetime_names =
                                            impl_lifetime_params.entry(id.to_string()).or_default();
                                        for name in &impl_lifetimes {
                                            if !lifetime_names.contains(name) {
                                                lifetime_names.push(name.clone());
                                            }
                                        }
                                        for own in &header.generic_params {
                                            if impl_param_names.contains(own) {
                                                issue(
                                                        &mut errors,
                                                        DiagnosticCode::Tir21,
                                                        &mpath,
                                                        format!(
                                                            "duplicate generic parameter {}: function {} also declares it as its own generic parameter",
                                                            own, id
                                                        ),
                                                    );
                                            }
                                        }
                                    }
                                },
                                _ => issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &mpath,
                                    "expected f<digits>",
                                ),
                            }
                        }
                    }
                    None => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.methods", path),
                        "expected array",
                    ),
                }
                true
            }
            "capability" => {
                if !check_optional_keys(decl, &DECL_COMMON, &["class"], &path, &mut errors) {
                    continue;
                }
                if let Some(class_value) = decl.get("class") {
                    let class = class_value.as_str();
                    if !class
                        .map(|class| CAPABILITY_CLASSES.contains(&class))
                        .unwrap_or(false)
                    {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.class", path),
                            "value is not in the closed set",
                        );
                    }
                }
                if let Some(name) = name {
                    if is_ident(name) && !capabilities_by_name.contains_key(name) {
                        capabilities_by_name.insert(name.to_string(), decl);
                    }
                }
                true
            }
            "grant" => {
                let keys = ["kind", "symbol_id", "name", "capability", "boundary"];
                if !check_optional_keys(decl, &keys, &["audit"], &path, &mut errors) {
                    continue;
                }
                for field in ["capability", "boundary"] {
                    match decl.get(field).and_then(Value::as_str) {
                        Some(value) if is_ident(value) => {}
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.{}", path, field),
                            "expected identifier",
                        ),
                    }
                }
                if let Some(audit) = decl.get("audit") {
                    if !matches!(audit, Value::Bool(_)) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.audit", path),
                            "expected boolean",
                        );
                    }
                }
                true
            }
            "const" => {
                let keys = ["kind", "symbol_id", "name", "type", "value", "budget"];
                if !check_keys(decl, &keys, &path, &mut errors) {
                    continue;
                }
                let t = validate_type(
                    decl.get("type"),
                    &format!("{}.type", path),
                    &mut errors,
                    &records_by_name,
                );
                const_value(
                    decl.get("value"),
                    t.as_ref(),
                    &format!("{}.value", path),
                    &mut errors,
                );
                match decl.get("budget").and_then(Value::as_i64) {
                    Some(budget) if budget >= 0 => {}
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.budget", path),
                        "expected non-negative integer",
                    ),
                }
                true
            }
            "fn" => {
                let keys = ["kind", "symbol_id", "name", "function_id"];
                if !check_keys(decl, &keys, &path, &mut errors) {
                    continue;
                }
                let function_id = decl.get("function_id").and_then(Value::as_str);
                match function_id {
                    Some(id) if is_prefixed_digits(id, b'f') => match headers.get(id) {
                        None => issue(
                            &mut errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.function_id", path),
                            format!("unresolved function {}", id),
                        ),
                        Some(header) => {
                            if let Some(expected) = &header.symbol_id {
                                if symbol_id.as_deref() != Some(expected.as_str()) {
                                    issue(
                                        &mut errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.symbol_id", path),
                                        "does not match function symbol_id",
                                    );
                                }
                            }
                            if let Some(display_name) = &header.display_name {
                                if name != Some(display_name.as_str()) {
                                    issue(
                                        &mut errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.name", path),
                                        "does not match function display_name",
                                    );
                                }
                            }
                            if !fn_decl_function_ids.insert(id.to_string()) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.function_id", path),
                                    "duplicate function declaration",
                                );
                            }
                        }
                    },
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.function_id", path),
                        "expected f<digits>",
                    ),
                }
                true
            }
            _ => true,
        };
        if keys_ok {
            if let Some(symbol) = symbol_id {
                if !decl_symbols.contains_key(&symbol) {
                    decl_symbols.insert(symbol.clone(), kind.to_string());
                    decl_by_symbol.insert(symbol, decl);
                }
            }
        }
    }

    let missing_fn_decls: Vec<String> = headers
        .keys()
        .filter(|id| !fn_decl_function_ids.contains(*id))
        .cloned()
        .collect();
    for function_id in missing_fn_decls {
        issue(
            &mut errors,
            DiagnosticCode::Tir22,
            "document.module.declarations",
            format!("missing fn declaration for function {}", function_id),
        );
    }

    let mut declared_capability_types: BTreeSet<String> = BTreeSet::new();
    for (index, decl) in declarations.iter().enumerate() {
        if decl.as_object().is_none() {
            continue;
        }
        let path = format!("document.module.declarations[{}]", index);
        if decl.get("kind").and_then(Value::as_str) == Some("grant") {
            if let Some(cap) = decl.get("capability").and_then(Value::as_str) {
                if is_ident(cap) {
                    match capabilities_by_name.get(cap) {
                        None => issue(
                            &mut errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.capability", path),
                            format!("unresolved capability {}", cap),
                        ),
                        Some(capability_decl) => {
                            let capability_class =
                                capability_decl.get("class").and_then(Value::as_str);
                            if capability_class
                                .map(|class| NON_ATTENUABLE_CLASSES.contains(&class))
                                .unwrap_or(false)
                                && decl.get("audit") != Some(&Value::Bool(true))
                            {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.audit", path),
                                    "required marker is missing for a non-attenuable capability class",
                                );
                            }
                        }
                    }
                }
            }
        }
        if decl.get("kind").and_then(Value::as_str) == Some("impl") {
            if let Some(trait_name) = decl.get("trait_name").and_then(Value::as_str) {
                if is_ident(trait_name) && !traits_by_name.contains(trait_name) {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.trait_name", path),
                        format!("unresolved trait {}", trait_name),
                    );
                }
            }
        }
        collect_capability_type_names(decl, &mut declared_capability_types);
    }
    for name in declared_capability_types
        .iter()
        .filter(|name| !capabilities_by_name.contains_key(name.as_str()))
    {
        issue(
            &mut errors,
            DiagnosticCode::Tir22,
            "document.module.declarations",
            format!("capability type names unresolved declaration {}", name),
        );
    }

    // -- specializations ----------------------------------------------------
    let mut specialization_map: BTreeMap<String, &Value> = BTreeMap::new();
    if let Some(Value::Array(specs)) = metadata.get("specializations") {
        let mut previous_identity: Option<&str> = None;
        for (index, spec) in specs.iter().enumerate() {
            let path = format!("document.module.metadata.specializations[{}]", index);
            if !check_keys(
                spec,
                &["identity", "symbol_id", "type_args"],
                &path,
                &mut errors,
            ) {
                continue;
            }
            let identity = spec.get("identity").and_then(Value::as_str);
            let Some(symbol_id) = spec
                .get("symbol_id")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
            else {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.symbol_id", path),
                    "expected non-empty string",
                );
                continue;
            };
            let type_args = match spec.get("type_args").and_then(Value::as_array) {
                Some(items) if !items.is_empty() => items,
                _ => {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.type_args", path),
                        "expected non-empty array",
                    );
                    continue;
                }
            };
            let mut valid_args: Vec<Value> = Vec::new();
            let mut args_ok = true;
            for (arg_index, arg) in type_args.iter().enumerate() {
                match validate_type(
                    Some(arg),
                    &format!("{}.type_args[{}]", path, arg_index),
                    &mut errors,
                    &records_by_name,
                ) {
                    Some(t) => valid_args.push(t),
                    None => {
                        args_ok = false;
                        break;
                    }
                }
            }
            if !args_ok {
                continue;
            }
            let mut rendered = Vec::new();
            for arg in &valid_args {
                rendered.push(render_type(arg).unwrap_or_default());
            }
            let expected_identity = format!("{}[{}]", symbol_id, rendered.join(","));
            if symbol_id.is_empty()
                || (!decl_symbols.contains_key(symbol_id)
                    && !headers_by_symbol.contains_key(symbol_id))
            {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.symbol_id", path),
                    format!("unresolved symbol {}", symbol_id),
                );
            }
            if identity != Some(expected_identity.as_str()) {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.identity", path),
                    format!(
                        "expected {:?} from symbol_id and type_args, got {:?}",
                        expected_identity, identity
                    ),
                );
            }
            let identity_value = identity.unwrap_or("");
            if let Some(previous) = previous_identity {
                if !(previous < identity_value) {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.identity", path),
                        "specializations are not in strict ascending identity order",
                    );
                }
            }
            previous_identity = Some(identity_value);
            if identity.is_none() || specialization_map.contains_key(identity_value) {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.identity", path),
                    "duplicate specialization identity",
                );
            } else {
                specialization_map.insert(identity_value.to_string(), spec);
            }
        }
    }

    // -- export table -------------------------------------------------------
    let export_table = module.get("export_table").expect("module keys checked");
    let mut exports_by_name: BTreeMap<String, &Value> = BTreeMap::new();
    if check_keys(
        export_table,
        &["schema_version", "exports"],
        "document.module.export_table",
        &mut errors,
    ) {
        if !export_table
            .get("schema_version")
            .and_then(Value::as_str)
            .map(|version| ACCEPTED_SCHEMA_VERSIONS.contains(&version))
            .unwrap_or(false)
        {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                "document.module.export_table.schema_version",
                "unsupported version",
            );
        }
        let exports: &[Value] = match export_table.get("exports").and_then(Value::as_array) {
            Some(items) => items,
            None => {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    "document.module.export_table.exports",
                    "expected array",
                );
                &[]
            }
        };
        let mut export_names: BTreeSet<String> = BTreeSet::new();
        for (index, entry) in exports.iter().enumerate() {
            let path = format!("document.module.export_table.exports[{}]", index);
            if !check_optional_keys(
                entry,
                &["version", "kind", "symbol_id", "export_name"],
                &["signature"],
                &path,
                &mut errors,
            ) {
                continue;
            }
            match entry.get("version").and_then(Value::as_i64) {
                Some(version) if version >= 1 => {}
                _ => issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.version", path),
                    "expected integer >= 1",
                ),
            }
            let kind = entry.get("kind").and_then(Value::as_str);
            if !kind.map(|k| EXPORT_KINDS.contains(&k)).unwrap_or(false) {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.kind", path),
                    "value is not in the closed set",
                );
            }
            match entry.get("export_name").and_then(Value::as_str) {
                Some(name) if !name.is_empty() => {
                    if !export_names.insert(name.to_string()) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.export_name", path),
                            format!("duplicate export name {}", name),
                        );
                    } else {
                        exports_by_name.insert(name.to_string(), entry);
                    }
                }
                _ => issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.export_name", path),
                    "expected non-empty string",
                ),
            }
            let Some(symbol_id) = entry
                .get("symbol_id")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
            else {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.symbol_id", path),
                    "expected non-empty string",
                );
                continue;
            };
            if kind == Some("fn") {
                if !entry.as_object().unwrap().contains_key("signature") {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &path,
                        "missing required field signature",
                    );
                    continue;
                }
                let export_sig = entry.get("signature").and_then(|value| {
                    signature_types(
                        value,
                        &format!("{}.signature", path),
                        &mut errors,
                        &records_by_name,
                    )
                });
                match headers_by_symbol
                    .get(symbol_id)
                    .and_then(|id| headers.get(id))
                {
                    None => issue(
                        &mut errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.symbol_id", path),
                        format!("unresolved function symbol {}", symbol_id),
                    ),
                    Some(header) => {
                        if let (Some(export_sig), Some(header_sig)) =
                            (export_sig, header.signature.as_ref())
                        {
                            if !signatures_equal(&export_sig, header_sig) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.signature", path),
                                    "export signature does not match function signature",
                                );
                            }
                        }
                    }
                }
            } else {
                if entry.as_object().unwrap().contains_key("signature") {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.signature", path),
                        format!("must be absent for export kind {}", kind.unwrap_or("")),
                    );
                }
                if decl_symbols.get(symbol_id).map(|k| k.as_str()) != kind {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.symbol_id", path),
                        format!("unresolved {} symbol {}", kind.unwrap_or(""), symbol_id),
                    );
                }
            }
        }
    }

    // -- function bodies ----------------------------------------------------
    for (check_id, entry) in &runtime_checks {
        if let Some(function) = entry
            .get("program_point")
            .and_then(|point| point.get("function"))
            .and_then(Value::as_str)
        {
            if !headers.contains_key(function) {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir22,
                    "document.module.runtime_checks",
                    format!("check {} names unresolved function {}", check_id, function),
                );
            }
        }
    }
    let context = Context {
        headers,
        headers_by_symbol,
        decl_symbols,
        decl_by_symbol,
        enums_by_name,
        records_by_name,
        specializations: specialization_map,
        exports_by_name,
        impl_generic_params,
        impl_lifetime_params,
        capabilities_by_name,
        conversion_relations,
        runtime_checks,
        termination,
        module_low_level: module.get("low_level").and_then(Value::as_bool) == Some(true),
        imports: import_table,
        allow_external,
    };
    for function in functions {
        if function.as_object().is_none() {
            continue;
        }
        if let Some(id) = function.get("id").and_then(Value::as_str) {
            if context.headers.contains_key(id) {
                validate_function(function, id, &context, &mut errors);
            }
        }
    }
    if context.module_low_level
        && !functions
            .iter()
            .any(|function| function.get("low_level").and_then(Value::as_bool) == Some(true))
    {
        issue(
            &mut errors,
            DiagnosticCode::Tir22,
            "document.module.low_level",
            "true requires at least one function with low_level true",
        );
    }
    validate_external_references(module, &module_id_text, allow_external, &context.imports, &mut errors);
    errors
}

fn validate_function(
    function: &Value,
    function_id: &str,
    context: &Context,
    errors: &mut Vec<ValidationError>,
) {
    let header = context.headers.get(function_id).expect("header exists");
    let path = header.path.clone();
    if !check_optional_keys_special(
        function,
        &[
            "id",
            "symbol_id",
            "display_name",
            "visibility",
            "signature",
            "arguments",
            "entry_block",
            "regions",
            "coverage",
            "effects",
            "generic_params",
        ],
        &["lifetime_params", "runtime_check_ids", "low_level"],
        &path,
        errors,
        Some(("coverage", DiagnosticCode::Tir20)),
    ) {
        return;
    }
    let function_low_level = match function.get("low_level") {
        None => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => {
            issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.low_level", path),
                "expected boolean",
            );
            false
        }
    };
    if function_low_level && !context.module_low_level {
        issue(
            errors,
            DiagnosticCode::Tir22,
            &format!("{}.low_level", path),
            "a low_level function requires module.low_level true",
        );
    }
    match function.get("visibility").and_then(Value::as_str) {
        Some("public" | "private") => {}
        _ => issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.visibility", path),
            "value is not in the closed set",
        ),
    }
    if let Some(effects_value) = function.get("effects") {
        effects(effects_value, &format!("{}.effects", path), errors);
    }
    if let Some(coverage_value) = function.get("coverage") {
        coverage(coverage_value, &format!("{}.coverage", path), true, errors);
    }
    let signature = header.signature.as_ref();
    let generic_param_names: BTreeSet<String> = header
        .generic_params
        .iter()
        .cloned()
        .chain(
            context
                .impl_generic_params
                .get(function_id)
                .into_iter()
                .flatten()
                .cloned(),
        )
        .collect();
    let mut allowed_lifetimes: BTreeSet<String> = header
        .lifetime_params
        .iter()
        .cloned()
        .chain(
            context
                .impl_lifetime_params
                .get(function_id)
                .into_iter()
                .flatten()
                .cloned(),
        )
        .collect();
    allowed_lifetimes.insert("static".to_string());
    let runtime_check_ids_raw: Vec<String> = function
        .get("runtime_check_ids")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|text| text.to_string()))
                .collect()
        })
        .unwrap_or_default();
    if let Some(value) = function.get("runtime_check_ids") {
        match value.as_array() {
            None => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.runtime_check_ids", path),
                "expected array",
            ),
            Some(items) => {
                let mut seen_checks: BTreeSet<String> = BTreeSet::new();
                for (index, item) in items.iter().enumerate() {
                    let cpath = format!("{}.runtime_check_ids[{}]", path, index);
                    let check_id = item.as_str().filter(|id| is_check_id(id));
                    match check_id {
                        None => issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &cpath,
                            "expected rc.<function>.<block>.<ordinal>",
                        ),
                        Some(check_id) => {
                            if !seen_checks.insert(check_id.to_string()) {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir21,
                                    &cpath,
                                    format!("duplicate runtime check id {}", check_id),
                                );
                            } else {
                                match context.runtime_checks.get(check_id) {
                                    None => issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &cpath,
                                        format!("unresolved runtime check {}", check_id),
                                    ),
                                    Some(entry) => {
                                        let attributed = entry
                                            .get("program_point")
                                            .and_then(|point| point.get("function"))
                                            .and_then(Value::as_str);
                                        if attributed != Some(function_id) {
                                            issue(
                                                errors,
                                                DiagnosticCode::Tir22,
                                                &cpath,
                                                format!(
                                                    "runtime check {} is not attributed to function {}",
                                                    check_id, function_id
                                                ),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut value_types: BTreeMap<String, Value> = BTreeMap::new();

    // arguments
    let arguments: &[Value] = match function.get("arguments").and_then(Value::as_array) {
        Some(items) => items,
        None => {
            issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.arguments", path),
                "expected array",
            );
            &[]
        }
    };
    let mut arg_types: Vec<Option<Value>> = Vec::new();
    let mut argument_names: BTreeSet<String> = BTreeSet::new();
    let mut cancel_arg_names: BTreeSet<String> = BTreeSet::new();
    for (index, argument) in arguments.iter().enumerate() {
        let arg_path = format!("{}.arguments[{}]", path, index);
        if !check_optional_keys(
            argument,
            &["id", "name", "type"],
            &["modifier", "requires"],
            &arg_path,
            errors,
        ) {
            arg_types.push(None);
            continue;
        }
        if let Some(modifier_value) = argument.get("modifier") {
            let modifier = modifier_value.as_str();
            if !modifier
                .map(|value| ARGUMENT_MODIFIERS.contains(&value))
                .unwrap_or(false)
            {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.modifier", arg_path),
                    format!("modifier value {:?} is not in the closed set", modifier),
                );
            }
        }
        match argument.get("name").and_then(Value::as_str) {
            Some(name) if is_ident(name) => {
                if !argument_names.insert(name.to_string()) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", arg_path),
                        format!("duplicate argument name {}", name),
                    );
                }
            }
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.name", arg_path),
                "expected identifier",
            ),
        }
        if argument.get("modifier").and_then(Value::as_str) == Some("cancel") {
            if let Some(name) = argument
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| is_ident(name))
            {
                cancel_arg_names.insert(name.to_string());
            }
        }
        let value_id = argument.get("id").and_then(Value::as_str);
        let t = validate_type(
            argument.get("type"),
            &format!("{}.type", arg_path),
            errors,
            &context.records_by_name,
        );
        // `requires` (schema 0.0.9): the rights a boundary grants to a `grant`
        // capability parameter; a closed, non-empty, duplicate-free subset of
        // read/write/call/attenuate in canonical order.
        if let Some(requires_value) = argument.get("requires") {
            let requires_path = format!("{}.requires", arg_path);
            let is_grant_capability = argument.get("modifier").and_then(Value::as_str)
                == Some("grant")
                && t.as_ref()
                    .and_then(|t| t.get("kind"))
                    .and_then(Value::as_str)
                    == Some("capability");
            if !is_grant_capability {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &requires_path,
                    "requires is allowed only on a grant capability argument",
                );
            }
            match requires_value.as_array() {
                None => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &requires_path,
                    "expected array",
                ),
                Some(items) => {
                    if items.is_empty() {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &requires_path,
                            "expected non-empty array",
                        );
                    }
                    let mut seen: Vec<&str> = Vec::new();
                    let mut last_index: Option<usize> = None;
                    for (index, item) in items.iter().enumerate() {
                        let ipath = format!("{}.requires[{}]", arg_path, index);
                        match item.as_str() {
                            Some(right) if CAPABILITY_RIGHTS.contains(&right) => {
                                if seen.contains(&right) {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir21,
                                        &ipath,
                                        format!("duplicate required right {}", right),
                                    );
                                } else {
                                    let rank = CAPABILITY_RIGHTS
                                        .iter()
                                        .position(|candidate| *candidate == right)
                                        .unwrap_or(0);
                                    if let Some(previous) = last_index {
                                        if rank < previous {
                                            issue(
                                                errors,
                                                DiagnosticCode::Tir21,
                                                &ipath,
                                                "required rights must be in canonical order read, write, call, attenuate",
                                            );
                                        }
                                    }
                                    last_index = Some(rank);
                                    seen.push(right);
                                }
                            }
                            _ => issue(
                                errors,
                                DiagnosticCode::Tir21,
                                &ipath,
                                "value is not in the closed set",
                            ),
                        }
                    }
                }
            }
        }
        arg_types.push(t.clone());
        match value_id {
            Some(id) if is_prefixed_digits(id, b'v') => {
                if value_types.contains_key(id) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.id", arg_path),
                        format!("duplicate value id {}", id),
                    );
                } else if let Some(t) = t {
                    value_types.insert(id.to_string(), t);
                }
            }
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.id", arg_path),
                "expected v<digits>",
            ),
        }
    }
    if let Some((param_types, _result)) = signature {
        if param_types.len() != arguments.len() {
            issue(
                errors,
                DiagnosticCode::Tir22,
                &format!("{}.arguments", path),
                "argument count does not match signature params",
            );
        } else {
            for (index, arg_type) in arg_types.iter().enumerate() {
                if let Some(arg_type) = arg_type {
                    if !types_equal(arg_type, &param_types[index]) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.arguments[{}].type", path, index),
                            format!("does not match signature params[{}]", index),
                        );
                    }
                }
            }
        }
    }

    // regions, blocks and block parameters
    let regions: &[Value] = match function.get("regions").and_then(Value::as_array) {
        Some(items) if !items.is_empty() => items,
        _ => {
            issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.regions", path),
                "expected non-empty array",
            );
            &[]
        }
    };
    let mut region_ids: BTreeSet<String> = BTreeSet::new();
    let mut block_records: Vec<(String, &Value)> = Vec::new();
    let mut block_params: BTreeMap<String, Vec<Option<Value>>> = BTreeMap::new();
    let mut blocks_by_id: BTreeSet<String> = BTreeSet::new();
    let mut region_alloc_regions: BTreeMap<(String, String), &Value> = BTreeMap::new();
    let mut task_regions: Vec<(String, &Value)> = Vec::new();
    let mut scope_tokens: BTreeSet<String> = BTreeSet::new();
    let mut scope_names: BTreeSet<String> = BTreeSet::new();
    for (region_index, region) in regions.iter().enumerate() {
        let region_path = format!("{}.regions[{}]", path, region_index);
        if !check_optional_keys(
            region,
            &["id", "kind", "blocks", "coverage"],
            &[
                "name",
                "allocator",
                "policy",
                "timeout",
                "cancel_token",
                "parent_scope",
            ],
            &region_path,
            errors,
        ) {
            continue;
        }
        let region_id = region.get("id").and_then(Value::as_str);
        match region_id {
            Some(id) if is_prefixed_digits(id, b'r') => {
                if !region_ids.insert(id.to_string()) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.id", region_path),
                        format!("duplicate region id {}", id),
                    );
                }
            }
            _ => issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.id", region_path),
                "expected r<digits>",
            ),
        }
        let kind = region.get("kind").and_then(Value::as_str);
        let Some(kind) = kind.filter(|k| REGION_KINDS.contains(k)) else {
            issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.kind", region_path),
                "value is not in the closed set",
            );
            continue;
        };
        if let Some(coverage_value) = region.get("coverage") {
            coverage(
                coverage_value,
                &format!("{}.coverage", region_path),
                false,
                errors,
            );
        }
        match kind {
            "region_alloc" | "arena" => {
                let has_name = region.get("name").is_some();
                let has_allocator = region.get("allocator").is_some();
                if !has_name || !has_allocator {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &region_path,
                        format!("region kind {} requires name and allocator", kind),
                    );
                } else {
                    let name_value = region.get("name");
                    match name_value.and_then(Value::as_str) {
                        Some(name) if is_ident(name) => {
                            if let Some(allocator) = region.get("allocator").and_then(Value::as_str)
                            {
                                region_alloc_regions
                                    .insert((name.to_string(), allocator.to_string()), region);
                            }
                        }
                        _ => issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.name", region_path),
                            "expected identifier",
                        ),
                    }
                    let allocator_valid = region
                        .get("allocator")
                        .and_then(Value::as_str)
                        .map(is_ident)
                        .unwrap_or(false);
                    if !allocator_valid {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.allocator", region_path),
                            "expected identifier",
                        );
                    }
                }
                for field in ["policy", "timeout", "cancel_token", "parent_scope"] {
                    if region.get(field).is_some() {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.{}", region_path, field),
                            "allowed only for scope or task regions",
                        );
                    }
                }
            }
            "scope" => {
                for field in ["name", "allocator", "parent_scope"] {
                    if region.get(field).is_some() {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.{}", region_path, field),
                            "allowed only for region_alloc, arena or task regions",
                        );
                    }
                }
                for field in ["policy", "timeout", "cancel_token"] {
                    if region.get(field).is_none() {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &region_path,
                            format!("region kind scope requires {}", field),
                        );
                    }
                }
                if let Some(policy_value) = region.get("policy") {
                    let policy = policy_value.as_str();
                    if !policy
                        .map(|policy| SCOPE_POLICIES.contains(&policy))
                        .unwrap_or(false)
                    {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.policy", region_path),
                            "value is not in the closed set",
                        );
                    }
                }
                if let Some(timeout) = region.get("timeout") {
                    let tpath = format!("{}.timeout", region_path);
                    if check_keys(timeout, &["value", "unit"], &tpath, errors) {
                        match timeout.get("value").and_then(Value::as_i64) {
                            Some(value) if value >= 1 => {}
                            _ => issue(
                                errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.value", tpath),
                                "expected positive integer",
                            ),
                        }
                        let unit = timeout.get("unit").and_then(Value::as_str);
                        if !unit
                            .map(|unit| TIMEOUT_UNITS.contains(&unit))
                            .unwrap_or(false)
                        {
                            issue(
                                errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.unit", tpath),
                                "value is not in the closed set",
                            );
                        }
                    }
                }
                if let Some(token_value) = region.get("cancel_token") {
                    match token_value.as_str().filter(|token| is_ident(token)) {
                        Some(token) => {
                            if !scope_tokens.insert(token.to_string()) {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.cancel_token", region_path),
                                    format!("duplicate cancel token {}", token),
                                );
                            }
                        }
                        None => issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.cancel_token", region_path),
                            "expected identifier",
                        ),
                    }
                }
            }
            "task" => {
                for field in ["allocator", "policy", "timeout", "cancel_token"] {
                    if region.get(field).is_some() {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.{}", region_path, field),
                            "allowed only for region_alloc, arena or scope regions",
                        );
                    }
                }
                for field in ["name", "parent_scope"] {
                    if region.get(field).is_none() {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &region_path,
                            format!("region kind task requires {}", field),
                        );
                    }
                }
                if let Some(name_value) = region.get("name") {
                    if !name_value.as_str().map(is_ident).unwrap_or(false) {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.name", region_path),
                            "expected identifier",
                        );
                    }
                }
                if let Some(parent_value) = region.get("parent_scope") {
                    if !parent_value.as_str().map(is_ident).unwrap_or(false) {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.parent_scope", region_path),
                            "expected identifier",
                        );
                    }
                }
                task_regions.push((region_path.clone(), region));
            }
            _ => {
                for field in [
                    "name",
                    "allocator",
                    "policy",
                    "timeout",
                    "cancel_token",
                    "parent_scope",
                ] {
                    if region.get(field).is_some() {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.{}", region_path, field),
                            "allowed only for region_alloc, arena, scope or task regions",
                        );
                    }
                }
            }
        }
        let blocks: &[Value] = match region.get("blocks").and_then(Value::as_array) {
            Some(items) if !items.is_empty() => items,
            _ => {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.blocks", region_path),
                    "expected non-empty array",
                );
                &[]
            }
        };
        for (block_index, block) in blocks.iter().enumerate() {
            let block_path = format!("{}.blocks[{}]", region_path, block_index);
            if !check_optional_keys(
                block,
                &["id", "instructions", "terminator"],
                &["params", "scope_name"],
                &block_path,
                errors,
            ) {
                continue;
            }
            let block_id = block.get("id").and_then(Value::as_str);
            match block_id {
                Some(id) if is_prefixed_digits(id, b'b') => {
                    if !blocks_by_id.insert(id.to_string()) {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.id", block_path),
                            format!("duplicate block id {}", id),
                        );
                    }
                }
                _ => issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.id", block_path),
                    "expected b<digits>",
                ),
            }
            if let Some(scope_name) = block.get("scope_name") {
                let valid = scope_name.as_str().map(is_ident).unwrap_or(false);
                if !valid {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.scope_name", block_path),
                        "expected identifier",
                    );
                } else if kind == "scope" && block_index == 0 {
                    scope_names.insert(scope_name.as_str().unwrap().to_string());
                }
                if kind != "scope" || block_index != 0 {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.scope_name", block_path),
                        "allowed only on the first block of a scope region",
                    );
                }
            } else if kind == "scope" && block_index == 0 {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.scope_name", block_path),
                    "required on the first block of a scope region",
                );
            }
            let params: &[Value] = match block.get("params") {
                Some(Value::Array(items)) => items,
                Some(_) => {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.params", block_path),
                        "expected array",
                    );
                    &[]
                }
                None => &[],
            };
            let mut param_types: Vec<Option<Value>> = Vec::new();
            if block
                .get("params")
                .map(|p| p.as_array().is_none())
                .unwrap_or(false)
            {
                // invalid params already reported; keep vector empty
            } else {
                for (param_index, param) in params.iter().enumerate() {
                    let param_path = format!("{}.params[{}]", block_path, param_index);
                    if !check_keys(param, &["id", "type"], &param_path, errors) {
                        param_types.push(None);
                        continue;
                    }
                    let value_id = param.get("id").and_then(Value::as_str);
                    let t = validate_type(
                        param.get("type"),
                        &format!("{}.type", param_path),
                        errors,
                        &context.records_by_name,
                    );
                    param_types.push(t.clone());
                    match value_id {
                        Some(id) if is_prefixed_digits(id, b'v') => {
                            if value_types.contains_key(id) {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.id", param_path),
                                    format!("duplicate value id {}", id),
                                );
                            } else if let Some(t) = t {
                                value_types.insert(id.to_string(), t);
                            }
                        }
                        _ => issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.id", param_path),
                            "expected v<digits>",
                        ),
                    }
                }
            }
            if let Some(id) = block_id {
                block_params.insert(id.to_string(), param_types);
            }
            block_records.push((block_path, block));
        }
    }

    // A region_alloc or arena block handle is a permitted borrow region of
    // the same function (DR-LDS-O06, schema 0.0.8 section 1.3).
    for (name, _) in region_alloc_regions.keys() {
        allowed_lifetimes.insert(name.clone());
    }

    let mut task_names: BTreeSet<String> = BTreeSet::new();
    for (region_path, region) in &task_regions {
        if let Some(name) = region
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| is_ident(name))
        {
            if !task_names.insert(name.to_string()) {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.name", region_path),
                    format!("duplicate task region name {}", name),
                );
            }
        }
        if let Some(parent_scope) = region
            .get("parent_scope")
            .and_then(Value::as_str)
            .filter(|name| is_ident(name))
        {
            if !scope_names.contains(parent_scope) {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.parent_scope", region_path),
                    format!("unresolved scope name {}", parent_scope),
                );
            }
        }
    }

    // register instruction definitions
    let mut instruction_defs: Vec<(String, &Value)> = Vec::new();
    let mut has_dispatch = false;
    let mut named_payloads: BTreeSet<(String, String)> = BTreeSet::new();
    for (block_path, block) in &block_records {
        let instructions = match block.get("instructions") {
            Some(Value::Array(items)) => items,
            Some(_) => {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.instructions", block_path),
                    "expected array",
                );
                continue;
            }
            None => continue,
        };
        for (instruction_index, instruction) in instructions.iter().enumerate() {
            let instr_path = format!("{}.instructions[{}]", block_path, instruction_index);
            if instruction.as_object().is_none() {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &instr_path,
                    "expected object",
                );
                continue;
            }
            let Some(kind) = instruction
                .get("kind")
                .and_then(Value::as_str)
                .filter(|kind| INSTRUCTION_KINDS.contains(kind))
            else {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &instr_path,
                    "instruction kind is not in the closed set",
                );
                continue;
            };
            let _ = kind;
            if kind == "dispatch" {
                has_dispatch = true;
            }
            if kind == "payload" {
                if let (Some(name), Some(case)) = (
                    instruction.get("name").and_then(Value::as_str),
                    instruction.get("case").and_then(Value::as_str),
                ) {
                    named_payloads.insert((name.to_string(), case.to_string()));
                }
            }
            let Some(value_id) = instruction
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| is_prefixed_digits(id, b'v'))
            else {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.id", instr_path),
                    "expected v<digits>",
                );
                continue;
            };
            let Some(type_value) = instruction.get("type") else {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &instr_path,
                    "missing required field type",
                );
                continue;
            };
            let t = validate_type(
                Some(type_value),
                &format!("{}.type", instr_path),
                errors,
                &context.records_by_name,
            );
            if value_types.contains_key(value_id) {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.id", instr_path),
                    format!("duplicate value id {}", value_id),
                );
                continue;
            }
            if let Some(t) = t {
                value_types.insert(value_id.to_string(), t);
            }
            instruction_defs.push((instr_path, instruction));
        }
    }

    let unit_type = {
        let mut map = BTreeMap::new();
        map.insert("kind".to_string(), Value::String("unit".to_string()));
        Value::Object(map)
    };
    let scalar_type = |kind: &str| {
        let mut map = BTreeMap::new();
        map.insert("kind".to_string(), Value::String(kind.to_string()));
        Value::Object(map)
    };
    let option_type = |element: Value| {
        let mut map = BTreeMap::new();
        map.insert("kind".to_string(), Value::String("option".to_string()));
        map.insert("element".to_string(), element);
        Value::Object(map)
    };
    let i64_type = scalar_type("i64");
    let text_type = scalar_type("text");
    let bytes_type = scalar_type("bytes");
    let bool_type = scalar_type("bool");
    let option_i64_type = option_type(i64_type.clone());
    let option_text_type = option_type(text_type.clone());
    let option_bytes_type = option_type(bytes_type.clone());
    let expected_result = signature.map(|(_, result)| result);
    let mut path_ids: BTreeMap<String, PathIdOwner> = BTreeMap::new();
    let instructions_by_id: BTreeMap<String, &Value> = instruction_defs
        .iter()
        .filter_map(|(_, instruction)| {
            instruction
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_string(), *instruction))
        })
        .collect();

    for (instr_path, instruction) in &instruction_defs {
        let kind = instruction
            .get("kind")
            .and_then(Value::as_str)
            .expect("kind pre-checked");
        let t = instruction.get("type");

        match kind {
            "const" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "type", "value"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                const_value(
                    instruction.get("value"),
                    t,
                    &format!("{}.value", instr_path),
                    errors,
                );
            }
            "let" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "name", "type", "value"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                match instruction.get("name").and_then(Value::as_str) {
                    Some(name) if is_ident(name) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", instr_path),
                        "expected identifier",
                    ),
                }
                let reference = get_value(
                    instruction.get("value"),
                    &format!("{}.value", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                if let (Some(reference), Some(t)) = (reference, t) {
                    if !types_equal(&reference, t) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "let type does not match its value",
                        );
                    }
                }
            }
            "binop" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "op", "operands", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let Some(op) = instruction
                    .get("op")
                    .and_then(Value::as_str)
                    .filter(|op| BINOP_OPS.contains(op))
                else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.op", instr_path),
                        "value is not in the closed set",
                    );
                    continue;
                };
                let Some(operands) = instruction.get("operands").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operands", instr_path),
                        "expected two values",
                    );
                    continue;
                };
                if operands.len() != 2 {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operands", instr_path),
                        "expected two values",
                    );
                    continue;
                }
                let left = get_value(
                    Some(&operands[0]),
                    &format!("{}.operands[0]", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let right = get_value(
                    Some(&operands[1]),
                    &format!("{}.operands[1]", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let (Some(left), Some(right), Some(t)) = (left, right, t) else {
                    continue;
                };
                if !types_equal(&left, &right) {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operands", instr_path),
                        "operand types differ",
                    );
                    continue;
                }
                let left_kind = left.get("kind").and_then(Value::as_str);
                let result_kind = t.get("kind").and_then(Value::as_str);
                match op {
                    "add" | "sub" | "mul" | "div" => {
                        if !matches!(left_kind, Some("i64" | "f64")) || !types_equal(t, &left) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                format!(
                                    "{} takes two equal i64 or f64 operands and yields that type",
                                    op
                                ),
                            );
                        }
                    }
                    "rem" => {
                        if left_kind != Some("i64") || result_kind != Some("i64") {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                "rem takes two i64 operands and yields i64",
                            );
                        }
                    }
                    "eq" | "ne" => {
                        if !matches!(left_kind, Some("i64" | "f64" | "bool" | "text"))
                            || result_kind != Some("bool")
                        {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                format!("{} takes two equal scalar operands and yields bool", op),
                            );
                        }
                    }
                    "lt" | "le" | "gt" | "ge" => {
                        if !matches!(left_kind, Some("i64" | "f64")) || result_kind != Some("bool")
                        {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                format!(
                                    "{} takes two equal i64 or f64 operands and yields bool",
                                    op
                                ),
                            );
                        }
                    }
                    "and" | "or" => {
                        if left_kind != Some("bool") || result_kind != Some("bool") {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                format!("{} takes two bool operands and yields bool", op),
                            );
                        }
                    }
                    _ => {}
                }
            }
            "call" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "callee", "arguments", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let callee = instruction.get("callee").and_then(Value::as_str);
                let Some(args) = instruction.get("arguments").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.arguments", instr_path),
                        "expected array",
                    );
                    continue;
                };
                let Some(callee) = callee else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.callee", instr_path),
                        "expected f<digits>",
                    );
                    continue;
                };
                if is_prefixed_digits(callee, b'f') {
                    let Some(callee_header) = context.headers.get(callee) else {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.callee", instr_path),
                            format!("unresolved function {}", callee),
                        );
                        continue;
                    };
                    if !callee_header.generic_params.is_empty() {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.callee", instr_path),
                            format!(
                                "generic function {} must be called through a specialization identity",
                                callee
                            ),
                        );
                        continue;
                    }
                    let Some((params, result)) = callee_header.signature.as_ref() else {
                        continue;
                    };
                    if args.len() != params.len() {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.arguments", instr_path),
                            "arity does not match callee signature",
                        );
                    }
                    for (index, arg) in args.iter().enumerate() {
                        let expected = params.get(index);
                        get_value(
                            Some(arg),
                            &format!("{}.arguments[{}]", instr_path, index),
                            expected,
                            &value_types,
                            errors,
                        );
                    }
                    if let Some(t) = t {
                        if !types_equal(t, result) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                "call type does not match callee result",
                            );
                        }
                    }
                } else if let Some(spec) = context.specializations.get(callee) {
                    let spec_symbol = spec.get("symbol_id").and_then(Value::as_str).unwrap_or("");
                    let Some(spec_header) = context
                        .headers_by_symbol
                        .get(spec_symbol)
                        .and_then(|id| context.headers.get(id))
                    else {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.callee", instr_path),
                            format!("specialization target {} is not a function", spec_symbol),
                        );
                        continue;
                    };
                    if spec_header.generic_params.is_empty() {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.callee", instr_path),
                            "specialization target function is not generic",
                        );
                        continue;
                    }
                    let type_args = spec
                        .get("type_args")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    if spec_header.generic_params.len() != type_args.len() {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            instr_path,
                            "specialization type argument count does not match generic parameters",
                        );
                        continue;
                    }
                    let mut mapping = BTreeMap::new();
                    for (name, arg) in spec_header.generic_params.iter().zip(type_args.iter()) {
                        mapping.insert(name.clone(), arg.clone());
                    }
                    let Some((params, result)) = spec_header.signature.as_ref() else {
                        continue;
                    };
                    let inst_params: Vec<Value> = params
                        .iter()
                        .map(|param| substitute_type(param, &mapping))
                        .collect();
                    let inst_result = substitute_type(result, &mapping);
                    if args.len() != inst_params.len() {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.arguments", instr_path),
                            "arity does not match instantiated signature",
                        );
                    }
                    for (index, arg) in args.iter().enumerate() {
                        let expected = inst_params.get(index);
                        get_value(
                            Some(arg),
                            &format!("{}.arguments[{}]", instr_path, index),
                            expected,
                            &value_types,
                            errors,
                        );
                    }
                    if let Some(t) = t {
                        if !types_equal(t, &inst_result) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                "call type does not match instantiated callee result",
                            );
                        }
                    }
                } else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.callee", instr_path),
                        "unknown function id or specialization identity",
                    );
                }
            }
            "const_ref" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "symbol", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let symbol = instruction.get("symbol").and_then(Value::as_str);
                let resolved = symbol
                    .and_then(|symbol| context.decl_symbols.get(symbol).map(|kind| (symbol, kind)));
                match resolved {
                    Some((_, kind)) if kind == "const" => {
                        if let Some(t) = t {
                            if let Some(decl) =
                                symbol.and_then(|symbol| context.decl_by_symbol.get(symbol))
                            {
                                if let Some(decl_type) = decl.get("type") {
                                    let mut scratch = Vec::new();
                                    if validate_type(
                                        Some(decl_type),
                                        &format!("{}.symbol", instr_path),
                                        &mut scratch,
                                        &context.records_by_name,
                                    )
                                    .is_some()
                                        && !types_equal(t, decl_type)
                                    {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.type", instr_path),
                                            "does not match const declaration type",
                                        );
                                    }
                                    errors.extend(scratch);
                                }
                            }
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.symbol", instr_path),
                        format!("unresolved const declaration {:?}", symbol),
                    ),
                }
            }
            "unary" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "op", "operand", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                match instruction.get("op").and_then(Value::as_str) {
                    Some("not") => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.op", instr_path),
                        "value is not in the closed set",
                    ),
                }
                let bool_type = {
                    let mut map = BTreeMap::new();
                    map.insert("kind".to_string(), Value::String("bool".to_string()));
                    Value::Object(map)
                };
                get_value(
                    instruction.get("operand"),
                    &format!("{}.operand", instr_path),
                    Some(&bool_type),
                    &value_types,
                    errors,
                );
                if let Some(t) = t {
                    if t.get("kind").and_then(Value::as_str) != Some("bool") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "unary not yields bool",
                        );
                    }
                }
            }
            "tuple" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "elements", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let Some(elements) = instruction.get("elements").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.elements", instr_path),
                        "expected array",
                    );
                    continue;
                };
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("tuple") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "tuple instruction requires a tuple type",
                    );
                    continue;
                }
                let expected_elements = t
                    .get("elements")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if elements.len() != expected_elements.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.elements", instr_path),
                        "count does not match tuple type",
                    );
                }
                for (index, element) in elements.iter().enumerate() {
                    let expected = expected_elements.get(index);
                    get_value(
                        Some(element),
                        &format!("{}.elements[{}]", instr_path, index),
                        expected,
                        &value_types,
                        errors,
                    );
                }
            }
            "record_literal" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "fields", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let Some(fields) = instruction.get("fields").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.fields", instr_path),
                        "expected array",
                    );
                    continue;
                };
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("record") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "record_literal requires a record type",
                    );
                    continue;
                }
                let type_fields = t
                    .get("fields")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if fields.len() != type_fields.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.fields", instr_path),
                        "count does not match record type fields",
                    );
                }
                for (index, field) in fields.iter().enumerate() {
                    let fpath = format!("{}.fields[{}]", instr_path, index);
                    if !check_keys(field, &["name", "value"], &fpath, errors) {
                        continue;
                    }
                    let type_field = type_fields.get(index);
                    let field_name = field.get("name").and_then(Value::as_str);
                    let expected_name = type_field
                        .and_then(|entry| entry.get("name"))
                        .and_then(Value::as_str);
                    if type_field.is_some() && field_name != expected_name {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.name", fpath),
                            "does not match record type field name",
                        );
                    }
                    let expected = type_field.and_then(|entry| entry.get("type"));
                    get_value(
                        field.get("value"),
                        &format!("{}.value", fpath),
                        expected,
                        &value_types,
                        errors,
                    );
                }
            }
            "variant" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "enum", "variant", "payload", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let enum_name = instruction.get("enum").and_then(Value::as_str);
                let variant_name = instruction.get("variant").and_then(Value::as_str);
                let Some(payload) = instruction.get("payload").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.payload", instr_path),
                        "expected array",
                    );
                    continue;
                };
                let Some(enum_name) = enum_name else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.enum", instr_path),
                        "unresolved enum",
                    );
                    continue;
                };
                let Some(decl) = context.enums_by_name.get(enum_name) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.enum", instr_path),
                        format!("unresolved enum {:?}", enum_name),
                    );
                    continue;
                };
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("enum")
                    || t.get("name").and_then(Value::as_str) != Some(enum_name)
                {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "variant instruction requires the matching enum type",
                    );
                    continue;
                }
                let enum_params = enum_generic_names(decl);
                let type_args = t
                    .get("args")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if enum_params.len() != type_args.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "enum type argument count does not match enum generic parameters",
                    );
                    continue;
                }
                let Some(variant) = find_variant(decl, variant_name) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.variant", instr_path),
                        format!("unresolved variant {:?}", variant_name),
                    );
                    continue;
                };
                let mut mapping = BTreeMap::new();
                for (name, arg) in enum_params.iter().zip(type_args.iter()) {
                    mapping.insert(name.clone(), arg.clone());
                }
                let variant_payload: Vec<Value> = variant
                    .get("payload")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| substitute_type(item, &mapping))
                            .collect()
                    })
                    .unwrap_or_default();
                if payload.len() != variant_payload.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.payload", instr_path),
                        "count does not match variant payload",
                    );
                }
                for (index, item) in payload.iter().enumerate() {
                    let expected = variant_payload.get(index);
                    get_value(
                        Some(item),
                        &format!("{}.payload[{}]", instr_path, index),
                        expected,
                        &value_types,
                        errors,
                    );
                }
            }
            "field" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "base", "field", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let base_type = get_value(
                    instruction.get("base"),
                    &format!("{}.base", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let Some(base_type) = base_type else { continue };
                if base_type.get("kind").and_then(Value::as_str) != Some("record") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.base", instr_path),
                        "field access requires a record base",
                    );
                    continue;
                }
                let field_name = instruction.get("field").and_then(Value::as_str);
                let matched =
                    base_type
                        .get("fields")
                        .and_then(Value::as_array)
                        .and_then(|fields| {
                            fields.iter().find(|field| {
                                field.get("name").and_then(Value::as_str) == field_name
                            })
                        });
                let Some(matched) = matched else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.field", instr_path),
                        format!("unknown record field {:?}", field_name),
                    );
                    continue;
                };
                if let Some(t) = t {
                    if matched
                        .get("type")
                        .map(|field_type| !types_equal(t, field_type))
                        .unwrap_or(true)
                    {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "does not match the selected field type",
                        );
                    }
                }
            }
            "array_literal" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "elements", "element_type", "size", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let element_type = validate_type(
                    instruction.get("element_type"),
                    &format!("{}.element_type", instr_path),
                    errors,
                    &context.records_by_name,
                );
                let size = instruction.get("size").and_then(Value::as_i64);
                let Some(elements) = instruction
                    .get("elements")
                    .and_then(Value::as_array)
                    .filter(|items| !items.is_empty())
                else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.elements", instr_path),
                        "expected non-empty array",
                    );
                    continue;
                };
                match size {
                    Some(size) if size >= 1 && size as usize == elements.len() => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.size", instr_path),
                        "expected integer equal to the element count",
                    ),
                }
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("array") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "array_literal requires an array type",
                    );
                    continue;
                }
                if t.get("size").and_then(Value::as_i64) != size {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "array type size does not match literal size",
                    );
                }
                if let Some(element_type) = element_type.as_ref() {
                    if t.get("element")
                        .map(|element| !types_equal(element, element_type))
                        .unwrap_or(true)
                    {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.element_type", instr_path),
                            "does not match array element type",
                        );
                    }
                }
                for (index, element) in elements.iter().enumerate() {
                    let expected = element_type.as_ref();
                    get_value(
                        Some(element),
                        &format!("{}.elements[{}]", instr_path, index),
                        expected,
                        &value_types,
                        errors,
                    );
                }
            }
            "borrow" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "region", "mutable", "value", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let region = instruction.get("region").and_then(Value::as_str);
                match region {
                    Some(region) if is_ident(region) => {
                        if region != "static" && !allowed_lifetimes.contains(region) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.region", instr_path),
                                format!(
                                    "borrow region {:?} is not a declared lifetime/region parameter, 'static', or a region/arena handle of the function",
                                    region
                                ),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.region", instr_path),
                        "expected identifier",
                    ),
                }
                let mutable = instruction.get("mutable").and_then(Value::as_bool);
                if mutable.is_none() {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.mutable", instr_path),
                        "expected boolean",
                    );
                }
                let value_type = get_value(
                    instruction.get("value"),
                    &format!("{}.value", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("borrow") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "borrow instruction requires a borrow type",
                    );
                    continue;
                }
                if t.get("region").and_then(Value::as_str) != region
                    || t.get("mutable").and_then(Value::as_bool) != mutable
                {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "borrow type does not match region and mutability",
                    );
                }
                if let Some(value_type) = value_type {
                    if t.get("target")
                        .map(|target| !types_equal(target, &value_type))
                        .unwrap_or(true)
                    {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "borrow target does not match the borrowed value type",
                        );
                    }
                }
            }
            "atomic" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "value", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let value_type = get_value(
                    instruction.get("value"),
                    &format!("{}.value", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("atomic") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "atomic instruction requires an atomic type",
                    );
                } else if let Some(value_type) = value_type {
                    if t.get("element")
                        .map(|element| !types_equal(element, &value_type))
                        .unwrap_or(true)
                    {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "atomic element does not match the wrapped value type",
                        );
                    }
                }
            }
            "move" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "value", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let reference = get_value(
                    instruction.get("value"),
                    &format!("{}.value", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                if let (Some(reference), Some(t)) = (reference, t) {
                    if !types_equal(&reference, t) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "move type does not match its value",
                        );
                    }
                }
            }
            "load_atomic" | "store_atomic" | "cas" => {
                let keys: &[&str] = match kind {
                    "load_atomic" => &["kind", "id", "tier", "place", "type"],
                    "store_atomic" => &["kind", "id", "tier", "place", "value", "type"],
                    _ => &["kind", "id", "tier", "place", "expected", "desired", "type"],
                };
                if !check_keys(instruction, keys, instr_path, errors) {
                    continue;
                }
                match instruction.get("tier").and_then(Value::as_str) {
                    Some(tier) if TIERS.contains(&tier) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.tier", instr_path),
                        "value is not in the closed set",
                    ),
                }
                let place_type = get_value(
                    instruction.get("place"),
                    &format!("{}.place", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let Some(place_type) = place_type else {
                    continue;
                };
                if place_type.get("kind").and_then(Value::as_str) != Some("atomic") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.place", instr_path),
                        "atomic operation requires a place of atomic type",
                    );
                    continue;
                }
                let element = place_type.get("element");
                match kind {
                    "load_atomic" => {
                        if let Some(t) = t {
                            if element
                                .map(|element| !types_equal(t, element))
                                .unwrap_or(true)
                            {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.type", instr_path),
                                    "load_atomic result must be the atomic element type",
                                );
                            }
                        }
                    }
                    "store_atomic" => {
                        get_value(
                            instruction.get("value"),
                            &format!("{}.value", instr_path),
                            element,
                            &value_types,
                            errors,
                        );
                        if let Some(t) = t {
                            if !types_equal(t, &unit_type) {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.type", instr_path),
                                    "store_atomic yields unit",
                                );
                            }
                        }
                    }
                    _ => {
                        get_value(
                            instruction.get("expected"),
                            &format!("{}.expected", instr_path),
                            element,
                            &value_types,
                            errors,
                        );
                        get_value(
                            instruction.get("desired"),
                            &format!("{}.desired", instr_path),
                            element,
                            &value_types,
                            errors,
                        );
                        if let Some(t) = t {
                            if t.get("kind").and_then(Value::as_str) != Some("bool") {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.type", instr_path),
                                    "cas yields bool",
                                );
                            }
                        }
                    }
                }
            }
            "dispatch" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "callee", "arguments", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let callee = instruction.get("callee").and_then(Value::as_str);
                let Some(args) = instruction.get("arguments").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.arguments", instr_path),
                        "expected array",
                    );
                    continue;
                };
                let Some(callee) = callee.filter(|callee| is_ident(callee)) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.callee", instr_path),
                        "expected identifier",
                    );
                    continue;
                };
                let entry = context.exports_by_name.get(callee);
                let Some(entry) =
                    entry.filter(|entry| entry.get("kind").and_then(Value::as_str) == Some("fn"))
                else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.callee", instr_path),
                        format!("unresolved function export {:?}", callee),
                    );
                    continue;
                };
                let Some(export_sig) = entry.get("signature").and_then(Value::as_object) else {
                    continue;
                };
                let (Some(params), Some(result)) = (
                    export_sig.get("params").and_then(Value::as_array),
                    export_sig.get("result").and_then(Value::as_object),
                ) else {
                    continue;
                };
                if args.len() != params.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.arguments", instr_path),
                        "arity does not match export signature",
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    let expected = params.get(index);
                    get_value(
                        Some(arg),
                        &format!("{}.arguments[{}]", instr_path, index),
                        expected,
                        &value_types,
                        errors,
                    );
                }
                let result_value = Value::Object(result.clone());
                if let Some(t) = t {
                    if !types_equal(t, &result_value) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "dispatch type does not match export result",
                        );
                    }
                }
            }
            "dispatch_external" => {
                if !context.allow_external {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.kind", instr_path),
                        "dispatch_external requires tir_schema_version 0.0.10",
                    );
                    continue;
                }
                if !check_keys(
                    instruction,
                    &[
                        "kind",
                        "id",
                        "module_id",
                        "export_name",
                        "export_version",
                        "arguments",
                        "type",
                    ],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let module_id = instruction.get("module_id").and_then(Value::as_str);
                let export_name = instruction.get("export_name").and_then(Value::as_str);
                let export_version = instruction.get("export_version").and_then(Value::as_i64);
                let Some(args) = instruction.get("arguments").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.arguments", instr_path),
                        "expected array",
                    );
                    continue;
                };
                let Some(module_id) = module_id.filter(|id| is_module_id(id)) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.module_id", instr_path),
                        "expected module ID",
                    );
                    continue;
                };
                let Some(export_name) = export_name.filter(|name| is_ident(name)) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.export_name", instr_path),
                        "expected identifier",
                    );
                    continue;
                };
                let Some(export_version) = export_version.filter(|version| *version >= 1) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.export_version", instr_path),
                        "expected integer >= 1",
                    );
                    continue;
                };
                let t = validate_type(
                    instruction.get("type"),
                    &format!("{}.type", instr_path),
                    errors,
                    &context.records_by_name,
                );
                let Some(import_module) = context.imports.get(module_id) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.module_id", instr_path),
                        format!("unresolved imported module {}", module_id),
                    );
                    continue;
                };
                let Some(entry) = import_module
                    .exports
                    .iter()
                    .find(|entry| entry.kind == "fn" && entry.export_name == export_name)
                else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.export_name", instr_path),
                        format!(
                            "unresolved imported fn export {}.{}",
                            module_id, export_name
                        ),
                    );
                    continue;
                };
                if entry.export_version != export_version {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.export_version", instr_path),
                        format!(
                            "imported export version {} does not match contract version {}",
                            export_version, entry.export_version
                        ),
                    );
                }
                let Some((params, result)) = entry.signature.as_ref() else {
                    continue;
                };
                if args.len() != params.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.arguments", instr_path),
                        "arity does not match imported export signature",
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    get_value(
                        Some(arg),
                        &format!("{}.arguments[{}]", instr_path, index),
                        params.get(index),
                        &value_types,
                        errors,
                    );
                }
                if let Some(t) = t {
                    if !types_equal(&t, result) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "dispatch_external type does not match imported export result",
                        );
                    }
                }
            }
            "region_alloc" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "region", "allocator", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let region = instruction.get("region").and_then(Value::as_str);
                let allocator = instruction.get("allocator").and_then(Value::as_str);
                match region {
                    Some(region) if is_ident(region) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.region", instr_path),
                        "expected identifier",
                    ),
                }
                match allocator {
                    Some(allocator) if is_ident(allocator) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.allocator", instr_path),
                        "expected identifier",
                    ),
                }
                if let (Some(region), Some(allocator)) = (region, allocator) {
                    if !region_alloc_regions
                        .contains_key(&(region.to_string(), allocator.to_string()))
                    {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            instr_path,
                            format!(
                                "no region of kind region_alloc declares name {:?} and allocator {:?}",
                                region, allocator
                            ),
                        );
                    }
                }
                if let Some(t) = t {
                    if !types_equal(t, &unit_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "region_alloc yields unit",
                        );
                    }
                }
            }
            "variant_payload" => {
                if !check_optional_keys(
                    instruction,
                    &["kind", "id", "scrutinee", "variant", "index", "type"],
                    &["name"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                if instruction.as_object().unwrap().contains_key("name")
                    && !instruction
                        .get("name")
                        .and_then(Value::as_str)
                        .map(is_ident)
                        .unwrap_or(false)
                {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", instr_path),
                        "expected identifier",
                    );
                }
                let scrutinee = get_value(
                    instruction.get("scrutinee"),
                    &format!("{}.scrutinee", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let Some(scrutinee) = scrutinee else { continue };
                if scrutinee.get("kind").and_then(Value::as_str) != Some("enum") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.scrutinee", instr_path),
                        "variant_payload requires an enum scrutinee",
                    );
                    continue;
                }
                let scrutinee_name = scrutinee.get("name").and_then(Value::as_str).unwrap_or("");
                let Some(decl) = context.enums_by_name.get(scrutinee_name) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.scrutinee", instr_path),
                        format!("unresolved enum {:?}", scrutinee_name),
                    );
                    continue;
                };
                let enum_params = enum_generic_names(decl);
                let type_args = scrutinee
                    .get("args")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if enum_params.len() != type_args.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.scrutinee", instr_path),
                        "enum type arguments do not match generic parameters",
                    );
                    continue;
                }
                let variant_name = instruction.get("variant").and_then(Value::as_str);
                let Some(variant) = find_variant(decl, variant_name) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.variant", instr_path),
                        format!("unresolved variant {:?}", variant_name),
                    );
                    continue;
                };
                let mut mapping = BTreeMap::new();
                for (name, arg) in enum_params.iter().zip(type_args.iter()) {
                    mapping.insert(name.clone(), arg.clone());
                }
                let variant_payload: Vec<Value> = variant
                    .get("payload")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| substitute_type(item, &mapping))
                            .collect()
                    })
                    .unwrap_or_default();
                let index = instruction.get("index").and_then(Value::as_i64);
                let Some(index) =
                    index.filter(|index| *index >= 0 && (*index as usize) < variant_payload.len())
                else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.index", instr_path),
                        "out of range for variant payload",
                    );
                    continue;
                };
                if let Some(t) = t {
                    if variant_payload
                        .get(index as usize)
                        .map(|payload_type| !types_equal(t, payload_type))
                        .unwrap_or(true)
                    {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "does not match the variant payload type",
                        );
                    }
                }
            }
            "scrutinee_field" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "scrutinee", "path", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let path_items: &[Value] = match instruction
                    .get("path")
                    .and_then(Value::as_array)
                    .filter(|items| !items.is_empty())
                {
                    Some(items) => items,
                    None => {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.path", instr_path),
                            "expected non-empty array",
                        );
                        continue;
                    }
                };
                for (index, item) in path_items.iter().enumerate() {
                    if !item.as_str().map(is_ident).unwrap_or(false) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.path[{}]", instr_path, index),
                            "expected identifier",
                        );
                    }
                }
                let Some(mut current) = get_value(
                    instruction.get("scrutinee"),
                    &format!("{}.scrutinee", instr_path),
                    None,
                    &value_types,
                    errors,
                ) else {
                    continue;
                };
                let mut ok = true;
                for (index, item) in path_items.iter().enumerate() {
                    let Some(item) = item.as_str().filter(|item| is_ident(item)) else {
                        ok = false;
                        break;
                    };
                    if current.get("kind").and_then(Value::as_str) != Some("record") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.path[{}]", instr_path, index),
                            "scrutinee_field path step requires a record value type",
                        );
                        ok = false;
                        break;
                    }
                    let matched =
                        current
                            .get("fields")
                            .and_then(Value::as_array)
                            .and_then(|fields| {
                                fields.iter().find(|field| {
                                    field.get("name").and_then(Value::as_str) == Some(item)
                                })
                            });
                    let Some(matched) = matched else {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.path[{}]", instr_path, index),
                            format!("field {:?} does not exist in the record value type", item),
                        );
                        ok = false;
                        break;
                    };
                    current = matched.get("type").cloned().unwrap_or(Value::Null);
                }
                if ok {
                    if let Some(t) = t {
                        if !types_equal(t, &current) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                "does not match the type of the field selected by path",
                            );
                        }
                    }
                }
            }
            "payload" => {
                if !check_optional_keys(
                    instruction,
                    &["kind", "id", "scrutinee", "case", "type"],
                    &["name"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                if instruction.as_object().unwrap().contains_key("name")
                    && !instruction
                        .get("name")
                        .and_then(Value::as_str)
                        .map(is_ident)
                        .unwrap_or(false)
                {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", instr_path),
                        "expected identifier",
                    );
                }
                let case = instruction.get("case").and_then(Value::as_str);
                if !case
                    .map(|case| PAYLOAD_CASES.contains(&case))
                    .unwrap_or(false)
                {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.case", instr_path),
                        "value is not in the closed set",
                    );
                    continue;
                }
                let case = case.unwrap();
                let Some(scrutinee_type) = get_value(
                    instruction.get("scrutinee"),
                    &format!("{}.scrutinee", instr_path),
                    None,
                    &value_types,
                    errors,
                ) else {
                    continue;
                };
                let payload_type = if case == "ok" || case == "err" {
                    if scrutinee_type.get("kind").and_then(Value::as_str) != Some("result") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.scrutinee", instr_path),
                            format!("payload case {} requires a Result scrutinee", case),
                        );
                        continue;
                    }
                    scrutinee_type
                        .get(if case == "ok" { "ok" } else { "error" })
                        .cloned()
                } else {
                    if scrutinee_type.get("kind").and_then(Value::as_str) != Some("option") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.scrutinee", instr_path),
                            "payload case some requires an Option scrutinee",
                        );
                        continue;
                    }
                    scrutinee_type.get("element").cloned()
                };
                if let (Some(t), Some(payload_type)) = (t, payload_type.as_ref()) {
                    if !types_equal(t, payload_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            format!("does not match the {} payload type of the scrutinee", case),
                        );
                    }
                }
            }
            "unsupported_construct" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "construct", "source_text", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let construct = instruction.get("construct").and_then(Value::as_str);
                let source_text = instruction.get("source_text");
                match construct {
                    Some(construct) if UNSUPPORTED_CONSTRUCTS.contains(&construct) => {
                        match source_text.and_then(Value::as_str) {
                            None => issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.source_text", instr_path),
                                "expected canonical text",
                            ),
                            Some(text) if construct == "load" && !is_load_source_text(text) => {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.source_text", instr_path),
                                    "expected canonical text load \"<path>\"",
                                );
                            }
                            Some(text) if construct == "unload" && !is_unload_source_text(text) => {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.source_text", instr_path),
                                    "expected canonical text unload NAME",
                                );
                            }
                            Some(_) => {}
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.construct", instr_path),
                        "unsupported_construct is permitted only for load and unload",
                    ),
                }
                if let Some(t) = t {
                    if !types_equal(t, &unit_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "unsupported_construct yields unit",
                        );
                    }
                }
            }
            "alloc" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "allocator", "region", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                match instruction.get("allocator").and_then(Value::as_str) {
                    Some(allocator) if is_ident(allocator) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.allocator", instr_path),
                        "expected identifier",
                    ),
                }
                let region = instruction.get("region").and_then(Value::as_str);
                match region {
                    Some(region) if is_ident(region) => {
                        let known = region_alloc_regions.keys().any(|(name, _)| name == region);
                        if !known {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.region", instr_path),
                                format!("no region_alloc or arena region named {:?}", region),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.region", instr_path),
                        "expected identifier",
                    ),
                }
            }
            "text_len" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "text", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("text"),
                    &format!("{}.text", instr_path),
                    Some(&text_type),
                    &value_types,
                    errors,
                );
                if let Some(t) = t {
                    if !types_equal(t, &i64_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "text_len yields i64",
                        );
                    }
                }
            }
            "text_byte_at" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "text", "index", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("text"),
                    &format!("{}.text", instr_path),
                    Some(&text_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("index"),
                    &format!("{}.index", instr_path),
                    Some(&i64_type),
                    &value_types,
                    errors,
                );
                if let Some(t) = t {
                    if !types_equal(t, &option_i64_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "text_byte_at yields option<i64>",
                        );
                    }
                }
            }
            "text_slice" => {
                if !check_keys(
                    instruction,
                    &[
                        "kind",
                        "id",
                        "text",
                        "start",
                        "end",
                        "allocator",
                        "region",
                        "type",
                    ],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("text"),
                    &format!("{}.text", instr_path),
                    Some(&text_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("start"),
                    &format!("{}.start", instr_path),
                    Some(&i64_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("end"),
                    &format!("{}.end", instr_path),
                    Some(&i64_type),
                    &value_types,
                    errors,
                );
                check_allocator_and_region(instruction, instr_path, &region_alloc_regions, errors);
                if let Some(t) = t {
                    if !types_equal(t, &option_text_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "text_slice yields option<text>",
                        );
                    }
                }
            }
            "text_concat" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "left", "right", "allocator", "region", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("left"),
                    &format!("{}.left", instr_path),
                    Some(&text_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("right"),
                    &format!("{}.right", instr_path),
                    Some(&text_type),
                    &value_types,
                    errors,
                );
                check_allocator_and_region(instruction, instr_path, &region_alloc_regions, errors);
                if let Some(t) = t {
                    if !types_equal(t, &text_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "text_concat yields text",
                        );
                    }
                }
            }
            "bytes_len" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "bytes", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("bytes"),
                    &format!("{}.bytes", instr_path),
                    Some(&bytes_type),
                    &value_types,
                    errors,
                );
                if let Some(t) = t {
                    if !types_equal(t, &i64_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "bytes_len yields i64",
                        );
                    }
                }
            }
            "bytes_get" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "bytes", "index", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("bytes"),
                    &format!("{}.bytes", instr_path),
                    Some(&bytes_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("index"),
                    &format!("{}.index", instr_path),
                    Some(&i64_type),
                    &value_types,
                    errors,
                );
                if let Some(t) = t {
                    if !types_equal(t, &option_i64_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "bytes_get yields option<i64>",
                        );
                    }
                }
            }
            "bytes_slice" => {
                if !check_keys(
                    instruction,
                    &[
                        "kind",
                        "id",
                        "bytes",
                        "start",
                        "end",
                        "allocator",
                        "region",
                        "type",
                    ],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("bytes"),
                    &format!("{}.bytes", instr_path),
                    Some(&bytes_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("start"),
                    &format!("{}.start", instr_path),
                    Some(&i64_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("end"),
                    &format!("{}.end", instr_path),
                    Some(&i64_type),
                    &value_types,
                    errors,
                );
                check_allocator_and_region(instruction, instr_path, &region_alloc_regions, errors);
                if let Some(t) = t {
                    if !types_equal(t, &option_bytes_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "bytes_slice yields option<bytes>",
                        );
                    }
                }
            }
            "bytes_concat" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "left", "right", "allocator", "region", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("left"),
                    &format!("{}.left", instr_path),
                    Some(&bytes_type),
                    &value_types,
                    errors,
                );
                get_value(
                    instruction.get("right"),
                    &format!("{}.right", instr_path),
                    Some(&bytes_type),
                    &value_types,
                    errors,
                );
                check_allocator_and_region(instruction, instr_path, &region_alloc_regions, errors);
                if let Some(t) = t {
                    if !types_equal(t, &bytes_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "bytes_concat yields bytes",
                        );
                    }
                }
            }
            "int_bitwise" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "op", "operands", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let Some(op) = instruction
                    .get("op")
                    .and_then(Value::as_str)
                    .filter(|op| INT_BITWISE_OPS.contains(op))
                else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.op", instr_path),
                        "value is not in the closed set",
                    );
                    continue;
                };
                let Some(operands) = instruction.get("operands").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operands", instr_path),
                        "expected two values",
                    );
                    continue;
                };
                let expected_operands = if op == "not" { 1 } else { 2 };
                if operands.len() != expected_operands {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operands", instr_path),
                        if op == "not" {
                            "not takes exactly one operand"
                        } else {
                            "expected two values"
                        },
                    );
                    continue;
                }
                for (index, operand) in operands.iter().enumerate() {
                    get_value(
                        Some(operand),
                        &format!("{}.operands[{}]", instr_path, index),
                        Some(&i64_type),
                        &value_types,
                        errors,
                    );
                }
                if let Some(t) = t {
                    if !types_equal(t, &i64_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "int_bitwise yields i64",
                        );
                    }
                }
            }
            "bytes_from_text" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "text", "allocator", "region", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("text"),
                    &format!("{}.text", instr_path),
                    Some(&text_type),
                    &value_types,
                    errors,
                );
                check_allocator_and_region(instruction, instr_path, &region_alloc_regions, errors);
                if let Some(t) = t {
                    if !types_equal(t, &bytes_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "bytes_from_text yields bytes",
                        );
                    }
                }
            }
            "text_from_bytes" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "bytes", "allocator", "region", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("bytes"),
                    &format!("{}.bytes", instr_path),
                    Some(&bytes_type),
                    &value_types,
                    errors,
                );
                check_allocator_and_region(instruction, instr_path, &region_alloc_regions, errors);
                if let Some(t) = t {
                    if !types_equal(t, &text_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "text_from_bytes yields text",
                        );
                    }
                }
            }
            "byte_text" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "n", "allocator", "region", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                get_value(
                    instruction.get("n"),
                    &format!("{}.n", instr_path),
                    Some(&i64_type),
                    &value_types,
                    errors,
                );
                check_allocator_and_region(instruction, instr_path, &region_alloc_regions, errors);
                if let Some(t) = t {
                    if !types_equal(t, &option_text_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "byte_text yields option<text>",
                        );
                    }
                }
            }
            "bytes_eq" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "op", "operands", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let Some(op) = instruction
                    .get("op")
                    .and_then(Value::as_str)
                    .filter(|op| matches!(*op, "eq" | "ne"))
                else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.op", instr_path),
                        "value is not in the closed set",
                    );
                    continue;
                };
                let _ = op;
                let Some(operands) = instruction.get("operands").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operands", instr_path),
                        "expected two bytes values",
                    );
                    continue;
                };
                if operands.len() != 2 {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operands", instr_path),
                        "expected two bytes values",
                    );
                    continue;
                }
                for (index, operand) in operands.iter().enumerate() {
                    get_value(
                        Some(operand),
                        &format!("{}.operands[{}]", instr_path, index),
                        Some(&bytes_type),
                        &value_types,
                        errors,
                    );
                }
                if let Some(t) = t {
                    if !types_equal(t, &bool_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "bytes_eq yields bool",
                        );
                    }
                }
            }
            "fn_ref" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "symbol", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let symbol = instruction.get("symbol").and_then(Value::as_str);
                let resolved = symbol.and_then(|symbol| context.headers.get(symbol));
                let Some(resolved) = resolved else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.symbol", instr_path),
                        format!(
                            "unresolved function reference {:?}",
                            instruction.get("symbol").and_then(Value::as_str)
                        ),
                    );
                    continue;
                };
                if !resolved.generic_params.is_empty() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.symbol", instr_path),
                        "fn_ref cannot reference a generic function",
                    );
                    continue;
                }
                let expected = match &resolved.signature {
                    Some((params, result)) => {
                        let mut map = BTreeMap::new();
                        map.insert("kind".to_string(), Value::String("fn".to_string()));
                        map.insert("params".to_string(), Value::Array(params.clone()));
                        map.insert("result".to_string(), result.clone());
                        Some(Value::Object(map))
                    }
                    None => None,
                };
                let Some(expected) = expected else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.symbol", instr_path),
                        "fn_ref target function has no signature",
                    );
                    continue;
                };
                if let Some(t) = t {
                    if !types_equal(t, &expected) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "fn_ref type does not match the referenced function signature",
                        );
                    }
                }
            }
            "call_indirect" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "callee", "arguments", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let callee = get_value(
                    instruction.get("callee"),
                    &format!("{}.callee", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let Some(callee) = callee else {
                    continue;
                };
                if callee.get("kind").and_then(Value::as_str) != Some("fn") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.callee", instr_path),
                        "callee must have fn type",
                    );
                    continue;
                }
                let params = callee
                    .get("params")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let result = callee.get("result").cloned().unwrap_or(Value::Null);
                let Some(arguments) = instruction.get("arguments").and_then(Value::as_array) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.arguments", instr_path),
                        "expected array",
                    );
                    continue;
                };
                if arguments.len() != params.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.arguments", instr_path),
                        "argument count does not match callee fn type params",
                    );
                } else {
                    for (index, argument) in arguments.iter().enumerate() {
                        get_value(
                            Some(argument),
                            &format!("{}.arguments[{}]", instr_path, index),
                            Some(&params[index]),
                            &value_types,
                            errors,
                        );
                    }
                }
                if let Some(t) = t {
                    if !types_equal(t, &result) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "call_indirect type does not match callee fn type result",
                        );
                    }
                }
            }
            "task_spawn" | "task_join" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "task", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let task = instruction.get("task").and_then(Value::as_str);
                match task {
                    Some(task) if is_ident(task) => {
                        if !task_names.contains(task) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.task", instr_path),
                                format!("unresolved task region {:?}", task),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.task", instr_path),
                        "expected identifier",
                    ),
                }
                if let Some(t) = t {
                    if !types_equal(t, &unit_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            format!("{} yields unit", kind),
                        );
                    }
                }
            }
            "scope_join" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "scope", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let scope = instruction.get("scope").and_then(Value::as_str);
                match scope {
                    Some(scope) if is_ident(scope) => {
                        if !scope_names.contains(scope) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.scope", instr_path),
                                format!("unresolved scope name {:?}", scope),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.scope", instr_path),
                        "expected identifier",
                    ),
                }
                if let Some(t) = t {
                    if !types_equal(t, &unit_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "scope_join yields unit",
                        );
                    }
                }
            }
            "cancel" => {
                if !check_optional_keys(
                    instruction,
                    &["kind", "id", "token", "type"],
                    &["path_id"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let token = instruction.get("token").and_then(Value::as_str);
                match token {
                    Some(token) if is_ident(token) => {
                        if !scope_tokens.contains(token) && !cancel_arg_names.contains(token) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.token", instr_path),
                                format!("unresolved cancel token {:?}", token),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.token", instr_path),
                        "expected identifier",
                    ),
                }
                if let Some(t) = t {
                    if !types_equal(t, &unit_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "cancel yields unit",
                        );
                    }
                }
                if instruction.as_object().unwrap().contains_key("path_id") {
                    register_path_id(
                        &mut path_ids,
                        instruction.get("path_id"),
                        instr_path,
                        "record",
                        instruction.get("id").and_then(Value::as_str),
                        errors,
                    );
                }
            }
            "propagate" => {
                if !check_keys(
                    instruction,
                    &[
                        "kind",
                        "id",
                        "operand",
                        "conversion_relation_id",
                        "path_id",
                        "type",
                    ],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let operand_type = get_value(
                    instruction.get("operand"),
                    &format!("{}.operand", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let relation = check_relation(
                    instruction.get("conversion_relation_id"),
                    instr_path,
                    context,
                    errors,
                );
                register_path_id(
                    &mut path_ids,
                    instruction.get("path_id"),
                    instr_path,
                    "node",
                    instruction.get("id").and_then(Value::as_str),
                    errors,
                );
                let Some(operand_type) = operand_type else {
                    continue;
                };
                let operand_kind = operand_type.get("kind").and_then(Value::as_str);
                if !matches!(operand_kind, Some("result" | "option")) {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.operand", instr_path),
                        "propagate requires a Result or Option operand",
                    );
                    continue;
                }
                if operand_kind == Some("result") {
                    if let Some(t) = t {
                        if operand_type
                            .get("ok")
                            .map(|ok| !types_equal(t, ok))
                            .unwrap_or(true)
                        {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                "propagate yields the Result ok type",
                            );
                        }
                    }
                    if let Some(expected_result) = &expected_result {
                        if expected_result.get("kind").and_then(Value::as_str) != Some("result") {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                instr_path,
                                "propagate on a Result operand requires a Result return type",
                            );
                        } else if expected_result
                            .get("ok")
                            .zip(operand_type.get("ok"))
                            .map(|(left, right)| !types_equal(left, right))
                            .unwrap_or(true)
                        {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                instr_path,
                                "propagate return ok type must equal the Result operand ok type",
                            );
                        } else if let Some(relation) = relation {
                            let rpath = format!("{}.conversion_relation_id", instr_path);
                            let from_ok = relation
                                .from
                                .as_ref()
                                .map(|from| {
                                    operand_type
                                        .get("error")
                                        .map(|error| types_equal(from, error))
                                        .unwrap_or(false)
                                })
                                .unwrap_or(false);
                            if !from_ok {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &rpath,
                                    "relation source does not match the operand error type",
                                );
                            }
                            let to_ok = relation
                                .to
                                .as_ref()
                                .map(|to| {
                                    expected_result
                                        .get("error")
                                        .map(|error| types_equal(to, error))
                                        .unwrap_or(false)
                                })
                                .unwrap_or(false);
                            if !to_ok {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &rpath,
                                    "relation target does not match the return error type",
                                );
                            }
                        }
                    }
                } else {
                    if let Some(t) = t {
                        if operand_type
                            .get("element")
                            .map(|element| !types_equal(t, element))
                            .unwrap_or(true)
                        {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                "propagate yields the Option element type",
                            );
                        }
                    }
                    if let Some(expected_result) = &expected_result {
                        if !types_equal(expected_result, &operand_type) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                instr_path,
                                "propagate return type must match the Option operand type",
                            );
                        } else if let Some(relation) = relation {
                            let rpath = format!("{}.conversion_relation_id", instr_path);
                            let element = operand_type.get("element");
                            let from_ok = relation
                                .from
                                .as_ref()
                                .map(|from| {
                                    element
                                        .map(|element| types_equal(from, element))
                                        .unwrap_or(false)
                                })
                                .unwrap_or(false);
                            if !from_ok {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &rpath,
                                    "relation source does not match the Option element type",
                                );
                            }
                            let to_ok = relation
                                .to
                                .as_ref()
                                .map(|to| {
                                    element
                                        .map(|element| types_equal(to, element))
                                        .unwrap_or(false)
                                })
                                .unwrap_or(false);
                            if !to_ok {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &rpath,
                                    "relation target does not match the Option element type",
                                );
                            }
                        }
                    }
                }
            }
            "convert" => {
                if !check_keys(
                    instruction,
                    &[
                        "kind",
                        "id",
                        "operand",
                        "conversion_relation_id",
                        "path_id",
                        "type",
                    ],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let operand_type = get_value(
                    instruction.get("operand"),
                    &format!("{}.operand", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let relation = check_relation(
                    instruction.get("conversion_relation_id"),
                    instr_path,
                    context,
                    errors,
                );
                register_path_id(
                    &mut path_ids,
                    instruction.get("path_id"),
                    instr_path,
                    "node",
                    instruction.get("id").and_then(Value::as_str),
                    errors,
                );
                if let (Some(operand_type), Some(relation)) = (operand_type, relation) {
                    let rpath = format!("{}.conversion_relation_id", instr_path);
                    let from_ok = relation
                        .from
                        .as_ref()
                        .map(|from| types_equal(from, &operand_type))
                        .unwrap_or(false);
                    if !from_ok {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &rpath,
                            "relation source does not match the operand type",
                        );
                    }
                    if let Some(t) = t {
                        let to_ok = relation
                            .to
                            .as_ref()
                            .map(|to| types_equal(to, t))
                            .unwrap_or(false);
                        if !to_ok {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.type", instr_path),
                                "does not match the conversion relation target type",
                            );
                        }
                    }
                }
            }
            "ok" | "err" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "value", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("result") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        format!("{} requires a Result type", kind),
                    );
                    continue;
                }
                let field = if kind == "ok" { "ok" } else { "error" };
                get_value(
                    instruction.get("value"),
                    &format!("{}.value", instr_path),
                    t.get(field),
                    &value_types,
                    errors,
                );
            }
            "some" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "value", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let Some(t) = t else { continue };
                if t.get("kind").and_then(Value::as_str) != Some("option") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.type", instr_path),
                        "some requires an Option type",
                    );
                    continue;
                }
                get_value(
                    instruction.get("value"),
                    &format!("{}.value", instr_path),
                    t.get("element"),
                    &value_types,
                    errors,
                );
            }
            "none" => {
                if !check_keys(instruction, &["kind", "id", "type"], instr_path, errors) {
                    continue;
                }
                if let Some(t) = t {
                    if t.get("kind").and_then(Value::as_str) != Some("option") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "none requires an Option type",
                        );
                    }
                }
            }
            "capability_grant" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "capability", "boundary", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let capability = instruction.get("capability").and_then(Value::as_str);
                match capability {
                    Some(capability) if is_ident(capability) => {
                        if !context.capabilities_by_name.contains_key(capability) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.capability", instr_path),
                                format!("unresolved capability declaration {:?}", capability),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.capability", instr_path),
                        "expected identifier",
                    ),
                }
                match instruction.get("boundary").and_then(Value::as_str) {
                    Some(boundary) if is_ident(boundary) => {}
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.boundary", instr_path),
                        "expected identifier",
                    ),
                }
                if let Some(t) = t {
                    let matches_capability = t.get("kind").and_then(Value::as_str)
                        == Some("capability")
                        && t.get("name").and_then(Value::as_str) == capability;
                    if !matches_capability {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "capability_grant requires the matching capability type",
                        );
                    }
                }
            }
            "capability_derive" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "parent", "capability", "rights", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let capability = instruction.get("capability").and_then(Value::as_str);
                match capability {
                    Some(capability) if is_ident(capability) => {
                        if !context.capabilities_by_name.contains_key(capability) {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.capability", instr_path),
                                format!("unresolved capability declaration {:?}", capability),
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.capability", instr_path),
                        "expected identifier",
                    ),
                }
                match instruction.get("rights").and_then(Value::as_array) {
                    None => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.rights", instr_path),
                        "expected non-empty array",
                    ),
                    Some(rights) if rights.is_empty() => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.rights", instr_path),
                        "expected non-empty array",
                    ),
                    Some(rights) => {
                        let mut seen_rights: BTreeSet<String> = BTreeSet::new();
                        for (index, right) in rights.iter().enumerate() {
                            let rpath = format!("{}.rights[{}]", instr_path, index);
                            let right = right.as_str();
                            match right {
                                Some(right) if CAPABILITY_RIGHTS.contains(&right) => {
                                    if !seen_rights.insert(right.to_string()) {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir21,
                                            &rpath,
                                            format!("duplicate right {}", right),
                                        );
                                    }
                                }
                                _ => issue(
                                    errors,
                                    DiagnosticCode::Tir21,
                                    &rpath,
                                    "value is not in the closed rights set",
                                ),
                            }
                        }
                    }
                }
                let parent_type = get_value(
                    instruction.get("parent"),
                    &format!("{}.parent", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                if let Some(parent_type) = parent_type {
                    if parent_type.get("kind").and_then(Value::as_str) != Some("capability") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.parent", instr_path),
                            "capability_derive requires a capability parent value",
                        );
                    } else if parent_type.get("name").and_then(Value::as_str) != capability {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.capability", instr_path),
                            "does not match the parent capability type",
                        );
                    }
                }
                if let Some(t) = t {
                    let matches_capability = t.get("kind").and_then(Value::as_str)
                        == Some("capability")
                        && t.get("name").and_then(Value::as_str) == capability;
                    if !matches_capability {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "capability_derive requires the matching capability type",
                        );
                    }
                }
            }
            "capability_revoke" => {
                if !check_keys(
                    instruction,
                    &["kind", "id", "value", "type"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let value_type = get_value(
                    instruction.get("value"),
                    &format!("{}.value", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                if let Some(value_type) = value_type {
                    if value_type.get("kind").and_then(Value::as_str) != Some("capability") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.value", instr_path),
                            "capability_revoke requires a capability value",
                        );
                    }
                }
                if let Some(t) = t {
                    if !types_equal(t, &unit_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "capability_revoke yields unit",
                        );
                    }
                }
            }
            "panic" => {
                if !check_optional_keys(
                    instruction,
                    &[
                        "kind",
                        "id",
                        "class",
                        "operand",
                        "termination",
                        "runtime_check_id",
                        "type",
                    ],
                    &["path_id"],
                    instr_path,
                    errors,
                ) {
                    continue;
                }
                let class = instruction.get("class").and_then(Value::as_str);
                if !class
                    .map(|class| PANIC_CLASSES.contains(&class))
                    .unwrap_or(false)
                {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.class", instr_path),
                        "value is not in the closed set",
                    );
                }
                get_value(
                    instruction.get("operand"),
                    &format!("{}.operand", instr_path),
                    None,
                    &value_types,
                    errors,
                );
                let termination_value = instruction.get("termination").and_then(Value::as_str);
                match termination_value {
                    Some(termination) if TERMINATION_BEHAVIORS.contains(&termination) => {
                        if termination != context.termination {
                            issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.termination", instr_path),
                                "does not match the module termination clause",
                            );
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.termination", instr_path),
                        "value is not in the closed set",
                    ),
                }
                let check_id = instruction.get("runtime_check_id").and_then(Value::as_str);
                match check_id {
                    Some(check_id) if is_check_id(check_id) => {
                        let cpath = format!("{}.runtime_check_id", instr_path);
                        match context.runtime_checks.get(check_id) {
                            None => issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &cpath,
                                format!("unresolved runtime check {}", check_id),
                            ),
                            Some(entry) => {
                                let attributed = entry
                                    .get("program_point")
                                    .and_then(|point| point.get("function"))
                                    .and_then(Value::as_str);
                                if attributed != Some(function_id) {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &cpath,
                                        format!(
                                            "runtime check {} is not attributed to function {}",
                                            check_id, function_id
                                        ),
                                    );
                                } else if !runtime_check_ids_raw.iter().any(|id| id == check_id) {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &cpath,
                                        format!(
                                            "runtime check {} is not listed in the function runtime_check_ids",
                                            check_id
                                        ),
                                    );
                                }
                            }
                        }
                    }
                    _ => issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.runtime_check_id", instr_path),
                        "expected rc.<function>.<block>.<ordinal>",
                    ),
                }
                if let Some(t) = t {
                    if !types_equal(t, &unit_type) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.type", instr_path),
                            "panic yields unit",
                        );
                    }
                }
                if instruction.as_object().unwrap().contains_key("path_id") {
                    register_path_id(
                        &mut path_ids,
                        instruction.get("path_id"),
                        instr_path,
                        "record",
                        None,
                        errors,
                    );
                }
            }
            _ => {}
        }
    }

    // generic param binding rule for function types
    let allowed_capabilities: BTreeSet<String> =
        context.capabilities_by_name.keys().cloned().collect();
    for (value_id, value_type) in &value_types {
        let mut used = BTreeSet::new();
        collect_param_names(value_type, &mut used);
        for name in used.difference(&generic_param_names) {
            issue(
                errors,
                DiagnosticCode::Tir22,
                &path,
                format!("type references undeclared generic parameter {}", name),
            );
        }
        check_lifetimes(
            value_type,
            &allowed_lifetimes,
            &format!("{}[{}]", path, value_id),
            errors,
        );
        let mut used_caps = BTreeSet::new();
        collect_capability_type_names(value_type, &mut used_caps);
        for name in used_caps.difference(&allowed_capabilities) {
            issue(
                errors,
                DiagnosticCode::Tir22,
                &path,
                format!(
                    "capability type references unresolved capability declaration {}",
                    name
                ),
            );
        }
    }
    if let Some((params, result)) = signature {
        let params_value = Value::Array(params.clone());
        check_lifetimes(
            &params_value,
            &allowed_lifetimes,
            &format!("{}.signature.params", path),
            errors,
        );
        check_lifetimes(
            result,
            &allowed_lifetimes,
            &format!("{}.signature.result", path),
            errors,
        );
        let mut sig_caps = BTreeSet::new();
        collect_capability_type_names(&params_value, &mut sig_caps);
        collect_capability_type_names(result, &mut sig_caps);
        for name in sig_caps.difference(&allowed_capabilities) {
            issue(
                errors,
                DiagnosticCode::Tir22,
                &path,
                format!(
                    "capability type references unresolved capability declaration {}",
                    name
                ),
            );
        }
    }

    // terminators
    let entry_block = function.get("entry_block").and_then(Value::as_str);
    match entry_block {
        Some(block) if is_prefixed_digits(block, b'b') => {
            if !blocks_by_id.contains(block) {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.entry_block", path),
                    format!("unresolved block {}", block),
                );
            } else if block_params
                .get(block)
                .map(|p| !p.is_empty())
                .unwrap_or(false)
            {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.entry_block", path),
                    "entry block must not declare parameters",
                );
            }
        }
        _ => issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.entry_block", path),
            "expected b<digits>",
        ),
    }

    for (block_path, block) in &block_records {
        let Some(terminator) = block.get("terminator") else {
            continue;
        };
        let tpath = format!("{}.terminator", block_path);
        let Some(terminator_map) = terminator.as_object() else {
            issue(errors, DiagnosticCode::Tir19, &tpath, "expected object");
            continue;
        };
        let _ = terminator_map;
        let kind = terminator.get("kind").and_then(Value::as_str);
        let Some(kind) = kind.filter(|kind| TERMINATOR_KINDS.contains(kind)) else {
            issue(
                errors,
                DiagnosticCode::Tir21,
                &format!("{}.kind", tpath),
                "value is not in the closed set",
            );
            continue;
        };
        match kind {
            "return" => {
                if !check_keys(terminator, &["kind", "value"], &tpath, errors) {
                    continue;
                }
                get_value(
                    terminator.get("value"),
                    &format!("{}.value", tpath),
                    expected_result,
                    &value_types,
                    errors,
                );
            }
            "br" => {
                if !check_keys(terminator, &["kind", "target", "args"], &tpath, errors) {
                    continue;
                }
                check_edge(
                    terminator,
                    &tpath,
                    &value_types,
                    &blocks_by_id,
                    &block_params,
                    errors,
                );
            }
            "cond_br" => {
                if !check_keys(
                    terminator,
                    &["kind", "cond", "then", "else"],
                    &tpath,
                    errors,
                ) {
                    continue;
                }
                let bool_type = {
                    let mut map = BTreeMap::new();
                    map.insert("kind".to_string(), Value::String("bool".to_string()));
                    Value::Object(map)
                };
                get_value(
                    terminator.get("cond"),
                    &format!("{}.cond", tpath),
                    Some(&bool_type),
                    &value_types,
                    errors,
                );
                for field in ["then", "else"] {
                    if let Some(edge) = terminator.get(field) {
                        let edge_path = format!("{}.{}", tpath, field);
                        if check_keys(edge, &["target", "args"], &edge_path, errors) {
                            check_edge(
                                edge,
                                &edge_path,
                                &value_types,
                                &blocks_by_id,
                                &block_params,
                                errors,
                            );
                        }
                    } else {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &tpath,
                            format!("missing required field {}", field),
                        );
                    }
                }
            }
            "switch" => {
                if !check_optional_keys(
                    terminator,
                    &["kind", "scrutinee", "arms"],
                    &["default"],
                    &tpath,
                    errors,
                ) {
                    continue;
                }
                let scrutinee_type = get_value(
                    terminator.get("scrutinee"),
                    &format!("{}.scrutinee", tpath),
                    None,
                    &value_types,
                    errors,
                );
                let arms: &[Value] = match terminator
                    .get("arms")
                    .and_then(Value::as_array)
                    .filter(|items| !items.is_empty())
                {
                    Some(items) => items,
                    None => {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.arms", tpath),
                            "expected non-empty array",
                        );
                        continue;
                    }
                };
                let mut seen_variants: BTreeSet<String> = BTreeSet::new();
                let mut seen_values: BTreeSet<String> = BTreeSet::new();
                let mut catch_all = false;
                let mut catch_all_count: usize = 0;
                let mut record_irrefutable_count: usize = 0;
                let enum_decl = scrutinee_type.as_ref().and_then(|scrutinee| {
                    if scrutinee.get("kind").and_then(Value::as_str) == Some("enum") {
                        scrutinee
                            .get("name")
                            .and_then(Value::as_str)
                            .and_then(|name| context.enums_by_name.get(name).copied())
                    } else {
                        None
                    }
                });
                let mut seen_result_option: BTreeSet<String> = BTreeSet::new();
                let mut pending_bindings: Vec<(String, String, String)> = Vec::new();
                for (arm_index, arm) in arms.iter().enumerate() {
                    let apath = format!("{}.arms[{}]", tpath, arm_index);
                    if arm.as_object().is_none() {
                        issue(errors, DiagnosticCode::Tir21, &apath, "expected object");
                        continue;
                    }
                    let pattern_kind = arm.get("pattern_kind").and_then(Value::as_str);
                    let Some(pattern_kind) =
                        pattern_kind.filter(|kind| PATTERN_KINDS.contains(kind))
                    else {
                        issue(
                            errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.pattern_kind", apath),
                            "value is not in the closed set",
                        );
                        continue;
                    };
                    let (expected_keys, optional_arm_keys): (&[&str], &[&str]) = match pattern_kind
                    {
                        "variant" => (
                            &["pattern_kind", "variant", "payload_count", "target", "args"],
                            &["failure_path"],
                        ),
                        "wildcard" => (&["pattern_kind", "target", "args"], &["failure_path"]),
                        "record" => (
                            &["pattern_kind", "record_name", "fields", "target", "args"],
                            &["failure_path"],
                        ),
                        "ok" | "err" | "some" => (
                            &["pattern_kind", "target", "args"],
                            &["binding", "failure_path"],
                        ),
                        "none" => (&["pattern_kind", "target", "args"], &["failure_path"]),
                        _ => (
                            &["pattern_kind", "value", "target", "args"],
                            &["failure_path"],
                        ),
                    };
                    if !check_optional_keys(arm, expected_keys, optional_arm_keys, &apath, errors) {
                        continue;
                    }
                    check_edge(
                        arm,
                        &apath,
                        &value_types,
                        &blocks_by_id,
                        &block_params,
                        errors,
                    );
                    let is_failure_arm = FAILURE_ARM_PATTERN_KINDS.contains(&pattern_kind);
                    if is_failure_arm && !arm.as_object().unwrap().contains_key("failure_path") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.failure_path", apath),
                            format!(
                                "TIR-22 a {} arm requires a failure_path record",
                                pattern_kind
                            ),
                        );
                    }
                    if let Some(failure_path) = arm.get("failure_path") {
                        let fpath = format!("{}.failure_path", apath);
                        if check_optional_keys(
                            failure_path,
                            &["path_id", "category", "exit_kind"],
                            &["node", "conversion_relation_id"],
                            &fpath,
                            errors,
                        ) {
                            let fp_id_value = failure_path.get("path_id");
                            let fp_id = fp_id_value
                                .and_then(Value::as_str)
                                .filter(|id| is_path_id(id));
                            let fp_node = failure_path
                                .get("node")
                                .and_then(Value::as_str)
                                .map(|node| node.to_string());
                            let fp_id_path = format!("{}.path_id", fpath);
                            match fp_id {
                                None => issue(
                                    errors,
                                    DiagnosticCode::Tir21,
                                    &fp_id_path,
                                    "expected p.<segment>.<segment>...",
                                ),
                                Some(fp_id) => {
                                    if let Some(owner) = path_ids.get_mut(fp_id) {
                                        if owner.kind == "node"
                                            && owner.value_id == fp_node
                                            && !owner.paired
                                        {
                                            owner.paired = true;
                                        } else {
                                            issue(
                                                errors,
                                                DiagnosticCode::Tir21,
                                                &fp_id_path,
                                                format!("duplicate path id {}", fp_id),
                                            );
                                        }
                                    } else {
                                        path_ids.insert(
                                            fp_id.to_string(),
                                            PathIdOwner {
                                                kind: "arm",
                                                value_id: fp_node.clone(),
                                                paired: false,
                                            },
                                        );
                                    }
                                }
                            }
                            let category = failure_path.get("category").and_then(Value::as_str);
                            if !category
                                .map(|category| FAILURE_PATH_CATEGORIES.contains(&category))
                                .unwrap_or(false)
                            {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.category", fpath),
                                    "value is not in the closed set",
                                );
                            }
                            let exit_kind = failure_path.get("exit_kind").and_then(Value::as_str);
                            if !exit_kind
                                .map(|kind| FAILURE_PATH_EXIT_KINDS.contains(&kind))
                                .unwrap_or(false)
                            {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir21,
                                    &format!("{}.exit_kind", fpath),
                                    "value is not in the closed set",
                                );
                            }
                            if let Some(node) = failure_path.get("node") {
                                get_value(
                                    Some(node),
                                    &format!("{}.node", fpath),
                                    None,
                                    &value_types,
                                    errors,
                                );
                            }
                            let node_instruction = fp_node
                                .as_deref()
                                .and_then(|node| instructions_by_id.get(node).copied());
                            if is_failure_arm {
                                if !failure_path.as_object().unwrap().contains_key("node") {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.node", fpath),
                                        format!(
                                            "TIR-22 a {} arm failure_path requires the node of its propagate or convert instruction",
                                            pattern_kind
                                        ),
                                    );
                                } else if !node_instruction
                                    .and_then(|instruction| {
                                        instruction.get("kind").and_then(Value::as_str)
                                    })
                                    .map(|kind| kind == "propagate" || kind == "convert")
                                    .unwrap_or(false)
                                {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.node", fpath),
                                        format!(
                                            "TIR-22 a {} arm failure_path node must be a propagate or convert instruction",
                                            pattern_kind
                                        ),
                                    );
                                }
                                if category != Some("result_failure_return") {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.category", fpath),
                                        format!(
                                            "TIR-22 a {} arm failure_path requires result_failure_return",
                                            pattern_kind
                                        ),
                                    );
                                }
                                if exit_kind != Some("return_error") {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.exit_kind", fpath),
                                        format!(
                                            "TIR-22 a {} arm failure_path requires return_error",
                                            pattern_kind
                                        ),
                                    );
                                }
                            }
                            if failure_path
                                .as_object()
                                .unwrap()
                                .contains_key("conversion_relation_id")
                            {
                                check_relation(
                                    failure_path.get("conversion_relation_id"),
                                    &fpath,
                                    context,
                                    errors,
                                );
                            } else if exit_kind == Some("return_error") {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.conversion_relation_id", fpath),
                                    "required for a return_error failure path",
                                );
                            }
                            if let Some(node_instruction) = node_instruction {
                                if matches!(
                                    node_instruction.get("kind").and_then(Value::as_str),
                                    Some("propagate" | "convert")
                                ) {
                                    if fp_id_value.and_then(Value::as_str)
                                        != node_instruction.get("path_id").and_then(Value::as_str)
                                    {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.path_id", fpath),
                                            format!(
                                                "must equal the path_id of its propagate/convert node {:?}",
                                                fp_node
                                            ),
                                        );
                                    }
                                    if failure_path
                                        .get("conversion_relation_id")
                                        .and_then(Value::as_str)
                                        != node_instruction
                                            .get("conversion_relation_id")
                                            .and_then(Value::as_str)
                                    {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.conversion_relation_id", fpath),
                                            format!(
                                                "must equal the conversion_relation_id of its propagate/convert node {:?}",
                                                fp_node
                                            ),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    match pattern_kind {
                        "variant" => {
                            let Some(scrutinee_type) = scrutinee_type.as_ref() else {
                                continue;
                            };
                            let Some(enum_decl) = enum_decl else {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.variant", apath),
                                    "variant pattern requires an enum scrutinee",
                                );
                                continue;
                            };
                            let _ = scrutinee_type;
                            let variant_name = arm.get("variant").and_then(Value::as_str);
                            let Some(variant_name) = variant_name.filter(|name| is_ident(name))
                            else {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.variant", apath),
                                    "expected identifier",
                                );
                                continue;
                            };
                            let Some(variant) = find_variant(enum_decl, Some(variant_name)) else {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.variant", apath),
                                    format!("unresolved variant {:?}", variant_name),
                                );
                                continue;
                            };
                            if !seen_variants.insert(variant_name.to_string()) {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.variant", apath),
                                    format!("duplicate arm for variant {}", variant_name),
                                );
                            }
                            let payload_count = arm.get("payload_count").and_then(Value::as_i64);
                            let arity = variant
                                .get("payload")
                                .and_then(Value::as_array)
                                .map(|items| items.len())
                                .unwrap_or(0);
                            match payload_count {
                                Some(count) if count >= 0 => {
                                    if count as usize != arity {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.payload_count", apath),
                                            "does not match variant payload arity",
                                        );
                                    }
                                }
                                _ => issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.payload_count", apath),
                                    "expected non-negative integer",
                                ),
                            }
                        }
                        "ok" | "err" | "some" | "none" => {
                            if pattern_kind != "none"
                                && arm.as_object().unwrap().contains_key("binding")
                            {
                                match arm.get("binding").and_then(Value::as_str) {
                                    Some(binding) if is_ident(binding) => pending_bindings.push((
                                        binding.to_string(),
                                        pattern_kind.to_string(),
                                        apath.clone(),
                                    )),
                                    _ => issue(
                                        errors,
                                        DiagnosticCode::Tir21,
                                        &format!("{}.binding", apath),
                                        "expected identifier",
                                    ),
                                }
                            }
                            if let Some(scrutinee_type) = scrutinee_type.as_ref() {
                                let required_kind = if pattern_kind == "ok" || pattern_kind == "err"
                                {
                                    "result"
                                } else {
                                    "option"
                                };
                                if scrutinee_type.get("kind").and_then(Value::as_str)
                                    != Some(required_kind)
                                {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &apath,
                                        format!(
                                            "TIR-22 {} pattern requires a {} scrutinee",
                                            pattern_kind, required_kind
                                        ),
                                    );
                                }
                            }
                            if !seen_result_option.insert(pattern_kind.to_string()) {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.pattern_kind", apath),
                                    format!("duplicate arm for {}", pattern_kind),
                                );
                            }
                        }
                        "int" => {
                            let Some(scrutinee_type) = scrutinee_type.as_ref() else {
                                continue;
                            };
                            if scrutinee_type.get("kind").and_then(Value::as_str) != Some("i64") {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &apath,
                                    "int pattern requires an i64 scrutinee",
                                );
                            }
                            match arm.get("value").and_then(Value::as_i64) {
                                Some(value) => {
                                    if !seen_values.insert(format!("int:{}", value)) {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.value", apath),
                                            "duplicate int arm",
                                        );
                                    }
                                }
                                None => issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.value", apath),
                                    "expected i64 integer",
                                ),
                            }
                        }
                        "text" => {
                            let Some(scrutinee_type) = scrutinee_type.as_ref() else {
                                continue;
                            };
                            if scrutinee_type.get("kind").and_then(Value::as_str) != Some("text") {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &apath,
                                    "text pattern requires a text scrutinee",
                                );
                            }
                            match arm.get("value").and_then(Value::as_str) {
                                Some(value) => {
                                    if !seen_values.insert(format!("text:{}", value)) {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.value", apath),
                                            "duplicate text arm",
                                        );
                                    }
                                }
                                None => issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.value", apath),
                                    "expected text string",
                                ),
                            }
                        }
                        "bool" => {
                            let Some(scrutinee_type) = scrutinee_type.as_ref() else {
                                continue;
                            };
                            if scrutinee_type.get("kind").and_then(Value::as_str) != Some("bool") {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &apath,
                                    "bool pattern requires a bool scrutinee",
                                );
                            }
                            match arm.get("value").and_then(Value::as_bool) {
                                Some(value) => {
                                    if !seen_values.insert(format!("bool:{}", value)) {
                                        issue(
                                            errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.value", apath),
                                            "duplicate bool arm",
                                        );
                                    }
                                }
                                None => issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.value", apath),
                                    "expected bool",
                                ),
                            }
                        }
                        "ident" => {
                            if !arm
                                .get("value")
                                .and_then(Value::as_str)
                                .map(is_ident)
                                .unwrap_or(false)
                            {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.value", apath),
                                    "expected identifier",
                                );
                            }
                            if catch_all_count >= 1 {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &apath,
                                    "at most one catch-all wildcard/ident arm is allowed",
                                );
                            }
                            catch_all_count += 1;
                            catch_all = true;
                        }
                        "record" => {
                            let record_name = arm.get("record_name").and_then(Value::as_str);
                            if !record_name.map(is_ident).unwrap_or(false) {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.record_name", apath),
                                    "expected identifier",
                                );
                            } else if let Some(name) = record_name {
                                if !context.records_by_name.contains_key(name) {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.record_name", apath),
                                        format!("unresolved record declaration {:?}", name),
                                    );
                                }
                            }
                            let mut scrutinee_record: Option<&Value> = None;
                            if let Some(scrutinee_type) = scrutinee_type.as_ref() {
                                if scrutinee_type.get("kind").and_then(Value::as_str)
                                    != Some("record")
                                {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &apath,
                                        "record pattern requires a record scrutinee",
                                    );
                                } else {
                                    scrutinee_record = Some(scrutinee_type);
                                }
                            }
                            let mut record_irrefutable = true;
                            match arm.get("fields").and_then(Value::as_array) {
                                Some(arm_fields) if !arm_fields.is_empty() => {
                                    let mut seen_fields = BTreeSet::new();
                                    for (field_index, field) in arm_fields.iter().enumerate() {
                                        let fpath = format!("{}.fields[{}]", apath, field_index);
                                        if !check_keys(field, &["name", "pattern"], &fpath, errors)
                                        {
                                            record_irrefutable = false;
                                            continue;
                                        }
                                        let field_name = field.get("name").and_then(Value::as_str);
                                        let Some(field_name) =
                                            field_name.filter(|name| is_ident(name))
                                        else {
                                            issue(
                                                errors,
                                                DiagnosticCode::Tir21,
                                                &format!("{}.name", fpath),
                                                "expected identifier",
                                            );
                                            record_irrefutable = false;
                                            continue;
                                        };
                                        if !seen_fields.insert(field_name.to_string()) {
                                            issue(
                                                errors,
                                                DiagnosticCode::Tir21,
                                                &format!("{}.name", fpath),
                                                format!("duplicate field pattern {}", field_name),
                                            );
                                            record_irrefutable = false;
                                            continue;
                                        }
                                        let mut field_type: Option<Value> = None;
                                        if let Some(record) = scrutinee_record {
                                            let matched = record
                                                .get("fields")
                                                .and_then(Value::as_array)
                                                .and_then(|fields| {
                                                    fields.iter().find(|candidate| {
                                                        candidate
                                                            .get("name")
                                                            .and_then(Value::as_str)
                                                            == Some(field_name)
                                                    })
                                                });
                                            match matched
                                                .and_then(|candidate| candidate.get("type"))
                                            {
                                                Some(t) => field_type = Some(t.clone()),
                                                None => issue(
                                                    errors,
                                                    DiagnosticCode::Tir22,
                                                    &format!("{}.name", fpath),
                                                    format!(
                                                        "field {:?} does not exist in the scrutinee record type",
                                                        field_name
                                                    ),
                                                ),
                                            }
                                        }
                                        let sub = validate_pattern(
                                            field.get("pattern").unwrap_or(&Value::Null),
                                            field_type.as_ref(),
                                            &format!("{}.pattern", fpath),
                                            errors,
                                            &context.records_by_name,
                                            &context.enums_by_name,
                                        );
                                        if sub != Some(true) {
                                            record_irrefutable = false;
                                        }
                                    }
                                }
                                _ => {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir21,
                                        &format!("{}.fields", apath),
                                        "expected non-empty array",
                                    );
                                    record_irrefutable = false;
                                }
                            }
                            if record_irrefutable {
                                record_irrefutable_count += 1;
                                if record_irrefutable_count > 1 {
                                    issue(
                                        errors,
                                        DiagnosticCode::Tir22,
                                        &apath,
                                        "at most one irrefutable record arm is allowed",
                                    );
                                }
                                catch_all = true;
                            }
                        }
                        _ => {
                            if catch_all_count >= 1 {
                                issue(
                                    errors,
                                    DiagnosticCode::Tir22,
                                    &apath,
                                    "at most one catch-all wildcard/ident arm is allowed",
                                );
                            }
                            catch_all_count += 1;
                            catch_all = true;
                        }
                    }
                }
                for (binding, payload_case, bpath) in &pending_bindings {
                    if !named_payloads.contains(&(binding.clone(), payload_case.clone())) {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.binding", bpath),
                            format!(
                                "TIR-22 no payload instruction carries the binding name {:?} for case {}",
                                binding, payload_case
                            ),
                        );
                    }
                }
                let has_default = terminator.as_object().unwrap().contains_key("default");
                if has_default {
                    if let Some(edge) = terminator.get("default") {
                        let edge_path = format!("{}.default", tpath);
                        if check_keys(edge, &["target", "args"], &edge_path, errors) {
                            check_edge(
                                edge,
                                &edge_path,
                                &value_types,
                                &blocks_by_id,
                                &block_params,
                                errors,
                            );
                        }
                    }
                    if catch_all {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.default", tpath),
                            "default must be absent when a catch-all arm is present",
                        );
                    }
                }
                let mut exhaustive = false;
                if let Some(scrutinee_type) = scrutinee_type.as_ref() {
                    match scrutinee_type.get("kind").and_then(Value::as_str) {
                        Some("enum") => {
                            if let Some(enum_decl) = enum_decl {
                                let all_variants: BTreeSet<String> = enum_decl
                                    .get("variants")
                                    .and_then(Value::as_array)
                                    .map(|variants| {
                                        variants
                                            .iter()
                                            .filter_map(|variant| {
                                                variant
                                                    .get("name")
                                                    .and_then(Value::as_str)
                                                    .map(|name| name.to_string())
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                exhaustive =
                                    !all_variants.is_empty() && seen_variants == all_variants;
                            }
                        }
                        Some("bool") => {
                            exhaustive = seen_values.contains("bool:true")
                                && seen_values.contains("bool:false");
                        }
                        Some("result") => {
                            exhaustive = seen_result_option.contains("ok")
                                && seen_result_option.contains("err");
                        }
                        Some("option") => {
                            exhaustive = seen_result_option.contains("some")
                                && seen_result_option.contains("none");
                        }
                        _ => {
                            if catch_all {
                                exhaustive = true;
                            }
                        }
                    }
                }
                if catch_all {
                    exhaustive = true;
                }
                if exhaustive && has_default {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.default", tpath),
                        "default must be absent when the match is exhaustive",
                    );
                }
                if !exhaustive && !has_default {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.default", tpath),
                        "default is required when the match is not exhaustive",
                    );
                }
            }
            _ => {
                check_keys(terminator, &["kind"], &tpath, errors);
            }
        }
    }

    let coverage_markers = function
        .get("coverage")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if function_low_level {
        for field in ["effects", "capabilities", "regions"] {
            if coverage_markers.get(field).and_then(Value::as_str) != Some("incomplete") {
                issue(
                    errors,
                    DiagnosticCode::Tir20,
                    &format!("{}.coverage.{}", path, field),
                    "a low_level function requires the incomplete coverage marker",
                );
            }
        }
    }
    if has_dispatch {
        for field in ["effects", "capabilities"] {
            if coverage_markers.get(field).and_then(Value::as_str) != Some("incomplete") {
                issue(
                    errors,
                    DiagnosticCode::Tir20,
                    &format!("{}.coverage.{}", path, field),
                    "a function with an indirect dispatch call requires the incomplete coverage marker",
                );
            }
        }
    }
}

fn validate_pattern(
    pattern: &Value,
    expected_type: Option<&Value>,
    path: &str,
    errors: &mut Vec<ValidationError>,
    records: &BTreeMap<String, &Value>,
    enums_by_name: &BTreeMap<String, &Value>,
) -> Option<bool> {
    let Some(map) = pattern.as_object() else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            "pattern must be an object",
        );
        return None;
    };
    let kind = map.get("kind").and_then(Value::as_str);
    let Some(kind) = kind.filter(|kind| NESTED_PATTERN_KINDS.contains(kind)) else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            &format!("{}.kind", path),
            format!("nested pattern kind {:?} is not in the closed set", kind),
        );
        return None;
    };
    match kind {
        "wildcard" => {
            if !check_keys(pattern, &["kind"], path, errors) {
                return None;
            }
            Some(true)
        }
        "ident" => {
            if !check_keys(pattern, &["kind", "name"], path, errors) {
                return None;
            }
            if !map
                .get("name")
                .and_then(Value::as_str)
                .map(is_ident)
                .unwrap_or(false)
            {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.name", path),
                    "expected identifier",
                );
                return None;
            }
            Some(true)
        }
        "int" | "text" | "bool" => {
            if !check_keys(pattern, &["kind", "value"], path, errors) {
                return None;
            }
            let value = map.get("value");
            if kind == "int" {
                if !matches!(value, Some(Value::Int(_))) {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.value", path),
                        "expected i64 integer",
                    );
                }
                if let Some(expected) = expected_type {
                    if expected.get("kind").and_then(Value::as_str) != Some("i64") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            path,
                            "int pattern requires an i64 value type",
                        );
                    }
                }
            } else if kind == "text" {
                if !matches!(value, Some(Value::String(_))) {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.value", path),
                        "expected text string",
                    );
                }
                if let Some(expected) = expected_type {
                    if expected.get("kind").and_then(Value::as_str) != Some("text") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            path,
                            "text pattern requires a text value type",
                        );
                    }
                }
            } else {
                if !matches!(value, Some(Value::Bool(_))) {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.value", path),
                        "expected bool",
                    );
                }
                if let Some(expected) = expected_type {
                    if expected.get("kind").and_then(Value::as_str) != Some("bool") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            path,
                            "bool pattern requires a bool value type",
                        );
                    }
                }
            }
            Some(false)
        }
        "ok" | "err" | "some" | "none" => {
            if kind == "none" {
                if !check_keys(pattern, &["kind"], path, errors) {
                    return None;
                }
                if let Some(expected) = expected_type {
                    if expected.get("kind").and_then(Value::as_str) != Some("option") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            path,
                            "TIR-22 none pattern requires an option value type",
                        );
                    }
                }
                return Some(false);
            }
            if !check_keys(pattern, &["kind", "payload"], path, errors) {
                return None;
            }
            let payload_type = match expected_type {
                None => None,
                Some(expected) if kind == "ok" || kind == "err" => {
                    if expected.get("kind").and_then(Value::as_str) != Some("result") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            path,
                            format!("TIR-22 {} pattern requires a result value type", kind),
                        );
                        None
                    } else {
                        expected
                            .get(if kind == "ok" { "ok" } else { "error" })
                            .cloned()
                    }
                }
                Some(expected) => {
                    if expected.get("kind").and_then(Value::as_str) != Some("option") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            path,
                            "TIR-22 some pattern requires an option value type",
                        );
                        None
                    } else {
                        expected.get("element").cloned()
                    }
                }
            };
            validate_pattern(
                map.get("payload").unwrap_or(&Value::Null),
                payload_type.as_ref(),
                &format!("{}.payload", path),
                errors,
                records,
                enums_by_name,
            );
            Some(false)
        }
        "variant" => {
            if !check_keys(
                pattern,
                &["kind", "variant", "payload_count", "payload"],
                path,
                errors,
            ) {
                return None;
            }
            let variant_name = map.get("variant").and_then(Value::as_str);
            let Some(variant_name) = variant_name.filter(|name| is_ident(name)) else {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.variant", path),
                    "expected identifier",
                );
                return None;
            };
            let payload_count = map.get("payload_count").and_then(Value::as_i64);
            if payload_count.map(|count| count < 0).unwrap_or(true) {
                issue(
                    errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.payload_count", path),
                    "expected non-negative integer",
                );
            }
            let payload: &[Value] = match map.get("payload").and_then(Value::as_array) {
                Some(items) => items,
                None => {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.payload", path),
                        "expected array",
                    );
                    &[]
                }
            };
            if let Some(expected) = expected_type {
                if expected.get("kind").and_then(Value::as_str) != Some("enum") {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        path,
                        "variant pattern requires an enum value type",
                    );
                    return Some(false);
                }
                let enum_name = expected.get("name").and_then(Value::as_str);
                let decl = enum_name.and_then(|name| enums_by_name.get(name));
                let Some(decl) = decl else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        path,
                        format!("unresolved enum {:?}", enum_name),
                    );
                    return Some(false);
                };
                let Some(variant) = find_variant(decl, Some(variant_name)) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.variant", path),
                        format!("unresolved variant {:?}", variant_name),
                    );
                    return Some(false);
                };
                let variant_payload: Vec<Value> = variant
                    .get("payload")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if let Some(count) = payload_count {
                    if count != variant_payload.len() as i64 {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.payload_count", path),
                            "does not match variant payload arity",
                        );
                    }
                }
                if payload.len() != variant_payload.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.payload", path),
                        "count does not match variant payload",
                    );
                }
                let generic_names = enum_generic_names(decl);
                let type_args = expected
                    .get("args")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if generic_names.len() != type_args.len() {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        path,
                        "enum type argument count does not match enum generic parameters",
                    );
                } else {
                    let mut mapping = BTreeMap::new();
                    for (name, arg) in generic_names.iter().zip(type_args.iter()) {
                        mapping.insert(name.clone(), arg.clone());
                    }
                    for (index, item) in payload.iter().enumerate() {
                        let item_type = variant_payload
                            .get(index)
                            .map(|item_type| substitute_type(item_type, &mapping));
                        validate_pattern(
                            item,
                            item_type.as_ref(),
                            &format!("{}.payload[{}]", path, index),
                            errors,
                            records,
                            enums_by_name,
                        );
                    }
                }
            }
            Some(false)
        }
        _ => {
            if !check_keys(pattern, &["kind", "record_name", "fields"], path, errors) {
                return None;
            }
            let record_name = map.get("record_name").and_then(Value::as_str);
            if !record_name.map(is_ident).unwrap_or(false) {
                issue(
                    errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.record_name", path),
                    "expected identifier",
                );
            } else if let Some(name) = record_name {
                if !records.contains_key(name) {
                    issue(
                        errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.record_name", path),
                        format!("unresolved record declaration {:?}", name),
                    );
                }
            }
            let fields: &[Value] = match map.get("fields").and_then(Value::as_array) {
                Some(items) if !items.is_empty() => items,
                _ => {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.fields", path),
                        "expected non-empty array",
                    );
                    return None;
                }
            };
            let mut irrefutable = true;
            let mut seen = BTreeSet::new();
            for (index, field) in fields.iter().enumerate() {
                let fpath = format!("{}.fields[{}]", path, index);
                if !check_keys(field, &["name", "pattern"], &fpath, errors) {
                    irrefutable = false;
                    continue;
                }
                let field_name = field.get("name").and_then(Value::as_str);
                let Some(field_name) = field_name.filter(|name| is_ident(name)) else {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", fpath),
                        "expected identifier",
                    );
                    irrefutable = false;
                    continue;
                };
                if !seen.insert(field_name.to_string()) {
                    issue(
                        errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.name", fpath),
                        format!("duplicate field pattern {}", field_name),
                    );
                    irrefutable = false;
                    continue;
                }
                let mut field_type: Option<Value> = None;
                if let Some(expected) = expected_type {
                    if expected.get("kind").and_then(Value::as_str) != Some("record") {
                        issue(
                            errors,
                            DiagnosticCode::Tir22,
                            path,
                            "record pattern requires a record value type",
                        );
                    } else {
                        let matched =
                            expected
                                .get("fields")
                                .and_then(Value::as_array)
                                .and_then(|fields| {
                                    fields.iter().find(|candidate| {
                                        candidate.get("name").and_then(Value::as_str)
                                            == Some(field_name)
                                    })
                                });
                        match matched.and_then(|candidate| candidate.get("type")) {
                            Some(t) => field_type = Some(t.clone()),
                            None => issue(
                                errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.name", fpath),
                                format!(
                                    "field {:?} does not exist in the record value type",
                                    field_name
                                ),
                            ),
                        }
                    }
                }
                let sub = validate_pattern(
                    field.get("pattern").unwrap_or(&Value::Null),
                    field_type.as_ref(),
                    &format!("{}.pattern", fpath),
                    errors,
                    records,
                    enums_by_name,
                );
                if sub != Some(true) {
                    irrefutable = false;
                }
            }
            Some(irrefutable)
        }
    }
}

fn enum_generic_names(decl: &Value) -> Vec<String> {
    decl.get("generic_params")
        .and_then(Value::as_array)
        .map(|params| {
            params
                .iter()
                .filter_map(|param| {
                    param
                        .get("name")
                        .and_then(Value::as_str)
                        .map(|name| name.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

fn find_variant<'a>(decl: &'a Value, variant_name: Option<&str>) -> Option<&'a Value> {
    let variant_name = variant_name?;
    decl.get("variants")
        .and_then(Value::as_array)?
        .iter()
        .find(|variant| variant.get("name").and_then(Value::as_str) == Some(variant_name))
}

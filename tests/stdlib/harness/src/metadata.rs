//! Object module metadata extraction, re-derivation checks and nm assertions.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use themis_tir::{canonical_json, parse_json_strict, sha256_hex, Value};

use crate::escape;
use crate::Check;

const META_PREFIX: &[u8] = b"{\"abi_profile_version\":";

#[derive(Debug, Clone)]
pub struct ExportInfo {
    pub export_name: String,
    pub kind: String,
    pub native_symbol: String,
    pub visibility: String,
    pub signature_result_kind: Option<String>,
    pub signature_params_len: Option<usize>,
    pub signature_param_kinds: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ModuleMeta {
    pub bytes: Vec<u8>,
    pub value: Value,
    pub module_id: String,
    pub generation_id: String,
    pub exports: Vec<ExportInfo>,
}

#[derive(Debug)]
pub struct MetaCheck {
    pub checks: Vec<Check>,
    pub meta: Option<ModuleMeta>,
    pub data: Value,
}

fn find_sub(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len())
        .find(|&index| &haystack[index..index + needle.len()] == needle)
}

fn bracket_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, &byte) in bytes[start..].iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(start + offset + 1);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn extract_module_meta(object_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut from = 0usize;
    let mut parse_errors: Vec<String> = Vec::new();
    while let Some(pos) = find_sub(&object_bytes[from..], META_PREFIX) {
        let start = from + pos;
        let Some(end) = bracket_end(object_bytes, start) else {
            parse_errors.push("unterminated embedded JSON object".to_string());
            from = start + 1;
            continue;
        };
        let slice = &object_bytes[start..end];
        match parse_json_strict(slice) {
            Ok(value) => {
                if value.get("record_kind").and_then(Value::as_str) == Some("module_meta") {
                    return Ok(slice.to_vec());
                }
            }
            Err(error) => parse_errors.push(format!("{}", error)),
        }
        from = start + 1;
    }
    if parse_errors.is_empty() {
        Err("themis.module_meta.v1 record not found in object".to_string())
    } else {
        Err(format!(
            "themis.module_meta.v1 record not found or unparsable: {}",
            parse_errors.join("; ")
        ))
    }
}

pub fn nm_m_object(path: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("/usr/bin/nm")
        .arg("-m")
        .arg(path)
        .output()
        .map_err(|error| format!("cannot run nm: {}", error))?;
    if !output.status.success() {
        return Err(format!(
            "nm failed on {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.to_string())
        .collect())
}

fn str_field<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value.get(field).and_then(Value::as_str)
}

fn without_meta_sha(value: &Value) -> Option<Value> {
    let mut map = value.as_object()?.clone();
    map.remove("meta_sha256");
    Some(Value::Object(map))
}

fn check_meta_fields(value: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let expect_str =
        |field: &str, expected: &str, errors: &mut Vec<String>| match str_field(value, field) {
            Some(actual) if actual == expected => {}
            Some(actual) => errors.push(format!(
                "{} is `{}`, expected `{}`",
                field, actual, expected
            )),
            None => errors.push(format!("{} missing or not a string", field)),
        };
    expect_str("schema_version", "1.0", &mut errors);
    expect_str("record_kind", "module_meta", &mut errors);
    expect_str("abi_profile_version", "0.0.1", &mut errors);
    for field in ["module_id", "generation_id"] {
        match str_field(value, field) {
            Some(text) if !text.is_empty() => {}
            Some(_) => errors.push(format!("{} must not be empty", field)),
            None => errors.push(format!("{} missing or not a string", field)),
        }
    }
    for field in [
        "module_name",
        "tir_schema_version",
        "span_table_sha256",
        "provenance_symbol",
        "meta_sha256",
    ] {
        match str_field(value, field) {
            Some(_) => {}
            None => errors.push(format!("{} missing or not a string", field)),
        }
    }
    match value.get("tir_hash") {
        Some(Value::Object(_)) => {}
        _ => errors.push("tir_hash missing or not an object".to_string()),
    }
    match value.get("export_table") {
        Some(Value::Object(table)) => {
            if table
                .get("schema_version")
                .and_then(Value::as_str)
                .is_none()
            {
                errors.push("export_table.schema_version missing or not a string".to_string());
            }
            if table.get("exports").and_then(Value::as_array).is_none() {
                errors.push("export_table.exports missing or not an array".to_string());
            }
        }
        _ => errors.push("export_table missing or not an object".to_string()),
    }
    for field in [
        "symbol_bindings",
        "dispatch_slots",
        "entry_grants",
        "runtime_checks",
    ] {
        if value.get(field).and_then(Value::as_array).is_none() {
            errors.push(format!("{} missing or not an array", field));
        }
    }
    if value
        .get("provenance_len")
        .and_then(Value::as_i64)
        .is_none()
    {
        errors.push("provenance_len missing or not an integer".to_string());
    }
    errors
}

fn check_export_symbols(
    module_id: &str,
    exports_value: &[Value],
) -> (Vec<String>, Vec<ExportInfo>) {
    let mut errors = Vec::new();
    let mut infos = Vec::new();
    for (index, export) in exports_value.iter().enumerate() {
        let export_name = str_field(export, "export_name");
        let kind = str_field(export, "kind");
        let native_symbol = str_field(export, "native_symbol");
        let visibility = str_field(export, "visibility");
        let label = format!("export_table.exports[{}]", index);
        let Some(export_name) = export_name else {
            errors.push(format!("{}: export_name missing or not a string", label));
            continue;
        };
        let Some(kind) = kind else {
            errors.push(format!("{}: kind missing or not a string", label));
            continue;
        };
        if export_name == "themis_main" {
            errors.push("themis_main must not be present in a library object".to_string());
        }
        let Some(native_symbol) = native_symbol else {
            errors.push(format!("{}: native_symbol missing or not a string", label));
            continue;
        };
        let Some(visibility) = visibility else {
            errors.push(format!("{}: visibility missing or not a string", label));
            continue;
        };
        match escape::export_symbol(module_id, export_name, kind) {
            Ok(derived) => {
                if native_symbol != derived {
                    errors.push(format!(
                        "{}: native_symbol `{}` does not equal derived `{}`",
                        label, native_symbol, derived
                    ));
                }
            }
            Err(error) => errors.push(format!("{}: export symbol error: {}", label, error)),
        }
        match escape::export_visibility(kind) {
            Ok(derived_visibility) => {
                if visibility != derived_visibility {
                    errors.push(format!(
                        "{}: visibility `{}` does not equal derived `{}`",
                        label, visibility, derived_visibility
                    ));
                }
            }
            Err(error) => errors.push(format!("{}: export visibility error: {}", label, error)),
        }
        let signature = export.get("signature");
        let signature_result_kind = signature
            .and_then(|sig| sig.get("result"))
            .and_then(|result| str_field(result, "kind"))
            .map(|kind| kind.to_string());
        let signature_params_len = signature
            .and_then(|sig| sig.get("params"))
            .and_then(Value::as_array)
            .map(Vec::len);
        let signature_param_kinds = signature
            .and_then(|sig| sig.get("params"))
            .and_then(Value::as_array)
            .map(|params| {
                params
                    .iter()
                    .map(|param| str_field(param, "kind").unwrap_or("").to_string())
                    .collect()
            })
            .unwrap_or_default();
        infos.push(ExportInfo {
            export_name: export_name.to_string(),
            kind: kind.to_string(),
            native_symbol: native_symbol.to_string(),
            visibility: visibility.to_string(),
            signature_result_kind,
            signature_params_len,
            signature_param_kinds,
        });
    }
    (errors, infos)
}

fn check_dispatch_slots(module_id: &str, value: &Value, exports: &[ExportInfo]) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(slots) = value.get("dispatch_slots").and_then(Value::as_array) else {
        return vec!["dispatch_slots missing or not an array".to_string()];
    };
    let mut expected_names: Vec<String> = exports
        .iter()
        .filter(|export| export.kind == "fn")
        .map(|export| export.export_name.clone())
        .collect();
    expected_names.sort();
    let mut actual_names = Vec::new();
    for (index, slot) in slots.iter().enumerate() {
        let label = format!("dispatch_slots[{}]", index);
        let Some(export_name) = str_field(slot, "export_name") else {
            errors.push(format!("{}: export_name missing", label));
            continue;
        };
        actual_names.push(export_name.to_string());
        let Some(slot_symbol) = str_field(slot, "slot_symbol") else {
            errors.push(format!("{}: slot_symbol missing", label));
            continue;
        };
        let Some(target_symbol) = str_field(slot, "target_symbol") else {
            errors.push(format!("{}: target_symbol missing", label));
            continue;
        };
        match escape::slot_symbol(module_id, export_name) {
            Ok(derived) => {
                if slot_symbol != derived {
                    errors.push(format!(
                        "{}: slot_symbol `{}` does not equal derived `{}`",
                        label, slot_symbol, derived
                    ));
                }
            }
            Err(error) => errors.push(format!("{}: slot_symbol error: {}", label, error)),
        }
        match escape::export_symbol(module_id, export_name, "fn") {
            Ok(derived) => {
                if target_symbol != derived {
                    errors.push(format!(
                        "{}: target_symbol `{}` does not equal derived `{}`",
                        label, target_symbol, derived
                    ));
                }
            }
            Err(error) => errors.push(format!("{}: target_symbol error: {}", label, error)),
        }
    }
    if actual_names != expected_names {
        errors.push(format!(
            "dispatch_slots export names {:?} do not equal sorted fn exports {:?}",
            actual_names, expected_names
        ));
    }
    errors
}

fn check_symbol_bindings(module_id: &str, value: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(bindings) = value.get("symbol_bindings").and_then(Value::as_array) else {
        return vec!["symbol_bindings missing or not an array".to_string()];
    };
    let mut ids: Vec<String> = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        let label = format!("symbol_bindings[{}]", index);
        let Some(symbol_id) = str_field(binding, "symbol_id") else {
            errors.push(format!("{}: symbol_id missing", label));
            continue;
        };
        let Some(display_name) = str_field(binding, "display_name") else {
            errors.push(format!("{}: display_name missing", label));
            continue;
        };
        let Some(native_symbol) = str_field(binding, "native_symbol") else {
            errors.push(format!("{}: native_symbol missing", label));
            continue;
        };
        let Some(kind) = str_field(binding, "binding") else {
            errors.push(format!("{}: binding missing", label));
            continue;
        };
        ids.push(symbol_id.to_string());
        let derived = match kind {
            "global" => escape::public_fn_symbol(module_id, display_name),
            "local" => escape::private_fn_symbol(module_id, symbol_id),
            other => {
                errors.push(format!("{}: unsupported binding `{}`", label, other));
                continue;
            }
        };
        match derived {
            Ok(derived) => {
                if native_symbol != derived {
                    errors.push(format!(
                        "{}: native_symbol `{}` does not equal derived `{}`",
                        label, native_symbol, derived
                    ));
                }
            }
            Err(error) => errors.push(format!("{}: symbol error: {}", label, error)),
        }
    }
    let mut sorted = ids.clone();
    sorted.sort();
    if ids != sorted {
        errors.push("symbol_bindings is not sorted by symbol_id".to_string());
    }
    errors
}

fn nm_checks(module_id: &str, value: &Value, nm_lines: &[String]) -> Vec<Check> {
    let mut checks = Vec::new();
    match escape::meta_symbol(module_id) {
        Ok(meta_symbol) => {
            let found = nm_lines
                .iter()
                .any(|line| line.contains(&meta_symbol) && line.contains("non-external"));
            checks.push(Check::new(
                "nm_meta_symbol",
                found,
                if found {
                    format!("non-external symbol {} present", meta_symbol)
                } else {
                    format!("non-external symbol {} missing from nm output", meta_symbol)
                },
            ));
        }
        Err(error) => checks.push(Check::new(
            "nm_meta_symbol",
            false,
            format!("cannot derive meta symbol: {}", error),
        )),
    }

    let mut export_errors = Vec::new();
    if let Some(exports) = value
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
    {
        for export in exports {
            let Some(visibility) = str_field(export, "visibility") else {
                continue;
            };
            if visibility != "global" {
                continue;
            }
            let Some(native_symbol) = str_field(export, "native_symbol") else {
                continue;
            };
            let kind = str_field(export, "kind").unwrap_or("");
            let section = match kind {
                "fn" => "(__TEXT,__text)",
                "const" => "(__TEXT,__const)",
                _ => {
                    export_errors.push(format!(
                        "export `{}`: unsupported global kind {}",
                        native_symbol, kind
                    ));
                    continue;
                }
            };
            let needle = format!(" _{}", native_symbol);
            let found = nm_lines.iter().any(|line| {
                line.contains(&needle)
                    && line.contains("external")
                    && !line.contains("non-external")
                    && line.contains(section)
            });
            if !found {
                export_errors.push(format!(
                    "export `{}` missing external {} line in nm output",
                    native_symbol, section
                ));
            }
        }
    }
    checks.push(Check::new(
        "nm_exports",
        export_errors.is_empty(),
        if export_errors.is_empty() {
            "all global exports present in nm".to_string()
        } else {
            export_errors.join("; ")
        },
    ));

    let mut slot_errors = Vec::new();
    if let Some(slots) = value.get("dispatch_slots").and_then(Value::as_array) {
        for slot in slots {
            let Some(slot_symbol) = str_field(slot, "slot_symbol") else {
                continue;
            };
            let needle = format!(" _{}", slot_symbol);
            let found = nm_lines.iter().any(|line| {
                line.contains(&needle)
                    && line.contains("external")
                    && !line.contains("non-external")
                    && line.contains("(__DATA,__data)")
            });
            if !found {
                slot_errors.push(format!(
                    "dispatch slot `{}` missing external (__DATA,__data) line in nm output",
                    slot_symbol
                ));
            }
        }
    }
    checks.push(Check::new(
        "nm_dispatch_slots",
        slot_errors.is_empty(),
        if slot_errors.is_empty() {
            "all dispatch slots present in nm".to_string()
        } else {
            slot_errors.join("; ")
        },
    ));

    let mut local_errors = Vec::new();
    if let Some(bindings) = value.get("symbol_bindings").and_then(Value::as_array) {
        for binding in bindings {
            if str_field(binding, "binding") != Some("local") {
                continue;
            }
            let Some(native_symbol) = str_field(binding, "native_symbol") else {
                continue;
            };
            let found = nm_lines
                .iter()
                .any(|line| line.contains(native_symbol) && line.contains("non-external"));
            if !found {
                local_errors.push(format!(
                    "local binding `{}` missing non-external line in nm output",
                    native_symbol
                ));
            }
        }
    }
    checks.push(Check::new(
        "nm_local_symbols",
        local_errors.is_empty(),
        if local_errors.is_empty() {
            "all local symbol bindings present in nm".to_string()
        } else {
            local_errors.join("; ")
        },
    ));
    checks
}

fn data_value(meta: &ModuleMeta, nm_meta_symbol_present: bool) -> Value {
    let mut map = BTreeMap::new();
    let module_name = meta
        .value
        .get("module_name")
        .and_then(Value::as_str)
        .unwrap_or("");
    map.insert(
        "module_id".to_string(),
        Value::String(meta.module_id.clone()),
    );
    map.insert(
        "generation_id".to_string(),
        Value::String(meta.generation_id.clone()),
    );
    map.insert(
        "module_name".to_string(),
        Value::String(module_name.to_string()),
    );
    let exports: Vec<Value> = meta
        .exports
        .iter()
        .map(|export| {
            let mut item = BTreeMap::new();
            item.insert(
                "export_name".to_string(),
                Value::String(export.export_name.clone()),
            );
            item.insert(
                "native_symbol".to_string(),
                Value::String(export.native_symbol.clone()),
            );
            item.insert(
                "visibility".to_string(),
                Value::String(export.visibility.clone()),
            );
            item.insert("kind".to_string(), Value::String(export.kind.clone()));
            Value::Object(item)
        })
        .collect();
    map.insert("exports".to_string(), Value::Array(exports));
    map.insert(
        "meta_sha256".to_string(),
        Value::String(
            str_field(&meta.value, "meta_sha256")
                .unwrap_or("")
                .to_string(),
        ),
    );
    map.insert(
        "record_sha256".to_string(),
        Value::String(sha256_hex(&meta.bytes)),
    );
    map.insert(
        "export_count".to_string(),
        Value::Int(meta.exports.len() as i64),
    );
    map.insert(
        "nm_meta_symbol_present".to_string(),
        Value::Bool(nm_meta_symbol_present),
    );
    Value::Object(map)
}

fn grants_len(value: &Value) -> usize {
    value
        .get("entry_grants")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0)
}

// ABI 0.3.0 section 7.1: entry_grants is a closed array of
// {capability_symbol_id, boundary, class, audit} populated whenever the object
// declares an exported capability grant; empty only when it declares none.
fn check_entry_grants(value: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(grants) = value.get("entry_grants").and_then(Value::as_array) else {
        return vec!["entry_grants missing or not an array".to_string()];
    };
    let exports = value
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array);
    for (index, grant) in grants.iter().enumerate() {
        let label = format!("entry_grants[{}]", index);
        let Some(fields) = grant.as_object() else {
            errors.push(format!("{}: must be an object", label));
            continue;
        };
        for key in fields.keys() {
            if !["capability_symbol_id", "boundary", "class", "audit"].contains(&key.as_str()) {
                errors.push(format!("{}: unknown field `{}`", label, key));
            }
        }
        for field in ["capability_symbol_id", "boundary", "class"] {
            match str_field(grant, field) {
                Some(text) if !text.is_empty() => {}
                Some(_) => errors.push(format!("{}: {} must not be empty", label, field)),
                None => errors.push(format!("{}: {} missing or not a string", label, field)),
            }
        }
        match grant.get("audit") {
            Some(Value::Bool(true)) => {}
            Some(Value::Bool(false)) => {
                // ABI 3.4: process_control requires the audit marker.
                if str_field(grant, "class") == Some("process_control") {
                    errors.push(format!(
                        "{}: audit must be true for non-attenuable class process_control",
                        label
                    ));
                }
            }
            _ => errors.push(format!("{}: audit missing or not a boolean", label)),
        }
        if let Some(symbol_id) = str_field(grant, "capability_symbol_id") {
            let matched = exports
                .map(|items| {
                    items.iter().any(|export| {
                        str_field(export, "kind") == Some("capability")
                            && str_field(export, "symbol_id") == Some(symbol_id)
                    })
                })
                .unwrap_or(false);
            if !matched {
                errors.push(format!(
                    "{}: capability_symbol_id `{}` does not name a capability export",
                    label, symbol_id
                ));
            }
        }
    }
    errors
}

pub fn verify_meta(object_path: &Path) -> MetaCheck {
    let mut checks = Vec::new();
    let bytes = match fs::read(object_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            checks.push(Check::new(
                "read_object",
                false,
                format!("cannot read {}: {}", object_path.display(), error),
            ));
            return MetaCheck {
                checks,
                meta: None,
                data: Value::Object(BTreeMap::new()),
            };
        }
    };
    checks.push(Check::new(
        "read_object",
        true,
        format!("{} bytes", bytes.len()),
    ));

    let nm_lines = match nm_m_object(object_path) {
        Ok(lines) => {
            checks.push(Check::new(
                "nm_object",
                true,
                format!("{} lines", lines.len()),
            ));
            lines
        }
        Err(error) => {
            checks.push(Check::new("nm_object", false, error));
            Vec::new()
        }
    };

    let record_bytes = match extract_module_meta(&bytes) {
        Ok(record_bytes) => {
            checks.push(Check::new(
                "meta_record",
                true,
                format!("{} bytes", record_bytes.len()),
            ));
            record_bytes
        }
        Err(error) => {
            checks.push(Check::new("meta_record", false, error));
            return MetaCheck {
                checks,
                meta: None,
                data: Value::Object(BTreeMap::new()),
            };
        }
    };
    let value = match parse_json_strict(&record_bytes) {
        Ok(value) => value,
        Err(error) => {
            checks.push(Check::new(
                "meta_parse",
                false,
                format!("record parse failed: {}", error),
            ));
            return MetaCheck {
                checks,
                meta: None,
                data: Value::Object(BTreeMap::new()),
            };
        }
    };

    let field_errors = check_meta_fields(&value);
    checks.push(Check::new(
        "meta_fields",
        field_errors.is_empty(),
        if field_errors.is_empty() {
            "all required module_meta fields present".to_string()
        } else {
            field_errors.join("; ")
        },
    ));

    let module_id = str_field(&value, "module_id").unwrap_or("").to_string();
    let generation_id = str_field(&value, "generation_id").unwrap_or("").to_string();

    let sha_ok = match (str_field(&value, "meta_sha256"), without_meta_sha(&value)) {
        (Some(stored), Some(without)) => match canonical_json(&without) {
            Ok(canonical) => {
                let recomputed = sha256_hex(&canonical);
                if recomputed == stored {
                    Ok(recomputed)
                } else {
                    Err(format!(
                        "stored meta_sha256 `{}` != recomputed `{}`",
                        stored, recomputed
                    ))
                }
            }
            Err(error) => Err(format!("canonicalization failed: {}", error)),
        },
        (None, _) => Err("meta_sha256 missing".to_string()),
        (_, None) => Err("module_meta is not an object".to_string()),
    };
    match sha_ok {
        Ok(digest) => checks.push(Check::new("meta_sha256", true, digest)),
        Err(error) => checks.push(Check::new("meta_sha256", false, error)),
    }

    let exports_array = value
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (export_errors, exports) = check_export_symbols(&module_id, &exports_array);
    checks.push(Check::new(
        "export_symbols",
        export_errors.is_empty(),
        if export_errors.is_empty() {
            format!("{} exports re-derived", exports.len())
        } else {
            export_errors.join("; ")
        },
    ));

    let slot_errors = check_dispatch_slots(&module_id, &value, &exports);
    checks.push(Check::new(
        "dispatch_slots",
        slot_errors.is_empty(),
        if slot_errors.is_empty() {
            "dispatch slots match fn exports".to_string()
        } else {
            slot_errors.join("; ")
        },
    ));

    let binding_errors = check_symbol_bindings(&module_id, &value);
    checks.push(Check::new(
        "symbol_bindings",
        binding_errors.is_empty(),
        if binding_errors.is_empty() {
            "symbol bindings match derivation".to_string()
        } else {
            binding_errors.join("; ")
        },
    ));

    let grant_errors = check_entry_grants(&value);
    checks.push(Check::new(
        "entry_grants",
        grant_errors.is_empty(),
        if grant_errors.is_empty() {
            format!("{} entry grants valid", grants_len(&value))
        } else {
            grant_errors.join("; ")
        },
    ));

    checks.extend(nm_checks(&module_id, &value, &nm_lines));

    let nm_meta_present = nm_lines.iter().any(|line| {
        escape::meta_symbol(&module_id)
            .map(|symbol| line.contains(&symbol) && line.contains("non-external"))
            .unwrap_or(false)
    });
    let meta = ModuleMeta {
        bytes: record_bytes,
        value,
        module_id,
        generation_id,
        exports,
    };
    let data = data_value(&meta, nm_meta_present);
    MetaCheck {
        checks,
        meta: Some(meta),
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_first_module_meta_object_and_skips_other_records() {
        let noise = br#"xx{"abi_profile_version":"0.0.1","record_kind":"build_provenance","nested":{"a":1}}yy"#;
        let meta = br#"{"abi_profile_version":"0.0.1","record_kind":"module_meta","module_id":"std.core.types"}"#;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(noise);
        bytes.extend_from_slice(b"zz");
        bytes.extend_from_slice(meta);
        let got = extract_module_meta(&bytes).unwrap();
        assert_eq!(got, meta);
    }

    #[test]
    fn extraction_errors_when_absent() {
        assert!(extract_module_meta(b"no json here").is_err());
    }

    fn capability_export(symbol_id: &str) -> Value {
        let mut map = BTreeMap::new();
        map.insert("kind".to_string(), Value::String("capability".to_string()));
        map.insert(
            "symbol_id".to_string(),
            Value::String(symbol_id.to_string()),
        );
        map.insert(
            "export_name".to_string(),
            Value::String("filesystem_cap".to_string()),
        );
        Value::Object(map)
    }

    fn grant_symbol(symbol_id: &str, class: &str, audit: bool) -> Value {
        let mut map = BTreeMap::new();
        map.insert(
            "capability_symbol_id".to_string(),
            Value::String(symbol_id.to_string()),
        );
        map.insert("boundary".to_string(), Value::String("main".to_string()));
        map.insert("class".to_string(), Value::String(class.to_string()));
        map.insert("audit".to_string(), Value::Bool(audit));
        Value::Object(map)
    }

    fn meta_with(grants: Vec<Value>, exports: Vec<Value>) -> Value {
        let mut table = BTreeMap::new();
        table.insert("exports".to_string(), Value::Array(exports));
        let mut root = BTreeMap::new();
        root.insert("entry_grants".to_string(), Value::Array(grants));
        root.insert("export_table".to_string(), Value::Object(table));
        Value::Object(root)
    }

    #[test]
    fn entry_grants_accepts_empty_and_closed_capability_grant() {
        let empty = meta_with(Vec::new(), Vec::new());
        assert!(check_entry_grants(&empty).is_empty());
        let meta = meta_with(
            vec![grant_symbol(
                "std.fs.file/capability#0",
                "filesystem",
                false,
            )],
            vec![capability_export("std.fs.file/capability#0")],
        );
        assert!(check_entry_grants(&meta).is_empty());
        let audited = meta_with(
            vec![grant_symbol(
                "std.os.process/capability#0",
                "process_control",
                true,
            )],
            vec![capability_export("std.os.process/capability#0")],
        );
        assert!(check_entry_grants(&audited).is_empty());
    }

    #[test]
    fn entry_grants_rejects_unknown_field_and_bad_values() {
        let exports = vec![capability_export("std.fs.file/capability#0")];
        let mut extra = grant_symbol("std.fs.file/capability#0", "filesystem", false);
        if let Value::Object(map) = &mut extra {
            map.insert(
                "handle_register".to_string(),
                Value::String("r0".to_string()),
            );
        }
        let errors = check_entry_grants(&meta_with(vec![extra], exports.clone()));
        assert!(errors.iter().any(|error| error.contains("unknown field")));

        let mut wrong_audit = grant_symbol("std.fs.file/capability#0", "filesystem", false);
        if let Value::Object(map) = &mut wrong_audit {
            map.insert("audit".to_string(), Value::String("no".to_string()));
        }
        let errors = check_entry_grants(&meta_with(vec![wrong_audit], exports.clone()));
        assert!(errors.iter().any(|error| error.contains("audit")));

        let errors = check_entry_grants(&meta_with(
            vec![grant_symbol(
                "std.fs.file/capability#0",
                "process_control",
                false,
            )],
            exports.clone(),
        ));
        assert!(errors.iter().any(|error| error.contains("process_control")));

        let errors = check_entry_grants(&meta_with(
            vec![grant_symbol(
                "std.fs.file/capability#9",
                "filesystem",
                false,
            )],
            exports,
        ));
        assert!(errors
            .iter()
            .any(|error| error.contains("does not name a capability export")));
    }

    #[test]
    fn entry_grants_rejects_non_array() {
        let mut root = BTreeMap::new();
        root.insert("entry_grants".to_string(), Value::String("[]".to_string()));
        assert_eq!(
            check_entry_grants(&Value::Object(root)),
            vec!["entry_grants missing or not an array".to_string()]
        );
    }
}

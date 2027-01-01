//! Parse and semantically validate an `expected.json` descriptor.

use std::fs;
use std::path::Path;

use themis_tir::{parse_json_strict, Value};

use crate::escape;
use crate::schema;
use crate::specindex::SpecIndex;

#[derive(Debug, Clone)]
pub struct Descriptor {
    value: Value,
    fixture_id: String,
    module_id: String,
    kind: String,
    phase: String,
    conformance_id: String,
    case: Option<String>,
}

impl Descriptor {
    pub fn value(&self) -> &Value {
        &self.value
    }

    pub fn fixture_id(&self) -> &str {
        &self.fixture_id
    }

    pub fn module_id(&self) -> &str {
        &self.module_id
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn phase(&self) -> &str {
        &self.phase
    }

    pub fn conformance_id(&self) -> &str {
        &self.conformance_id
    }

    pub fn case(&self) -> Option<&str> {
        self.case.as_deref()
    }

    pub fn expected(&self) -> &Value {
        self.value
            .get("expected")
            .expect("validated expected field")
    }

    pub fn source(&self) -> Option<&Value> {
        self.value.get("source")
    }

    pub fn entries(&self) -> Option<&Vec<Value>> {
        self.expected().get("entries").and_then(Value::as_array)
    }

    pub fn error_code(&self) -> Option<&str> {
        self.expected().get("error_code").and_then(Value::as_str)
    }

    pub fn trap(&self) -> Option<&Value> {
        self.expected().get("trap")
    }

    pub fn entry_allocator(&self) -> bool {
        self.expected()
            .get("entry_allocator")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// Expected process-terminating signal (`expected.expected_signal`), for a
    /// fixture that proves real signal delivery (SIGTERM) without a runtime-check
    /// record.
    pub fn expected_signal(&self) -> Option<&str> {
        self.expected()
            .get("expected_signal")
            .and_then(Value::as_str)
    }
}

pub fn load_descriptor(path: &Path, spec: &SpecIndex) -> Result<Descriptor, String> {
    load_descriptor_with_optional_spec(path, Some(spec))
}

pub fn load_descriptor_with_optional_spec(
    path: &Path,
    spec: Option<&SpecIndex>,
) -> Result<Descriptor, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read descriptor {}: {}", path.display(), error))?;
    let value = parse_json_strict(text.as_bytes())
        .map_err(|error| format!("descriptor JSON parse failed: {}", error))?;
    schema::embedded().validate(&value)?;

    let fixture_id = req_string(&value, "fixture_id")?;
    let module_id = req_string(&value, "module_id")?;
    let kind = req_string(&value, "kind")?;
    let phase = req_string(&value, "phase")?;
    let conformance_id = req_string(&value, "conformance_id")?;
    let case = value
        .get("case")
        .and_then(Value::as_str)
        .map(|text| text.to_string());

    if let Some(spec) = spec {
        if !spec.has_module(&module_id) {
            return Err(format!(
                "module_id `{}` is not in the parsed spec",
                module_id
            ));
        }
        if !spec.has_conformance_id(&conformance_id) {
            return Err(format!(
                "conformance_id `{}` is not in the parsed spec",
                conformance_id
            ));
        }
    }
    let expected = value
        .get("expected")
        .ok_or_else(|| "descriptor missing expected".to_string())?;

    match kind.as_str() {
        "positive" | "negative" => validate_result_descriptor(&kind, &module_id, expected, spec)?,
        "capability" | "refusal" => {}
        "reloadable" => validate_reloadable(&module_id, case.as_deref(), expected)?,
        other => return Err(format!("unsupported descriptor kind `{}`", other)),
    }

    Ok(Descriptor {
        value,
        fixture_id,
        module_id,
        kind,
        phase,
        conformance_id,
        case,
    })
}

fn req_string(value: &Value, field: &str) -> Result<String, String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(|text| text.to_string())
        .ok_or_else(|| format!("descriptor field `{}` must be a string", field))
}

fn validate_result_descriptor(
    kind: &str,
    module_id: &str,
    expected: &Value,
    spec: Option<&SpecIndex>,
) -> Result<(), String> {
    let entries = expected
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| "expected.entries must be an array".to_string())?;
    let trap = expected.get("trap");
    let trap_exit = match trap {
        Some(trap) => match trap.get("signal").and_then(Value::as_str) {
            Some("SIGTRAP") => Some(133),
            Some("SIGABRT") => Some(134),
            other => {
                return Err(format!(
                    "expected.trap.signal `{:?}` is not SIGTRAP or SIGABRT",
                    other
                ))
            }
        },
        None => None,
    };
    let expected_signal = expected.get("expected_signal");
    let signal_exit = match expected_signal {
        Some(value) => match value.as_str() {
            Some("SIGTERM") => Some(143),
            other => {
                return Err(format!(
                    "expected.expected_signal `{:?}` is not SIGTERM",
                    other
                ))
            }
        },
        None => None,
    };
    if trap.is_some() && expected_signal.is_some() {
        return Err(
            "expected.trap and expected.expected_signal are mutually exclusive".to_string(),
        );
    }
    if kind == "negative" {
        let error_code = expected
            .get("error_code")
            .and_then(Value::as_str)
            .ok_or_else(|| "negative descriptor requires a string error_code".to_string())?;
        if error_code.is_empty() {
            return Err("negative descriptor requires a non-empty error_code".to_string());
        }
        if let Some(spec) = spec {
            if !spec.has_error_code(error_code) {
                return Err(format!(
                    "error_code `{}` is not in the parsed spec error codes",
                    error_code
                ));
            }
            let number = spec
                .code_number(error_code)
                .ok_or_else(|| format!("error_code `{}` has no numeric value", error_code))?;
            for (index, entry) in entries.iter().enumerate() {
                let result = entry
                    .get("expected_result")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| {
                        format!("entries[{}].expected_result must be an integer", index)
                    })?;
                if result != number {
                    return Err(format!(
                        "entries[{}].expected_result {} does not equal code_number({}) = {}",
                        index, result, error_code, number
                    ));
                }
                if spec.decode_result(result) != Some(error_code) {
                    return Err(format!(
                        "entries[{}].expected_result {} does not decode to {}",
                        index, result, error_code
                    ));
                }
            }
        } else {
            for (index, entry) in entries.iter().enumerate() {
                entry
                    .get("expected_result")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| {
                        format!("entries[{}].expected_result must be an integer", index)
                    })?;
            }
        }
    } else {
        match expected.get("error_code") {
            Some(Value::Null) => {}
            _ => return Err("positive descriptor requires error_code null".to_string()),
        }
        for (index, entry) in entries.iter().enumerate() {
            let result = entry
                .get("expected_result")
                .and_then(Value::as_i64)
                .ok_or_else(|| format!("entries[{}].expected_result must be an integer", index))?;
            if result != 0 {
                return Err(format!(
                    "positive entries[{}].expected_result must be 0, got {}",
                    index, result
                ));
            }
        }
    }

    for (index, entry) in entries.iter().enumerate() {
        let export_name = entry
            .get("export_name")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("entries[{}].export_name must be a string", index))?;
        if export_name.is_empty() {
            return Err(format!("entries[{}].export_name must not be empty", index));
        }
        if export_name == "themis_main" {
            return Err(format!(
                "entries[{}].export_name must not be themis_main",
                index
            ));
        }
        if let Some(native_symbol) = entry.get("native_symbol") {
            let native_symbol = native_symbol
                .as_str()
                .ok_or_else(|| format!("entries[{}].native_symbol must be a string", index))?;
            let derived = escape::export_symbol(module_id, export_name, "fn")?;
            if native_symbol != derived {
                return Err(format!(
                    "entries[{}].native_symbol `{}` does not equal derived `{}`",
                    index, native_symbol, derived
                ));
            }
        }
        let result = entry
            .get("expected_result")
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("entries[{}].expected_result must be an integer", index))?;
        if result != 0 {
            if let Some(spec) = spec {
                if spec.decode_result(result).is_none() {
                    return Err(format!(
                        "entries[{}].expected_result {} is not 0 and not a parsed STD-E-* code value",
                        index, result
                    ));
                }
            } else if kind == "positive" {
                return Err(format!(
                    "positive entries[{}].expected_result must be 0, got {}",
                    index, result
                ));
            }
        }
        let exit_status = entry
            .get("expected_exit_status")
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("entries[{}].expected_exit_status must be an integer", index))?;
        match trap_exit.or(signal_exit) {
            Some(expected_exit) => {
                if exit_status != expected_exit {
                    return Err(format!(
                        "entries[{}].expected_exit_status {} must be {} for {}",
                        index,
                        exit_status,
                        expected_exit,
                        if trap_exit.is_some() {
                            "trap signal"
                        } else {
                            "expected_signal"
                        }
                    ));
                }
                if trap_exit.is_none() {
                    let exercises = entry
                        .get("exercises")
                        .and_then(Value::as_array)
                        .ok_or_else(|| format!("entries[{}].exercises must be an array", index))?;
                    if exercises.is_empty() {
                        return Err(format!(
                            "entries[{}].exercises must be non-empty without trap",
                            index
                        ));
                    }
                }
            }
            None => {
                if exit_status != 0 {
                    return Err(format!(
                        "entries[{}].expected_exit_status must be 0 without trap, got {}",
                        index, exit_status
                    ));
                }
                let exercises = entry
                    .get("exercises")
                    .and_then(Value::as_array)
                    .ok_or_else(|| format!("entries[{}].exercises must be an array", index))?;
                if exercises.is_empty() {
                    return Err(format!(
                        "entries[{}].exercises must be non-empty without trap",
                        index
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_reloadable(
    module_id: &str,
    case: Option<&str>,
    expected: &Value,
) -> Result<(), String> {
    let case = case.ok_or_else(|| "reloadable descriptor requires case".to_string())?;
    match case {
        "load_01" => {
            let meta = expected
                .get("module_meta")
                .ok_or_else(|| "load_01 expected.module_meta missing".to_string())?;
            let meta_module = meta
                .get("module_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "load_01 module_meta.module_id missing".to_string())?;
            if meta_module != module_id {
                return Err(format!(
                    "load_01 module_meta.module_id `{}` does not equal descriptor module_id `{}`",
                    meta_module, module_id
                ));
            }
        }
        "load_02" | "load_03" => {}
        "load_05" => validate_load05(expected)?,
        "load_04" => {
            let kinds: Vec<&str> = expected
                .get("handle_kinds")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let mut set: Vec<&str> = kinds.clone();
            set.sort();
            set.dedup();
            const ALL: [&str; 6] = [
                "Frame",
                "Callback",
                "FunctionRef",
                "ExternalHandle",
                "Thread",
                "Task",
            ];
            let mut expected_set = ALL.to_vec();
            expected_set.sort();
            if set != expected_set {
                return Err(
                    "load_04 handle_kinds must cover all six handle kinds exactly".to_string(),
                );
            }
        }
        other => return Err(format!("unsupported reloadable case `{}`", other)),
    }
    Ok(())
}

fn require_documents(value: &Value, field: &str) -> Result<(), String> {
    let documents = value
        .get(field)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("load_05 {} must be an array of 2 non-empty strings", field))?;
    if documents.len() != 2 {
        return Err(format!(
            "load_05 {} must contain exactly 2 entries, got {}",
            field,
            documents.len()
        ));
    }
    for (index, document) in documents.iter().enumerate() {
        match document.as_str() {
            Some(text) if !text.is_empty() => {}
            _ => {
                return Err(format!(
                    "load_05 {}[{}] must be a non-empty string",
                    field, index
                ))
            }
        }
    }
    Ok(())
}

fn validate_load05(expected: &Value) -> Result<(), String> {
    let control = expected
        .get("control")
        .ok_or_else(|| "load_05 expected.control is mandatory".to_string())?;
    if !matches!(control, Value::Object(_)) {
        return Err("load_05 expected.control must be an object".to_string());
    }
    require_documents(control, "documents")?;
    match control.get("verdict").and_then(Value::as_str) {
        Some("allowed") => {}
        other => {
            return Err(format!(
                "load_05 control.verdict must be \"allowed\", got {:?}",
                other
            ))
        }
    }
    require_documents(expected, "documents")?;
    match expected.get("change_class").and_then(Value::as_str) {
        Some("layout") | Some("export") | Some("signature") => {}
        other => {
            return Err(format!(
                "load_05 change_class must be layout, export or signature, got {:?}",
                other
            ))
        }
    }
    match expected.get("tool").and_then(Value::as_str) {
        Some("tir-verify") => {}
        other => {
            return Err(format!(
                "load_05 tool must be \"tir-verify\", got {:?}",
                other
            ))
        }
    }
    match expected.get("diagnostic_code").and_then(Value::as_str) {
        Some(text) if !text.is_empty() => {}
        other => {
            return Err(format!(
                "load_05 diagnostic_code must be a non-empty string, got {:?}",
                other
            ))
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn reject_helpers_do_not_hardcode_codes() {
        // Semantic checks are exercised against a parsed spec index in
        // integration tests; here we just assert the shape of a small spec.
        let spec_text = r#"{"schema_version":"1.0","spec_version":"0.0.4","modules":["std.core.types"],"error_codes":["STD-E-COR-01"],"error_code_number":{"STD-E-COR-01":101},"conformance_ids":["STD-COR-01"],"abi_symbols":["_themis_rt_init"]}"#;
        let spec = crate::specindex::load(spec_text).unwrap();
        assert_eq!(spec.decode_result(101), Some("STD-E-COR-01"));
        assert!(spec.code_number("STD-E-COR-01").is_some());
    }
}

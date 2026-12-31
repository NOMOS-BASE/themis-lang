//! Parsed spec index written by the stdlib fixture runner.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use themis_tir::{parse_json_strict, Value};

#[derive(Debug, Clone)]
pub struct SpecIndex {
    pub spec_version: String,
    pub modules: Vec<String>,
    pub error_codes: Vec<String>,
    pub error_code_number: BTreeMap<String, i64>,
    pub conformance_ids: Vec<String>,
    pub abi_symbols: Vec<String>,
}

pub fn load_file(path: &Path) -> Result<SpecIndex, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read spec index {}: {}", path.display(), error))?;
    load(&text)
}

pub fn load(text: &str) -> Result<SpecIndex, String> {
    let value = parse_json_strict(text.as_bytes())
        .map_err(|error| format!("spec index JSON parse failed: {}", error))?;
    let schema_version = req_str(&value, "schema_version")?;
    if schema_version != "1.0" {
        return Err(format!(
            "spec index schema_version is `{}`, expected `1.0`",
            schema_version
        ));
    }
    let spec_version = req_str(&value, "spec_version")?.to_string();
    let modules = req_string_array(&value, "modules")?;
    let error_codes = req_string_array(&value, "error_codes")?;
    let conformance_ids = req_string_array(&value, "conformance_ids")?;
    let abi_symbols = req_string_array(&value, "abi_symbols")?;
    let number_obj = value
        .get("error_code_number")
        .and_then(Value::as_object)
        .ok_or_else(|| "spec index field `error_code_number` must be an object".to_string())?;
    let mut error_code_number = BTreeMap::new();
    for (code, number) in number_obj {
        let number = number
            .as_i64()
            .ok_or_else(|| format!("spec index error_code_number.{} must be an integer", code))?;
        error_code_number.insert(code.clone(), number);
    }

    let code_set: std::collections::BTreeSet<&String> = error_codes.iter().collect();
    let number_set: std::collections::BTreeSet<&String> = error_code_number.keys().collect();
    if code_set != number_set {
        return Err("spec index error_code_number keys differ from error_codes".to_string());
    }
    if code_set.len() != error_codes.len() {
        return Err("spec index error_codes contains duplicates".to_string());
    }

    validate_encoding(&error_codes, &error_code_number)?;

    Ok(SpecIndex {
        spec_version,
        modules,
        error_codes,
        error_code_number,
        conformance_ids,
        abi_symbols,
    })
}

fn req_str<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("spec index field `{}` must be a string", field))
}

fn req_string_array(value: &Value, field: &str) -> Result<Vec<String>, String> {
    let items = value
        .get(field)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("spec index field `{}` must be an array", field))?;
    if items.is_empty() {
        return Err(format!("spec index field `{}` must be non-empty", field));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| format!("spec index field `{}` entries must be strings", field))?;
        out.push(text.to_string());
    }
    Ok(out)
}

fn parse_code(code: &str) -> Result<(String, i64), String> {
    let rest = code
        .strip_prefix("STD-E-")
        .ok_or_else(|| format!("error code `{}` lacks STD-E- prefix", code))?;
    let mut parts = rest.split('-');
    let area = parts
        .next()
        .ok_or_else(|| format!("error code `{}` has no area", code))?;
    let nn = parts
        .next()
        .ok_or_else(|| format!("error code `{}` has no ordinal", code))?;
    if parts.next().is_some() {
        return Err(format!("error code `{}` has extra segments", code));
    }
    if !(2..=3).contains(&area.len()) || !area.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(format!(
            "error code `{}` area `{}` must be 2-3 uppercase letters",
            code, area
        ));
    }
    if nn.is_empty() || !nn.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!(
            "error code `{}` ordinal `{}` must be decimal digits",
            code, nn
        ));
    }
    let ordinal = nn
        .parse::<i64>()
        .map_err(|_| format!("error code `{}` ordinal out of range", code))?;
    Ok((area.to_string(), ordinal))
}

fn validate_encoding(codes: &[String], mapping: &BTreeMap<String, i64>) -> Result<(), String> {
    let mut area_order: Vec<String> = Vec::new();
    let mut parsed: Vec<(String, String, i64)> = Vec::new();
    for code in codes {
        let (area, ordinal) = parse_code(code)?;
        if !area_order.contains(&area) {
            area_order.push(area.clone());
        }
        parsed.push((code.clone(), area, ordinal));
    }
    let mut seen_values = std::collections::BTreeSet::new();
    for (code, area, ordinal) in parsed {
        let area_index = area_order
            .iter()
            .position(|candidate| *candidate == area)
            .map(|index| index as i64 + 1)
            .ok_or_else(|| format!("error code `{}` has unknown area", code))?;
        let expected = area_index * 100 + ordinal;
        let actual = *mapping
            .get(&code)
            .ok_or_else(|| format!("missing mapping for error code `{}`", code))?;
        if actual != expected {
            return Err(format!(
                "error code `{}` maps to {}, expected {} (area index {} + ordinal {})",
                code, actual, expected, area_index, ordinal
            ));
        }
        if !seen_values.insert(actual) {
            return Err(format!(
                "error code `{}` value {} collides with another code",
                code, actual
            ));
        }
    }
    Ok(())
}

impl SpecIndex {
    pub fn decode_result(&self, value: i64) -> Option<&str> {
        self.error_code_number
            .iter()
            .find(|(_, number)| **number == value)
            .map(|(code, _)| code.as_str())
    }

    pub fn code_number(&self, code: &str) -> Option<i64> {
        self.error_code_number.get(code).copied()
    }

    pub fn has_module(&self, module_id: &str) -> bool {
        self.modules.iter().any(|item| item == module_id)
    }

    pub fn has_conformance_id(&self, conformance_id: &str) -> bool {
        self.conformance_ids
            .iter()
            .any(|item| item == conformance_id)
    }

    pub fn has_error_code(&self, code: &str) -> bool {
        self.error_codes.iter().any(|item| item == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(mapping: &str) -> String {
        format!(
            r#"{{"schema_version":"1.0","spec_version":"0.0.4","modules":["std.core.types"],"error_codes":["STD-E-COR-01","STD-E-COR-02","STD-E-MEM-01"],"error_code_number":{},"conformance_ids":["STD-COR-01"],"abi_symbols":["_themis_rt_init"]}}"#,
            mapping
        )
    }

    #[test]
    fn decode_round_trip() {
        let spec = load(&doc(
            r#"{"STD-E-COR-01":101,"STD-E-COR-02":102,"STD-E-MEM-01":201}"#,
        ))
        .unwrap();
        assert_eq!(spec.decode_result(101), Some("STD-E-COR-01"));
        assert_eq!(spec.decode_result(201), Some("STD-E-MEM-01"));
        assert_eq!(spec.decode_result(999), None);
        assert_eq!(spec.code_number("STD-E-MEM-01"), Some(201));
        assert_eq!(spec.code_number("STD-E-MEM-02"), None);
    }

    #[test]
    fn rejects_inconsistent_maps() {
        assert!(load(&doc(
            r#"{"STD-E-COR-01":101,"STD-E-COR-02":102,"STD-E-MEM-01":102}"#
        ))
        .is_err());
        assert!(load(&doc(
            r#"{"STD-E-COR-01":101,"STD-E-COR-02":102,"STD-E-MEM-01":301}"#
        ))
        .is_err());
        assert!(load(&doc(r#"{"STD-E-COR-01":101,"STD-E-COR-02":102}"#)).is_err());
        assert!(load(&doc(
            r#"{"STD-E-COR-01":101,"STD-E-COR-02":102,"STD-E-BAD-01":301,"STD-E-MEM-01":201}"#
        ))
        .is_err());
    }
}

//! Independent TIR verifier for the declared V1 fragment.
//!
//! Uses only the canonical TIR decoder/TCB functions (`parse_json_strict`,
//! `canonical_json`, `Value`); it never calls the compiler validator.

use std::collections::{BTreeMap, BTreeSet};

use themis_tir::{canonical_json, parse_json_strict, Value};

const TIR18: &str = "TIR-18";
const TIR19: &str = "TIR-19";
const TIR20: &str = "TIR-20";
const TIR21: &str = "TIR-21";
const TIR22: &str = "TIR-22";

pub const OBLIGATION_IDS: [&str; 7] = [
    "VR-STRUCT",
    "VR-OWN",
    "VR-LIFE",
    "VR-EFF",
    "VR-CAP",
    "VR-EXH",
    "VR-ABI",
];

const ROOT_FIELDS: [&str; 4] = [
    "tir_schema_version",
    "canonical_form_version",
    "source_revision",
    "module",
];
const MODULE_FIELDS: [&str; 4] = ["module_id", "generation_id", "export_table", "functions"];
const FUNCTION_FIELDS: [&str; 9] = [
    "id",
    "symbol_id",
    "display_name",
    "visibility",
    "signature",
    "arguments",
    "entry_block",
    "regions",
    "coverage",
];
const REGION_FIELDS: [&str; 4] = ["id", "kind", "blocks", "coverage"];
const BLOCK_FIELDS: [&str; 3] = ["id", "instructions", "terminator"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail { code: String },
    Unknown,
    Unsupported,
}

impl Verdict {
    pub fn as_string(&self) -> String {
        match self {
            Verdict::Pass => "pass".to_string(),
            Verdict::Fail { code } => format!("fail({})", code),
            Verdict::Unknown => "unknown".to_string(),
            Verdict::Unsupported => "unsupported".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    pub id: &'static str,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub verdict: Verdict,
    pub obligations: Vec<Obligation>,
}

impl VerificationReport {
    pub fn obligation_status(&self, id: &str) -> Option<&str> {
        self.obligations
            .iter()
            .find(|obligation| obligation.id == id)
            .map(|obligation| obligation.status.as_str())
    }
}

fn report(verdict: Verdict, statuses: [(&'static str, &str); 7]) -> VerificationReport {
    VerificationReport {
        verdict,
        obligations: OBLIGATION_IDS
            .iter()
            .map(|id| Obligation {
                id,
                status: statuses
                    .iter()
                    .find(|(key, _)| key == id)
                    .expect("status for every obligation id")
                    .1
                    .to_string(),
            })
            .collect(),
    }
}

fn fail_report(code: &str) -> VerificationReport {
    let struct_status = format!("fail({})", code);
    VerificationReport {
        verdict: Verdict::Fail {
            code: code.to_string(),
        },
        obligations: vec![
            Obligation {
                id: "VR-STRUCT",
                status: struct_status,
            },
            Obligation {
                id: "VR-OWN",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-LIFE",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-EFF",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-CAP",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-EXH",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-ABI",
                status: "unknown".to_string(),
            },
        ],
    }
}

fn unsupported_report() -> VerificationReport {
    VerificationReport {
        verdict: Verdict::Unsupported,
        obligations: OBLIGATION_IDS
            .iter()
            .map(|id| Obligation {
                id,
                status: "unsupported".to_string(),
            })
            .collect(),
    }
}

/// Verify canonical TIR bytes independently. Out-of-fragment obligations are
/// `unsupported` or `unknown` (partial coverage), never `absent`.
pub fn verify_bytes(bytes: &[u8]) -> VerificationReport {
    let document = match parse_json_strict(bytes) {
        Ok(document) => document,
        Err(_) => return fail_report(TIR18),
    };
    let canonical = match canonical_json(&document) {
        Ok(canonical) => canonical,
        Err(_) => return fail_report(TIR18),
    };
    if canonical != bytes {
        return fail_report(TIR18);
    }
    if let Some(object) = document.as_object() {
        if let Some(version) = object.get("tir_schema_version") {
            if version.as_str() != Some("0.0.1") {
                return unsupported_report();
            }
        }
    }

    match check_document(&document) {
        Ok(coverage) => report(
            Verdict::Pass,
            [
                ("VR-STRUCT", "pass"),
                ("VR-OWN", "unsupported"),
                ("VR-LIFE", "unsupported"),
                (
                    "VR-EFF",
                    if coverage.effects_incomplete {
                        "unknown"
                    } else {
                        "unsupported"
                    },
                ),
                (
                    "VR-CAP",
                    if coverage.capabilities_incomplete {
                        "unknown"
                    } else {
                        "unsupported"
                    },
                ),
                ("VR-EXH", "unsupported"),
                ("VR-ABI", "unsupported"),
            ],
        ),
        Err(code) => fail_report(code),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    I64,
    Bool,
    Unit,
}

impl Kind {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "i64" => Some(Kind::I64),
            "bool" => Some(Kind::Bool),
            "unit" => Some(Kind::Unit),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Signature {
    params: Vec<Kind>,
    result: Kind,
}

#[derive(Debug, Default)]
struct Coverage {
    effects_incomplete: bool,
    capabilities_incomplete: bool,
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_prefixed_digits(value: &str, prefix: u8) -> bool {
    value.as_bytes().first() == Some(&prefix) && is_digits(&value[1..])
}

fn is_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    match bytes.next() {
        Some(byte) if byte.is_ascii_alphabetic() || byte == b'_' => {}
        _ => return false,
    }
    bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn check_keys(
    value: &Value,
    expected: &[&str],
    special: Option<(&str, &'static str)>,
) -> Result<(), &'static str> {
    let Some(map) = value.as_object() else {
        return Err(TIR21);
    };
    for key in expected {
        if !map.contains_key(*key) {
            return Err(match special {
                Some((name, code)) if name == *key => code,
                _ => TIR21,
            });
        }
    }
    for key in map.keys() {
        if !expected.contains(&key.as_str()) {
            return Err(TIR21);
        }
    }
    Ok(())
}

fn type_kind(value: Option<&Value>) -> Result<Kind, &'static str> {
    let Some(map) = value.and_then(Value::as_object) else {
        return Err(TIR21);
    };
    if map.len() != 1 || !map.contains_key("kind") {
        return Err(TIR21);
    }
    map.get("kind")
        .and_then(Value::as_str)
        .and_then(Kind::parse)
        .ok_or(TIR21)
}

fn signature_kinds(value: &Value) -> Result<Signature, &'static str> {
    check_keys(value, &["params", "result"], None)?;
    let Some(params) = value.get("params").and_then(Value::as_array) else {
        return Err(TIR21);
    };
    let mut param_kinds = Vec::new();
    for param in params {
        param_kinds.push(type_kind(Some(param))?);
    }
    let result = type_kind(value.get("result"))?;
    Ok(Signature {
        params: param_kinds,
        result,
    })
}

fn signature_opt(value: &Value) -> Option<Signature> {
    let map = value.as_object()?;
    if map.len() != 2 || !map.contains_key("params") || !map.contains_key("result") {
        return None;
    }
    let params = map.get("params")?.as_array()?;
    let mut param_kinds = Vec::new();
    for param in params {
        let param_map = param.as_object()?;
        if param_map.len() != 1 {
            return None;
        }
        param_kinds.push(Kind::parse(param_map.get("kind")?.as_str()?)?);
    }
    let result_map = map.get("result")?.as_object()?;
    if result_map.len() != 1 {
        return None;
    }
    let result = Kind::parse(result_map.get("kind")?.as_str()?)?;
    Some(Signature {
        params: param_kinds,
        result,
    })
}

fn coverage(value: &Value, coverage: &mut Coverage) -> Result<(), &'static str> {
    let Some(map) = value.as_object() else {
        return Err(TIR20);
    };
    for field in ["capabilities", "effects"] {
        if !map.contains_key(field) {
            return Err(TIR20);
        }
    }
    for key in map.keys() {
        if key != "capabilities" && key != "effects" {
            return Err(TIR21);
        }
    }
    for field in ["capabilities", "effects"] {
        let marker = map.get(field).and_then(Value::as_str);
        if !matches!(marker, Some("absent" | "present" | "incomplete")) {
            return Err(TIR20);
        }
        if marker == Some("incomplete") {
            if field == "capabilities" {
                coverage.capabilities_incomplete = true;
            } else {
                coverage.effects_incomplete = true;
            }
        }
    }
    Ok(())
}

fn binop_result_kind(op: &str) -> Option<Kind> {
    match op {
        "add" | "sub" | "mul" => Some(Kind::I64),
        "eq" | "lt" => Some(Kind::Bool),
        _ => None,
    }
}

fn check_ref(
    value: Option<&Value>,
    expected: Option<Kind>,
    value_types: &BTreeMap<String, Kind>,
) -> Result<Kind, &'static str> {
    let Some(id) = value.and_then(Value::as_str) else {
        return Err(TIR22);
    };
    if !is_prefixed_digits(id, b'v') {
        return Err(TIR22);
    }
    let kind = *value_types.get(id).ok_or(TIR22)?;
    if let Some(expected) = expected {
        if kind != expected {
            return Err(TIR22);
        }
    }
    Ok(kind)
}

fn check_document(document: &Value) -> Result<Coverage, &'static str> {
    check_keys(document, &ROOT_FIELDS, None)?;
    if document.get("tir_schema_version").and_then(Value::as_str) != Some("0.0.1") {
        return Err(TIR21);
    }
    if document
        .get("canonical_form_version")
        .and_then(Value::as_str)
        != Some("0.0.1")
    {
        return Err(TIR21);
    }
    match document.get("source_revision").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => {}
        _ => return Err(TIR21),
    }

    let module = document.get("module").expect("root keys checked");
    check_keys(module, &MODULE_FIELDS, None)?;
    match module.get("module_id").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => {}
        _ => return Err(TIR21),
    }
    match module.get("generation_id").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => {}
        _ => return Err(TIR21),
    }
    let Some(functions) = module
        .get("functions")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
    else {
        return Err(TIR21);
    };

    let mut declared_by_id: BTreeMap<String, &Value> = BTreeMap::new();
    let mut declared_by_symbol: BTreeMap<String, &Value> = BTreeMap::new();
    for function in functions {
        if function.as_object().is_none() {
            continue;
        }
        if let Some(id) = function.get("id").and_then(Value::as_str) {
            declared_by_id.entry(id.to_string()).or_insert(function);
        }
        if let Some(symbol) = function.get("symbol_id").and_then(Value::as_str) {
            declared_by_symbol
                .entry(symbol.to_string())
                .or_insert(function);
        }
    }

    let mut coverage_state = Coverage::default();
    let mut function_ids: BTreeSet<String> = BTreeSet::new();
    let mut symbols: BTreeSet<String> = BTreeSet::new();
    for function in functions {
        check_function(
            function,
            &declared_by_id,
            &mut coverage_state,
            &mut function_ids,
            &mut symbols,
        )?;
    }

    let export_table = module.get("export_table").expect("module keys checked");
    check_keys(export_table, &["schema_version", "exports"], None)?;
    if export_table.get("schema_version").and_then(Value::as_str) != Some("0.0.1") {
        return Err(TIR21);
    }
    let Some(exports) = export_table.get("exports").and_then(Value::as_array) else {
        return Err(TIR21);
    };
    let mut export_names: BTreeSet<String> = BTreeSet::new();
    for entry in exports {
        check_keys(entry, &["symbol_id", "export_name", "signature"], None)?;
        let export_name = entry.get("export_name").and_then(Value::as_str);
        match export_name {
            Some(name) if !name.is_empty() => {
                if !export_names.insert(name.to_string()) {
                    return Err(TIR21);
                }
            }
            _ => return Err(TIR21),
        }
        let export_signature = signature_kinds(entry.get("signature").expect("keys checked"))?;
        match entry.get("symbol_id").and_then(Value::as_str) {
            None => return Err(TIR21),
            Some(symbol_id) => {
                let function = declared_by_symbol.get(symbol_id).ok_or(TIR21)?;
                let target = function
                    .get("signature")
                    .and_then(signature_opt)
                    .ok_or(TIR22)?;
                if target != export_signature {
                    return Err(TIR22);
                }
            }
        }
    }

    Ok(coverage_state)
}

fn check_function(
    function: &Value,
    declared_by_id: &BTreeMap<String, &Value>,
    coverage_state: &mut Coverage,
    function_ids: &mut BTreeSet<String>,
    symbols: &mut BTreeSet<String>,
) -> Result<(), &'static str> {
    check_keys(function, &FUNCTION_FIELDS, Some(("coverage", TIR20)))?;
    let id = function.get("id").and_then(Value::as_str);
    match id {
        Some(id) if is_prefixed_digits(id, b'f') => {
            if !function_ids.insert(id.to_string()) {
                return Err(TIR21);
            }
        }
        _ => return Err(TIR21),
    }
    for field in ["symbol_id", "display_name"] {
        match function.get(field).and_then(Value::as_str) {
            Some(value) if !value.is_empty() => {}
            _ => return Err(TIR21),
        }
    }
    let symbol = function
        .get("symbol_id")
        .and_then(Value::as_str)
        .expect("symbol checked");
    if !symbols.insert(symbol.to_string()) {
        return Err(TIR21);
    }
    let visibility = function.get("visibility").and_then(Value::as_str);
    if !matches!(visibility, Some("public" | "private")) {
        return Err(TIR21);
    }
    let signature = signature_kinds(function.get("signature").expect("keys checked"))?;

    let Some(arguments) = function.get("arguments").and_then(Value::as_array) else {
        return Err(TIR21);
    };
    let mut value_types: BTreeMap<String, Kind> = BTreeMap::new();
    let mut argument_kinds: Vec<Kind> = Vec::new();
    for argument in arguments {
        check_keys(argument, &["id", "type"], None)?;
        let value_id = argument.get("id").and_then(Value::as_str);
        match value_id {
            Some(id) if is_prefixed_digits(id, b'v') => {
                if value_types.contains_key(id) {
                    return Err(TIR21);
                }
                let kind = type_kind(argument.get("type"))?;
                value_types.insert(id.to_string(), kind);
                argument_kinds.push(kind);
            }
            _ => return Err(TIR21),
        }
    }
    if argument_kinds != signature.params {
        return Err(TIR22);
    }

    coverage(
        function.get("coverage").expect("keys checked"),
        coverage_state,
    )?;

    let Some(regions) = function
        .get("regions")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
    else {
        return Err(TIR21);
    };
    let mut region_ids: BTreeSet<String> = BTreeSet::new();
    let mut block_ids: BTreeSet<String> = BTreeSet::new();
    let mut block_records: Vec<&Value> = Vec::new();
    for region in regions {
        check_keys(region, &REGION_FIELDS, Some(("coverage", TIR20)))?;
        match region.get("id").and_then(Value::as_str) {
            Some(id) if is_prefixed_digits(id, b'r') => {
                if !region_ids.insert(id.to_string()) {
                    return Err(TIR21);
                }
            }
            _ => return Err(TIR21),
        }
        let region_kind = region.get("kind").and_then(Value::as_str);
        if !matches!(
            region_kind,
            Some("function_body" | "loop_body" | "branch" | "scope")
        ) {
            return Err(TIR21);
        }
        coverage(
            region.get("coverage").expect("keys checked"),
            coverage_state,
        )?;
        let Some(blocks) = region.get("blocks").and_then(Value::as_array) else {
            return Err(TIR21);
        };
        for block in blocks {
            check_keys(block, &BLOCK_FIELDS, Some(("terminator", TIR19)))?;
            match block.get("id").and_then(Value::as_str) {
                Some(id) if is_prefixed_digits(id, b'b') => {
                    if !block_ids.insert(id.to_string()) {
                        return Err(TIR21);
                    }
                }
                _ => return Err(TIR21),
            }
            block_records.push(block);
        }
    }

    let mut instructions: Vec<&Value> = Vec::new();
    for block in &block_records {
        let Some(items) = block.get("instructions").and_then(Value::as_array) else {
            return Err(TIR21);
        };
        for instruction in items {
            instructions.push(instruction);
        }
    }

    for instruction in &instructions {
        let Some(map) = instruction.as_object() else {
            return Err(TIR21);
        };
        let kind = map.get("kind").and_then(Value::as_str);
        let kind = match kind {
            Some(kind @ ("const" | "let" | "binop" | "call")) => kind,
            _ => return Err(TIR21),
        };
        let value_id = map.get("id").and_then(Value::as_str);
        let Some(value_id) = value_id.filter(|id| is_prefixed_digits(id, b'v')) else {
            return Err(TIR21);
        };
        if value_types.contains_key(value_id) {
            return Err(TIR21);
        }
        match kind {
            "const" => {
                check_keys(instruction, &["kind", "id", "type", "value"], None)?;
                let kind = type_kind(instruction.get("type"))?;
                let literal = instruction.get("value").expect("keys checked");
                let matches = match kind {
                    Kind::I64 => matches!(literal, Value::Int(_)),
                    Kind::Bool => matches!(literal, Value::Bool(_)),
                    Kind::Unit => matches!(literal, Value::Null),
                };
                if !matches {
                    return Err(TIR22);
                }
                value_types.insert(value_id.to_string(), kind);
            }
            "let" => {
                check_keys(instruction, &["kind", "id", "name", "type", "value"], None)?;
                let kind = type_kind(instruction.get("type"))?;
                let name = instruction.get("name").and_then(Value::as_str);
                if !name.map(is_name).unwrap_or(false) {
                    return Err(TIR21);
                }
                value_types.insert(value_id.to_string(), kind);
            }
            "binop" => {
                check_keys(instruction, &["kind", "id", "op", "operands", "type"], None)?;
                let kind = type_kind(instruction.get("type"))?;
                let op = instruction.get("op").and_then(Value::as_str);
                let Some(expected) = op.and_then(binop_result_kind) else {
                    return Err(TIR21);
                };
                if kind != expected {
                    return Err(TIR22);
                }
                let operands_ok = matches!(
                    instruction.get("operands").and_then(Value::as_array),
                    Some(items) if items.len() == 2
                );
                if !operands_ok {
                    return Err(TIR21);
                }
                value_types.insert(value_id.to_string(), kind);
            }
            "call" => {
                check_keys(
                    instruction,
                    &["kind", "id", "callee", "arguments", "type"],
                    None,
                )?;
                let kind = type_kind(instruction.get("type"))?;
                let callee = instruction.get("callee").and_then(Value::as_str);
                match callee {
                    Some(callee) if is_prefixed_digits(callee, b'f') => {
                        if !declared_by_id.contains_key(callee) {
                            return Err(TIR22);
                        }
                    }
                    _ => return Err(TIR22),
                }
                if !matches!(instruction.get("arguments"), Some(Value::Array(_))) {
                    return Err(TIR21);
                }
                value_types.insert(value_id.to_string(), kind);
            }
            _ => return Err(TIR21),
        }
    }

    for instruction in &instructions {
        let Some(kind) = instruction.get("kind").and_then(Value::as_str) else {
            continue;
        };
        match kind {
            "let" => {
                let ref_kind = check_ref(instruction.get("value"), None, &value_types)?;
                let declared = type_kind(instruction.get("type"))?;
                if declared != ref_kind {
                    return Err(TIR22);
                }
            }
            "binop" => {
                let Some(operands) = instruction.get("operands").and_then(Value::as_array) else {
                    return Err(TIR21);
                };
                if operands.len() != 2 {
                    return Err(TIR21);
                }
                for operand in operands {
                    check_ref(Some(operand), Some(Kind::I64), &value_types)?;
                }
            }
            "call" => {
                let Some(arguments) = instruction.get("arguments").and_then(Value::as_array) else {
                    return Err(TIR21);
                };
                let mut argument_kinds = Vec::new();
                for argument in arguments {
                    argument_kinds.push(check_ref(Some(argument), None, &value_types)?);
                }
                let callee = instruction
                    .get("callee")
                    .and_then(Value::as_str)
                    .expect("callee checked");
                if let Some(callee_signature) = declared_by_id
                    .get(callee)
                    .and_then(|function| function.get("signature"))
                    .and_then(signature_opt)
                {
                    if callee_signature.params.len() != argument_kinds.len() {
                        return Err(TIR22);
                    }
                    for (actual, expected) in argument_kinds.iter().zip(&callee_signature.params) {
                        if actual != expected {
                            return Err(TIR22);
                        }
                    }
                    let declared = type_kind(instruction.get("type"))?;
                    if declared != callee_signature.result {
                        return Err(TIR22);
                    }
                }
            }
            _ => {}
        }
    }

    match function.get("entry_block").and_then(Value::as_str) {
        Some(block) if is_prefixed_digits(block, b'b') => {
            if !block_ids.contains(block) {
                return Err(TIR22);
            }
        }
        _ => return Err(TIR21),
    }

    for block in &block_records {
        let terminator = block.get("terminator").expect("keys checked");
        let Some(map) = terminator.as_object() else {
            return Err(TIR19);
        };
        let Some(kind) = map.get("kind").and_then(Value::as_str) else {
            return Err(TIR21);
        };
        match kind {
            "return" => {
                check_keys(terminator, &["kind", "value"], None)?;
                check_ref(
                    terminator.get("value"),
                    Some(signature.result),
                    &value_types,
                )?;
            }
            "br" => {
                check_keys(terminator, &["kind", "target"], None)?;
                let target = terminator.get("target").and_then(Value::as_str);
                if !matches!(target, Some(target) if block_ids.contains(target)) {
                    return Err(TIR22);
                }
            }
            "cond_br" => {
                check_keys(
                    terminator,
                    &["kind", "cond", "then_block", "else_block"],
                    None,
                )?;
                check_ref(terminator.get("cond"), Some(Kind::Bool), &value_types)?;
                for field in ["then_block", "else_block"] {
                    let target = terminator.get(field).and_then(Value::as_str);
                    if !matches!(target, Some(target) if block_ids.contains(target)) {
                        return Err(TIR22);
                    }
                }
            }
            "unreachable" => {
                check_keys(terminator, &["kind"], None)?;
            }
            _ => return Err(TIR21),
        }
    }

    Ok(())
}

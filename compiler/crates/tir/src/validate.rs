use std::collections::{BTreeMap, BTreeSet};

use themis_diag::DiagnosticCode;

use crate::error::ValidationError;
use crate::json::Value;

pub const TIR_SCHEMA_VERSION: &str = "0.0.1";
pub const CANONICAL_FORM_VERSION: &str = "0.0.1";
pub const I64_MIN: i64 = i64::MIN;
pub const I64_MAX: i64 = i64::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarKind {
    I64,
    Bool,
    Unit,
}

impl ScalarKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ScalarKind::I64 => "i64",
            ScalarKind::Bool => "bool",
            ScalarKind::Unit => "unit",
        }
    }

    pub fn parse(kind: &str) -> Option<Self> {
        match kind {
            "i64" => Some(ScalarKind::I64),
            "bool" => Some(ScalarKind::Bool),
            "unit" => Some(ScalarKind::Unit),
            _ => None,
        }
    }
}

type SignatureKinds = (Vec<ScalarKind>, ScalarKind);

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

fn is_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    match bytes.next() {
        Some(b) if b.is_ascii_alphabetic() || b == b'_' => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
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

fn type_kind(
    value: Option<&Value>,
    path: &str,
    errors: &mut Vec<ValidationError>,
) -> Option<ScalarKind> {
    let Some(map) = value.and_then(Value::as_object) else {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            "type must be an object with only 'kind'",
        );
        return None;
    };
    if map.len() != 1 || !map.contains_key("kind") {
        issue(
            errors,
            DiagnosticCode::Tir21,
            path,
            "type must be an object with only 'kind'",
        );
        return None;
    }
    let kind = map.get("kind").and_then(Value::as_str);
    match kind.and_then(ScalarKind::parse) {
        Some(parsed) => Some(parsed),
        None => {
            issue(
                errors,
                DiagnosticCode::Tir21,
                path,
                format!("type kind {:?} is not in the closed set", kind),
            );
            None
        }
    }
}

fn signature_kinds(
    value: &Value,
    path: &str,
    errors: &mut Vec<ValidationError>,
) -> Option<SignatureKinds> {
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
    let mut param_kinds = Vec::new();
    for (index, param) in params.iter().enumerate() {
        let kind = type_kind(Some(param), &format!("{}.params[{}]", path, index), errors);
        let Some(kind) = kind else {
            return None;
        };
        param_kinds.push(kind);
    }
    let result = type_kind(value.get("result"), &format!("{}.result", path), errors)?;
    Some((param_kinds, result))
}

fn coverage(value: &Value, path: &str, errors: &mut Vec<ValidationError>) {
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
    for field in ["capabilities", "effects"] {
        if !map.contains_key(field) {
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
        if key != "capabilities" && key != "effects" {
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
    for field in ["capabilities", "effects"] {
        let item = map.get(field).and_then(Value::as_str);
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
}

fn binop_result_kind(op: &str) -> Option<ScalarKind> {
    match op {
        "add" | "sub" | "mul" => Some(ScalarKind::I64),
        "eq" | "lt" => Some(ScalarKind::Bool),
        _ => None,
    }
}

fn check_ref(
    value: Option<&Value>,
    path: &str,
    expected: Option<ScalarKind>,
    value_types: &BTreeMap<String, ScalarKind>,
    errors: &mut Vec<ValidationError>,
) -> Option<ScalarKind> {
    let Some(id) = value.and_then(Value::as_str) else {
        issue(errors, DiagnosticCode::Tir22, path, "expected v<digits>");
        return None;
    };
    if !is_prefixed_digits(id, b'v') {
        issue(errors, DiagnosticCode::Tir22, path, "expected v<digits>");
        return None;
    }
    let Some(kind) = value_types.get(id).copied() else {
        issue(
            errors,
            DiagnosticCode::Tir22,
            path,
            format!("unresolved value {}", id),
        );
        return None;
    };
    if let Some(expected_kind) = expected {
        if kind != expected_kind {
            issue(
                errors,
                DiagnosticCode::Tir22,
                path,
                format!(
                    "value {} has type {}, expected {}",
                    id,
                    kind.as_str(),
                    expected_kind.as_str()
                ),
            );
        }
    }
    Some(kind)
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
    if document.get("tir_schema_version").and_then(Value::as_str) != Some(TIR_SCHEMA_VERSION) {
        issue(
            &mut errors,
            DiagnosticCode::Tir21,
            "document.tir_schema_version",
            "unsupported version",
        );
    }
    if document
        .get("canonical_form_version")
        .and_then(Value::as_str)
        != Some(CANONICAL_FORM_VERSION)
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
    if !check_keys(
        module,
        &["module_id", "generation_id", "export_table", "functions"],
        "document.module",
        &mut errors,
    ) {
        return errors;
    }
    match module.get("module_id").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => {}
        _ => issue(
            &mut errors,
            DiagnosticCode::Tir21,
            "document.module.module_id",
            "expected non-empty string",
        ),
    }
    match module.get("generation_id").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => {}
        _ => issue(
            &mut errors,
            DiagnosticCode::Tir21,
            "document.module.generation_id",
            "expected non-empty string",
        ),
    }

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

    let mut declared_functions_by_id: BTreeMap<String, &Value> = BTreeMap::new();
    let mut declared_functions_by_symbol: BTreeMap<String, &Value> = BTreeMap::new();
    for candidate in functions {
        if candidate.as_object().is_none() {
            continue;
        }
        if let Some(id) = candidate.get("id").and_then(Value::as_str) {
            declared_functions_by_id
                .entry(id.to_string())
                .or_insert(candidate);
        }
        if let Some(symbol) = candidate.get("symbol_id").and_then(Value::as_str) {
            declared_functions_by_symbol
                .entry(symbol.to_string())
                .or_insert(candidate);
        }
    }

    let mut functions_by_id: BTreeMap<String, &Value> = BTreeMap::new();
    let mut functions_by_symbol: BTreeMap<String, &Value> = BTreeMap::new();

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

    for (index, function) in functions.iter().enumerate() {
        let path = format!("document.module.functions[{}]", index);
        if !check_keys_special(
            function,
            &FUNCTION_FIELDS,
            &path,
            &mut errors,
            Some(("coverage", DiagnosticCode::Tir20)),
        ) {
            continue;
        }
        let function_id = function.get("id").and_then(Value::as_str);
        match function_id {
            Some(id) if is_prefixed_digits(id, b'f') => {
                if functions_by_id.contains_key(id) {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.id", path),
                        format!("duplicate function id {}", id),
                    );
                }
            }
            _ => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.id", path),
                "expected f<digits>",
            ),
        }
        for field in ["symbol_id", "display_name"] {
            match function.get(field).and_then(Value::as_str) {
                Some(value) if !value.is_empty() => {}
                _ => issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.{}", path, field),
                    "expected non-empty string",
                ),
            }
        }
        let visibility = function.get("visibility").and_then(Value::as_str);
        if !matches!(visibility, Some("public" | "private")) {
            issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.visibility", path),
                "value is not in the closed set",
            );
        }
        let signature = signature_kinds(
            function.get("signature").expect("function keys checked"),
            &format!("{}.signature", path),
            &mut errors,
        );

        let arguments: &[Value] = match function.get("arguments") {
            Some(Value::Array(items)) => items,
            _ => {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.arguments", path),
                    "expected array",
                );
                &[]
            }
        };
        let mut value_types: BTreeMap<String, ScalarKind> = BTreeMap::new();
        for (arg_index, argument) in arguments.iter().enumerate() {
            let arg_path = format!("{}.arguments[{}]", path, arg_index);
            if !check_keys(argument, &["id", "type"], &arg_path, &mut errors) {
                continue;
            }
            let value_id = argument.get("id").and_then(Value::as_str);
            match value_id {
                Some(id) if is_prefixed_digits(id, b'v') => {
                    if value_types.contains_key(id) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.id", arg_path),
                            format!("duplicate value id {}", id),
                        );
                    } else {
                        let kind = type_kind(
                            argument.get("type"),
                            &format!("{}.type", arg_path),
                            &mut errors,
                        );
                        if let Some(kind) = kind {
                            value_types.insert(id.to_string(), kind);
                        }
                    }
                }
                _ => issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.id", arg_path),
                    "expected v<digits>",
                ),
            }
        }
        if let Some((param_kinds, _result_kind)) = &signature {
            let arg_kinds: Vec<Option<ScalarKind>> = arguments
                .iter()
                .map(|argument| {
                    argument
                        .get("id")
                        .and_then(Value::as_str)
                        .and_then(|id| value_types.get(id).copied())
                })
                .collect();
            let expected_kinds: Vec<Option<ScalarKind>> =
                param_kinds.iter().map(|kind| Some(*kind)).collect();
            if arg_kinds != expected_kinds {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir22,
                    &format!("{}.arguments", path),
                    "argument types do not match signature params",
                );
            }
        }
        coverage(
            function.get("coverage").expect("function keys checked"),
            &format!("{}.coverage", path),
            &mut errors,
        );

        let regions: &[Value] = match function.get("regions") {
            Some(Value::Array(items)) if !items.is_empty() => items,
            _ => {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.regions", path),
                    "expected non-empty array",
                );
                &[]
            }
        };
        let mut block_ids: BTreeSet<String> = BTreeSet::new();
        let mut block_records: Vec<(String, &Value)> = Vec::new();
        let mut region_ids: BTreeSet<String> = BTreeSet::new();
        for (region_index, region) in regions.iter().enumerate() {
            let region_path = format!("{}.regions[{}]", path, region_index);
            if !check_keys_special(
                region,
                &["id", "kind", "blocks", "coverage"],
                &region_path,
                &mut errors,
                Some(("coverage", DiagnosticCode::Tir20)),
            ) {
                continue;
            }
            let region_id = region.get("id").and_then(Value::as_str);
            match region_id {
                Some(id) if is_prefixed_digits(id, b'r') => {
                    if region_ids.contains(id) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.id", region_path),
                            format!("duplicate region id {}", id),
                        );
                    } else {
                        region_ids.insert(id.to_string());
                    }
                }
                _ => issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.id", region_path),
                    "expected r<digits>",
                ),
            }
            let region_kind = region.get("kind").and_then(Value::as_str);
            if !matches!(
                region_kind,
                Some("function_body" | "loop_body" | "branch" | "scope")
            ) {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.kind", region_path),
                    "value is not in the closed set",
                );
            }
            coverage(
                region.get("coverage").expect("region keys checked"),
                &format!("{}.coverage", region_path),
                &mut errors,
            );
            let blocks: &[Value] = match region.get("blocks") {
                Some(Value::Array(items)) => items,
                _ => {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.blocks", region_path),
                        "expected array",
                    );
                    &[]
                }
            };
            for (block_index, block) in blocks.iter().enumerate() {
                let block_path = format!("{}.blocks[{}]", region_path, block_index);
                if !check_keys_special(
                    block,
                    &["id", "instructions", "terminator"],
                    &block_path,
                    &mut errors,
                    Some(("terminator", DiagnosticCode::Tir19)),
                ) {
                    continue;
                }
                let block_id = block.get("id").and_then(Value::as_str);
                match block_id {
                    Some(id) if is_prefixed_digits(id, b'b') => {
                        if block_ids.contains(id) {
                            issue(
                                &mut errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.id", block_path),
                                format!("duplicate block id {}", id),
                            );
                        } else {
                            block_ids.insert(id.to_string());
                        }
                    }
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.id", block_path),
                        "expected b<digits>",
                    ),
                }
                block_records.push((block_path, block));
            }
        }

        let mut instruction_defs: Vec<(String, &Value)> = Vec::new();
        for (block_path, block) in &block_records {
            let instructions = match block.get("instructions") {
                Some(Value::Array(items)) => items,
                _ => {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.instructions", block_path),
                        "expected array",
                    );
                    continue;
                }
            };
            for (instruction_index, instruction) in instructions.iter().enumerate() {
                instruction_defs.push((
                    format!("{}.instructions[{}]", block_path, instruction_index),
                    instruction,
                ));
            }
        }

        for (instruction_path, instruction) in &instruction_defs {
            let kind = instruction.get("kind").and_then(Value::as_str);
            let in_closed_set = matches!(kind, Some("const" | "let" | "binop" | "call"));
            if !in_closed_set {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    instruction_path,
                    "instruction kind is not in the closed set",
                );
                continue;
            }
            let kind = kind.expect("closed set checked");
            let value_id = instruction.get("id").and_then(Value::as_str);
            let Some(value_id) = value_id.filter(|id| is_prefixed_digits(id, b'v')) else {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.id", instruction_path),
                    "expected v<digits>",
                );
                continue;
            };
            if value_types.contains_key(value_id) {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.id", instruction_path),
                    format!("duplicate value id {}", value_id),
                );
                continue;
            }
            match kind {
                "const" => {
                    if !check_keys(
                        instruction,
                        &["kind", "id", "type", "value"],
                        instruction_path,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let tkind = type_kind(
                        instruction.get("type"),
                        &format!("{}.type", instruction_path),
                        &mut errors,
                    );
                    let literal = instruction.get("value").expect("keys checked");
                    match tkind {
                        Some(ScalarKind::I64) => match literal {
                            Value::Int(_) => {}
                            _ => issue(
                                &mut errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.value", instruction_path),
                                "expected i64 integer",
                            ),
                        },
                        Some(ScalarKind::Bool) => {
                            if !matches!(literal, Value::Bool(_)) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.value", instruction_path),
                                    "expected bool",
                                );
                            }
                        }
                        Some(ScalarKind::Unit) => {
                            if !matches!(literal, Value::Null) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.value", instruction_path),
                                    "unit const value must be null",
                                );
                            }
                        }
                        None => {}
                    }
                    if let Some(kind) = tkind {
                        value_types.insert(value_id.to_string(), kind);
                    }
                }
                "let" => {
                    if !check_keys(
                        instruction,
                        &["kind", "id", "name", "type", "value"],
                        instruction_path,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let tkind = type_kind(
                        instruction.get("type"),
                        &format!("{}.type", instruction_path),
                        &mut errors,
                    );
                    let name = instruction.get("name").and_then(Value::as_str);
                    if !name.map(is_name).unwrap_or(false) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.name", instruction_path),
                            "expected identifier",
                        );
                    }
                    if let Some(kind) = tkind {
                        value_types.insert(value_id.to_string(), kind);
                    }
                }
                "binop" => {
                    if !check_keys(
                        instruction,
                        &["kind", "id", "op", "operands", "type"],
                        instruction_path,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let tkind = type_kind(
                        instruction.get("type"),
                        &format!("{}.type", instruction_path),
                        &mut errors,
                    );
                    let op = instruction.get("op").and_then(Value::as_str);
                    match op.and_then(binop_result_kind) {
                        Some(expected_kind) => {
                            if let Some(tkind) = tkind {
                                if tkind != expected_kind {
                                    issue(
                                        &mut errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.type", instruction_path),
                                        format!(
                                            "result type does not match binop {}",
                                            op.unwrap_or("")
                                        ),
                                    );
                                }
                            }
                        }
                        None => issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.op", instruction_path),
                            "value is not in the closed set",
                        ),
                    }
                    let operands_ok = matches!(
                        instruction.get("operands").and_then(Value::as_array),
                        Some(items) if items.len() == 2
                    );
                    if !operands_ok {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.operands", instruction_path),
                            "expected two values",
                        );
                    }
                    if let Some(kind) = tkind {
                        value_types.insert(value_id.to_string(), kind);
                    }
                }
                "call" => {
                    if !check_keys(
                        instruction,
                        &["kind", "id", "callee", "arguments", "type"],
                        instruction_path,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let tkind = type_kind(
                        instruction.get("type"),
                        &format!("{}.type", instruction_path),
                        &mut errors,
                    );
                    let callee = instruction.get("callee").and_then(Value::as_str);
                    match callee {
                        Some(callee) if is_prefixed_digits(callee, b'f') => {
                            if !declared_functions_by_id.contains_key(callee) {
                                issue(
                                    &mut errors,
                                    DiagnosticCode::Tir22,
                                    &format!("{}.callee", instruction_path),
                                    format!("unresolved function {}", callee),
                                );
                            }
                        }
                        _ => issue(
                            &mut errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.callee", instruction_path),
                            "expected f<digits>",
                        ),
                    }
                    if !matches!(instruction.get("arguments"), Some(Value::Array(_))) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir21,
                            &format!("{}.arguments", instruction_path),
                            "expected array",
                        );
                    }
                    if let Some(kind) = tkind {
                        value_types.insert(value_id.to_string(), kind);
                    }
                }
                _ => {}
            }
        }

        for (instruction_path, instruction) in &instruction_defs {
            if instruction.as_object().is_none() {
                continue;
            }
            let kind = instruction.get("kind").and_then(Value::as_str);
            match kind {
                Some("let") => {
                    if let Some(value) = instruction.get("value") {
                        if value.as_str().is_some() {
                            let ref_kind = check_ref(
                                Some(value),
                                &format!("{}.value", instruction_path),
                                None,
                                &value_types,
                                &mut errors,
                            );
                            if let Some(type_map) =
                                instruction.get("type").and_then(Value::as_object)
                            {
                                if let Some(ref_kind) = ref_kind {
                                    let raw = type_map.get("kind").and_then(Value::as_str);
                                    if raw != Some(ref_kind.as_str()) {
                                        issue(
                                            &mut errors,
                                            DiagnosticCode::Tir22,
                                            &format!("{}.type", instruction_path),
                                            "let type does not match its value",
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                Some("binop") => {
                    if let Some(operands) = instruction.get("operands").and_then(Value::as_array) {
                        if operands.len() == 2 {
                            for (operand_index, operand) in operands.iter().enumerate() {
                                check_ref(
                                    Some(operand),
                                    &format!("{}.operands[{}]", instruction_path, operand_index),
                                    Some(ScalarKind::I64),
                                    &value_types,
                                    &mut errors,
                                );
                            }
                        }
                    }
                }
                Some("call") => {
                    let callee = instruction.get("callee").and_then(Value::as_str);
                    let arguments = instruction.get("arguments").and_then(Value::as_array);
                    if let Some(arguments) = arguments {
                        for (arg_index, argument) in arguments.iter().enumerate() {
                            check_ref(
                                Some(argument),
                                &format!("{}.arguments[{}]", instruction_path, arg_index),
                                None,
                                &value_types,
                                &mut errors,
                            );
                        }
                    }
                    let callee_function =
                        callee.and_then(|callee| declared_functions_by_id.get(callee).copied());
                    if let (Some(callee_function), Some(arguments)) = (callee_function, arguments) {
                        if let Some(callee_signature) =
                            callee_function.get("signature").and_then(Value::as_object)
                        {
                            if let Some(params) =
                                callee_signature.get("params").and_then(Value::as_array)
                            {
                                if params.len() != arguments.len() {
                                    issue(
                                        &mut errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.arguments", instruction_path),
                                        "arity does not match callee signature",
                                    );
                                }
                            }
                            let result = callee_signature.get("result").and_then(Value::as_object);
                            let tkind = instruction.get("type").and_then(Value::as_object);
                            if let (Some(result), Some(tkind)) = (result, tkind) {
                                let result_kind = result.get("kind").and_then(Value::as_str);
                                let tkind_kind = tkind.get("kind").and_then(Value::as_str);
                                if result_kind != tkind_kind {
                                    issue(
                                        &mut errors,
                                        DiagnosticCode::Tir22,
                                        &format!("{}.type", instruction_path),
                                        "call type does not match callee result",
                                    );
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        let entry_block = function.get("entry_block").and_then(Value::as_str);
        match entry_block {
            Some(block) if is_prefixed_digits(block, b'b') => {
                if !block_ids.contains(block) {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir22,
                        &format!("{}.entry_block", path),
                        format!("unresolved block {}", block),
                    );
                }
            }
            _ => issue(
                &mut errors,
                DiagnosticCode::Tir21,
                &format!("{}.entry_block", path),
                "expected b<digits>",
            ),
        }

        for (block_path, block) in &block_records {
            let terminator = block.get("terminator").expect("block keys checked");
            let terminator_path = format!("{}.terminator", block_path);
            let Some(terminator_map) = terminator.as_object() else {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir19,
                    &terminator_path,
                    "expected object",
                );
                continue;
            };
            let kind = terminator_map.get("kind").and_then(Value::as_str);
            let Some(kind) = kind else {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.kind", terminator_path),
                    "value is not in the closed set",
                );
                continue;
            };
            if !matches!(kind, "return" | "br" | "cond_br" | "unreachable") {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    &format!("{}.kind", terminator_path),
                    "value is not in the closed set",
                );
                continue;
            }
            match kind {
                "return" => {
                    if !check_keys(
                        terminator,
                        &["kind", "value"],
                        &terminator_path,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let expected_result = signature.as_ref().map(|(_, result)| *result);
                    check_ref(
                        terminator.get("value"),
                        &format!("{}.value", terminator_path),
                        expected_result,
                        &value_types,
                        &mut errors,
                    );
                }
                "br" => {
                    if !check_keys(
                        terminator,
                        &["kind", "target"],
                        &terminator_path,
                        &mut errors,
                    ) {
                        continue;
                    }
                    let target = terminator.get("target").and_then(Value::as_str);
                    if !matches!(target, Some(target) if block_ids.contains(target)) {
                        issue(
                            &mut errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.target", terminator_path),
                            format!("unresolved block {:?}", target),
                        );
                    }
                }
                "cond_br" => {
                    if !check_keys(
                        terminator,
                        &["kind", "cond", "then_block", "else_block"],
                        &terminator_path,
                        &mut errors,
                    ) {
                        continue;
                    }
                    check_ref(
                        terminator.get("cond"),
                        &format!("{}.cond", terminator_path),
                        Some(ScalarKind::Bool),
                        &value_types,
                        &mut errors,
                    );
                    for field in ["then_block", "else_block"] {
                        let target = terminator.get(field).and_then(Value::as_str);
                        if !matches!(target, Some(target) if block_ids.contains(target)) {
                            issue(
                                &mut errors,
                                DiagnosticCode::Tir22,
                                &format!("{}.{}", terminator_path, field),
                                format!("unresolved block {:?}", target),
                            );
                        }
                    }
                }
                "unreachable" => {
                    check_keys(terminator, &["kind"], &terminator_path, &mut errors);
                }
                _ => {}
            }
        }

        if let Some(id) = function_id {
            if is_prefixed_digits(id, b'f') {
                functions_by_id.insert(id.to_string(), function);
            }
        }
        if let Some(symbol) = function.get("symbol_id").and_then(Value::as_str) {
            if !symbol.is_empty() {
                if functions_by_symbol.contains_key(symbol) {
                    issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.symbol_id", path),
                        format!("duplicate symbol id {}", symbol),
                    );
                } else {
                    functions_by_symbol.insert(symbol.to_string(), function);
                }
            }
        }
    }

    if let Some(export_table) = module.get("export_table") {
        if check_keys(
            export_table,
            &["schema_version", "exports"],
            "document.module.export_table",
            &mut errors,
        ) {
            if export_table.get("schema_version").and_then(Value::as_str)
                != Some(TIR_SCHEMA_VERSION)
            {
                issue(
                    &mut errors,
                    DiagnosticCode::Tir21,
                    "document.module.export_table.schema_version",
                    "unsupported version",
                );
            }
            let exports: &[Value] = match export_table.get("exports") {
                Some(Value::Array(items)) => items,
                _ => {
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
                if !check_keys(
                    entry,
                    &["symbol_id", "export_name", "signature"],
                    &path,
                    &mut errors,
                ) {
                    continue;
                }
                let symbol_id = entry.get("symbol_id").and_then(Value::as_str);
                let export_name = entry.get("export_name").and_then(Value::as_str);
                match export_name {
                    Some(name) if !name.is_empty() => {
                        if export_names.contains(name) {
                            issue(
                                &mut errors,
                                DiagnosticCode::Tir21,
                                &format!("{}.export_name", path),
                                format!("duplicate export name {}", name),
                            );
                        } else {
                            export_names.insert(name.to_string());
                        }
                    }
                    _ => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.export_name", path),
                        "expected non-empty string",
                    ),
                }
                let export_signature = signature_kinds(
                    entry.get("signature").expect("entry keys checked"),
                    &format!("{}.signature", path),
                    &mut errors,
                );
                match symbol_id {
                    None => issue(
                        &mut errors,
                        DiagnosticCode::Tir21,
                        &format!("{}.symbol_id", path),
                        "expected string",
                    ),
                    Some(symbol_id) => match declared_functions_by_symbol.get(symbol_id) {
                        None => issue(
                            &mut errors,
                            DiagnosticCode::Tir22,
                            &format!("{}.symbol_id", path),
                            format!("unresolved symbol {}", symbol_id),
                        ),
                        Some(function) => {
                            if let Some(export_signature) = export_signature {
                                if let Some(function_signature) =
                                    function.get("signature").and_then(Value::as_object)
                                {
                                    let params =
                                        function_signature.get("params").and_then(Value::as_array);
                                    let result =
                                        function_signature.get("result").and_then(Value::as_object);
                                    if let (Some(params), Some(result)) = (params, result) {
                                        let export_params: Vec<Option<&str>> = export_signature
                                            .0
                                            .iter()
                                            .map(|kind| Some(kind.as_str()))
                                            .collect();
                                        let function_params: Vec<Option<&str>> = params
                                            .iter()
                                            .map(|param| param.get("kind").and_then(Value::as_str))
                                            .collect();
                                        let export_result = Some(export_signature.1.as_str());
                                        let function_result =
                                            result.get("kind").and_then(Value::as_str);
                                        if export_params != function_params
                                            || export_result != function_result
                                        {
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
                        }
                    },
                }
            }
        }
    }

    errors
}

use std::collections::{BTreeMap, BTreeSet};

use themis_tir::{canonical_json, parse_json_strict, Value};

use crate::{
    CONTRACT_ID, DEFINED_BEHAVIOUR_SUBSET, PASS_ID, PASS_VERSION, PRESERVATION_CONTRACT,
    TIR_SCHEMA_VERSION,
};

pub struct OptMetadata {
    pub pass_id: &'static str,
    pub pass_version: &'static str,
    pub preservation_contract: &'static str,
    pub contract_id: &'static str,
    pub defined_behaviour_subset: &'static str,
    pub tir_schema_version: &'static str,
    pub supported_functions: usize,
    pub unsupported_functions: usize,
    pub folded_binops: usize,
    pub eliminated_instructions: usize,
}

impl OptMetadata {
    pub fn changed(&self) -> bool {
        self.folded_binops > 0 || self.eliminated_instructions > 0
    }

    pub fn to_json(&self) -> Value {
        let mut map = BTreeMap::new();
        map.insert(
            "pass_id".to_string(),
            Value::String(self.pass_id.to_string()),
        );
        map.insert(
            "pass_version".to_string(),
            Value::String(self.pass_version.to_string()),
        );
        map.insert(
            "preservation_contract".to_string(),
            Value::String(self.preservation_contract.to_string()),
        );
        map.insert(
            "contract_id".to_string(),
            Value::String(self.contract_id.to_string()),
        );
        map.insert(
            "defined_behaviour_subset".to_string(),
            Value::String(self.defined_behaviour_subset.to_string()),
        );
        map.insert(
            "tir_schema_version".to_string(),
            Value::String(self.tir_schema_version.to_string()),
        );
        map.insert(
            "supported_functions".to_string(),
            Value::Int(self.supported_functions as i64),
        );
        map.insert(
            "unsupported_functions".to_string(),
            Value::Int(self.unsupported_functions as i64),
        );
        map.insert(
            "folded_binops".to_string(),
            Value::Int(self.folded_binops as i64),
        );
        map.insert(
            "eliminated_instructions".to_string(),
            Value::Int(self.eliminated_instructions as i64),
        );
        map.insert("changed".to_string(), Value::Bool(self.changed()));
        Value::Object(map)
    }
}

pub struct OptOutput {
    pub document: Value,
    pub metadata: OptMetadata,
}

fn metadata() -> OptMetadata {
    OptMetadata {
        pass_id: PASS_ID,
        pass_version: PASS_VERSION,
        preservation_contract: PRESERVATION_CONTRACT,
        contract_id: CONTRACT_ID,
        defined_behaviour_subset: DEFINED_BEHAVIOUR_SUBSET,
        tir_schema_version: TIR_SCHEMA_VERSION,
        supported_functions: 0,
        unsupported_functions: 0,
        folded_binops: 0,
        eliminated_instructions: 0,
    }
}

fn object_mut(value: &mut Value) -> Option<&mut BTreeMap<String, Value>> {
    match value {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

fn array_mut(value: &mut Value) -> Option<&mut Vec<Value>> {
    match value {
        Value::Array(items) => Some(items),
        _ => None,
    }
}

fn scalar_kind(value: &Value) -> Option<&str> {
    let map = value.as_object()?;
    let kind = map.get("kind")?.as_str()?;
    if matches!(kind, "i64" | "bool" | "unit") {
        Some(kind)
    } else {
        None
    }
}

/// DB-1.0 type kinds: DB-0.1 scalars plus the bytes/text and function-value
/// types of the TIR 0.0.9 WP-27 surface (THEMIS-PRES-001 section 5.1).
fn db10_kind(value: &Value) -> Option<&'static str> {
    let map = value.as_object()?;
    let kind = map.get("kind")?.as_str()?;
    match kind {
        "i64" => Some("i64"),
        "bool" => Some("bool"),
        "unit" => Some("unit"),
        "text" => Some("text"),
        "bytes" => Some("bytes"),
        "fn" => Some("fn"),
        _ => None,
    }
}

fn has_no_generic_params(function: &Value) -> bool {
    match function.get("generic_params") {
        None => true,
        Some(Value::Array(items)) => items.is_empty(),
        Some(_) => false,
    }
}

fn db01_implied_check(entry: &Value) -> bool {
    let kind = entry.get("check_kind").and_then(Value::as_str);
    let behavior = entry.get("failure_behavior").and_then(Value::as_str);
    let mandatory = entry.get("mandatory").and_then(Value::as_bool);
    let policy = entry.get("policy_selected").and_then(Value::as_bool);
    // THEMIS-LANG-LDS-001 section 4.6 adds the recursion depth budget as a
    // resource_quota check with failure behavior panic_record; the reference
    // evaluator keeps executing DB-0.1 functions and never interprets the
    // check record itself, so the mandatory resource_quota record stays inside
    // the executed subset for either failure behavior.
    let behavior_implied = behavior == Some("trap")
        || (kind == Some("resource_quota") && behavior == Some("panic_record"));
    if !behavior_implied || mandatory != Some(true) || policy != Some(false) {
        return false;
    }
    let point = entry.get("program_point");
    let has_instruction = point
        .map(|p| p.get("instruction").is_some())
        .unwrap_or(false);
    match kind {
        Some("overflow") => has_instruction,
        Some("resource_quota") => point.is_some() && !has_instruction,
        _ => false,
    }
}

fn map_outside_db01(module: &BTreeMap<String, Value>) -> bool {
    if module.get("low_level").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    match module.get("runtime_checks") {
        // DB-0.1 5.2 requires checked i64 arithmetic (VM-07) and the 256-frame
        // call bound (VM-08); the mandatory trap checks that encode those two
        // rules stay inside the executable subset. Any other runtime check is
        // still outside DB-0.1.
        Some(Value::Array(items)) => !items.iter().all(db01_implied_check),
        _ => false,
    }
}

pub(crate) fn module_outside_db01(module: &Value) -> bool {
    module.as_object().map(map_outside_db01).unwrap_or(false)
}

fn edge_supported(edge: &Value) -> bool {
    // DB-0.1 5.1 allows cond_br targets with no block arguments; 5.3 places
    // block arguments on a terminator edge outside the subset.
    edge.get("target").and_then(Value::as_str).is_some()
        && edge
            .get("args")
            .and_then(Value::as_array)
            .is_some_and(|args| args.is_empty())
}

fn terminator_supported(terminator: &Value) -> bool {
    // DB-0.1 5.1 terminators are the closed pair return and cond_br; 5.3 places
    // br, block arguments and block parameters outside DB-0.1, and 5.4 says a
    // gate accepting them violates PRES-04.
    match terminator.get("kind").and_then(Value::as_str) {
        Some("return") => terminator.get("value").and_then(Value::as_str).is_some(),
        Some("cond_br") => {
            terminator.get("cond").and_then(Value::as_str).is_some()
                && terminator.get("then").map(edge_supported).unwrap_or(false)
                && terminator.get("else").map(edge_supported).unwrap_or(false)
        }
        _ => false,
    }
}

fn instruction_supported(instruction: &Value, functions_by_id: &BTreeMap<String, &Value>) -> bool {
    let Some(kind) = instruction.get("kind").and_then(Value::as_str) else {
        return false;
    };
    let Some(type_value) = instruction.get("type") else {
        return false;
    };
    let Some(type_kind) = scalar_kind(type_value) else {
        return false;
    };
    match kind {
        "const" => true,
        "let" => instruction.get("value").and_then(Value::as_str).is_some(),
        "binop" => {
            let Some(op) = instruction.get("op").and_then(Value::as_str) else {
                return false;
            };
            let expected = match op {
                "add" | "sub" | "mul" => "i64",
                "eq" | "lt" => "bool",
                _ => return false,
            };
            if type_kind != expected {
                return false;
            }
            match instruction.get("operands").and_then(Value::as_array) {
                Some(operands) if operands.len() == 2 => {
                    operands.iter().all(|item| item.as_str().is_some())
                }
                _ => false,
            }
        }
        "call" => {
            let Some(callee) = instruction.get("callee").and_then(Value::as_str) else {
                return false;
            };
            let Some(target) = functions_by_id.get(callee) else {
                return false;
            };
            has_no_generic_params(target)
                && instruction
                    .get("arguments")
                    .and_then(Value::as_array)
                    .is_some()
        }
        _ => false,
    }
}

/// DB-1.0 instruction admission: the DB-0.1 instructions plus the TIR 0.0.9
/// bytes conversions and equality, first-class function references and
/// indirect calls. Any other instruction is outside DB-1.0.
fn instruction_supported_db10(
    instruction: &Value,
    functions_by_id: &BTreeMap<String, &Value>,
) -> bool {
    let Some(kind) = instruction.get("kind").and_then(Value::as_str) else {
        return false;
    };
    let Some(type_value) = instruction.get("type") else {
        return false;
    };
    let Some(type_kind) = db10_kind(type_value) else {
        return false;
    };
    match kind {
        "bytes_from_text" => {
            type_kind == "bytes" && instruction.get("text").and_then(Value::as_str).is_some()
        }
        "text_from_bytes" => {
            type_kind == "text" && instruction.get("bytes").and_then(Value::as_str).is_some()
        }
        "bytes_eq" => {
            type_kind == "bool"
                && matches!(
                    instruction.get("op").and_then(Value::as_str),
                    Some("eq" | "ne")
                )
                && match instruction.get("operands").and_then(Value::as_array) {
                    Some(operands) if operands.len() == 2 => {
                        operands.iter().all(|item| item.as_str().is_some())
                    }
                    _ => false,
                }
        }
        "fn_ref" => {
            type_kind == "fn"
                && match instruction.get("symbol").and_then(Value::as_str) {
                    Some(symbol) => match functions_by_id.get(symbol) {
                        Some(target) => has_no_generic_params(target),
                        None => false,
                    },
                    None => false,
                }
        }
        "call_indirect" => {
            instruction.get("callee").and_then(Value::as_str).is_some()
                && instruction
                    .get("arguments")
                    .and_then(Value::as_array)
                    .is_some_and(|arguments| arguments.iter().all(|item| item.as_str().is_some()))
        }
        "const" => matches!(type_kind, "i64" | "bool" | "unit" | "text" | "bytes"),
        "let" => instruction.get("value").and_then(Value::as_str).is_some(),
        "binop" => {
            let Some(op) = instruction.get("op").and_then(Value::as_str) else {
                return false;
            };
            let expected = match op {
                "add" | "sub" | "mul" => "i64",
                "eq" | "lt" => "bool",
                _ => return false,
            };
            if type_kind != expected {
                return false;
            }
            match instruction.get("operands").and_then(Value::as_array) {
                Some(operands) if operands.len() == 2 => {
                    operands.iter().all(|item| item.as_str().is_some())
                }
                _ => false,
            }
        }
        "call" => {
            let Some(callee) = instruction.get("callee").and_then(Value::as_str) else {
                return false;
            };
            let Some(target) = functions_by_id.get(callee) else {
                return false;
            };
            has_no_generic_params(target)
                && instruction
                    .get("arguments")
                    .and_then(Value::as_array)
                    .is_some()
        }
        _ => false,
    }
}

/// DB-1.0 function admission: one `function_body` region with no block
/// parameters, `return`/`cond_br` terminators without branch arguments, and
/// every instruction admitted by `instruction_supported_db10`.
pub fn function_supported_db10(
    function: &Value,
    functions_by_id: &BTreeMap<String, &Value>,
) -> bool {
    if function.get("low_level").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    if !has_no_generic_params(function) {
        return false;
    }
    let Some(signature) = function.get("signature") else {
        return false;
    };
    let Some(params) = signature.get("params").and_then(Value::as_array) else {
        return false;
    };
    if !params.iter().all(|param| db10_kind(param).is_some()) {
        return false;
    }
    if signature.get("result").and_then(db10_kind).is_none() {
        return false;
    }
    let Some(arguments) = function.get("arguments").and_then(Value::as_array) else {
        return false;
    };
    if arguments.len() != params.len() {
        return false;
    }
    for (argument, param) in arguments.iter().zip(params.iter()) {
        let Some(arg_kind) = argument.get("type").and_then(db10_kind) else {
            return false;
        };
        if Some(arg_kind) != db10_kind(param) {
            return false;
        }
    }
    let Some(regions) = function.get("regions").and_then(Value::as_array) else {
        return false;
    };
    if regions.len() != 1 {
        return false;
    }
    let region = &regions[0];
    // DB-1.0 admits the allocating conversions in a function whose single
    // region is a `region_alloc` or `arena` region (the allocator/region
    // identifiers are recorded metadata with no observable DB-1.0 effect and
    // no `region_alloc` marker or `br` terminator is needed); plain
    // `function_body` regions carry the non-allocating DB-1.0 programs.
    if !matches!(
        region.get("kind").and_then(Value::as_str),
        Some("function_body" | "region_alloc" | "arena")
    ) {
        return false;
    }
    let Some(blocks) = region.get("blocks").and_then(Value::as_array) else {
        return false;
    };
    if blocks.is_empty() {
        return false;
    }
    for block in blocks {
        if let Some(params_value) = block.get("params") {
            match params_value {
                Value::Array(items) if items.is_empty() => {}
                _ => return false,
            }
        }
        let Some(instructions) = block.get("instructions").and_then(Value::as_array) else {
            return false;
        };
        if !instructions
            .iter()
            .all(|instruction| instruction_supported_db10(instruction, functions_by_id))
        {
            return false;
        }
        let Some(terminator) = block.get("terminator") else {
            return false;
        };
        if !terminator_supported(terminator) {
            return false;
        }
    }
    true
}

pub(crate) fn function_supported(
    function: &Value,
    functions_by_id: &BTreeMap<String, &Value>,
) -> bool {
    if function.get("low_level").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    if !has_no_generic_params(function) {
        return false;
    }
    let Some(signature) = function.get("signature") else {
        return false;
    };
    let Some(params) = signature.get("params").and_then(Value::as_array) else {
        return false;
    };
    if !params.iter().all(|param| scalar_kind(param).is_some()) {
        return false;
    }
    if signature.get("result").and_then(scalar_kind).is_none() {
        return false;
    }
    let Some(arguments) = function.get("arguments").and_then(Value::as_array) else {
        return false;
    };
    if arguments.len() != params.len() {
        return false;
    }
    for (argument, param) in arguments.iter().zip(params.iter()) {
        let Some(arg_kind) = argument.get("type").and_then(scalar_kind) else {
            return false;
        };
        if Some(arg_kind) != scalar_kind(param) {
            return false;
        }
    }
    let Some(regions) = function.get("regions").and_then(Value::as_array) else {
        return false;
    };
    if regions.len() != 1 {
        return false;
    }
    let region = &regions[0];
    if region.get("kind").and_then(Value::as_str) != Some("function_body") {
        return false;
    }
    let Some(blocks) = region.get("blocks").and_then(Value::as_array) else {
        return false;
    };
    if blocks.is_empty() {
        return false;
    }
    for block in blocks {
        if let Some(params_value) = block.get("params") {
            match params_value {
                Value::Array(items) if items.is_empty() => {}
                _ => return false,
            }
        }
        let Some(instructions) = block.get("instructions").and_then(Value::as_array) else {
            return false;
        };
        if !instructions
            .iter()
            .all(|instruction| instruction_supported(instruction, functions_by_id))
        {
            return false;
        }
        let Some(terminator) = block.get("terminator") else {
            return false;
        };
        if !terminator_supported(terminator) {
            return false;
        }
    }
    true
}

fn function_blocks_mut(function: &mut Value) -> Option<&mut Vec<Value>> {
    let map = object_mut(function)?;
    let regions = array_mut(map.get_mut("regions")?)?;
    let region = regions.first_mut()?;
    let region_map = object_mut(region)?;
    array_mut(region_map.get_mut("blocks")?)
}

fn fold_constants(function: &mut Value) -> usize {
    let mut folded = 0usize;
    let Some(blocks) = function_blocks_mut(function) else {
        return 0;
    };
    for block in blocks.iter_mut() {
        let mut constants: BTreeMap<String, (String, Value)> = BTreeMap::new();
        let Some(block_map) = object_mut(block) else {
            continue;
        };
        let Some(instructions_value) = block_map.get_mut("instructions") else {
            continue;
        };
        let Some(instructions) = array_mut(instructions_value) else {
            continue;
        };
        for instruction in instructions.iter_mut() {
            let replacement = {
                let Some(map) = instruction.as_object() else {
                    continue;
                };
                let Some(kind) = map.get("kind").and_then(Value::as_str) else {
                    continue;
                };
                let Some(id) = map.get("id").and_then(Value::as_str) else {
                    continue;
                };
                match kind {
                    "const" => {
                        if let (Some(type_kind), Some(literal)) = (
                            map.get("type").and_then(scalar_kind),
                            map.get("value").cloned(),
                        ) {
                            constants.insert(id.to_string(), (type_kind.to_string(), literal));
                        }
                        None
                    }
                    "binop" => {
                        let Some(op) = map.get("op").and_then(Value::as_str) else {
                            continue;
                        };
                        let Some(operands) = map.get("operands").and_then(Value::as_array) else {
                            continue;
                        };
                        if operands.len() != 2 {
                            continue;
                        }
                        let (Some(left_id), Some(right_id)) =
                            (operands[0].as_str(), operands[1].as_str())
                        else {
                            continue;
                        };
                        let (Some((left_kind, left_lit)), Some((right_kind, right_lit))) =
                            (constants.get(left_id), constants.get(right_id))
                        else {
                            continue;
                        };
                        if left_kind != "i64" || right_kind != "i64" {
                            continue;
                        }
                        let (Value::Int(left), Value::Int(right)) = (left_lit, right_lit) else {
                            continue;
                        };
                        let Some(original_type) = map.get("type").cloned() else {
                            continue;
                        };
                        match op {
                            "add" | "sub" | "mul" => {
                                if original_type.get("kind").and_then(Value::as_str) != Some("i64")
                                {
                                    continue;
                                }
                                let result = match op {
                                    "add" => left.checked_add(*right),
                                    "sub" => left.checked_sub(*right),
                                    "mul" => left.checked_mul(*right),
                                    _ => None,
                                };
                                let Some(result) = result else {
                                    continue;
                                };
                                let mut replacement = BTreeMap::new();
                                replacement
                                    .insert("kind".to_string(), Value::String("const".to_string()));
                                replacement.insert("id".to_string(), Value::String(id.to_string()));
                                replacement.insert("type".to_string(), original_type);
                                replacement.insert("value".to_string(), Value::Int(result));
                                Some((
                                    Value::Object(replacement),
                                    id.to_string(),
                                    "i64".to_string(),
                                    Value::Int(result),
                                ))
                            }
                            "eq" | "lt" => {
                                if original_type.get("kind").and_then(Value::as_str) != Some("bool")
                                {
                                    continue;
                                }
                                let result = if op == "eq" {
                                    left == right
                                } else {
                                    left < right
                                };
                                let mut replacement = BTreeMap::new();
                                replacement
                                    .insert("kind".to_string(), Value::String("const".to_string()));
                                replacement.insert("id".to_string(), Value::String(id.to_string()));
                                replacement.insert("type".to_string(), original_type);
                                replacement.insert("value".to_string(), Value::Bool(result));
                                Some((
                                    Value::Object(replacement),
                                    id.to_string(),
                                    "bool".to_string(),
                                    Value::Bool(result),
                                ))
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                }
            };
            if let Some((new_instruction, id, kind, literal)) = replacement {
                *instruction = new_instruction;
                constants.insert(id, (kind, literal));
                folded += 1;
            }
        }
    }
    folded
}

fn collect_used(function: &Value) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    let Some(blocks) = function
        .get("regions")
        .and_then(Value::as_array)
        .and_then(|regions| regions.first())
        .and_then(|region| region.get("blocks"))
        .and_then(Value::as_array)
    else {
        return used;
    };
    for block in blocks {
        if let Some(instructions) = block.get("instructions").and_then(Value::as_array) {
            for instruction in instructions {
                match instruction.get("kind").and_then(Value::as_str) {
                    Some("let") => {
                        if let Some(value) = instruction.get("value").and_then(Value::as_str) {
                            used.insert(value.to_string());
                        }
                    }
                    Some("binop") => {
                        if let Some(operands) =
                            instruction.get("operands").and_then(Value::as_array)
                        {
                            for operand in operands {
                                if let Some(id) = operand.as_str() {
                                    used.insert(id.to_string());
                                }
                            }
                        }
                    }
                    Some("call") => {
                        if let Some(arguments) =
                            instruction.get("arguments").and_then(Value::as_array)
                        {
                            for argument in arguments {
                                if let Some(id) = argument.as_str() {
                                    used.insert(id.to_string());
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let Some(terminator) = block.get("terminator") else {
            continue;
        };
        match terminator.get("kind").and_then(Value::as_str) {
            Some("return") => {
                if let Some(value) = terminator.get("value").and_then(Value::as_str) {
                    used.insert(value.to_string());
                }
            }
            Some("cond_br") => {
                if let Some(cond) = terminator.get("cond").and_then(Value::as_str) {
                    used.insert(cond.to_string());
                }
                for field in ["then", "else"] {
                    if let Some(edge) = terminator.get(field) {
                        if let Some(args) = edge.get("args").and_then(Value::as_array) {
                            for arg in args {
                                if let Some(id) = arg.as_str() {
                                    used.insert(id.to_string());
                                }
                            }
                        }
                    }
                }
            }
            Some("br") => {
                if let Some(args) = terminator.get("args").and_then(Value::as_array) {
                    for arg in args {
                        if let Some(id) = arg.as_str() {
                            used.insert(id.to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    used
}

fn eliminate_dead(function: &mut Value) -> usize {
    let mut total = 0usize;
    loop {
        let used = collect_used(function);
        let Some(blocks) = function_blocks_mut(function) else {
            break;
        };
        let mut removed = 0usize;
        for block in blocks.iter_mut() {
            let Some(block_map) = object_mut(block) else {
                continue;
            };
            let Some(instructions_value) = block_map.get_mut("instructions") else {
                continue;
            };
            let Some(instructions) = array_mut(instructions_value) else {
                continue;
            };
            let before = instructions.len();
            instructions.retain(|instruction| {
                let Some(kind) = instruction.get("kind").and_then(Value::as_str) else {
                    return true;
                };
                if kind != "const" && kind != "let" {
                    return true;
                }
                let Some(id) = instruction.get("id").and_then(Value::as_str) else {
                    return true;
                };
                used.contains(id)
            });
            removed += before - instructions.len();
        }
        total += removed;
        if removed == 0 {
            break;
        }
    }
    total
}

fn optimize_function(function: &mut Value, meta: &mut OptMetadata) {
    meta.folded_binops += fold_constants(function);
    meta.eliminated_instructions += eliminate_dead(function);
}

pub fn optimize_document(document: &Value) -> OptOutput {
    let mut document_out = document.clone();
    let mut meta = metadata();
    let Some(root) = document_out.as_object() else {
        return OptOutput {
            document: document_out,
            metadata: meta,
        };
    };
    let Some(module) = root.get("module") else {
        return OptOutput {
            document: document_out,
            metadata: meta,
        };
    };
    let functions: Vec<Value> = module
        .get("functions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if module_outside_db01(module) {
        meta.unsupported_functions = functions.len();
        return OptOutput {
            document: document_out,
            metadata: meta,
        };
    }
    let functions_by_id: BTreeMap<String, &Value> = functions
        .iter()
        .filter_map(|function| {
            function
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_string(), function))
        })
        .collect();
    let flags: Vec<bool> = functions
        .iter()
        .map(|function| function_supported(function, &functions_by_id))
        .collect();
    for flag in &flags {
        if *flag {
            meta.supported_functions += 1;
        } else {
            meta.unsupported_functions += 1;
        }
    }
    {
        let Some(root_mut) = object_mut(&mut document_out) else {
            return OptOutput {
                document: document_out,
                metadata: meta,
            };
        };
        let Some(module_mut) = root_mut.get_mut("module").and_then(object_mut) else {
            return OptOutput {
                document: document_out,
                metadata: meta,
            };
        };
        let Some(functions_mut) = module_mut.get_mut("functions").and_then(array_mut) else {
            return OptOutput {
                document: document_out,
                metadata: meta,
            };
        };
        for (index, function) in functions_mut.iter_mut().enumerate() {
            if flags.get(index).copied().unwrap_or(false) {
                optimize_function(function, &mut meta);
            }
        }
    }
    OptOutput {
        document: document_out,
        metadata: meta,
    }
}

pub fn optimize_bytes(bytes: &[u8]) -> Result<OptOutput, String> {
    let document = parse_json_strict(bytes).map_err(|error| error.to_string())?;
    let output = optimize_document(&document);
    let canonical = canonical_json(&output.document).map_err(|error| error.to_string())?;
    let reparsed = parse_json_strict(&canonical).map_err(|error| error.to_string())?;
    Ok(OptOutput {
        document: reparsed,
        metadata: output.metadata,
    })
}

pub fn inject_defect(document: &Value) -> Value {
    let mut document_out = document.clone();
    let Some(module) = object_mut(&mut document_out)
        .and_then(|root| root.get_mut("module"))
        .and_then(object_mut)
    else {
        return document_out;
    };
    if map_outside_db01(module) {
        return document_out;
    }
    let functions_snapshot = module
        .get("functions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let functions_by_id: BTreeMap<String, &Value> = functions_snapshot
        .iter()
        .filter_map(|function| {
            function
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_string(), function))
        })
        .collect();
    let flags: Vec<bool> = functions_snapshot
        .iter()
        .map(|function| function_supported(function, &functions_by_id))
        .collect();
    let Some(functions_mut) = module.get_mut("functions").and_then(array_mut) else {
        return document_out;
    };
    for (index, function) in functions_mut.iter_mut().enumerate() {
        if !flags.get(index).copied().unwrap_or(false) {
            continue;
        }
        let Some(blocks) = function_blocks_mut(function) else {
            continue;
        };
        let mut changed = false;
        for block in blocks.iter_mut() {
            let Some(block_map) = object_mut(block) else {
                continue;
            };
            let Some(instructions_value) = block_map.get_mut("instructions") else {
                continue;
            };
            let Some(instructions) = array_mut(instructions_value) else {
                continue;
            };
            for instruction in instructions.iter_mut() {
                let Some(map) = object_mut(instruction) else {
                    continue;
                };
                let is_i64_const = map.get("kind").and_then(Value::as_str) == Some("const")
                    && map
                        .get("type")
                        .and_then(|value| value.get("kind"))
                        .and_then(Value::as_str)
                        == Some("i64");
                if !is_i64_const {
                    continue;
                }
                let Some(Value::Int(value)) = map.get("value") else {
                    continue;
                };
                let next = value.wrapping_add(1);
                map.insert("value".to_string(), Value::Int(next));
                changed = true;
                break;
            }
            if changed {
                break;
            }
        }
    }
    document_out
}

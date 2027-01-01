// SPDX-License-Identifier: Apache-2.0

//! Conservative automatic-parallelization Stage A analysis over TIR
//! (`docs/design/runtime-task-scheduler.md` section 6.4).
//!
//! This module is an **analysis and report only**. It never spawns tasks,
//! changes TIR, emits code or alters existing default outputs. The report
//! lists proven candidate regions with their proof facts and an explicit
//! do-not-parallelize reason list for every rejected function or candidate
//! region. Missing information is always treated as "do not parallelize".
//!
//! Proof scope (conservative by construction):
//! - only straight-line independent `let` right-hand sides and call-argument
//!   computations are considered (candidates 1 and 2 of section 6.2);
//! - the enclosing function must be effect-free, capability/region/task-free,
//!   non-low-level, coverage-complete and non-trapping;
//! - only direct local calls to non-generic, non-recursive, pure-total
//!   functions are accepted; dynamic, indirect, external, specialized and
//!   unknown calls are rejected;
//! - i64 `add`/`sub`/`mul`/`div`/`rem` are accepted only when every operand is
//!   a compile-time i64 constant and the checked operation is proven in range
//!   (and non-zero for `div`/`rem`); all other checked arithmetic is rejected
//!   with the associated runtime-check ids in the reason;
//! - loops (`loop_body` regions or CFG back edges), recursion (call cycles)
//!   and structured tasks/scopes are always rejected. Stage A has no
//!   bounded-loop or bounded-recursion proof;
//! - candidate regions must exceed a deterministic work-unit threshold.

use std::collections::{BTreeMap, BTreeSet};

use themis_tir::{canonical_json, parse_json_strict, validate_document, Value};

pub const REPORT_SCHEMA_VERSION: &str = "themis.auto_parallel_report.v1";
pub const REPORT_RECORD_KIND: &str = "auto_parallel_analysis";
pub const ANALYSIS_PASS_ID: &str = "themis-tir-opt-auto-parallel";
pub const ANALYSIS_PASS_VERSION: &str = "0.1.0";
pub const ANALYSIS_STAGE: &str = "A";
/// Default deterministic work-unit threshold for a candidate computation.
pub const DEFAULT_MIN_COST: u64 = 4;
/// Default runtime recursion budget when `metadata.recursion_budget` is absent
/// (THEMIS-LANG-LDS-001 section 4.6 / TIR schema section 1.2.3).
pub const DEFAULT_RECURSION_BUDGET: i64 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalysisOptions {
    /// Minimum work units for each parallelizable binding RHS / argument
    /// computation. Must be at least 1.
    pub min_cost: u64,
}

impl Default for AnalysisOptions {
    fn default() -> Self {
        AnalysisOptions {
            min_cost: DEFAULT_MIN_COST,
        }
    }
}

/// Analyze a parsed TIR document. The document is validated first; invalid
/// input is an error, never a partial report.
pub fn analyze_document(document: &Value, options: &AnalysisOptions) -> Result<Value, String> {
    if options.min_cost == 0 {
        return Err("min-cost must be at least 1".to_string());
    }
    let errors = validate_document(document);
    if !errors.is_empty() {
        let summary = errors
            .iter()
            .take(4)
            .map(|error| format!("{}: {} at {}", error.code, error.message, error.path))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("invalid TIR document: {}", summary));
    }
    let model = ModuleModel::build(document)?;
    Ok(analyze_model(&model, options))
}

/// Parse, validate and analyze TIR JSON bytes.
pub fn analyze_bytes(bytes: &[u8], options: &AnalysisOptions) -> Result<Value, String> {
    let document =
        parse_json_strict(bytes).map_err(|error| format!("invalid TIR JSON: {}", error))?;
    analyze_document(&document, options)
}

/// Canonical JSON report for TIR bytes (single line, no trailing newline).
pub fn analyze_json(bytes: &[u8], options: &AnalysisOptions) -> Result<String, String> {
    let report = analyze_bytes(bytes, options)?;
    let bytes = canonical_json(&report).map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

// ---------------------------------------------------------------------------
// Report value helpers
// ---------------------------------------------------------------------------

fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn integer(value: u64) -> Value {
    Value::Int(value as i64)
}

fn boolean(value: bool) -> Value {
    Value::Bool(value)
}

fn array(items: Vec<Value>) -> Value {
    Value::Array(items)
}

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn str_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn array_field<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn type_kind(value: &Value) -> &str {
    value.get("kind").and_then(Value::as_str).unwrap_or("")
}

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Reason {
    code: String,
    detail: String,
}

impl Reason {
    fn new(code: &str, detail: impl Into<String>) -> Self {
        Reason {
            code: code.to_string(),
            detail: detail.into(),
        }
    }
}

fn sort_reasons(reasons: &mut Vec<Reason>) {
    reasons.sort();
    reasons.dedup();
}

fn reasons_value(reasons: &[Reason]) -> Value {
    array(
        reasons
            .iter()
            .map(|reason| {
                object(vec![
                    ("code", string(&reason.code)),
                    ("detail", string(&reason.detail)),
                ])
            })
            .collect(),
    )
}

#[derive(Debug, Clone)]
struct InstructionModel {
    id: String,
    kind: String,
    block_id: String,
    position: usize,
    raw: Value,
    uses: Vec<String>,
}

#[derive(Debug, Clone)]
struct BlockModel {
    id: String,
    region_id: String,
    region_kind: String,
    instruction_indices: Vec<usize>,
    terminator: Value,
}

#[derive(Debug, Clone)]
struct CheckModel {
    id: String,
    kind: String,
    condition: String,
    failure_behavior: String,
    function_id: String,
    block_id: String,
    instruction: Option<String>,
}

#[derive(Debug, Clone)]
struct FunctionModel {
    id: String,
    display_name: String,
    symbol_id: String,
    visibility: String,
    effects: Vec<String>,
    coverage: Value,
    low_level: bool,
    generic_params: Vec<String>,
    lifetime_params: Vec<String>,
    raw: Value,
    blocks: Vec<BlockModel>,
    flat: Vec<InstructionModel>,
    defs: BTreeMap<String, usize>,
    checks: Vec<CheckModel>,
    missing_check_ids: Vec<String>,
    instruction_checks: BTreeMap<String, Vec<CheckModel>>,
    function_checks: Vec<CheckModel>,
    call_sites: Vec<(String, String)>,
    direct_callees: BTreeSet<String>,
    unknown_callee_calls: Vec<(String, String)>,
}

impl FunctionModel {
    fn instruction(&self, id: &str) -> Option<&InstructionModel> {
        self.defs.get(id).map(|index| &self.flat[*index])
    }
}

struct ModuleModel {
    schema_version: String,
    canonical_form_version: String,
    module_id: String,
    module_name: String,
    source_revision: String,
    recursion_budget: i64,
    recursion_budget_source: String,
    functions: Vec<FunctionModel>,
    function_index: BTreeMap<String, usize>,
    const_decls: BTreeMap<String, i64>,
    enum_decls: BTreeMap<String, Value>,
    impl_methods: BTreeSet<String>,
}

fn collect_value_uses(
    value: &Value,
    kind: &str,
    defined: &BTreeSet<String>,
    own_id: &str,
    out: &mut BTreeSet<String>,
) {
    match value {
        Value::String(text) => {
            if text != own_id && defined.contains(text) {
                out.insert(text.clone());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_value_uses(item, kind, defined, own_id, out);
            }
        }
        Value::Object(map) => {
            for (key, nested) in map {
                if key == "type" || key == "id" {
                    continue;
                }
                let include_callee = key == "callee" && kind == "call_indirect";
                if matches!(
                    key.as_str(),
                    "kind"
                        | "op"
                        | "name"
                        | "variant"
                        | "field"
                        | "case"
                        | "tier"
                        | "allocator"
                        | "region"
                        | "task"
                        | "scope"
                        | "token"
                        | "boundary"
                        | "capability"
                        | "symbol"
                        | "conversion_relation_id"
                        | "path_id"
                        | "construct"
                        | "source_text"
                        | "runtime_check_id"
                        | "parent_scope"
                        | "module_id"
                        | "export_name"
                        | "export_version"
                        | "class"
                        | "termination"
                        | "enum"
                        | "path"
                        | "element_type"
                ) && !include_callee
                {
                    continue;
                }
                if key == "callee" && !include_callee {
                    continue;
                }
                collect_value_uses(nested, kind, defined, own_id, out);
            }
        }
        _ => {}
    }
}

fn build_function(raw: &Value) -> Result<FunctionModel, String> {
    let id = str_field(raw, "id").to_string();
    let display_name = str_field(raw, "display_name").to_string();
    let symbol_id = str_field(raw, "symbol_id").to_string();
    let visibility = str_field(raw, "visibility").to_string();
    let effects = array_field(raw, "effects")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect::<Vec<_>>();
    let coverage = raw
        .get("coverage")
        .cloned()
        .ok_or_else(|| format!("function {} has no coverage", id))?;
    let low_level = raw
        .get("low_level")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let generic_params = array_field(raw, "generic_params")
        .iter()
        .filter_map(|param| param.get("name").and_then(Value::as_str))
        .map(str::to_string)
        .collect::<Vec<_>>();
    let lifetime_params = array_field(raw, "lifetime_params")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect::<Vec<_>>();

    let mut defined: BTreeSet<String> = BTreeSet::new();
    for argument in array_field(raw, "arguments") {
        if let Some(arg_id) = argument.get("id").and_then(Value::as_str) {
            defined.insert(arg_id.to_string());
        }
    }

    let mut blocks: Vec<BlockModel> = Vec::new();
    let mut flat: Vec<InstructionModel> = Vec::new();
    let mut defs: BTreeMap<String, usize> = BTreeMap::new();
    for region in array_field(raw, "regions") {
        let region_id = str_field(region, "id").to_string();
        let region_kind = str_field(region, "kind").to_string();
        for block in array_field(region, "blocks") {
            let block_id = str_field(block, "id").to_string();
            for param in array_field(block, "params") {
                defined.insert(str_field(param, "id").to_string());
            }
            let mut instruction_indices = Vec::new();
            for instruction in array_field(block, "instructions") {
                let inst_id = str_field(instruction, "id").to_string();
                let position = flat.len();
                defined.insert(inst_id.clone());
                defs.insert(inst_id.clone(), position);
                instruction_indices.push(position);
                flat.push(InstructionModel {
                    id: inst_id,
                    kind: str_field(instruction, "kind").to_string(),
                    block_id: block_id.clone(),
                    position,
                    raw: instruction.clone(),
                    uses: Vec::new(),
                });
            }
            blocks.push(BlockModel {
                id: block_id,
                region_id: region_id.clone(),
                region_kind: region_kind.clone(),
                instruction_indices,
                terminator: block.get("terminator").cloned().unwrap_or(Value::Null),
            });
        }
    }
    let mut call_sites = Vec::new();
    let mut direct_callees = BTreeSet::new();
    let mut unknown_callee_calls = Vec::new();
    for instruction in &mut flat {
        let mut uses = BTreeSet::new();
        collect_value_uses(
            &instruction.raw,
            &instruction.kind,
            &defined,
            &instruction.id,
            &mut uses,
        );
        instruction.uses = uses.into_iter().collect();
    }
    for instruction in &flat {
        if instruction.kind == "call" {
            let callee = str_field(&instruction.raw, "callee").to_string();
            call_sites.push((instruction.id.clone(), callee.clone()));
            direct_callees.insert(callee);
        }
    }
    // Unknown/specialized callees are computed in the module pass; keep all
    // call sites here. `unknown_callee_calls` is filled by the caller.
    unknown_callee_calls.clear();

    Ok(FunctionModel {
        id,
        display_name,
        symbol_id,
        visibility,
        effects,
        coverage,
        low_level,
        generic_params,
        lifetime_params,
        raw: raw.clone(),
        blocks,
        flat,
        defs,
        checks: Vec::new(),
        missing_check_ids: Vec::new(),
        instruction_checks: BTreeMap::new(),
        function_checks: Vec::new(),
        call_sites,
        direct_callees,
        unknown_callee_calls,
    })
}

impl ModuleModel {
    fn build(document: &Value) -> Result<ModuleModel, String> {
        let module = document
            .get("module")
            .ok_or_else(|| "TIR document has no module".to_string())?;
        let schema_version = str_field(document, "tir_schema_version").to_string();
        let canonical_form_version = str_field(document, "canonical_form_version").to_string();
        let source_revision = str_field(document, "source_revision").to_string();
        let module_id = str_field(module, "module_id").to_string();
        let module_name = str_field(module, "module_name").to_string();

        let mut functions = Vec::new();
        for raw_function in array_field(module, "functions") {
            functions.push(build_function(raw_function)?);
        }
        let mut function_index = BTreeMap::new();
        for (index, function) in functions.iter().enumerate() {
            function_index.insert(function.id.clone(), index);
        }

        let metadata = module.get("metadata").cloned().unwrap_or(Value::Null);
        let (recursion_budget, recursion_budget_source) = match metadata.get("recursion_budget") {
            Some(budget) => (
                budget
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(DEFAULT_RECURSION_BUDGET),
                budget
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    .to_string(),
            ),
            None => (DEFAULT_RECURSION_BUDGET, "default".to_string()),
        };

        let mut const_decls = BTreeMap::new();
        let mut enum_decls = BTreeMap::new();
        let mut impl_methods = BTreeSet::new();
        for declaration in array_field(module, "declarations") {
            match str_field(declaration, "kind") {
                "const" => {
                    let ty = declaration.get("type").cloned().unwrap_or(Value::Null);
                    if type_kind(&ty) == "i64" {
                        if let Some(value) = declaration.get("value").and_then(Value::as_i64) {
                            if let Some(symbol) =
                                declaration.get("symbol_id").and_then(Value::as_str)
                            {
                                const_decls.insert(symbol.to_string(), value);
                            }
                        }
                    }
                }
                "enum" => {
                    if let Some(name) = declaration.get("name").and_then(Value::as_str) {
                        enum_decls.insert(name.to_string(), declaration.clone());
                    }
                }
                "impl" => {
                    for method in array_field(declaration, "methods") {
                        if let Some(method_id) = method.as_str() {
                            impl_methods.insert(method_id.to_string());
                        }
                    }
                }
                _ => {}
            }
        }

        // Attach runtime-check records to their function and program point.
        let mut checks_by_id: BTreeMap<String, CheckModel> = BTreeMap::new();
        for raw_check in array_field(module, "runtime_checks") {
            let id = str_field(raw_check, "check_id").to_string();
            let point = raw_check
                .get("program_point")
                .cloned()
                .unwrap_or(Value::Null);
            let check = CheckModel {
                id: id.clone(),
                kind: str_field(raw_check, "check_kind").to_string(),
                condition: str_field(raw_check, "condition").to_string(),
                failure_behavior: str_field(raw_check, "failure_behavior").to_string(),
                function_id: str_field(&point, "function").to_string(),
                block_id: str_field(&point, "block").to_string(),
                instruction: point
                    .get("instruction")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            checks_by_id.insert(id, check);
        }
        for function in &mut functions {
            let mut attached: BTreeMap<String, CheckModel> = BTreeMap::new();
            let mut listed_ids: BTreeSet<String> = BTreeSet::new();
            if let Some(raw_ids) = function
                .raw
                .get("runtime_check_ids")
                .and_then(Value::as_array)
            {
                for raw_id in raw_ids {
                    if let Some(id) = raw_id.as_str() {
                        listed_ids.insert(id.to_string());
                    }
                }
            }
            for instruction in &function.flat {
                if let Some(id) = instruction
                    .raw
                    .get("runtime_check_id")
                    .and_then(Value::as_str)
                {
                    listed_ids.insert(id.to_string());
                }
            }
            for id in &listed_ids {
                match checks_by_id.get(id) {
                    Some(check) if check.function_id == function.id => {
                        attached.insert(id.clone(), check.clone());
                    }
                    Some(_) => {
                        function.missing_check_ids.push(id.clone());
                    }
                    None => function.missing_check_ids.push(id.clone()),
                }
            }
            for check in checks_by_id.values() {
                if check.function_id == function.id {
                    attached
                        .entry(check.id.clone())
                        .or_insert_with(|| check.clone());
                }
            }
            function.checks = attached.into_values().collect();
            function
                .checks
                .sort_by(|left, right| left.id.cmp(&right.id));
            for check in &function.checks {
                match &check.instruction {
                    Some(instruction_id) => function
                        .instruction_checks
                        .entry(instruction_id.clone())
                        .or_default()
                        .push(check.clone()),
                    None => function.function_checks.push(check.clone()),
                }
            }
            function.missing_check_ids.sort();
            function.missing_check_ids.dedup();
        }
        // Classify calls to unknown/specialized callees after all functions are
        // known.
        for function in &mut functions {
            for (instruction_id, callee) in &function.call_sites {
                if !function_index.contains_key(callee) {
                    function
                        .unknown_callee_calls
                        .push((instruction_id.clone(), callee.clone()));
                }
            }
        }

        Ok(ModuleModel {
            schema_version,
            canonical_form_version,
            module_id,
            module_name,
            source_revision,
            recursion_budget,
            recursion_budget_source,
            functions,
            function_index,
            const_decls,
            enum_decls,
            impl_methods,
        })
    }
}

// ---------------------------------------------------------------------------
// Instruction evaluation and constant proofs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct InstructionEval {
    reasons: Vec<Reason>,
    const_arithmetic_proven: bool,
    f64_arithmetic: bool,
    call_callee: Option<String>,
}

fn eval_checked_i64(op: &str, left: i64, right: i64) -> Option<i64> {
    match op {
        "add" => left.checked_add(right),
        "sub" => left.checked_sub(right),
        "mul" => left.checked_mul(right),
        "div" => left.checked_div(right),
        "rem" => left.checked_rem(right),
        _ => None,
    }
}

fn constant_i64_inner(
    module: &ModuleModel,
    function: &FunctionModel,
    value_id: &str,
    memo: &mut BTreeMap<String, Option<i64>>,
    visiting: &mut BTreeSet<String>,
) -> Option<i64> {
    if let Some(cached) = memo.get(value_id) {
        return *cached;
    }
    if !visiting.insert(value_id.to_string()) {
        return None;
    }
    let result = (|| {
        let index = *function.defs.get(value_id)?;
        let instruction = &function.flat[index];
        match instruction.kind.as_str() {
            "const" => {
                if type_kind(instruction.raw.get("type")?) != "i64" {
                    return None;
                }
                instruction.raw.get("value").and_then(Value::as_i64)
            }
            "let" => {
                let value = instruction.raw.get("value").and_then(Value::as_str)?;
                constant_i64_inner(module, function, value, memo, visiting)
            }
            "const_ref" => {
                let symbol = instruction.raw.get("symbol").and_then(Value::as_str)?;
                module.const_decls.get(symbol).copied()
            }
            "binop" => {
                let ty = instruction.raw.get("type")?;
                if type_kind(ty) != "i64" {
                    return None;
                }
                let op = instruction.raw.get("op").and_then(Value::as_str)?;
                let operands = instruction.raw.get("operands").and_then(Value::as_array)?;
                if operands.len() != 2 {
                    return None;
                }
                let left =
                    constant_i64_inner(module, function, operands[0].as_str()?, memo, visiting)?;
                let right =
                    constant_i64_inner(module, function, operands[1].as_str()?, memo, visiting)?;
                eval_checked_i64(op, left, right)
            }
            "int_bitwise" => {
                let op = instruction.raw.get("op").and_then(Value::as_str)?;
                let operands = instruction.raw.get("operands").and_then(Value::as_array)?;
                let mut values: Vec<i64> = Vec::new();
                for operand in operands {
                    values.push(constant_i64_inner(
                        module,
                        function,
                        operand.as_str()?,
                        memo,
                        visiting,
                    )?);
                }
                match (op, values.as_slice()) {
                    ("not", [value]) => Some(!*value),
                    ("xor", [left, right]) => Some(left ^ right),
                    ("and", [left, right]) => Some(left & right),
                    ("or", [left, right]) => Some(left | right),
                    ("shl", [left, right]) => Some(left.wrapping_shl((*right & 63) as u32)),
                    ("shr", [left, right]) => Some(left.wrapping_shr((*right & 63) as u32)),
                    _ => None,
                }
            }
            "unary" => None,
            _ => None,
        }
    })();
    visiting.remove(value_id);
    memo.insert(value_id.to_string(), result);
    result
}

fn constant_i64(module: &ModuleModel, function: &FunctionModel, value_id: &str) -> Option<i64> {
    let mut memo = BTreeMap::new();
    let mut visiting = BTreeSet::new();
    constant_i64_inner(module, function, value_id, &mut memo, &mut visiting)
}

fn check_ids_for_instruction(function: &FunctionModel, instruction_id: &str) -> Vec<String> {
    function
        .instruction_checks
        .get(instruction_id)
        .map(|checks| checks.iter().map(|check| check.id.clone()).collect())
        .unwrap_or_default()
}

fn eval_instruction(
    module: &ModuleModel,
    function: &FunctionModel,
    instruction: &InstructionModel,
) -> InstructionEval {
    let mut eval = InstructionEval::default();
    match instruction.kind.as_str() {
        "const" | "let" | "const_ref" | "unary" | "tuple" | "record_literal" | "variant"
        | "field" | "array_literal" | "ok" | "err" | "some" | "none" | "text_len"
        | "text_byte_at" | "bytes_len" | "bytes_get" | "int_bitwise" | "bytes_eq" => {}
        "binop" => {
            let op = str_field(&instruction.raw, "op");
            let ty = instruction.raw.get("type").cloned().unwrap_or(Value::Null);
            let kind = type_kind(&ty);
            if matches!(op, "add" | "sub" | "mul" | "div" | "rem") {
                if kind == "i64" {
                    let operands = array_field(&instruction.raw, "operands");
                    let proven = if operands.len() == 2 {
                        match (
                            constant_i64(module, function, operands[0].as_str().unwrap_or("")),
                            constant_i64(module, function, operands[1].as_str().unwrap_or("")),
                        ) {
                            (Some(left), Some(right)) => {
                                eval_checked_i64(op, left, right).is_some()
                            }
                            _ => false,
                        }
                    } else {
                        false
                    };
                    if proven {
                        eval.const_arithmetic_proven = true;
                    } else {
                        let code = if matches!(op, "div" | "rem") {
                            "division_or_remainder_potential_trap"
                        } else {
                            "checked_arithmetic_potential_trap"
                        };
                        let check_ids = check_ids_for_instruction(function, &instruction.id);
                        let check_note = if check_ids.is_empty() {
                            "no runtime-check record is attached; checked i64 arithmetic is still potentially trapping".to_string()
                        } else {
                            format!("runtime check(s) {}", check_ids.join(", "))
                        };
                        eval.reasons.push(Reason::new(
                            code,
                            format!(
                                "instruction `{}` in `{}.{}` performs checked i64 `{}` on non-constant or out-of-range operands; {}",
                                instruction.id, function.id, instruction.block_id, op, check_note
                            ),
                        ));
                    }
                } else if kind == "f64" {
                    // TIR emits no overflow/divide-by-zero runtime check for f64
                    // arithmetic; IEEE operations are total. Any attached check
                    // record is still rejected below in check evaluation.
                    eval.f64_arithmetic = true;
                } else {
                    eval.reasons.push(Reason::new(
                        "unknown_instruction_kind",
                        format!(
                            "instruction `{}` in `{}.{}` has unsupported arithmetic type `{}`",
                            instruction.id, function.id, instruction.block_id, kind
                        ),
                    ));
                }
            } else if !matches!(op, "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "and" | "or") {
                eval.reasons.push(Reason::new(
                    "unknown_instruction_kind",
                    format!(
                        "instruction `{}` in `{}.{}` has unsupported binop `{}`",
                        instruction.id, function.id, instruction.block_id, op
                    ),
                ));
            }
        }
        "call" => {
            let callee = str_field(&instruction.raw, "callee").to_string();
            if module.function_index.contains_key(&callee) {
                eval.call_callee = Some(callee);
            } else {
                eval.reasons.push(Reason::new(
                    "specialized_or_unknown_callee",
                    format!(
                        "instruction `{}` in `{}.{}` calls `{}`, which is not a non-generic local function id",
                        instruction.id, function.id, instruction.block_id, callee
                    ),
                ));
            }
        }
        "move" => {
            eval.reasons.push(Reason::new(
                "linear_or_ownership_operation",
                format!(
                    "instruction `{}` in `{}.{}` is a move/linear ownership operation",
                    instruction.id, function.id, instruction.block_id
                ),
            ));
        }
        "borrow" | "region_alloc" | "alloc" => {
            eval.reasons.push(Reason::new(
                "allocation_or_region_mutation",
                format!(
                    "instruction `{}` in `{}.{}` is `{}` (borrow/allocation/region operation)",
                    instruction.id, function.id, instruction.block_id, instruction.kind
                ),
            ));
        }
        "text_slice" | "bytes_slice" | "byte_text" | "text_concat" | "bytes_concat"
        | "bytes_from_text" | "text_from_bytes" => {
            eval.reasons.push(Reason::new(
                "allocation_or_region_mutation",
                format!(
                    "instruction `{}` in `{}.{}` is `{}`, which allocates into an explicit region",
                    instruction.id, function.id, instruction.block_id, instruction.kind
                ),
            ));
        }
        "atomic" | "load_atomic" | "store_atomic" | "cas" => {
            eval.reasons.push(Reason::new(
                "atomic_or_memory_mutation",
                format!(
                    "instruction `{}` in `{}.{}` is `{}` (atomic/shared-memory operation)",
                    instruction.id, function.id, instruction.block_id, instruction.kind
                ),
            ));
        }
        "variant_payload" | "scrutinee_field" | "payload" => {
            eval.reasons.push(Reason::new(
                "partial_projection_or_match_payload",
                format!(
                    "instruction `{}` in `{}.{}` is `{}` (match/payload projection whose arm guard is not proven here)",
                    instruction.id, function.id, instruction.block_id, instruction.kind
                ),
            ));
        }
        "dispatch" => {
            eval.reasons.push(Reason::new(
                "dynamic_or_external_call",
                format!(
                    "instruction `{}` in `{}.{}` is a dynamic `dispatch` call",
                    instruction.id, function.id, instruction.block_id
                ),
            ));
        }
        "dispatch_external" => {
            eval.reasons.push(Reason::new(
                "dynamic_or_external_call",
                format!(
                    "instruction `{}` in `{}.{}` calls external module `{}` export `{}` without a verified pure-total contract",
                    instruction.id,
                    function.id,
                    instruction.block_id,
                    str_field(&instruction.raw, "module_id"),
                    str_field(&instruction.raw, "export_name")
                ),
            ));
        }
        "fn_ref" => {
            eval.reasons.push(Reason::new(
                "indirect_call_or_function_value",
                format!(
                    "instruction `{}` in `{}.{}` creates a function value (`fn_ref`)",
                    instruction.id, function.id, instruction.block_id
                ),
            ));
        }
        "call_indirect" => {
            eval.reasons.push(Reason::new(
                "indirect_call_or_function_value",
                format!(
                    "instruction `{}` in `{}.{}` is an indirect `call_indirect` call",
                    instruction.id, function.id, instruction.block_id
                ),
            ));
        }
        "capability_grant" | "capability_derive" | "capability_revoke" => {
            eval.reasons.push(Reason::new(
                "capability_operation",
                format!(
                    "instruction `{}` in `{}.{}` is `{}` (capability operation)",
                    instruction.id, function.id, instruction.block_id, instruction.kind
                ),
            ));
        }
        "panic" => {
            eval.reasons.push(Reason::new(
                "explicit_panic",
                format!(
                    "instruction `{}` in `{}.{}` is an explicit panic",
                    instruction.id, function.id, instruction.block_id
                ),
            ));
        }
        "propagate" | "convert" => {
            eval.reasons.push(Reason::new(
                "panic_or_result_propagation",
                format!(
                    "instruction `{}` in `{}.{}` is `{}` (early result propagation/conversion path)",
                    instruction.id, function.id, instruction.block_id, instruction.kind
                ),
            ));
        }
        "unsupported_construct" => {
            eval.reasons.push(Reason::new(
                "unsupported_construct",
                format!(
                    "instruction `{}` in `{}.{}` is `{}` (unsupported construct)",
                    instruction.id,
                    function.id,
                    instruction.block_id,
                    str_field(&instruction.raw, "construct")
                ),
            ));
        }
        "task_spawn" | "task_join" | "scope_join" | "cancel" => {
            eval.reasons.push(Reason::new(
                "structured_task_or_scope",
                format!(
                    "instruction `{}` in `{}.{}` is `{}` (explicit task/scope/cancellation control)",
                    instruction.id, function.id, instruction.block_id, instruction.kind
                ),
            ));
        }
        other => {
            eval.reasons.push(Reason::new(
                "unknown_instruction_kind",
                format!(
                    "instruction `{}` in `{}.{}` has unsupported kind `{}`",
                    instruction.id, function.id, instruction.block_id, other
                ),
            ));
        }
    }
    eval
}

// ---------------------------------------------------------------------------
// Type, region and terminator analysis
// ---------------------------------------------------------------------------

fn type_is_dangerous(
    module: &ModuleModel,
    ty: &Value,
    substitutions: &BTreeMap<String, Value>,
    depth: usize,
) -> bool {
    if depth > 64 {
        return true;
    }
    let kind = type_kind(ty);
    match kind {
        "i64" | "bool" | "unit" | "f64" | "text" | "bytes" => false,
        "allocator" | "region" | "arena" | "capability" | "slice" | "linear" | "atomic"
        | "borrow" | "fn" => true,
        "param" => {
            let name = ty.get("name").and_then(Value::as_str).unwrap_or("");
            match substitutions.get(name) {
                Some(replacement) => {
                    type_is_dangerous(module, replacement, substitutions, depth + 1)
                }
                None => true,
            }
        }
        "result" => {
            ty.get("ok")
                .map(|inner| type_is_dangerous(module, inner, substitutions, depth + 1))
                .unwrap_or(true)
                || ty
                    .get("error")
                    .map(|inner| type_is_dangerous(module, inner, substitutions, depth + 1))
                    .unwrap_or(true)
        }
        "option" => ty
            .get("element")
            .map(|inner| type_is_dangerous(module, inner, substitutions, depth + 1))
            .unwrap_or(true),
        "tuple" => array_field(ty, "elements")
            .iter()
            .any(|inner| type_is_dangerous(module, inner, substitutions, depth + 1)),
        "array" => ty
            .get("element")
            .map(|inner| type_is_dangerous(module, inner, substitutions, depth + 1))
            .unwrap_or(true),
        "record" => {
            for field in array_field(ty, "fields") {
                if let Some(field_type) = field.get("type") {
                    if type_is_dangerous(module, field_type, substitutions, depth + 1) {
                        return true;
                    }
                }
            }
            array_field(ty, "args")
                .iter()
                .any(|arg| type_is_dangerous(module, arg, substitutions, depth + 1))
        }
        "enum" => {
            if array_field(ty, "args")
                .iter()
                .any(|arg| type_is_dangerous(module, arg, substitutions, depth + 1))
            {
                return true;
            }
            let name = ty.get("name").and_then(Value::as_str).unwrap_or("");
            let Some(declaration) = module.enum_decls.get(name) else {
                return true;
            };
            let mut local_substitutions = BTreeMap::new();
            let generic_names = array_field(declaration, "generic_params");
            let args = array_field(ty, "args");
            if generic_names.len() != args.len() {
                return true;
            }
            for (generic, arg) in generic_names.iter().zip(args.iter()) {
                if let Some(generic_name) = generic.get("name").and_then(Value::as_str) {
                    local_substitutions.insert(generic_name.to_string(), arg.clone());
                }
            }
            for variant in array_field(declaration, "variants") {
                for payload in array_field(variant, "payload") {
                    if type_is_dangerous(module, payload, &local_substitutions, depth + 1) {
                        return true;
                    }
                }
            }
            false
        }
        _ => true,
    }
}

fn collect_terminator_targets(terminator: &Value, out: &mut BTreeSet<String>) {
    match terminator {
        Value::Object(map) => {
            for (key, value) in map {
                if key == "target" {
                    if let Some(target) = value.as_str() {
                        out.insert(target.to_string());
                    }
                } else {
                    collect_terminator_targets(value, out);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_terminator_targets(item, out);
            }
        }
        _ => {}
    }
}

fn cfg_cycle_blocks(function: &FunctionModel) -> BTreeSet<String> {
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for block in &function.blocks {
        let mut targets = BTreeSet::new();
        collect_terminator_targets(&block.terminator, &mut targets);
        adjacency.insert(block.id.clone(), targets);
    }
    let mut cycle_blocks = BTreeSet::new();
    for block in &function.blocks {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<String> = adjacency
            .get(&block.id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect();
        while let Some(next) = stack.pop() {
            if !seen.insert(next.clone()) {
                continue;
            }
            if let Some(targets) = adjacency.get(&next) {
                for target in targets {
                    if !seen.contains(target) {
                        stack.push(target.clone());
                    }
                }
            }
        }
        if seen.contains(&block.id) {
            cycle_blocks.insert(block.id.clone());
        }
    }
    cycle_blocks
}

fn block_edges(function: &FunctionModel) -> Vec<(String, String)> {
    let mut edges = Vec::new();
    for block in &function.blocks {
        let mut targets = BTreeSet::new();
        collect_terminator_targets(&block.terminator, &mut targets);
        for target in targets {
            edges.push((block.id.clone(), target));
        }
    }
    edges.sort();
    edges
}

// ---------------------------------------------------------------------------
// Function-level analysis
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct CheckStatus {
    id: String,
    kind: String,
    failure_behavior: String,
    block_id: String,
    instruction: Option<String>,
    proven: bool,
    proof: String,
}

#[derive(Debug, Clone)]
struct FunctionAnalysis {
    pure_total: bool,
    recursive: bool,
    call_graph_acyclic: bool,
    call_depth: Option<i64>,
    call_depth_limit: i64,
    reasons: Vec<Reason>,
    facts: Vec<Reason>,
    checks: Vec<CheckStatus>,
    eval: BTreeMap<String, InstructionEval>,
    candidates: Vec<Value>,
    rejected_regions: Vec<Value>,
}

fn reachable_from(start: &str, adjacency: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<String> = adjacency
        .get(start)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .collect();
    while let Some(node) = stack.pop() {
        if !seen.insert(node.clone()) {
            continue;
        }
        if let Some(targets) = adjacency.get(&node) {
            for target in targets {
                if !seen.contains(target) {
                    stack.push(target.clone());
                }
            }
        }
    }
    seen
}

fn compute_call_depth(
    id: &str,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    reaches_cycle: &BTreeSet<String>,
    unknown_callees: &BTreeSet<String>,
    memo: &mut BTreeMap<String, Option<i64>>,
) -> Option<i64> {
    if reaches_cycle.contains(id) || unknown_callees.contains(id) {
        return None;
    }
    if let Some(cached) = memo.get(id) {
        return *cached;
    }
    // The graph over nodes that do not reach a cycle is acyclic.
    memo.insert(id.to_string(), None);
    let mut max_depth = 0i64;
    if let Some(callees) = adjacency.get(id) {
        for callee in callees {
            let depth =
                compute_call_depth(callee, adjacency, reaches_cycle, unknown_callees, memo)?;
            max_depth = max_depth.max(depth);
        }
    }
    let depth = Some(max_depth + 1);
    memo.insert(id.to_string(), depth);
    depth
}

fn evaluate_checks(
    function: &FunctionModel,
    eval: &BTreeMap<String, InstructionEval>,
    call_graph_acyclic: bool,
    call_depth: Option<i64>,
    limit: i64,
) -> (Vec<CheckStatus>, Vec<Reason>) {
    let mut statuses = Vec::new();
    let mut reasons = Vec::new();
    for check in &function.checks {
        let mut proven = false;
        let mut proof = String::new();
        if let Some(instruction_id) = &check.instruction {
            if let Some(instruction_eval) = eval.get(instruction_id) {
                let instruction = function.instruction(instruction_id);
                let arithmetic_safe = instruction_eval.const_arithmetic_proven;
                if check.kind == "overflow"
                    && instruction
                        .map(|inst| inst.kind == "binop")
                        .unwrap_or(false)
                    && instruction
                        .map(|inst| {
                            matches!(
                                str_field(&inst.raw, "op"),
                                "add" | "sub" | "mul" | "div" | "rem"
                            ) && type_kind(inst.raw.get("type").unwrap_or(&Value::Null)) == "i64"
                        })
                        .unwrap_or(false)
                    && arithmetic_safe
                {
                    proven = true;
                    proof =
                        "constant-folded i64 operands stay within the checked range".to_string();
                } else if check.kind == "divide_by_zero"
                    && instruction
                        .map(|inst| inst.kind == "binop")
                        .unwrap_or(false)
                    && instruction
                        .map(|inst| matches!(str_field(&inst.raw, "op"), "div" | "rem"))
                        .unwrap_or(false)
                    && arithmetic_safe
                {
                    proven = true;
                    proof = "constant divisor is non-zero and the checked division/remainder is defined"
                        .to_string();
                }
                if !proven {
                    let arithmetic_check = instruction
                        .map(|inst| inst.kind == "binop")
                        .unwrap_or(false)
                        && matches!(check.kind.as_str(), "overflow" | "divide_by_zero")
                        && !instruction_eval.reasons.is_empty();
                    if !arithmetic_check {
                        reasons.push(Reason::new(
                            "runtime_check_not_proven",
                            format!(
                                "runtime check `{}` ({} / {}) at `{}.{}.{}` cannot be proven non-failing",
                                check.id,
                                check.kind,
                                check.failure_behavior,
                                function.id,
                                check.block_id,
                                check.instruction.as_deref().unwrap_or("?")
                            ),
                        ));
                    }
                }
            } else {
                reasons.push(Reason::new(
                    "unresolved_runtime_check",
                    format!(
                        "runtime check `{}` points at unknown instruction `{}` in `{}`",
                        check.id, instruction_id, function.id
                    ),
                ));
            }
        } else if check.kind == "resource_quota" && check.condition.contains("call depth") {
            if call_graph_acyclic {
                if let Some(depth) = call_depth {
                    if depth <= limit {
                        proven = true;
                        proof = format!(
                            "call graph is acyclic and max call depth {} <= recursion budget {}",
                            depth, limit
                        );
                    } else {
                        reasons.push(Reason::new(
                            "call_depth_exceeds_recursion_budget",
                            format!(
                                "function `{}` has max call depth {} above the recursion budget {}; the call-depth runtime check can fail",
                                function.id, depth, limit
                            ),
                        ));
                    }
                } else {
                    reasons.push(Reason::new(
                        "runtime_check_not_proven",
                        format!(
                            "runtime check `{}` (call depth) cannot be proven because call depth is unknown",
                            check.id
                        ),
                    ));
                }
            } else {
                reasons.push(Reason::new(
                    "runtime_check_not_proven",
                    format!(
                        "runtime check `{}` (call depth) cannot be proven because the call graph is recursive or reaches recursion",
                        check.id
                    ),
                ));
            }
        } else {
            reasons.push(Reason::new(
                "runtime_check_not_proven",
                format!(
                    "runtime check `{}` ({} / {}) on function `{}` cannot be proven non-failing",
                    check.id, check.kind, check.failure_behavior, function.id
                ),
            ));
        }
        statuses.push(CheckStatus {
            id: check.id.clone(),
            kind: check.kind.clone(),
            failure_behavior: check.failure_behavior.clone(),
            block_id: check.block_id.clone(),
            instruction: check.instruction.clone(),
            proven,
            proof,
        });
    }
    for missing in &function.missing_check_ids {
        reasons.push(Reason::new(
            "unresolved_runtime_check",
            format!(
                "runtime check `{}` listed by function `{}` has no module runtime-check record",
                missing, function.id
            ),
        ));
    }
    statuses.sort_by(|left, right| left.id.cmp(&right.id));
    (statuses, reasons)
}

fn function_local_analysis(
    module: &ModuleModel,
    function: &FunctionModel,
    recursive: bool,
    call_graph_acyclic: bool,
    call_depth: Option<i64>,
) -> (
    BTreeMap<String, InstructionEval>,
    Vec<CheckStatus>,
    Vec<Reason>,
) {
    let mut eval = BTreeMap::new();
    for instruction in &function.flat {
        eval.insert(
            instruction.id.clone(),
            eval_instruction(module, function, instruction),
        );
    }

    let mut reasons: Vec<Reason> = Vec::new();
    if !function.effects.is_empty() {
        reasons.push(Reason::new(
            "declared_effects",
            format!(
                "function `{}` declares effects [{}]",
                function.id,
                function.effects.join(", ")
            ),
        ));
    }
    let effects_empty = function.effects.is_empty();
    for marker_name in ["effects", "capabilities", "regions"] {
        let marker = function
            .coverage
            .get(marker_name)
            .and_then(Value::as_str)
            .unwrap_or("");
        if marker_name == "effects" && !effects_empty {
            // `effects` already records the declared effect set; the coverage
            // marker is expected to be `present` for that case.
            continue;
        }
        if marker == "incomplete" {
            reasons.push(Reason::new(
                "incomplete_coverage",
                format!(
                    "function `{}` coverage.{}=incomplete; missing analysis information is treated as do-not-parallelize",
                    function.id, marker_name
                ),
            ));
        } else if marker != "absent" {
            reasons.push(Reason::new(
                "coverage_not_negative",
                format!(
                    "function `{}` coverage.{}={}; Stage A requires an explicit absent finding for effects/capabilities/regions, not a positive or partial coverage result",
                    function.id, marker_name, marker
                ),
            ));
        }
    }
    if function.coverage.get("obligations").and_then(Value::as_str) == Some("partial") {
        reasons.push(Reason::new(
            "obligations_partial",
            format!(
                "function `{}` coverage.obligations=partial; runtime-check obligations are only partially covered",
                function.id
            ),
        ));
    }
    if function.low_level {
        reasons.push(Reason::new(
            "low_level_unchecked",
            format!(
                "function `{}` is marked low_level=true (outside the checked analysis)",
                function.id
            ),
        ));
    }
    if !function.generic_params.is_empty() {
        reasons.push(Reason::new(
            "generic_or_impl_function",
            format!(
                "function `{}` has generic parameters [{}]; generic/specialized functions are not analyzed",
                function.id,
                function.generic_params.join(", ")
            ),
        ));
    }
    if !function.lifetime_params.is_empty() {
        reasons.push(Reason::new(
            "lifetime_or_region_parameter",
            format!(
                "function `{}` has lifetime/region parameters [{}]",
                function.id,
                function.lifetime_params.join(", ")
            ),
        ));
    }
    if module.impl_methods.contains(&function.id) {
        reasons.push(Reason::new(
            "generic_or_impl_function",
            format!(
                "function `{}` is an impl/trait method; dispatch and impl scope are not analyzed",
                function.id
            ),
        ));
    }
    for argument in array_field(&function.raw, "arguments") {
        let arg_id = str_field(argument, "id");
        let arg_name = str_field(argument, "name");
        if let Some(modifier) = argument.get("modifier").and_then(Value::as_str) {
            reasons.push(Reason::new(
                "capability_or_resource_parameter",
                format!(
                    "argument `{}` (`{}`) has modifier `{}`",
                    arg_id, arg_name, modifier
                ),
            ));
        }
        if argument
            .get("requires")
            .and_then(Value::as_array)
            .map(|rights| !rights.is_empty())
            .unwrap_or(false)
        {
            reasons.push(Reason::new(
                "capability_or_resource_parameter",
                format!(
                    "argument `{}` (`{}`) carries capability rights `requires`",
                    arg_id, arg_name
                ),
            ));
        }
        if let Some(ty) = argument.get("type") {
            if type_is_dangerous(module, ty, &BTreeMap::new(), 0) {
                reasons.push(Reason::new(
                    "capability_or_resource_parameter",
                    format!(
                        "argument `{}` (`{}`) has capability/region/allocator/atomic/function/linear type `{}`",
                        arg_id, arg_name, type_kind(ty)
                    ),
                ));
            }
        }
    }
    if let Some(result_type) = function
        .raw
        .get("signature")
        .and_then(|sig| sig.get("result"))
    {
        if type_is_dangerous(module, result_type, &BTreeMap::new(), 0) {
            reasons.push(Reason::new(
                "capability_or_region_value",
                format!(
                    "function `{}` returns capability/region/allocator/atomic/function/linear type `{}`",
                    function.id,
                    type_kind(result_type)
                ),
            ));
        }
    }
    for region in array_field(&function.raw, "regions") {
        let region_id = str_field(region, "id");
        let region_kind = str_field(region, "kind");
        if region_kind == "task" {
            reasons.push(Reason::new(
                "structured_task_or_scope",
                format!(
                    "function `{}` contains task region `{}` (name `{}`, parent_scope `{}`); explicit tasks are never auto-parallelized",
                    function.id,
                    region_id,
                    str_field(region, "name"),
                    str_field(region, "parent_scope")
                ),
            ));
        } else if region_kind == "scope" {
            reasons.push(Reason::new(
                "structured_task_or_scope",
                format!(
                    "function `{}` contains scope region `{}` (policy `{}`, cancel_token `{}`); structured scopes are explicit concurrency",
                    function.id,
                    region_id,
                    str_field(region, "policy"),
                    str_field(region, "cancel_token")
                ),
            ));
        } else if matches!(region_kind, "region_alloc" | "arena") {
            reasons.push(Reason::new(
                "allocation_or_region_mutation",
                format!(
                    "function `{}` contains `{}` region `{}` (allocator `{}`)",
                    function.id,
                    region_kind,
                    region_id,
                    str_field(region, "allocator")
                ),
            ));
        }
        for block in array_field(region, "blocks") {
            for param in array_field(block, "params") {
                if let Some(ty) = param.get("type") {
                    if type_is_dangerous(module, ty, &BTreeMap::new(), 0) {
                        reasons.push(Reason::new(
                            "capability_or_region_value",
                            format!(
                                "block parameter `{}` in `{}.{}` has capability/region/allocator/atomic/function/linear type `{}`",
                                str_field(param, "id"),
                                function.id,
                                str_field(block, "id"),
                                type_kind(ty)
                            ),
                        ));
                    }
                }
            }
        }
    }
    let cycle_blocks = cfg_cycle_blocks(function);
    let loop_regions: Vec<String> = function
        .blocks
        .iter()
        .filter(|block| block.region_kind == "loop_body")
        .map(|block| block.region_id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if !loop_regions.is_empty() || !cycle_blocks.is_empty() {
        let mut detail = vec![format!("function `{}`", function.id)];
        if !loop_regions.is_empty() {
            detail.push(format!(
                "has loop_body region(s) [{}]",
                loop_regions.join(", ")
            ));
        }
        if !cycle_blocks.is_empty() {
            detail.push(format!(
                "has CFG cycle block(s) [{}] (edges {})",
                cycle_blocks.iter().cloned().collect::<Vec<_>>().join(", "),
                block_edges(function)
                    .into_iter()
                    .filter(|(from, to)| cycle_blocks.contains(from) && cycle_blocks.contains(to))
                    .map(|(from, to)| format!("{}->{}", from, to))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        detail.push("Stage A has no bounded trip-count proof".to_string());
        reasons.push(Reason::new("loop_or_back_edge", detail.join("; ")));
    }

    for instruction in &function.flat {
        if let Some(instruction_eval) = eval.get(&instruction.id) {
            reasons.extend(instruction_eval.reasons.clone());
        }
        if let Some(ty) = instruction.raw.get("type") {
            if type_is_dangerous(module, ty, &BTreeMap::new(), 0) {
                reasons.push(Reason::new(
                    "capability_or_region_value",
                    format!(
                        "instruction `{}` in `{}.{}` produces capability/region/allocator/atomic/function/linear type `{}`",
                        instruction.id,
                        function.id,
                        instruction.block_id,
                        type_kind(ty)
                    ),
                ));
            }
        }
    }
    for (instruction_id, callee) in &function.unknown_callee_calls {
        reasons.push(Reason::new(
            "specialized_or_unknown_callee",
            format!(
                "call `{}` in `{}` targets `{}`, which is not a local function id (specialization or unknown callee)",
                instruction_id, function.id, callee
            ),
        ));
    }
    if recursive {
        reasons.push(Reason::new(
            "recursion",
            format!(
                "function `{}` participates in a recursive call cycle; Stage A has no bounded-recursion/termination proof",
                function.id
            ),
        ));
    }
    if call_graph_acyclic {
        if let Some(depth) = call_depth {
            if depth > module.recursion_budget {
                reasons.push(Reason::new(
                    "call_depth_exceeds_recursion_budget",
                    format!(
                        "function `{}` max call depth {} exceeds recursion budget {}",
                        function.id, depth, module.recursion_budget
                    ),
                ));
            }
        }
    }
    let (statuses, check_reasons) = evaluate_checks(
        function,
        &eval,
        call_graph_acyclic,
        call_depth,
        module.recursion_budget,
    );
    reasons.extend(check_reasons);
    sort_reasons(&mut reasons);
    (eval, statuses, reasons)
}

fn callee_failure_reasons(
    callsite: &str,
    callee: &FunctionModel,
    callee_analysis: &FunctionAnalysis,
) -> Vec<Reason> {
    let mut reasons = Vec::new();
    if !callee.effects.is_empty() {
        reasons.push(Reason::new(
            "effectful_callee",
            format!(
                "call `{}` to `{}` (`{}`) has effects [{}]",
                callsite,
                callee.id,
                callee.display_name,
                callee.effects.join(", ")
            ),
        ));
    }
    let codes = callee_analysis
        .reasons
        .iter()
        .map(|reason| reason.code.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(", ");
    reasons.push(Reason::new(
        "call_to_non_pure_total_callee",
        format!(
            "call `{}` to `{}` (`{}`) is not pure-total: {}",
            callsite, callee.id, callee.display_name, codes
        ),
    ));
    // Propagate the primary failure codes to the caller/region so a trap,
    // effect, recursion or task failure stays explicit at the call site.
    // Parameter-capability details stay on the callee's own function entry.
    const PRIMARY_PROPAGATION_CODES: &[&str] = &[
        "declared_effects",
        "checked_arithmetic_potential_trap",
        "division_or_remainder_potential_trap",
        "recursion",
        "runtime_check_not_proven",
        "call_depth_exceeds_recursion_budget",
        "low_level_unchecked",
        "incomplete_coverage",
        "structured_task_or_scope",
        "dynamic_or_external_call",
        "indirect_call_or_function_value",
        "specialized_or_unknown_callee",
        "explicit_panic",
        "call_to_non_pure_total_callee",
    ];
    for reason in &callee_analysis.reasons {
        if !PRIMARY_PROPAGATION_CODES.contains(&reason.code.as_str()) {
            continue;
        }
        reasons.push(Reason::new(
            &reason.code,
            format!(
                "call `{}` to `{}` (`{}`): {}",
                callsite, callee.id, callee.display_name, reason.detail
            ),
        ));
    }
    reasons
}

fn build_function_facts(
    module: &ModuleModel,
    function: &FunctionModel,
    analysis: &FunctionAnalysis,
) -> Vec<Reason> {
    let codes = analysis
        .reasons
        .iter()
        .map(|reason| reason.code.as_str())
        .collect::<BTreeSet<_>>();
    let mut facts = Vec::new();
    if !codes.contains("declared_effects") {
        facts.push(Reason::new(
            "declared_effects_empty",
            format!("function `{}` declares effects []", function.id),
        ));
    }
    if !codes.contains("incomplete_coverage")
        && !codes.contains("coverage_not_negative")
        && !codes.contains("obligations_partial")
        && !codes.contains("low_level_unchecked")
    {
        facts.push(Reason::new(
            "coverage_complete",
            format!(
                "coverage effects={} capabilities={} regions={} obligations={}",
                function
                    .coverage
                    .get("effects")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                function
                    .coverage
                    .get("capabilities")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                function
                    .coverage
                    .get("regions")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                function
                    .coverage
                    .get("obligations")
                    .and_then(Value::as_str)
                    .unwrap_or("absent")
            ),
        ));
    }
    if !codes.contains("loop_or_back_edge") {
        facts.push(Reason::new(
            "no_loop_or_back_edge",
            format!(
                "function `{}` has no loop_body region and no CFG cycle",
                function.id
            ),
        ));
    }
    if analysis.call_graph_acyclic {
        if let Some(depth) = analysis.call_depth {
            facts.push(Reason::new(
                "call_graph_acyclic",
                format!(
                    "function `{}` does not reach a recursive call cycle; max call depth {}",
                    function.id, depth
                ),
            ));
            if depth <= analysis.call_depth_limit {
                facts.push(Reason::new(
                    "call_depth_bounded",
                    format!(
                        "max call depth {} <= recursion budget {} (source {})",
                        depth, analysis.call_depth_limit, module.recursion_budget_source
                    ),
                ));
            }
        }
    }
    let all_checks_proven =
        analysis.checks.iter().all(|check| check.proven) && function.missing_check_ids.is_empty();
    if all_checks_proven {
        let detail = if analysis.checks.is_empty() {
            "no runtime checks are associated with this function".to_string()
        } else {
            analysis
                .checks
                .iter()
                .map(|check| format!("{} proved safe ({})", check.id, check.proof))
                .collect::<Vec<_>>()
                .join("; ")
        };
        facts.push(Reason::new("runtime_checks_proven_safe", detail));
    }
    if !codes.contains("capability_or_resource_parameter")
        && !codes.contains("capability_or_region_value")
        && !codes.contains("capability_operation")
        && !codes.contains("allocation_or_region_mutation")
        && !codes.contains("atomic_or_memory_mutation")
        && !codes.contains("structured_task_or_scope")
        && !codes.contains("linear_or_ownership_operation")
    {
        facts.push(Reason::new(
            "no_capability_region_or_task_construct",
            "no capability, allocation, borrow, atomic, linear or task/scope parameter or instruction",
        ));
    }
    if !codes.contains("dynamic_or_external_call")
        && !codes.contains("indirect_call_or_function_value")
        && !codes.contains("specialized_or_unknown_callee")
    {
        facts.push(Reason::new(
            "no_dynamic_or_external_calls",
            "only direct local non-generic calls are present",
        ));
    }
    if !codes.contains("generic_or_impl_function")
        && !codes.contains("lifetime_or_region_parameter")
    {
        facts.push(Reason::new(
            "no_generic_or_impl_scope",
            "function has no generic/lifetime parameters and is not an impl method",
        ));
    }
    if !codes.contains("capability_or_resource_parameter")
        && !codes.contains("capability_or_region_value")
    {
        facts.push(Reason::new(
            "pure_value_parameters_and_results",
            "arguments, block parameters, instruction types and result contain only pure value types",
        ));
    }
    if analysis.pure_total {
        let callees = function.direct_callees.iter().cloned().collect::<Vec<_>>();
        facts.push(Reason::new(
            "local_calls_pure_total",
            if callees.is_empty() {
                "function makes no local calls".to_string()
            } else {
                format!(
                    "direct local callees are pure-total: {}",
                    callees.join(", ")
                )
            },
        ));
        let proven_arithmetic = analysis
            .eval
            .values()
            .filter(|eval| eval.const_arithmetic_proven)
            .count();
        if proven_arithmetic > 0 {
            facts.push(Reason::new(
                "checked_arithmetic_proven_safe_by_constants",
                format!(
                    "{} checked i64 arithmetic instruction(s) have constant operands proven in range",
                    proven_arithmetic
                ),
            ));
        }
        let f64_arithmetic = analysis
            .eval
            .values()
            .filter(|eval| eval.f64_arithmetic)
            .count();
        if f64_arithmetic > 0 {
            facts.push(Reason::new(
                "f64_arithmetic_total_without_runtime_check",
                format!(
                    "{} f64 arithmetic instruction(s) have no runtime-check obligation in TIR",
                    f64_arithmetic
                ),
            ));
        }
    }
    sort_reasons(&mut facts);
    facts
}

fn analyze_functions(model: &ModuleModel) -> Vec<FunctionAnalysis> {
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut unknown_callees: BTreeSet<String> = BTreeSet::new();
    for function in &model.functions {
        let local = function
            .direct_callees
            .iter()
            .filter(|callee| model.function_index.contains_key(*callee))
            .cloned()
            .collect::<BTreeSet<_>>();
        if !function.unknown_callee_calls.is_empty() {
            unknown_callees.insert(function.id.clone());
        }
        adjacency.insert(function.id.clone(), local);
    }
    let recursive_set: BTreeSet<String> = model
        .functions
        .iter()
        .filter(|function| reachable_from(&function.id, &adjacency).contains(&function.id))
        .map(|function| function.id.clone())
        .collect();
    let reaches_cycle: BTreeSet<String> = model
        .functions
        .iter()
        .filter(|function| {
            let reachable = reachable_from(&function.id, &adjacency);
            recursive_set.contains(&function.id)
                || reachable.iter().any(|node| recursive_set.contains(node))
        })
        .map(|function| function.id.clone())
        .collect();
    let mut depth_memo: BTreeMap<String, Option<i64>> = BTreeMap::new();
    let mut depths: BTreeMap<String, Option<i64>> = BTreeMap::new();
    for function in &model.functions {
        let depth = compute_call_depth(
            &function.id,
            &adjacency,
            &reaches_cycle,
            &unknown_callees,
            &mut depth_memo,
        );
        depths.insert(function.id.clone(), depth);
    }

    let mut eals: Vec<(
        BTreeMap<String, InstructionEval>,
        Vec<CheckStatus>,
        Vec<Reason>,
    )> = Vec::new();
    for function in &model.functions {
        let recursive = recursive_set.contains(&function.id);
        let acyclic = !reaches_cycle.contains(&function.id);
        let depth = *depths.get(&function.id).unwrap_or(&None);
        eals.push(function_local_analysis(
            model, function, recursive, acyclic, depth,
        ));
    }

    // Pure-total fixed point: a function is pure-total only if its local
    // analysis is clean and every direct local callee is pure-total.
    let mut pure: Vec<bool> = eals
        .iter()
        .map(|(_, _, reasons)| reasons.is_empty())
        .collect();
    loop {
        let mut changed = false;
        for (index, function) in model.functions.iter().enumerate() {
            if !pure[index] {
                continue;
            }
            for callee in &function.direct_callees {
                if let Some(callee_index) = model.function_index.get(callee) {
                    if !pure[*callee_index] {
                        pure[index] = false;
                        changed = true;
                        break;
                    }
                } else {
                    pure[index] = false;
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }

    // Final reason lists. Functions in a recursive cycle keep their local
    // reasons; non-cycle functions propagate callee reasons through the DAG of
    // non-cycle calls (cycle members are leaves for this purpose).
    let mut final_reasons: BTreeMap<String, Vec<Reason>> = BTreeMap::new();
    fn resolve_reasons(
        id: &str,
        model: &ModuleModel,
        recursive_set: &BTreeSet<String>,
        pure_map: &BTreeMap<String, bool>,
        local_reasons: &BTreeMap<String, Vec<Reason>>,
        memo: &mut BTreeMap<String, Vec<Reason>>,
        visiting: &mut BTreeSet<String>,
    ) -> Vec<Reason> {
        if let Some(cached) = memo.get(id) {
            return cached.clone();
        }
        let mut reasons = local_reasons.get(id).cloned().unwrap_or_default();
        if !recursive_set.contains(id) {
            visiting.insert(id.to_string());
            let function = &model.functions[model.function_index[id]];
            for (callsite, callee) in &function.call_sites {
                let Some(callee_index) = model.function_index.get(callee) else {
                    continue;
                };
                if pure_map.get(callee).copied().unwrap_or(false) {
                    continue;
                }
                if visiting.contains(callee) {
                    continue;
                }
                let callee_reasons = resolve_reasons(
                    callee,
                    model,
                    recursive_set,
                    pure_map,
                    local_reasons,
                    memo,
                    visiting,
                );
                let callee_function = &model.functions[*callee_index];
                let mut pseudo = FunctionAnalysis {
                    pure_total: false,
                    recursive: recursive_set.contains(callee),
                    call_graph_acyclic: false,
                    call_depth: None,
                    call_depth_limit: model.recursion_budget,
                    reasons: callee_reasons,
                    facts: Vec::new(),
                    checks: Vec::new(),
                    eval: BTreeMap::new(),
                    candidates: Vec::new(),
                    rejected_regions: Vec::new(),
                };
                pseudo.reasons.sort();
                reasons.extend(callee_failure_reasons(callsite, callee_function, &pseudo));
            }
            visiting.remove(id);
        }
        sort_reasons(&mut reasons);
        memo.insert(id.to_string(), reasons.clone());
        reasons
    }
    let pure_map: BTreeMap<String, bool> = model
        .functions
        .iter()
        .enumerate()
        .map(|(index, function)| (function.id.clone(), pure[index]))
        .collect();
    let local_map: BTreeMap<String, Vec<Reason>> = model
        .functions
        .iter()
        .enumerate()
        .map(|(index, function)| (function.id.clone(), eals[index].2.clone()))
        .collect();
    let mut resolved: BTreeMap<String, Vec<Reason>> = BTreeMap::new();
    for function in &model.functions {
        let mut visiting = BTreeSet::new();
        let reasons = resolve_reasons(
            &function.id,
            model,
            &recursive_set,
            &pure_map,
            &local_map,
            &mut resolved,
            &mut visiting,
        );
        final_reasons.insert(function.id.clone(), reasons);
    }

    let mut analyses = Vec::new();
    for (index, function) in model.functions.iter().enumerate() {
        let (eval, checks, local_reasons) = eals[index].clone();
        let recursive = recursive_set.contains(&function.id);
        let acyclic = !reaches_cycle.contains(&function.id);
        let depth = *depths.get(&function.id).unwrap_or(&None);
        let reasons = final_reasons
            .get(&function.id)
            .cloned()
            .unwrap_or(local_reasons);
        let pure_total = pure[index];
        let mut analysis = FunctionAnalysis {
            pure_total,
            recursive,
            call_graph_acyclic: acyclic,
            call_depth: depth,
            call_depth_limit: model.recursion_budget,
            reasons,
            facts: Vec::new(),
            checks,
            eval,
            candidates: Vec::new(),
            rejected_regions: Vec::new(),
        };
        analysis.facts = build_function_facts(model, function, &analysis);
        analyses.push(analysis);
    }
    analyses
}

// ---------------------------------------------------------------------------
// Region analysis
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct BindingComputation {
    let_id: String,
    name: String,
    rhs_value: String,
    slice: BTreeSet<String>,
    boundary_lets: BTreeSet<String>,
    instruction_ids: Vec<String>,
    cost_units: u64,
}

fn slice_for_value(function: &FunctionModel, root: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut slice = BTreeSet::new();
    let mut boundary_lets = BTreeSet::new();
    let mut stack = vec![root.to_string()];
    let mut seen = BTreeSet::new();
    while let Some(value_id) = stack.pop() {
        if !seen.insert(value_id.clone()) {
            continue;
        }
        let Some(index) = function.defs.get(&value_id) else {
            continue;
        };
        let instruction = &function.flat[*index];
        if instruction.kind == "let" {
            boundary_lets.insert(instruction.id.clone());
            continue;
        }
        if slice.insert(instruction.id.clone()) {
            for used in &instruction.uses {
                if !seen.contains(used) {
                    stack.push(used.clone());
                }
            }
        }
    }
    (slice, boundary_lets)
}

fn ordered_ids(function: &FunctionModel, slice: &BTreeSet<String>) -> Vec<String> {
    let mut ids: Vec<(usize, String)> = slice
        .iter()
        .filter_map(|id| function.defs.get(id).map(|index| (*index, id.clone())))
        .collect();
    ids.sort();
    ids.into_iter().map(|(_, id)| id).collect()
}

fn inline_units(function: &FunctionModel) -> u64 {
    function
        .flat
        .iter()
        .map(|instruction| if instruction.kind == "call" { 4 } else { 1 })
        .sum::<u64>()
        .min(64)
}

fn instruction_weight(module: &ModuleModel, instruction: &InstructionModel) -> u64 {
    if instruction.kind == "call" {
        let callee = str_field(&instruction.raw, "callee");
        match module.function_index.get(callee) {
            Some(index) => 4 + inline_units(&module.functions[*index]),
            None => 4 + 64,
        }
    } else if instruction.kind == "let" {
        0
    } else {
        1
    }
}

fn slice_cost(module: &ModuleModel, function: &FunctionModel, slice: &BTreeSet<String>) -> u64 {
    slice
        .iter()
        .filter_map(|id| function.instruction(id))
        .map(|instruction| instruction_weight(module, instruction))
        .sum()
}

fn slice_external_inputs(function: &FunctionModel, slice: &BTreeSet<String>) -> BTreeSet<String> {
    let mut inputs = BTreeSet::new();
    for id in slice {
        if let Some(instruction) = function.instruction(id) {
            for used in &instruction.uses {
                if !slice.contains(used) {
                    inputs.insert(used.clone());
                }
            }
        }
    }
    inputs
}

fn region_reasons_for_slice(
    model: &ModuleModel,
    function: &FunctionModel,
    analyses: &[FunctionAnalysis],
    slice: &BTreeSet<String>,
) -> (Vec<Reason>, BTreeSet<String>) {
    let mut reasons = Vec::new();
    let mut callees = BTreeSet::new();
    for id in slice {
        let Some(instruction) = function.instruction(id) else {
            continue;
        };
        if let Some(index) = model.function_index.get(&function.id) {
            if let Some(eval) = analyses[*index].eval.get(id) {
                reasons.extend(eval.reasons.clone());
            }
        }
        if instruction.kind == "call" {
            let callee = str_field(&instruction.raw, "callee");
            callees.insert(callee.to_string());
            if let Some(callee_index) = model.function_index.get(callee) {
                if !analyses[*callee_index].pure_total {
                    reasons.extend(callee_failure_reasons(
                        &instruction.id,
                        &model.functions[*callee_index],
                        &analyses[*callee_index],
                    ));
                }
            }
        }
    }
    (reasons, callees)
}

fn closure_proof_facts(
    model: &ModuleModel,
    analyses: &[FunctionAnalysis],
    seeds: &[String],
) -> (Vec<String>, Vec<Reason>) {
    let mut closure = BTreeSet::new();
    let mut stack: Vec<String> = seeds.to_vec();
    while let Some(id) = stack.pop() {
        if !closure.insert(id.clone()) {
            continue;
        }
        if let Some(index) = model.function_index.get(&id) {
            for callee in &model.functions[*index].direct_callees {
                if !closure.contains(callee) {
                    stack.push(callee.clone());
                }
            }
        }
    }
    let mut check_ids = BTreeSet::new();
    let mut const_arithmetic = 0usize;
    let mut f64_arithmetic = 0usize;
    for id in &closure {
        if let Some(index) = model.function_index.get(id) {
            for check in &analyses[*index].checks {
                if check.proven {
                    check_ids.insert(check.id.clone());
                }
            }
            const_arithmetic += analyses[*index]
                .eval
                .values()
                .filter(|eval| eval.const_arithmetic_proven)
                .count();
            f64_arithmetic += analyses[*index]
                .eval
                .values()
                .filter(|eval| eval.f64_arithmetic)
                .count();
        }
    }
    let mut facts = vec![Reason::new(
        "call_closure_pure_total",
        format!(
            "every function in the call closure [{}] is pure-total",
            closure.iter().cloned().collect::<Vec<_>>().join(", ")
        ),
    )];
    if const_arithmetic > 0 {
        facts.push(Reason::new(
            "checked_arithmetic_proven_safe_by_constants",
            format!(
                "{} checked i64 arithmetic instruction(s) in the call closure have constant operands proven in range",
                const_arithmetic
            ),
        ));
    }
    if f64_arithmetic > 0 {
        facts.push(Reason::new(
            "f64_arithmetic_total_without_runtime_check",
            format!(
                "{} f64 arithmetic instruction(s) in the call closure have no runtime-check obligation in TIR",
                f64_arithmetic
            ),
        ));
    }
    (check_ids.into_iter().collect(), facts)
}

fn region_proof(
    function: &FunctionModel,
    analysis: &FunctionAnalysis,
    independence: &str,
    callees: &BTreeSet<String>,
    call_target: Option<&FunctionModel>,
    shared_inputs: &BTreeSet<String>,
    check_ids: &[String],
    region_facts: &[Reason],
) -> Value {
    let mut facts = analysis.facts.clone();
    facts.extend(region_facts.iter().cloned());
    sort_reasons(&mut facts);
    let pairs = vec![
        ("function_id", string(&function.id)),
        ("effects", string("none")),
        ("pure", boolean(true)),
        ("total", boolean(true)),
        ("non_trapping", boolean(true)),
        ("independence", string(independence)),
        (
            "termination",
            object(vec![
                ("style", string("acyclic_call_graph")),
                (
                    "max_call_depth",
                    analysis
                        .call_depth
                        .map(|depth| Value::Int(depth))
                        .unwrap_or(Value::Null),
                ),
                ("recursion_budget", Value::Int(analysis.call_depth_limit)),
            ]),
        ),
        (
            "callees",
            array(callees.iter().map(|callee| string(callee)).collect()),
        ),
        (
            "shared_read_only_inputs",
            array(shared_inputs.iter().map(|value| string(value)).collect()),
        ),
        (
            "runtime_checks_proven_safe",
            array(check_ids.iter().map(|id| string(id)).collect()),
        ),
        (
            "call_target",
            match call_target {
                Some(target) => object(vec![
                    ("function_id", string(&target.id)),
                    ("display_name", string(&target.display_name)),
                    ("symbol_id", string(&target.symbol_id)),
                ]),
                None => Value::Null,
            },
        ),
        ("facts", reasons_value(&facts)),
    ];
    object(pairs)
}

fn analyze_regions(model: &ModuleModel, analyses: &mut Vec<FunctionAnalysis>, min_cost: u64) {
    let mut ordered_functions: Vec<usize> = (0..model.functions.len()).collect();
    ordered_functions.sort_by_key(|index| function_sort_key(&model.functions[*index].id));

    for function_index in ordered_functions {
        let function = &model.functions[function_index];
        let analysis_snapshot = analyses[function_index].clone();
        let threshold = min_cost;
        let mut candidates = Vec::new();
        let mut rejected_regions = Vec::new();
        for block in &function.blocks {
            let block_lets: Vec<usize> = block
                .instruction_indices
                .iter()
                .copied()
                .filter(|index| function.flat[*index].kind == "let")
                .collect();
            let mut let_region_counter = 0usize;
            if !block_lets.is_empty() {
                let mut runs: Vec<Vec<BindingComputation>> = Vec::new();
                let mut current_run: Vec<BindingComputation> = Vec::new();
                let mut previous_let_position: Option<usize> = None;
                for let_index in &block_lets {
                    let instruction = &function.flat[*let_index];
                    let let_position = instruction.position;
                    let root = str_field(&instruction.raw, "value").to_string();
                    let (slice, boundary_lets) = slice_for_value(function, &root);
                    let instruction_ids = ordered_ids(function, &slice);
                    let cost_units = slice_cost(model, function, &slice);
                    let computation = BindingComputation {
                        let_id: instruction.id.clone(),
                        name: str_field(&instruction.raw, "name").to_string(),
                        rhs_value: root,
                        slice,
                        boundary_lets,
                        instruction_ids,
                        cost_units,
                    };
                    let contiguous = match previous_let_position {
                        None => true,
                        Some(previous) => {
                            let mut ok = true;
                            for position in (previous + 1)..=let_position {
                                if position == let_position {
                                    continue;
                                }
                                let candidate_id = &function.flat[position].id;
                                let in_current_slice = current_run
                                    .last()
                                    .map(|last| last.slice.contains(candidate_id))
                                    .unwrap_or(false)
                                    || computation.slice.contains(candidate_id);
                                if !in_current_slice {
                                    ok = false;
                                    break;
                                }
                            }
                            ok
                        }
                    };
                    if !contiguous {
                        if !current_run.is_empty() {
                            runs.push(std::mem::take(&mut current_run));
                        }
                        current_run.push(computation);
                    } else {
                        current_run.push(computation);
                    }
                    previous_let_position = Some(let_position);
                }
                if !current_run.is_empty() {
                    runs.push(current_run);
                }
                // Partition each run into independent groups.
                let mut region_bindings: Vec<(Vec<BindingComputation>, Vec<Reason>, bool)> =
                    Vec::new();
                for run in &runs {
                    let mut groups: Vec<Vec<BindingComputation>> = Vec::new();
                    let mut dependency_reasons: Vec<Reason> = Vec::new();
                    for computation in run {
                        let mut joined = false;
                        if let Some(group) = groups.last_mut() {
                            let group_let_ids: BTreeSet<String> =
                                group.iter().map(|binding| binding.let_id.clone()).collect();
                            let group_slice: BTreeSet<String> = group
                                .iter()
                                .flat_map(|binding| binding.slice.iter().cloned())
                                .collect();
                            let crosses_binding = computation
                                .boundary_lets
                                .iter()
                                .any(|id| group_let_ids.contains(id));
                            let shared_slice =
                                computation.slice.iter().any(|id| group_slice.contains(id));
                            if crosses_binding || shared_slice {
                                let prior = group
                                    .last()
                                    .map(|binding| binding.name.clone())
                                    .unwrap_or_else(|| "?".to_string());
                                dependency_reasons.push(Reason::new(
                                    "dependent_let_rhs",
                                    format!(
                                        "binding `{}` depends on earlier binding `{}` in the same straight-line group",
                                        computation.name, prior
                                    ),
                                ));
                            } else {
                                group.push(computation.clone());
                                joined = true;
                            }
                        }
                        if !joined {
                            groups.push(vec![computation.clone()]);
                        }
                    }
                    let multi_groups: Vec<Vec<BindingComputation>> = groups
                        .iter()
                        .filter(|group| group.len() >= 2)
                        .cloned()
                        .collect();
                    if multi_groups.is_empty() && run.len() >= 2 {
                        let mut reasons = dependency_reasons;
                        if reasons.is_empty() {
                            reasons.push(Reason::new(
                                "dependent_let_rhs",
                                "consecutive let bindings do not form an independent group",
                            ));
                        }
                        region_bindings.push((run.clone(), reasons, true));
                    } else {
                        for group in multi_groups {
                            region_bindings.push((group, Vec::new(), false));
                        }
                    }
                }
                for (bindings, dependency_reasons, dependency_only) in region_bindings {
                    let region_id = format!(
                        "region.{}.{}.lets.{}",
                        function.id, block.id, let_region_counter
                    );
                    let_region_counter += 1;
                    let total_cost: u64 = bindings.iter().map(|binding| binding.cost_units).sum();
                    let all_meet = bindings
                        .iter()
                        .all(|binding| binding.cost_units >= threshold);
                    let combined_slice: BTreeSet<String> = bindings
                        .iter()
                        .flat_map(|binding| binding.slice.iter().cloned())
                        .collect();
                    let instruction_ids = ordered_ids(function, &combined_slice);
                    let mut shared_inputs = BTreeSet::new();
                    for binding in &bindings {
                        for input in slice_external_inputs(function, &binding.slice) {
                            shared_inputs.insert(input);
                        }
                    }
                    let mut reasons: Vec<Reason> = Vec::new();
                    let mut callees = BTreeSet::new();
                    for binding in &bindings {
                        let (slice_reasons, slice_callees) =
                            region_reasons_for_slice(model, function, analyses, &binding.slice);
                        reasons.extend(slice_reasons);
                        callees.extend(slice_callees);
                    }
                    reasons.extend(dependency_reasons.clone());
                    if !analysis_snapshot.pure_total {
                        reasons.push(Reason::new(
                            "function_not_pure_total",
                            format!(
                                "enclosing function `{}` is not pure-total: {}",
                                function.id,
                                analysis_snapshot
                                    .reasons
                                    .iter()
                                    .map(|reason| reason.code.as_str())
                                    .collect::<BTreeSet<_>>()
                                    .into_iter()
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        ));
                    }
                    if dependency_only {
                        // Dependency reasons are the primary explanation; still
                        // include function/slice reasons so the entry is explicit.
                    } else if !all_meet {
                        let below = bindings
                            .iter()
                            .filter(|binding| binding.cost_units < threshold)
                            .map(|binding| {
                                format!("binding `{}` = {} units", binding.name, binding.cost_units)
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        reasons.push(Reason::new(
                            "below_cost_threshold",
                            format!(
                                "each binding RHS must reach the work-unit threshold {}; {}",
                                threshold, below
                            ),
                        ));
                    }
                    sort_reasons(&mut reasons);
                    let bindings_value = array(
                        bindings
                            .iter()
                            .map(|binding| {
                                object(vec![
                                    ("let_id", string(&binding.let_id)),
                                    ("name", string(&binding.name)),
                                    ("rhs_value", string(&binding.rhs_value)),
                                    (
                                        "rhs_instruction_ids",
                                        array(
                                            binding
                                                .instruction_ids
                                                .iter()
                                                .map(|id| string(id))
                                                .collect(),
                                        ),
                                    ),
                                    ("cost_units", integer(binding.cost_units)),
                                ])
                            })
                            .collect(),
                    );
                    let base_pairs =
                        |reasons: Option<&[Reason]>, proof: Option<Value>, cost_meets: bool| {
                            let mut pairs = vec![
                                ("region_id", string(&region_id)),
                                ("region_kind", string("independent_let_rhs")),
                                ("function_id", string(&function.id)),
                                ("display_name", string(&function.display_name)),
                                ("symbol_id", string(&function.symbol_id)),
                                ("block_id", string(&block.id)),
                                ("tir_region_id", string(&block.region_id)),
                                ("tir_region_kind", string(&block.region_kind)),
                                (
                                    "instruction_ids",
                                    array(instruction_ids.iter().map(|id| string(id)).collect()),
                                ),
                                ("bindings", bindings_value.clone()),
                                (
                                    "cost",
                                    object(vec![
                                        ("units", integer(total_cost)),
                                        ("threshold", integer(threshold)),
                                        ("meets_threshold", boolean(cost_meets)),
                                    ]),
                                ),
                            ];
                            if let Some(reasons) = reasons {
                                pairs.push(("reasons", reasons_value(reasons)));
                            }
                            if let Some(proof) = proof {
                                pairs.push(("proof", proof));
                            }
                            object(pairs)
                        };
                    if reasons.is_empty()
                        && analysis_snapshot.pure_total
                        && !dependency_only
                        && all_meet
                    {
                        let facts = vec![
                            Reason::new(
                                "independent_let_rhs",
                                format!(
                                    "{} consecutive let right-hand sides are independent",
                                    bindings.len()
                                ),
                            ),
                            Reason::new(
                                "independence_disjoint_ssa_slices",
                                "RHS instruction slices are pairwise disjoint; no binding reads a binding defined by another RHS in the group; shared inputs are read-only SSA values",
                            ),
                            Reason::new(
                                "cost_threshold_met",
                                format!(
                                    "each binding RHS cost >= threshold {}; region total {} units",
                                    threshold, total_cost
                                ),
                            ),
                        ];
                        let (check_ids, closure_facts) =
                            closure_proof_facts(model, analyses, &[function.id.clone()]);
                        let mut all_facts = facts.clone();
                        all_facts.extend(closure_facts);
                        let proof = region_proof(
                            function,
                            &analysis_snapshot,
                            "disjoint_ssa_rhs_slices_no_cross_binding_reads",
                            &callees,
                            None,
                            &shared_inputs,
                            &check_ids,
                            &all_facts,
                        );
                        let value = base_pairs(None, Some(proof), true);
                        candidates.push(value);
                    } else {
                        if dependency_only && all_meet && reasons.len() == dependency_reasons.len()
                        {
                            // No extra cost reason for dependency failures unless
                            // the group also falls below threshold.
                        }
                        let value = base_pairs(Some(&reasons), None, all_meet);
                        rejected_regions.push(value);
                    }
                }
            }

            // Call-argument regions.
            for instruction_index in &block.instruction_indices {
                let instruction = &function.flat[*instruction_index];
                if instruction.kind != "call" {
                    continue;
                }
                let callee_id = str_field(&instruction.raw, "callee").to_string();
                let arg_values: Vec<String> = array_field(&instruction.raw, "arguments")
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                if arg_values.len() < 2 {
                    continue;
                }
                struct ArgComputation {
                    index: usize,
                    value: String,
                    slice: BTreeSet<String>,
                    instruction_ids: Vec<String>,
                    cost_units: u64,
                }
                let mut arguments: Vec<ArgComputation> = Vec::new();
                let mut computations: Vec<usize> = Vec::new();
                for (index, value) in arg_values.iter().enumerate() {
                    let (slice, _boundary) = slice_for_value(function, value);
                    let instruction_ids = ordered_ids(function, &slice);
                    let cost_units = slice_cost(model, function, &slice);
                    if !slice.is_empty() {
                        computations.push(arguments.len());
                    }
                    arguments.push(ArgComputation {
                        index,
                        value: value.clone(),
                        slice,
                        instruction_ids,
                        cost_units,
                    });
                }
                if computations.len() < 2 {
                    continue;
                }
                let region_id = format!(
                    "region.{}.{}.call.{}",
                    function.id, block.id, instruction.id
                );
                let total_cost: u64 = computations
                    .iter()
                    .map(|index| arguments[*index].cost_units)
                    .sum();
                let all_meet = computations
                    .iter()
                    .all(|index| arguments[*index].cost_units >= threshold);
                let mut combined_slice: BTreeSet<String> = BTreeSet::new();
                let mut shared_inputs = BTreeSet::new();
                let mut shared = Vec::new();
                for (position, index) in computations.iter().enumerate() {
                    let argument = &arguments[*index];
                    for other in computations.iter().skip(position + 1) {
                        if argument
                            .slice
                            .iter()
                            .any(|id| arguments[*other].slice.contains(id))
                        {
                            shared.push((argument.index, arguments[*other].index));
                        }
                    }
                    combined_slice.extend(argument.slice.iter().cloned());
                    for input in slice_external_inputs(function, &argument.slice) {
                        shared_inputs.insert(input);
                    }
                }
                shared.sort();
                shared.dedup();
                let instruction_ids = ordered_ids(function, &combined_slice);
                let mut reasons: Vec<Reason> = Vec::new();
                let mut callees = BTreeSet::new();
                for index in &computations {
                    let (slice_reasons, slice_callees) = region_reasons_for_slice(
                        model,
                        function,
                        analyses,
                        &arguments[*index].slice,
                    );
                    reasons.extend(slice_reasons);
                    callees.extend(slice_callees);
                }
                let target = model
                    .function_index
                    .get(&callee_id)
                    .map(|index| &model.functions[*index]);
                match target {
                    Some(callee) => {
                        let callee_index = model.function_index[&callee_id];
                        if !analyses[callee_index].pure_total {
                            reasons.extend(callee_failure_reasons(
                                &instruction.id,
                                callee,
                                &analyses[callee_index],
                            ));
                        }
                    }
                    None => reasons.push(Reason::new(
                        "specialized_or_unknown_callee",
                        format!(
                            "call `{}` in `{}` targets `{}`, which is not a local function id (specialization or unknown callee)",
                            instruction.id, function.id, callee_id
                        ),
                    )),
                }
                if !shared.is_empty() {
                    reasons.push(Reason::new(
                        "shared_computation_between_arguments",
                        format!(
                            "argument computations share instruction(s): {}",
                            shared
                                .iter()
                                .map(|(left, right)| format!("arg{} and arg{}", left, right))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    ));
                }
                if !analysis_snapshot.pure_total {
                    reasons.push(Reason::new(
                        "function_not_pure_total",
                        format!(
                            "enclosing function `{}` is not pure-total: {}",
                            function.id,
                            analysis_snapshot
                                .reasons
                                .iter()
                                .map(|reason| reason.code.as_str())
                                .collect::<BTreeSet<_>>()
                                .into_iter()
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    ));
                }
                if !all_meet {
                    let below = computations
                        .iter()
                        .filter(|index| arguments[**index].cost_units < threshold)
                        .map(|index| {
                            format!(
                                "arg{} = {} units",
                                arguments[*index].index, arguments[*index].cost_units
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    reasons.push(Reason::new(
                        "below_cost_threshold",
                        format!(
                            "each computed argument must reach the work-unit threshold {}; {}",
                            threshold, below
                        ),
                    ));
                }
                sort_reasons(&mut reasons);
                let arguments_value = array(
                    arguments
                        .iter()
                        .map(|argument| {
                            object(vec![
                                ("index", integer(argument.index as u64)),
                                ("value", string(&argument.value)),
                                (
                                    "instruction_ids",
                                    array(
                                        argument
                                            .instruction_ids
                                            .iter()
                                            .map(|id| string(id))
                                            .collect(),
                                    ),
                                ),
                                ("cost_units", integer(argument.cost_units)),
                            ])
                        })
                        .collect(),
                );
                let base_pairs =
                    |reasons: Option<&[Reason]>, proof: Option<Value>, cost_meets: bool| {
                        let mut pairs = vec![
                            ("region_id", string(&region_id)),
                            ("region_kind", string("call_arguments")),
                            ("function_id", string(&function.id)),
                            ("display_name", string(&function.display_name)),
                            ("symbol_id", string(&function.symbol_id)),
                            ("block_id", string(&block.id)),
                            ("tir_region_id", string(&block.region_id)),
                            ("tir_region_kind", string(&block.region_kind)),
                            ("call_id", string(&instruction.id)),
                            ("callee_function_id", string(&callee_id)),
                            (
                                "callee_display_name",
                                string(
                                    target
                                        .map(|callee| callee.display_name.as_str())
                                        .unwrap_or(""),
                                ),
                            ),
                            (
                                "parallelized_argument_indexes",
                                array(
                                    computations
                                        .iter()
                                        .map(|index| integer(arguments[*index].index as u64))
                                        .collect(),
                                ),
                            ),
                            (
                                "instruction_ids",
                                array(instruction_ids.iter().map(|id| string(id)).collect()),
                            ),
                            ("arguments", arguments_value.clone()),
                            (
                                "cost",
                                object(vec![
                                    ("units", integer(total_cost)),
                                    ("threshold", integer(threshold)),
                                    ("meets_threshold", boolean(cost_meets)),
                                ]),
                            ),
                        ];
                        if let Some(reasons) = reasons {
                            pairs.push(("reasons", reasons_value(reasons)));
                        }
                        if let Some(proof) = proof {
                            pairs.push(("proof", proof));
                        }
                        object(pairs)
                    };
                if reasons.is_empty() && analysis_snapshot.pure_total && all_meet {
                    let mut object_facts = vec![
                        Reason::new(
                            "independent_call_arguments",
                            format!(
                                "{} argument computations of the pure call `{}` are independent",
                                computations.len(),
                                instruction.id
                            ),
                        ),
                        Reason::new(
                            "independence_disjoint_ssa_slices",
                            "argument instruction slices are pairwise disjoint; shared inputs are read-only SSA values",
                        ),
                        Reason::new(
                            "cost_threshold_met",
                            format!(
                                "each computed argument cost >= threshold {}; region total {} units",
                                threshold, total_cost
                            ),
                        ),
                    ];
                    if let Some(callee) = target {
                        object_facts.push(Reason::new(
                            "call_target_pure_total",
                            format!(
                                "call target `{}` (`{}`) is pure-total",
                                callee.id, callee.display_name
                            ),
                        ));
                    }
                    let check_seeds = vec![function.id.clone(), callee_id.clone()];
                    let (check_ids, closure_facts) =
                        closure_proof_facts(model, analyses, &check_seeds);
                    let mut all_facts = object_facts.clone();
                    all_facts.extend(closure_facts);
                    let proof = region_proof(
                        function,
                        &analysis_snapshot,
                        "disjoint_ssa_argument_slices",
                        &callees,
                        target,
                        &shared_inputs,
                        &check_ids,
                        &all_facts,
                    );
                    candidates.push(base_pairs(None, Some(proof), true));
                } else {
                    rejected_regions.push(base_pairs(Some(&reasons), None, all_meet));
                }
            }
        }
        analyses[function_index].candidates = candidates;
        analyses[function_index].rejected_regions = rejected_regions;
    }
}

fn function_sort_key(id: &str) -> (u64, String) {
    let numeric = id
        .strip_prefix('f')
        .and_then(|rest| rest.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    (numeric, id.to_string())
}

fn block_sort_key(id: &str) -> (u64, String) {
    let numeric = id
        .strip_prefix('b')
        .and_then(|rest| rest.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    (numeric, id.to_string())
}

fn region_sort_key(region: &Value) -> ((u64, String), (u64, String), String, String) {
    let function_id = str_field(region, "function_id");
    let block_id = str_field(region, "block_id");
    let kind = str_field(region, "region_kind");
    let region_id = str_field(region, "region_id");
    (
        function_sort_key(function_id),
        block_sort_key(block_id),
        kind.to_string(),
        region_id.to_string(),
    )
}

// ---------------------------------------------------------------------------
// Report assembly
// ---------------------------------------------------------------------------

fn analyze_model(model: &ModuleModel, options: &AnalysisOptions) -> Value {
    let mut analyses = analyze_functions(model);
    analyze_regions(model, &mut analyses, options.min_cost);

    let mut functions_out = Vec::new();
    let mut candidates = Vec::new();
    let mut rejected_regions = Vec::new();
    let mut do_not_parallelize = Vec::new();
    let mut pure_total_functions = 0usize;

    let mut function_order: Vec<usize> = (0..model.functions.len()).collect();
    function_order.sort_by_key(|index| function_sort_key(&model.functions[*index].id));
    for index in function_order {
        let function = &model.functions[index];
        let analysis = &analyses[index];
        if analysis.pure_total {
            pure_total_functions += 1;
        } else {
            do_not_parallelize.push(object(vec![
                ("scope", string("function")),
                ("function_id", string(&function.id)),
                ("display_name", string(&function.display_name)),
                ("symbol_id", string(&function.symbol_id)),
                ("reasons", reasons_value(&analysis.reasons)),
            ]));
        }
        let candidate_ids: Vec<Value> = analysis
            .candidates
            .iter()
            .map(|region| string(str_field(region, "region_id")))
            .collect();
        let rejected_ids: Vec<Value> = analysis
            .rejected_regions
            .iter()
            .map(|region| string(str_field(region, "region_id")))
            .collect();
        candidates.extend(analysis.candidates.iter().cloned());
        rejected_regions.extend(analysis.rejected_regions.iter().cloned());
        let checks_value = array(
            analysis
                .checks
                .iter()
                .map(|check| {
                    let mut pairs = vec![
                        ("check_id", string(&check.id)),
                        ("check_kind", string(&check.kind)),
                        ("failure_behavior", string(&check.failure_behavior)),
                        ("block_id", string(&check.block_id)),
                        (
                            "status",
                            string(if check.proven {
                                "proven_safe"
                            } else {
                                "unproven"
                            }),
                        ),
                        ("proof", string(&check.proof)),
                    ];
                    if let Some(instruction) = &check.instruction {
                        pairs.push(("instruction_id", string(instruction)));
                    }
                    object(pairs)
                })
                .collect(),
        );
        functions_out.push(object(vec![
            ("function_id", string(&function.id)),
            ("display_name", string(&function.display_name)),
            ("symbol_id", string(&function.symbol_id)),
            ("visibility", string(&function.visibility)),
            (
                "effects",
                array(
                    function
                        .effects
                        .iter()
                        .map(|effect| string(effect))
                        .collect(),
                ),
            ),
            ("coverage", function.coverage.clone()),
            ("low_level", boolean(function.low_level)),
            ("pure_total", boolean(analysis.pure_total)),
            ("recursive", boolean(analysis.recursive)),
            ("call_graph_acyclic", boolean(analysis.call_graph_acyclic)),
            (
                "call_depth",
                analysis.call_depth.map(Value::Int).unwrap_or(Value::Null),
            ),
            ("call_depth_limit", Value::Int(analysis.call_depth_limit)),
            (
                "calls",
                array(
                    function
                        .direct_callees
                        .iter()
                        .map(|callee| string(callee))
                        .collect(),
                ),
            ),
            ("checks", checks_value),
            ("facts", reasons_value(&analysis.facts)),
            ("reasons", reasons_value(&analysis.reasons)),
            ("candidate_regions", array(candidate_ids)),
            ("rejected_regions", array(rejected_ids)),
        ]));
    }
    candidates.sort_by_key(region_sort_key);
    rejected_regions.sort_by_key(region_sort_key);
    for region in &rejected_regions {
        let mut entry = match region {
            Value::Object(map) => map.clone(),
            _ => BTreeMap::new(),
        };
        entry.insert("scope".to_string(), string("region"));
        do_not_parallelize.push(Value::Object(entry));
    }

    let summary = object(vec![
        ("functions", integer(model.functions.len() as u64)),
        ("pure_total_functions", integer(pure_total_functions as u64)),
        (
            "not_pure_total_functions",
            integer((model.functions.len() - pure_total_functions) as u64),
        ),
        ("candidate_regions", integer(candidates.len() as u64)),
        ("rejected_regions", integer(rejected_regions.len() as u64)),
        (
            "do_not_parallelize_entries",
            integer(do_not_parallelize.len() as u64),
        ),
    ]);

    object(vec![
        ("schema_version", string(REPORT_SCHEMA_VERSION)),
        ("record_kind", string(REPORT_RECORD_KIND)),
        (
            "analysis",
            object(vec![
                ("pass_id", string(ANALYSIS_PASS_ID)),
                ("pass_version", string(ANALYSIS_PASS_VERSION)),
                ("stage", string(ANALYSIS_STAGE)),
                ("auto_spawn", boolean(false)),
                ("codegen_enabled", boolean(false)),
            ]),
        ),
        (
            "options",
            object(vec![("min_cost", integer(options.min_cost))]),
        ),
        (
            "tir",
            object(vec![
                ("tir_schema_version", string(&model.schema_version)),
                (
                    "canonical_form_version",
                    string(&model.canonical_form_version),
                ),
                ("module_id", string(&model.module_id)),
                ("module_name", string(&model.module_name)),
                ("source_revision", string(&model.source_revision)),
            ]),
        ),
        ("summary", summary),
        ("candidates", array(candidates)),
        ("do_not_parallelize", array(do_not_parallelize)),
        ("functions", array(functions_out)),
    ])
}

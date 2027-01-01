//! WP-10 semantic obligation rules over canonical TIR schema 0.0.8.
//!
//! Rules are closed and declared in `docs/design/verifier-release-record.md`.
//! Structural validity is guaranteed by the caller before `evaluate`.

use std::collections::{BTreeMap, BTreeSet};

use themis_tir::Value;

use crate::proof::{build_proof, check_proof};

pub const OBLIGATION_IDS: [&str; 11] = [
    "VR-STRUCT",
    "VR-OWN",
    "VR-LIFE",
    "VR-RGN",
    "VR-SCP",
    "VR-CONC",
    "VR-EFF",
    "VR-CAP",
    "VR-ERR",
    "VR-EXH",
    "VR-ABI",
];

const NON_ATTENUABLE_CLASSES: [&str; 3] = ["process_control", "ffi", "device"];
const CAPABILITY_EFFECT_CLASSES: [&str; 4] = ["filesystem", "network", "process_control", "device"];
const CAPABILITY_RIGHTS: [&str; 4] = ["read", "write", "call", "attenuate"];
const PANIC_CLASSES: [&str; 3] = [
    "invariant_violation",
    "resource_exhaustion",
    "explicit_abort",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub claim_id: String,
    pub obligation_id: &'static str,
    pub domain: &'static str,
    pub rule_id: &'static str,
    pub verdict: &'static str,
    pub proposition: String,
    pub location: Location,
    pub reason: Option<String>,
    pub evidence_id: String,
    pub proof: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Location {
    pub function: String,
    pub block: Option<String>,
    pub instruction: Option<String>,
}

impl Location {
    pub fn to_tir_path(&self, root: &str) -> String {
        if self.function.is_empty() {
            return root.to_string();
        }
        let mut path = format!("{}.module.functions[{}]", root, self.function);
        if let Some(block) = &self.block {
            path.push_str(&format!(".blocks[{}]", block));
            if let Some(instruction) = &self.instruction {
                path.push_str(&format!(".instructions[{}]", instruction));
            }
        }
        path
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub evidence_id: String,
    pub kind: &'static str,
    pub tir_hash: Option<String>,
    pub tir_path: String,
    pub location: Location,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ObligationReport {
    pub claims: Vec<Claim>,
    pub evidence: Vec<Evidence>,
}

impl ObligationReport {
    pub fn new() -> Self {
        ObligationReport::default()
    }
}

fn function_location(function: &str) -> Location {
    Location {
        function: function.to_string(),
        block: None,
        instruction: None,
    }
}

fn block_location(function: &str, block: &str) -> Location {
    Location {
        function: function.to_string(),
        block: Some(block.to_string()),
        instruction: None,
    }
}

fn instruction_location(function: &str, block: &str, instruction: &str) -> Location {
    Location {
        function: function.to_string(),
        block: Some(block.to_string()),
        instruction: Some(instruction.to_string()),
    }
}

fn push_failed(
    claims: &mut Vec<Claim>,
    obligation_id: &'static str,
    domain: &'static str,
    rule_id: &'static str,
    proposition: String,
    location: Location,
    reason: impl Into<String>,
) {
    claims.push(Claim {
        claim_id: String::new(),
        obligation_id,
        domain,
        rule_id,
        verdict: "failed",
        proposition,
        location,
        reason: Some(reason.into()),
        evidence_id: String::new(),
        proof: None,
    });
}

fn push_unknown(
    claims: &mut Vec<Claim>,
    obligation_id: &'static str,
    domain: &'static str,
    rule_id: &'static str,
    proposition: String,
    location: Location,
    reason: impl Into<String>,
) {
    claims.push(Claim {
        claim_id: String::new(),
        obligation_id,
        domain,
        rule_id,
        verdict: "unknown",
        proposition,
        location,
        reason: Some(reason.into()),
        evidence_id: String::new(),
        proof: None,
    });
}

fn push_proven(
    claims: &mut Vec<Claim>,
    obligation_id: &'static str,
    domain: &'static str,
    rule_id: &'static str,
    proposition: String,
    location: Location,
    premise_ref: String,
    fact: &'static str,
) {
    let premises = vec![(premise_ref, fact.to_string())];
    let proof = build_proof(&proposition, rule_id, &premises);
    let (verdict, reason, proof) = match check_proof(&proof, &proposition) {
        Ok(()) => ("proven_static", None, Some(proof)),
        Err(code) => ("unknown", Some(format!("proof_rejected:{}", code)), None),
    };
    claims.push(Claim {
        claim_id: String::new(),
        obligation_id,
        domain,
        rule_id,
        verdict,
        proposition,
        location,
        reason,
        evidence_id: String::new(),
        proof,
    });
}

/// A call or dispatch target that does not resolve to a declared module
/// function is a structural violation (TIR-22); `VR-STRUCT` rejects it before
/// semantic evaluation on the canonical `verify_bytes` path. On the public
/// `evaluate` entry point the semantic rules report it as a failed structural
/// claim rather than an unknown semantic obligation.
fn push_unresolved_callee_failure(
    claims: &mut Vec<Claim>,
    function: &str,
    kind: &str,
    callee: &str,
    loc: Location,
    reason: String,
) {
    push_failed(
        claims,
        "VR-STRUCT",
        "structural",
        "TIR-22",
        format!(
            "Every {} callee {} in function {} resolves to a declared module function",
            kind, callee, function
        ),
        loc,
        reason,
    );
}

pub(crate) fn finalize(mut claims: Vec<Claim>, tir_hash: Option<&str>) -> ObligationReport {
    claims.sort_by(|a, b| {
        a.obligation_id
            .cmp(b.obligation_id)
            .then_with(|| a.domain.cmp(b.domain))
            .then_with(|| a.location.function.cmp(&b.location.function))
            .then_with(|| a.location.block.cmp(&b.location.block))
            .then_with(|| a.location.instruction.cmp(&b.location.instruction))
            .then_with(|| a.rule_id.cmp(b.rule_id))
            .then_with(|| a.proposition.cmp(&b.proposition))
    });
    let mut evidence = Vec::new();
    for (index, claim) in claims.iter_mut().enumerate() {
        let suffix = index + 1;
        claim.claim_id = format!("clm_{:06}", suffix);
        claim.evidence_id = format!("evd_{:06}", suffix);
        let tir_path = claim.location.to_tir_path("$");
        evidence.push(Evidence {
            evidence_id: claim.evidence_id.clone(),
            kind: "tir_span",
            tir_hash: tir_hash.map(str::to_string),
            tir_path,
            location: claim.location.clone(),
        });
    }
    ObligationReport { claims, evidence }
}

pub fn obligation_status(claims: &[Claim], id: &str) -> String {
    let mut has_unknown = false;
    let mut has_proven = false;
    for claim in claims {
        if claim.obligation_id != id {
            continue;
        }
        if claim.verdict == "failed" {
            return format!("fail({})", claim.rule_id);
        }
        if claim.verdict == "unknown" {
            has_unknown = true;
        }
        if claim.verdict == "proven_static" {
            has_proven = true;
        }
    }
    if has_unknown {
        "unknown".to_string()
    } else if has_proven {
        "pass".to_string()
    } else {
        "unsupported".to_string()
    }
}

fn str_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn type_kind(value: &Value) -> Option<&str> {
    str_field(value, "kind")
}

fn argument_info(argument: &Value) -> ArgumentInfo {
    let modifier = str_field(argument, "modifier").map(str::to_string);
    let capability = argument.get("type").and_then(|argument_type| {
        if type_kind(argument_type) == Some("capability") {
            str_field(argument_type, "name").map(str::to_string)
        } else {
            None
        }
    });
    let requires = argument
        .get("requires")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        });
    ArgumentInfo {
        modifier,
        capability,
        requires,
    }
}

fn type_contains_linear(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("linear") {
                return true;
            }
            map.values().any(type_contains_linear)
        }
        Value::Array(items) => items.iter().any(type_contains_linear),
        _ => false,
    }
}

fn type_contains_capability(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("capability") {
                return true;
            }
            map.values().any(type_contains_capability)
        }
        Value::Array(items) => items.iter().any(type_contains_capability),
        _ => false,
    }
}

fn collect_value_ids(value: &Value, values: &BTreeMap<String, Value>, out: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            if values.contains_key(text) {
                out.push(text.clone());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_value_ids(item, values, out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                if key == "id" {
                    continue;
                }
                collect_value_ids(item, values, out);
            }
        }
        _ => {}
    }
}

fn collect_borrow_type_regions(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("borrow")
                && map.contains_key("target")
                && !map.contains_key("id")
            {
                if let Some(region) = map.get("region").and_then(Value::as_str) {
                    out.push(region.to_string());
                }
            }
            for item in map.values() {
                collect_borrow_type_regions(item, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_borrow_type_regions(item, out);
            }
        }
        _ => {}
    }
}

#[derive(Clone)]
enum DefKind {
    Argument { modifier: Option<String> },
    BlockParam,
    Instruction { kind: String },
}

struct Def {
    kind: DefKind,
    order: usize,
}

struct UseSite {
    order: usize,
    loc: Location,
    region_id: String,
    region_kind: String,
}

struct Instr<'a> {
    kind: String,
    id: String,
    value: &'a Value,
    loc: Location,
    region_id: String,
    region_kind: String,
    order: usize,
}

struct BlockInfo<'a> {
    id: String,
    region_id: String,
    region_kind: String,
    terminator: Option<&'a Value>,
    term_order: usize,
    term_loc: Location,
    instr_range: (usize, usize),
}

struct FnModel<'a> {
    fval: &'a Value,
    id: String,
    regions: Vec<&'a Value>,
    instructions: Vec<Instr<'a>>,
    blocks: Vec<BlockInfo<'a>>,
    instr_by_id: BTreeMap<String, usize>,
    value_types: BTreeMap<String, Value>,
    defs: BTreeMap<String, Def>,
    uses: BTreeMap<String, Vec<UseSite>>,
    linear: BTreeSet<String>,
    lifetime_params: BTreeSet<String>,
    effects: BTreeSet<String>,
    runtime_check_ids: BTreeSet<String>,
    cancel_arg_names: BTreeSet<String>,
    result_type: Option<Value>,
    arguments: BTreeMap<String, ArgumentInfo>,
}

impl<'a> FnModel<'a> {
    fn value_type(&self, id: &str) -> Option<&Value> {
        self.value_types.get(id)
    }

    fn instruction(&self, id: &str) -> Option<&Instr<'a>> {
        self.instr_by_id
            .get(id)
            .map(|index| &self.instructions[*index])
    }

    fn instruction_by_id(&self, id: &str) -> Option<&Instr<'a>> {
        self.instruction(id)
    }
}

struct ModuleCtx {
    aliasing: String,
    termination: String,
    capabilities: BTreeMap<String, Option<String>>,
    grants: Vec<GrantDecl>,
    relations: BTreeMap<String, Relation>,
    runtime_checks: BTreeMap<String, String>,
    function_effects_by_id: BTreeMap<String, BTreeSet<String>>,
    function_effects_by_symbol: BTreeMap<String, BTreeSet<String>>,
    module_id: String,
    generation_id: String,
    module_name: String,
    export_schema_version: String,
    exports: Vec<ExportInfo>,
    function_infos: BTreeMap<String, FunctionInfo>,
    functions_by_symbol: BTreeMap<String, String>,
    declarations_by_symbol: BTreeMap<String, DeclInfo>,
    enums: BTreeMap<String, Vec<(String, usize)>>,
}

struct GrantDecl {
    capability: String,
    boundary: String,
    audit: bool,
}

struct ExportInfo {
    export_name: String,
    kind: String,
    symbol_id: String,
    version: i64,
    signature: Option<Value>,
}

struct FunctionInfo {
    id: String,
    symbol_id: Option<String>,
    display_name: Option<String>,
    visibility: String,
    signature: Option<Value>,
    arguments: Vec<ArgumentInfo>,
}

#[derive(Clone, Default)]
struct ArgumentInfo {
    modifier: Option<String>,
    capability: Option<String>,
    requires: Option<BTreeSet<String>>,
}

struct DeclInfo {
    kind: String,
    name: String,
}

struct Relation {
    from: Value,
    to: Value,
}

impl ModuleCtx {
    fn capability_class(&self, name: &str) -> Option<String> {
        self.capabilities.get(name).cloned().flatten()
    }
}

fn build_module<'a>(module: &'a Value) -> (ModuleCtx, Vec<&'a Value>) {
    let functions: Vec<&Value> = module
        .get("functions")
        .and_then(Value::as_array)
        .map(|items| items.iter().collect())
        .unwrap_or_default();
    let aliasing = str_field(module, "aliasing").unwrap_or("").to_string();
    let termination = str_field(module, "termination")
        .unwrap_or("abort")
        .to_string();
    let module_id = str_field(module, "module_id").unwrap_or("").to_string();
    let generation_id = str_field(module, "generation_id").unwrap_or("").to_string();
    let module_name = str_field(module, "module_name").unwrap_or("").to_string();
    let export_schema_version = module
        .get("export_table")
        .and_then(|table| table.get("schema_version"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut exports = Vec::new();
    if let Some(items) = module
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
    {
        for item in items {
            exports.push(ExportInfo {
                export_name: str_field(item, "export_name").unwrap_or("").to_string(),
                kind: str_field(item, "kind").unwrap_or("").to_string(),
                symbol_id: str_field(item, "symbol_id").unwrap_or("").to_string(),
                version: item.get("version").and_then(Value::as_i64).unwrap_or(0),
                signature: item.get("signature").cloned(),
            });
        }
    }
    let mut capabilities: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut grants = Vec::new();
    let mut declarations_by_symbol: BTreeMap<String, DeclInfo> = BTreeMap::new();
    let mut enums: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    if let Some(declarations) = module.get("declarations").and_then(Value::as_array) {
        for decl in declarations {
            if let Some(symbol_id) = str_field(decl, "symbol_id") {
                declarations_by_symbol.insert(
                    symbol_id.to_string(),
                    DeclInfo {
                        kind: str_field(decl, "kind").unwrap_or("").to_string(),
                        name: str_field(decl, "name").unwrap_or("").to_string(),
                    },
                );
            }
            match str_field(decl, "kind") {
                Some("capability") => {
                    if let Some(name) = str_field(decl, "name") {
                        capabilities.insert(
                            name.to_string(),
                            str_field(decl, "class").map(str::to_string),
                        );
                    }
                }
                Some("enum") => {
                    if let Some(name) = str_field(decl, "name") {
                        let variants = decl
                            .get("variants")
                            .and_then(Value::as_array)
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(|variant| {
                                        let variant_name = str_field(variant, "name")?.to_string();
                                        let arity = variant
                                            .get("payload")
                                            .and_then(Value::as_array)
                                            .map(Vec::len)
                                            .unwrap_or(0);
                                        Some((variant_name, arity))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        enums.insert(name.to_string(), variants);
                    }
                }
                Some("grant") => {
                    if let (Some(capability), Some(boundary)) =
                        (str_field(decl, "capability"), str_field(decl, "boundary"))
                    {
                        grants.push(GrantDecl {
                            capability: capability.to_string(),
                            boundary: boundary.to_string(),
                            audit: decl.get("audit") == Some(&Value::Bool(true)),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    let mut relations = BTreeMap::new();
    if let Some(items) = module.get("conversion_relations").and_then(Value::as_array) {
        for item in items {
            if let Some(id) = str_field(item, "id") {
                relations.insert(
                    id.to_string(),
                    Relation {
                        from: item.get("from").cloned().unwrap_or(Value::Null),
                        to: item.get("to").cloned().unwrap_or(Value::Null),
                    },
                );
            }
        }
    }
    let mut runtime_checks = BTreeMap::new();
    if let Some(items) = module.get("runtime_checks").and_then(Value::as_array) {
        for item in items {
            if let Some(check_id) = str_field(item, "check_id") {
                let function = item
                    .get("program_point")
                    .and_then(|point| point.get("function"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                runtime_checks.insert(check_id.to_string(), function);
            }
        }
    }
    let mut function_effects_by_id = BTreeMap::new();
    let mut function_effects_by_symbol = BTreeMap::new();
    let mut function_infos = BTreeMap::new();
    let mut functions_by_symbol = BTreeMap::new();
    for function in &functions {
        let mut effects = BTreeSet::new();
        if let Some(items) = function.get("effects").and_then(Value::as_array) {
            for item in items {
                if let Some(text) = item.as_str() {
                    effects.insert(text.to_string());
                }
            }
        }
        if let Some(id) = str_field(function, "id") {
            function_effects_by_id.insert(id.to_string(), effects.clone());
        }
        if let Some(symbol) = str_field(function, "symbol_id") {
            function_effects_by_symbol.insert(symbol.to_string(), effects);
        }
        let id = str_field(function, "id").unwrap_or("").to_string();
        let symbol_id = str_field(function, "symbol_id").map(str::to_string);
        if let Some(symbol) = &symbol_id {
            functions_by_symbol.insert(symbol.clone(), id.clone());
        }
        function_infos.insert(
            id.clone(),
            FunctionInfo {
                id,
                symbol_id,
                display_name: str_field(function, "display_name").map(str::to_string),
                visibility: str_field(function, "visibility").unwrap_or("").to_string(),
                signature: function.get("signature").cloned(),
                arguments: function
                    .get("arguments")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().map(argument_info).collect())
                    .unwrap_or_default(),
            },
        );
    }
    let ctx = ModuleCtx {
        aliasing,
        termination,
        capabilities,
        grants,
        relations,
        runtime_checks,
        function_effects_by_id,
        function_effects_by_symbol,
        module_id,
        generation_id,
        module_name,
        export_schema_version,
        exports,
        function_infos,
        functions_by_symbol,
        declarations_by_symbol,
        enums,
    };
    (ctx, functions)
}

fn build_fn<'a>(fval: &'a Value) -> FnModel<'a> {
    let id = str_field(fval, "id").unwrap_or("").to_string();
    let mut value_types: BTreeMap<String, Value> = BTreeMap::new();
    let mut defs: BTreeMap<String, Def> = BTreeMap::new();
    let mut cancel_arg_names = BTreeSet::new();
    let mut arguments_info: BTreeMap<String, ArgumentInfo> = BTreeMap::new();
    if let Some(arguments) = fval.get("arguments").and_then(Value::as_array) {
        for argument in arguments {
            let arg_id = str_field(argument, "id").unwrap_or("").to_string();
            let arg_type = argument.get("type").cloned().unwrap_or(Value::Null);
            let info = argument_info(argument);
            let modifier = info.modifier.clone();
            if modifier.as_deref() == Some("cancel") {
                if let Some(name) = str_field(argument, "name") {
                    cancel_arg_names.insert(name.to_string());
                }
            }
            if !arg_id.is_empty() {
                value_types.insert(arg_id.clone(), arg_type);
                arguments_info.insert(arg_id.clone(), info);
                defs.insert(
                    arg_id,
                    Def {
                        kind: DefKind::Argument { modifier },
                        order: 0,
                    },
                );
            }
        }
    }
    let mut regions: Vec<&'a Value> = Vec::new();
    let mut instructions: Vec<Instr<'a>> = Vec::new();
    let mut blocks: Vec<BlockInfo<'a>> = Vec::new();
    let regions_value = fval.get("regions").and_then(Value::as_array);
    let mut order = 1usize;
    if let Some(region_items) = regions_value {
        for region in region_items {
            regions.push(region);
            let region_id = str_field(region, "id").unwrap_or("").to_string();
            let region_kind = str_field(region, "kind").unwrap_or("").to_string();
            let Some(region_blocks) = region.get("blocks").and_then(Value::as_array) else {
                continue;
            };
            for block in region_blocks {
                let block_id = str_field(block, "id").unwrap_or("").to_string();
                if let Some(params) = block.get("params").and_then(Value::as_array) {
                    for param in params {
                        let param_id = str_field(param, "id").unwrap_or("").to_string();
                        let param_type = param.get("type").cloned().unwrap_or(Value::Null);
                        if !param_id.is_empty() {
                            value_types.insert(param_id.clone(), param_type);
                            defs.insert(
                                param_id,
                                Def {
                                    kind: DefKind::BlockParam,
                                    order,
                                },
                            );
                        }
                        order += 1;
                    }
                }
                let instr_start = instructions.len();
                if let Some(items) = block.get("instructions").and_then(Value::as_array) {
                    for instruction in items {
                        let instr_id = str_field(instruction, "id").unwrap_or("").to_string();
                        let instr_kind = str_field(instruction, "kind").unwrap_or("").to_string();
                        let instr_type = instruction.get("type").cloned().unwrap_or(Value::Null);
                        if !instr_id.is_empty() {
                            let loc = instruction_location(&id, &block_id, &instr_id);
                            value_types.insert(instr_id.clone(), instr_type);
                            defs.insert(
                                instr_id.clone(),
                                Def {
                                    kind: DefKind::Instruction {
                                        kind: instr_kind.clone(),
                                    },
                                    order,
                                },
                            );
                            instructions.push(Instr {
                                kind: instr_kind,
                                id: instr_id,
                                value: instruction,
                                loc,
                                region_id: region_id.clone(),
                                region_kind: region_kind.clone(),
                                order,
                            });
                        }
                        order += 1;
                    }
                }
                let instr_end = instructions.len();
                let terminator = block.get("terminator");
                let term_order = order;
                order += 1;
                let term_loc = block_location(&id, &block_id);
                blocks.push(BlockInfo {
                    id: block_id.clone(),
                    region_id: region_id.clone(),
                    region_kind: region_kind.clone(),
                    terminator,
                    term_order,
                    term_loc,
                    instr_range: (instr_start, instr_end),
                });
            }
        }
    }
    let mut instr_by_id = BTreeMap::new();
    for (index, instr) in instructions.iter().enumerate() {
        instr_by_id.insert(instr.id.clone(), index);
    }
    let mut uses: BTreeMap<String, Vec<UseSite>> = BTreeMap::new();
    for block in &blocks {
        for index in block.instr_range.0..block.instr_range.1 {
            let instr = &instructions[index];
            let mut found = Vec::new();
            collect_value_ids(instr.value, &value_types, &mut found);
            for value_id in found {
                uses.entry(value_id).or_default().push(UseSite {
                    order: instr.order,
                    loc: instr.loc.clone(),
                    region_id: instr.region_id.clone(),
                    region_kind: instr.region_kind.clone(),
                });
            }
        }
        if let Some(terminator) = block.terminator {
            let mut found = Vec::new();
            collect_value_ids(terminator, &value_types, &mut found);
            for value_id in found {
                uses.entry(value_id).or_default().push(UseSite {
                    order: block.term_order,
                    loc: block.term_loc.clone(),
                    region_id: block.region_id.clone(),
                    region_kind: block.region_kind.clone(),
                });
            }
        }
    }
    let mut linear = BTreeSet::new();
    for (value_id, def) in &defs {
        if let Some(value_type) = value_types.get(value_id) {
            if type_contains_linear(value_type) {
                linear.insert(value_id.clone());
            }
        }
        match &def.kind {
            DefKind::Argument {
                modifier: Some(modifier),
            } if modifier == "move" => {
                linear.insert(value_id.clone());
            }
            DefKind::Instruction { kind } if kind == "move" => {
                linear.insert(value_id.clone());
            }
            _ => {}
        }
    }
    loop {
        let mut changed = false;
        for instr in &instructions {
            if instr.kind == "let" {
                if let Some(source) = str_field(instr.value, "value") {
                    if linear.contains(source) && linear.insert(instr.id.clone()) {
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut lifetime_params = BTreeSet::new();
    if let Some(items) = fval.get("lifetime_params").and_then(Value::as_array) {
        for item in items {
            if let Some(text) = item.as_str() {
                lifetime_params.insert(text.to_string());
            }
        }
    }
    let mut effects = BTreeSet::new();
    if let Some(items) = fval.get("effects").and_then(Value::as_array) {
        for item in items {
            if let Some(text) = item.as_str() {
                effects.insert(text.to_string());
            }
        }
    }
    let mut runtime_check_ids = BTreeSet::new();
    if let Some(items) = fval.get("runtime_check_ids").and_then(Value::as_array) {
        for item in items {
            if let Some(text) = item.as_str() {
                runtime_check_ids.insert(text.to_string());
            }
        }
    }
    let result_type = fval
        .get("signature")
        .and_then(|signature| signature.get("result"))
        .cloned();
    FnModel {
        fval,
        id,
        regions,
        instructions,
        blocks,
        instr_by_id,
        value_types,
        defs,
        uses,
        linear,
        lifetime_params,
        effects,
        runtime_check_ids,
        cancel_arg_names,
        result_type,
        arguments: arguments_info,
    }
}

fn eval_own(model: &FnModel, claims: &mut Vec<Claim>) {
    let mut failed = false;
    for value_id in &model.linear {
        let sites = model.uses.get(value_id).map(Vec::as_slice).unwrap_or(&[]);
        if sites.len() > 1 {
            failed = true;
            let location = sites[1].loc.clone();
            push_failed(
                claims,
                "VR-OWN",
                "ownership",
                "OWN-LINEAR-USE-TWICE",
                format!(
                    "Linear value {} is used more than once in function {}",
                    value_id, model.id
                ),
                location,
                format!("value {} has {} uses", value_id, sites.len()),
            );
        }
    }
    let mut first_move: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for instr in &model.instructions {
        if instr.kind != "move" {
            continue;
        }
        if let Some(value_id) = str_field(instr.value, "value") {
            first_move
                .entry(value_id.to_string())
                .or_insert((instr.order, instr.id.clone()));
        }
    }
    for (value_id, (move_order, move_id)) in &first_move {
        let Some(sites) = model.uses.get(value_id) else {
            continue;
        };
        if let Some(site) = sites.iter().find(|site| site.order > *move_order) {
            failed = true;
            push_failed(
                claims,
                "VR-OWN",
                "ownership",
                "OWN-USE-AFTER-MOVE",
                format!(
                    "Moved value {} in function {} is not used after move instruction {}",
                    value_id, model.id, move_id
                ),
                site.loc.clone(),
                format!(
                    "value {} is used after move instruction {}",
                    value_id, move_id
                ),
            );
        }
    }
    for instr in &model.instructions {
        if instr.kind != "panic" {
            continue;
        }
        let mut live: Vec<&String> = Vec::new();
        for value_id in &model.linear {
            let Some(def) = model.defs.get(value_id) else {
                continue;
            };
            if def.order >= instr.order {
                continue;
            }
            let used_before = model
                .uses
                .get(value_id)
                .map(|sites| sites.iter().any(|site| site.order <= instr.order))
                .unwrap_or(false);
            if !used_before {
                live.push(value_id);
            }
        }
        if let Some(first) = live.first() {
            failed = true;
            push_failed(
                claims,
                "VR-OWN",
                "ownership",
                "OWN-PANIC-LIVE-LINEAR",
                format!(
                    "Panic instruction {} occurs while linear value {} is live in function {}",
                    instr.id, first, model.id
                ),
                instr.loc.clone(),
                format!("linear value {} has no use at or before the panic", first),
            );
        }
    }
    if !failed {
        push_proven(
            claims,
            "VR-OWN",
            "ownership",
            "OWN-LINEAR-DISCIPLINE",
            format!(
                "Every linear or moved SSA value in function {} is used at most once and no panic occurs while a linear value is live",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "linear values used at most once and no live linear value at panic",
        );
    }
}

fn eval_life(model: &FnModel, module: &ModuleCtx, claims: &mut Vec<Claim>) {
    if module.aliasing != "tree_borrows" {
        push_unknown(
            claims,
            "VR-LIFE",
            "lifetime",
            "LIFE-ALIASING-UNSUPPORTED",
            format!(
                "Borrows of function {} are analyzed under the declared Tree Borrows aliasing model",
                model.id
            ),
            function_location(&model.id),
            "aliasing model outside declared Tree Borrows subset",
        );
        return;
    }
    let mut failed = false;
    let mut declared = model.lifetime_params.clone();
    declared.insert("static".to_string());
    for region in &model.regions {
        let kind = str_field(region, "kind");
        if matches!(kind, Some("region_alloc" | "arena")) {
            if let Some(name) = str_field(region, "name") {
                declared.insert(name.to_string());
            }
        }
    }
    let check_borrow_types =
        |value: &Value, location: &Location, claims: &mut Vec<Claim>, failed: &mut bool| {
            let mut regions = Vec::new();
            collect_borrow_type_regions(value, &mut regions);
            for region in regions {
                if !declared.contains(&region) {
                    *failed = true;
                    push_failed(
                        claims,
                        "VR-LIFE",
                        "lifetime",
                        "LIFE-BORROW-REGION-UNDECLARED",
                        format!(
                            "Borrow type in function {} names undeclared region {}",
                            model.id, region
                        ),
                        location.clone(),
                        format!(
                            "region {} is not static or a declared lifetime parameter",
                            region
                        ),
                    );
                }
            }
        };
    if let Some(signature) = model.fval.get("signature") {
        check_borrow_types(
            signature,
            &function_location(&model.id),
            claims,
            &mut failed,
        );
    }
    if let Some(arguments) = model.fval.get("arguments").and_then(Value::as_array) {
        for argument in arguments {
            if let Some(arg_type) = argument.get("type") {
                check_borrow_types(arg_type, &function_location(&model.id), claims, &mut failed);
            }
        }
    }
    for instr in &model.instructions {
        if instr.kind == "borrow" {
            if let Some(region) = str_field(instr.value, "region") {
                if !declared.contains(region) {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-LIFE",
                        "lifetime",
                        "LIFE-BORROW-REGION-UNDECLARED",
                        format!(
                            "Borrow instruction {} in function {} names undeclared region {}",
                            instr.id, model.id, region
                        ),
                        instr.loc.clone(),
                        format!(
                            "region {} is not static or a declared lifetime parameter",
                            region
                        ),
                    );
                }
            }
        }
        check_borrow_types(instr.value, &instr.loc, claims, &mut failed);
    }
    let mut first_move_order: BTreeMap<String, usize> = BTreeMap::new();
    for instr in &model.instructions {
        if instr.kind == "move" {
            if let Some(value_id) = str_field(instr.value, "value") {
                first_move_order
                    .entry(value_id.to_string())
                    .or_insert(instr.order);
            }
        }
    }
    for instr in &model.instructions {
        if instr.kind != "borrow" {
            continue;
        }
        if let Some(value_id) = str_field(instr.value, "value") {
            let result_of_move = model
                .defs
                .get(value_id)
                .map(|def| {
                    matches!(
                        &def.kind,
                        DefKind::Instruction { kind } if kind == "move"
                    )
                })
                .unwrap_or(false);
            let moved_earlier = first_move_order
                .get(value_id)
                .map(|move_order| *move_order < instr.order)
                .unwrap_or(false);
            if result_of_move || moved_earlier {
                failed = true;
                push_failed(
                    claims,
                    "VR-LIFE",
                    "lifetime",
                    "LIFE-BORROW-AFTER-MOVE",
                    format!(
                        "Borrow of value {} in function {} is formed after the value was moved",
                        value_id, model.id
                    ),
                    instr.loc.clone(),
                    format!("value {} was moved before the borrow", value_id),
                );
            }
        }
        let region = str_field(instr.value, "region").unwrap_or("");
        let mutable = instr.value.get("mutable").and_then(Value::as_bool);
        let borrow_type = model.value_type(&instr.id);
        let borrowed_type =
            str_field(instr.value, "value").and_then(|value_id| model.value_type(value_id));
        let ok = match borrow_type {
            Some(t) if type_kind(t) == Some("borrow") => {
                let type_region = str_field(t, "region");
                let type_mutable = t.get("mutable").and_then(Value::as_bool);
                let target_ok = match (t.get("target"), borrowed_type) {
                    (Some(target), Some(borrowed)) => target == borrowed,
                    _ => false,
                };
                type_region == Some(region) && type_mutable == mutable && target_ok
            }
            _ => false,
        };
        if !ok {
            failed = true;
            push_failed(
                claims,
                "VR-LIFE",
                "lifetime",
                "LIFE-BORROW-RESULT-TYPE",
                format!(
                    "Borrow result type of instruction {} in function {} matches region, mutability and borrowed value",
                    instr.id, model.id
                ),
                instr.loc.clone(),
                "borrow result type does not match the instruction",
            );
        }
    }
    if !failed {
        push_proven(
            claims,
            "VR-LIFE",
            "lifetime",
            "LIFE-TREE-BORROWS-SUBSET",
            format!(
                "Borrows of function {} respect declared named regions and are not formed on moved values under the declared Tree Borrows subset",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "borrows respect named regions and are not formed on moved values",
        );
    }
}

fn eval_rgn(model: &FnModel, _module: &ModuleCtx, claims: &mut Vec<Claim>) {
    let unsupported = model
        .instructions
        .iter()
        .any(|instr| instr.kind == "unsupported_construct");
    if unsupported {
        push_unknown(
            claims,
            "VR-RGN",
            "region",
            "RGN-LOWLEVEL-UNKNOWN",
            format!(
                "Region behavior of function {} is analyzed without unsupported constructs",
                model.id
            ),
            function_location(&model.id),
            "function contains unsupported_construct",
        );
        return;
    }
    #[derive(Clone)]
    struct RegionEntry {
        kind: String,
        allocator: String,
        region_id: String,
    }
    let mut regions_by_name: BTreeMap<String, Vec<RegionEntry>> = BTreeMap::new();
    for region in &model.regions {
        let kind = str_field(region, "kind").unwrap_or("");
        if kind != "region_alloc" && kind != "arena" {
            continue;
        }
        let Some(name) = str_field(region, "name") else {
            continue;
        };
        let Some(allocator) = str_field(region, "allocator") else {
            continue;
        };
        let region_id = str_field(region, "id").unwrap_or("").to_string();
        regions_by_name
            .entry(name.to_string())
            .or_default()
            .push(RegionEntry {
                kind: kind.to_string(),
                allocator: allocator.to_string(),
                region_id,
            });
    }
    let mut failed = false;
    for instr in &model.instructions {
        match instr.kind.as_str() {
            "alloc" | "text_slice" | "bytes_slice" | "text_concat" | "bytes_concat"
            | "bytes_from_text" | "text_from_bytes" | "byte_text" => {
                let label = if instr.kind == "alloc" {
                    "Allocation instruction".to_string()
                } else {
                    format!("{} instruction", instr.kind)
                };
                let region_name = str_field(instr.value, "region").unwrap_or("");
                let allocator = str_field(instr.value, "allocator").unwrap_or("");
                match regions_by_name.get(region_name) {
                    None => {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-RGN",
                            "region",
                            "RGN-REGION-UNKNOWN",
                            format!(
                                "{} {} in function {} names known region {}",
                                label, instr.id, model.id, region_name
                            ),
                            instr.loc.clone(),
                            format!("no region_alloc or arena region named {}", region_name),
                        );
                    }
                    Some(entries) => {
                        if !entries.iter().any(|entry| entry.allocator == allocator) {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-RGN",
                                "region",
                                "RGN-ALLOCATOR-MISMATCH",
                                format!(
                                    "{} {} in function {} uses the declared allocator of region {}",
                                    label, instr.id, model.id, region_name
                                ),
                                instr.loc.clone(),
                                format!(
                                    "allocator {} does not match region {} allocator",
                                    allocator, region_name
                                ),
                            );
                        }
                    }
                }
            }
            "region_alloc" => {
                let region_name = str_field(instr.value, "region").unwrap_or("");
                let allocator = str_field(instr.value, "allocator").unwrap_or("");
                let matches = regions_by_name
                    .get(region_name)
                    .map(|entries| {
                        entries.iter().any(|entry| {
                            entry.kind == "region_alloc" && entry.allocator == allocator
                        })
                    })
                    .unwrap_or(false);
                if !matches {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-RGN",
                        "region",
                        "RGN-REGION-UNKNOWN",
                        format!(
                            "Region declaration instruction {} in function {} matches a declared region_alloc region",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!(
                            "no region_alloc region named {} with allocator {}",
                            region_name, allocator
                        ),
                    );
                }
            }
            _ => {}
        }
    }
    for instr in &model.instructions {
        if !matches!(
            instr.kind.as_str(),
            "alloc"
                | "text_slice"
                | "bytes_slice"
                | "text_concat"
                | "bytes_concat"
                | "bytes_from_text"
                | "text_from_bytes"
                | "byte_text"
        ) {
            continue;
        }
        let region_name = str_field(instr.value, "region").unwrap_or("");
        let Some(entries) = regions_by_name.get(region_name) else {
            continue;
        };
        let region_ids: BTreeSet<String> = entries
            .iter()
            .map(|entry| entry.region_id.clone())
            .collect();
        let Some(uses) = model.uses.get(&instr.id) else {
            continue;
        };
        if let Some(escaping) = uses
            .iter()
            .find(|site| !region_ids.contains(&site.region_id))
        {
            failed = true;
            push_failed(
                claims,
                "VR-RGN",
                "region",
                "RGN-ESCAPE",
                format!(
                    "Allocated value {} does not escape region {} in function {}",
                    instr.id, region_name, model.id
                ),
                escaping.loc.clone(),
                format!("value {} is used outside region {}", instr.id, region_name),
            );
        }
    }
    if !failed {
        push_proven(
            claims,
            "VR-RGN",
            "region",
            "RGN-REGION-DISCIPLINE",
            format!(
                "Allocations in function {} use the declared region allocator and no allocated value escapes its region",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "allocations use the declared allocator and do not escape their region",
        );
    }
}

fn branch_targets(terminator: &Value) -> Vec<String> {
    let mut targets = Vec::new();
    match str_field(terminator, "kind") {
        Some("br") => {
            if let Some(target) = str_field(terminator, "target") {
                targets.push(target.to_string());
            }
        }
        Some("switch") => {
            if let Some(arms) = terminator.get("arms").and_then(Value::as_array) {
                for arm in arms {
                    if let Some(target) = str_field(arm, "target") {
                        targets.push(target.to_string());
                    }
                }
            }
        }
        _ => {}
    }
    targets
}

fn eval_scope_exit_joins(model: &FnModel, claims: &mut Vec<Claim>) -> bool {
    // scope_join is required on every scope exit path when the scope owns
    // tasks; taskless scopes keep the pre-existing existence-only behaviour
    // (TIR-21 fixture).
    let mut region_index: BTreeMap<String, usize> = BTreeMap::new();
    for (index, region) in model.regions.iter().enumerate() {
        if let Some(id) = str_field(region, "id") {
            region_index.insert(id.to_string(), index);
        }
    }
    let mut block_index: BTreeMap<String, usize> = BTreeMap::new();
    for (index, block) in model.blocks.iter().enumerate() {
        block_index.insert(block.id.clone(), index);
    }
    let mut tasks_by_scope: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for region in &model.regions {
        if str_field(region, "kind") == Some("task") {
            if let (Some(name), Some(parent_scope)) =
                (str_field(region, "name"), str_field(region, "parent_scope"))
            {
                tasks_by_scope
                    .entry(parent_scope.to_string())
                    .or_default()
                    .push(name.to_string());
            }
        }
    }
    let mut failed = false;
    for (scope_idx, region) in model.regions.iter().enumerate() {
        if str_field(region, "kind") != Some("scope") {
            continue;
        }
        let Some(scope_name) = region
            .get("blocks")
            .and_then(Value::as_array)
            .and_then(|blocks| {
                blocks
                    .iter()
                    .find_map(|block| str_field(block, "scope_name"))
            })
        else {
            continue;
        };
        let Some(tasks) = tasks_by_scope.get(scope_name) else {
            continue;
        };
        if tasks.is_empty() {
            continue;
        }
        let Some(entry_id) = region
            .get("blocks")
            .and_then(Value::as_array)
            .and_then(|blocks| blocks.first())
            .and_then(|block| str_field(block, "id"))
        else {
            continue;
        };
        let Some(entry_index) = block_index.get(entry_id).copied() else {
            continue;
        };
        // Seed from the scope entry block only: dead blocks after a mid-block
        // exit are not exit paths of the scope.
        let mut visited: BTreeSet<usize> = BTreeSet::new();
        let mut worklist: Vec<usize> = vec![entry_index];
        let mut exit_blocks: Vec<usize> = Vec::new();
        while let Some(index) = worklist.pop() {
            if !visited.insert(index) {
                continue;
            }
            let block = &model.blocks[index];
            let Some(terminator) = block.terminator else {
                continue;
            };
            let kind = str_field(terminator, "kind");
            if kind == Some("return") {
                exit_blocks.push(index);
                continue;
            }
            if kind == Some("unreachable") {
                // A task-local `ret` lowers to `unreachable`; the scope entry
                // block itself keeps the pre-existing empty-body behaviour
                // (TIR-39 fixture).
                if index != entry_index {
                    exit_blocks.push(index);
                }
                continue;
            }
            let continuation = if index + 1 < model.blocks.len()
                && model.blocks[index + 1].region_id == block.region_id
            {
                Some(index + 1)
            } else {
                None
            };
            let mut exits = false;
            for target in branch_targets(terminator) {
                let Some(target_index) = block_index.get(&target).copied() else {
                    continue;
                };
                let target_block = &model.blocks[target_index];
                let target_region = region_index
                    .get(&target_block.region_id)
                    .copied()
                    .unwrap_or(scope_idx);
                if target_block.region_kind == "task" {
                    let parent_scope = model
                        .regions
                        .get(target_region)
                        .and_then(|region| str_field(region, "parent_scope"))
                        .unwrap_or("");
                    if parent_scope == scope_name {
                        // Task child of this scope: the task body runs
                        // separately; the enclosing flow continues in the
                        // block following the spawn.
                        if let Some(next) = continuation {
                            worklist.push(next);
                        }
                    } else if target_region < scope_idx {
                        // Outside this scope (task owned by an enclosing
                        // scope): leaving the scope is an exit path.
                        exits = true;
                    } else if let Some(next) = continuation {
                        // Task owned by a nested scope; its body is skipped
                        // here and the nested flow continues after it.
                        worklist.push(next);
                    }
                    continue;
                }
                if target_region < scope_idx {
                    exits = true;
                } else {
                    worklist.push(target_index);
                }
            }
            if exits {
                exit_blocks.push(index);
            }
        }
        for exit_block in exit_blocks {
            let block = &model.blocks[exit_block];
            let mut joined: BTreeSet<String> = BTreeSet::new();
            let mut scope_joined = false;
            for instruction in &model.instructions[block.instr_range.0..block.instr_range.1] {
                match instruction.kind.as_str() {
                    "task_join" => {
                        if let Some(task) = str_field(instruction.value, "task") {
                            joined.insert(task.to_string());
                        }
                    }
                    "scope_join" => {
                        if str_field(instruction.value, "scope") == Some(scope_name) {
                            scope_joined = true;
                        }
                    }
                    _ => {}
                }
            }
            for task in tasks {
                if !joined.contains(task) {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-SCP",
                        "scope",
                        "SCP-JOIN-MISSING",
                        format!(
                            "Every exit block of scope {} in function {} joins task {}",
                            scope_name, model.id, task
                        ),
                        block.term_loc.clone(),
                        format!(
                            "scope {} exit block leaves the scope without task_join for {}",
                            scope_name, task
                        ),
                    );
                }
            }
            if !scope_joined {
                failed = true;
                push_failed(
                    claims,
                    "VR-SCP",
                    "scope",
                    "SCP-JOIN-MISSING",
                    format!(
                        "Every exit block of scope {} in function {} emits scope_join",
                        scope_name, model.id
                    ),
                    block.term_loc.clone(),
                    format!(
                        "scope {} exit block leaves the scope without scope_join",
                        scope_name
                    ),
                );
            }
        }
    }
    failed
}

fn eval_scp(model: &FnModel, claims: &mut Vec<Claim>) {
    let mut scope_names = BTreeSet::new();
    let mut cancel_tokens = BTreeSet::new();
    let mut task_regions: Vec<(String, String)> = Vec::new();
    let mut task_names = BTreeSet::new();
    let mut failed = false;
    for region in &model.regions {
        match str_field(region, "kind") {
            Some("scope") => {
                let mut missing = Vec::new();
                for field in ["policy", "timeout", "cancel_token"] {
                    if region.get(field).is_none() {
                        missing.push(field);
                    }
                }
                if !missing.is_empty() {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-SCP",
                        "scope",
                        "SCP-SCOPE-REGION-FIELDS",
                        format!(
                            "Scope region of function {} declares policy, timeout and cancel token",
                            model.id
                        ),
                        function_location(&model.id),
                        format!("scope region lacks {}", missing.join(",")),
                    );
                }
                if let Some(timeout) = region.get("timeout") {
                    let value_ok = timeout
                        .get("value")
                        .and_then(Value::as_i64)
                        .map(|value| value >= 1)
                        .unwrap_or(false);
                    let unit_ok =
                        matches!(str_field(timeout, "unit"), Some("milliseconds" | "seconds"));
                    if !value_ok || !unit_ok {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-SCP",
                            "scope",
                            "SCP-SCOPE-REGION-FIELDS",
                            format!(
                                "Scope region of function {} declares policy, timeout and cancel token",
                                model.id
                            ),
                            function_location(&model.id),
                            "scope timeout must declare an integer value >= 1 and unit milliseconds or seconds",
                        );
                    }
                }
                if let Some(token) = str_field(region, "cancel_token") {
                    cancel_tokens.insert(token.to_string());
                }
                if let Some(blocks) = region.get("blocks").and_then(Value::as_array) {
                    for block in blocks {
                        if let Some(scope_name) = str_field(block, "scope_name") {
                            scope_names.insert(scope_name.to_string());
                        }
                    }
                }
            }
            Some("task") => {
                let task_name = str_field(region, "name").unwrap_or("").to_string();
                let parent_scope = str_field(region, "parent_scope").unwrap_or("");
                task_names.insert(task_name.clone());
                task_regions.push((task_name.clone(), parent_scope.to_string()));
            }
            _ => {}
        }
    }
    for (task_name, parent_scope) in &task_regions {
        if !scope_names.contains(parent_scope) {
            failed = true;
            push_failed(
                claims,
                "VR-SCP",
                "scope",
                "SCP-SCOPE-REGION-FIELDS",
                format!(
                    "Task region {} in function {} names a declared parent scope",
                    task_name, model.id
                ),
                function_location(&model.id),
                format!(
                    "parent_scope {} is not a scope name of the function",
                    parent_scope
                ),
            );
        }
    }
    let mut spawned_tasks = BTreeSet::new();
    let mut joined_tasks = BTreeSet::new();
    for instr in &model.instructions {
        match instr.kind.as_str() {
            "task_spawn" | "task_join" => {
                let task = str_field(instr.value, "task").unwrap_or("");
                if !task_names.contains(task) {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-SCP",
                        "scope",
                        "SCP-SCOPE-REGION-FIELDS",
                        format!(
                            "{} instruction {} in function {} names a task region",
                            instr.kind, instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!("task {} is not a task region of the function", task),
                    );
                }
                if instr.kind == "task_spawn" {
                    spawned_tasks.insert(task.to_string());
                } else {
                    joined_tasks.insert(task.to_string());
                    if !spawned_tasks.contains(task) && !has_task_spawn(model, task) {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-SCP",
                            "scope",
                            "SCP-JOIN-MISSING",
                            format!(
                                "task_join instruction {} in function {} joins a spawned task",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            format!("task {} was never spawned by task_spawn", task),
                        );
                    }
                }
            }
            "scope_join" => {
                let scope = str_field(instr.value, "scope").unwrap_or("");
                if !scope_names.contains(scope) {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-SCP",
                        "scope",
                        "SCP-SCOPE-REGION-FIELDS",
                        format!(
                            "scope_join instruction {} in function {} names a declared scope",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!("scope {} is not a scope name of the function", scope),
                    );
                }
            }
            "cancel" => {
                let token = str_field(instr.value, "token").unwrap_or("");
                if !cancel_tokens.contains(token) && !model.cancel_arg_names.contains(token) {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-SCP",
                        "scope",
                        "SCP-CANCEL-MISUSE",
                        format!(
                            "cancel instruction {} in function {} names a declared cancel token",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!(
                            "token {} is not a scope cancel token or cancel argument",
                            token
                        ),
                    );
                }
            }
            _ => {}
        }
    }
    for (task_name, _) in &task_regions {
        if !joined_tasks.contains(task_name) {
            failed = true;
            push_failed(
                claims,
                "VR-SCP",
                "scope",
                "SCP-JOIN-MISSING",
                format!(
                    "Task region {} in function {} is joined by a task_join instruction",
                    task_name, model.id
                ),
                function_location(&model.id),
                format!("no task_join instruction joins task {}", task_name),
            );
        }
    }
    if eval_scope_exit_joins(model, claims) {
        failed = true;
    }
    if !failed {
        push_proven(
            claims,
            "VR-SCP",
            "scope",
            "SCP-STRUCTURED-DISCIPLINE",
            format!(
                "Structured scope and task regions of function {} declare policy, timeout, cancel token and parent scope and every task is spawned and joined",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "scope and task regions are structured and every task is spawned and joined",
        );
    }
}

fn has_task_spawn(model: &FnModel, task: &str) -> bool {
    model
        .instructions
        .iter()
        .any(|instr| instr.kind == "task_spawn" && str_field(instr.value, "task") == Some(task))
}

struct ConcAccess {
    name: String,
    write: bool,
    atomic: bool,
    seq: usize,
    loc: Location,
}

struct ConcFlatEvent<'a> {
    seq: usize,
    region_id: String,
    kind: String,
    value: &'a Value,
    is_terminator: bool,
    loc: Location,
}

struct ConcRegion<'a> {
    id: String,
    kind: String,
    name: Option<String>,
    blocks: Vec<&'a Value>,
    first_block: Option<String>,
}

fn conc_collect_recorded_uses(
    value: &Value,
    skip: &[&str],
    bind_names: &BTreeMap<String, String>,
    shared_names: &BTreeSet<String>,
    seq: usize,
    loc: &Location,
    out: &mut Vec<ConcAccess>,
) {
    match value {
        Value::String(text) => {
            if let Some(bound) = bind_names.get(text) {
                if shared_names.contains(bound) {
                    out.push(ConcAccess {
                        name: bound.clone(),
                        write: false,
                        atomic: false,
                        seq,
                        loc: loc.clone(),
                    });
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                conc_collect_recorded_uses(item, skip, bind_names, shared_names, seq, loc, out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                if skip.iter().any(|name| *name == key) {
                    continue;
                }
                conc_collect_recorded_uses(item, skip, bind_names, shared_names, seq, loc, out);
            }
        }
        _ => {}
    }
}

fn conc_event_accesses(
    event: &ConcFlatEvent,
    bind_names: &BTreeMap<String, String>,
    shared_names: &BTreeSet<String>,
) -> Vec<ConcAccess> {
    let mut out = Vec::new();
    if event.is_terminator {
        conc_collect_recorded_uses(
            event.value,
            &["id", "kind", "type", "loc"],
            bind_names,
            shared_names,
            event.seq,
            &event.loc,
            &mut out,
        );
        return out;
    }
    let instr = event.value;
    match event.kind.as_str() {
        "let" => {
            if let Some(name) = str_field(instr, "name") {
                if shared_names.contains(name) {
                    out.push(ConcAccess {
                        name: name.to_string(),
                        write: true,
                        atomic: false,
                        seq: event.seq,
                        loc: event.loc.clone(),
                    });
                }
            }
            if let Some(value_id) = str_field(instr, "value") {
                if let Some(bound) = bind_names.get(value_id) {
                    if shared_names.contains(bound) {
                        out.push(ConcAccess {
                            name: bound.clone(),
                            write: false,
                            atomic: false,
                            seq: event.seq,
                            loc: event.loc.clone(),
                        });
                    }
                }
            }
        }
        "load_atomic" | "store_atomic" | "cas" => {
            if let Some(place_id) = str_field(instr, "place") {
                if let Some(bound) = bind_names.get(place_id) {
                    if shared_names.contains(bound) {
                        out.push(ConcAccess {
                            name: bound.clone(),
                            write: event.kind != "load_atomic",
                            atomic: true,
                            seq: event.seq,
                            loc: event.loc.clone(),
                        });
                    }
                }
            }
            conc_collect_recorded_uses(
                instr,
                &["id", "kind", "type", "loc", "place"],
                bind_names,
                shared_names,
                event.seq,
                &event.loc,
                &mut out,
            );
        }
        _ => {
            conc_collect_recorded_uses(
                instr,
                &["id", "kind", "type", "loc"],
                bind_names,
                shared_names,
                event.seq,
                &event.loc,
                &mut out,
            );
        }
    }
    out
}

fn flatten_conc_region<'a>(
    model: &FnModel<'a>,
    regions: &[ConcRegion<'a>],
    entry_regions: &BTreeMap<String, usize>,
    region_idx: usize,
    seq: &mut usize,
    active: &mut BTreeSet<usize>,
    events: &mut Vec<ConcFlatEvent<'a>>,
) {
    if !active.insert(region_idx) {
        return;
    }
    let region = &regions[region_idx];
    for block in &region.blocks {
        let block_id = str_field(block, "id").unwrap_or("").to_string();
        if let Some(instructions) = block.get("instructions").and_then(Value::as_array) {
            for instr in instructions {
                let instr_id = str_field(instr, "id").unwrap_or("");
                let loc = model
                    .instruction(instr_id)
                    .map(|entry| entry.loc.clone())
                    .unwrap_or_else(|| instruction_location(&model.id, &block_id, instr_id));
                let event_seq = *seq;
                *seq += 1;
                events.push(ConcFlatEvent {
                    seq: event_seq,
                    region_id: region.id.clone(),
                    kind: str_field(instr, "kind").unwrap_or("").to_string(),
                    value: instr,
                    is_terminator: false,
                    loc,
                });
            }
        }
        if let Some(terminator) = block.get("terminator") {
            let event_seq = *seq;
            *seq += 1;
            events.push(ConcFlatEvent {
                seq: event_seq,
                region_id: region.id.clone(),
                kind: "terminator".to_string(),
                value: terminator,
                is_terminator: true,
                loc: block_location(&model.id, &block_id),
            });
            if str_field(terminator, "kind") == Some("br") {
                if let Some(target) = str_field(terminator, "target") {
                    if let Some(&target_idx) = entry_regions.get(target) {
                        if target_idx != region_idx && regions[target_idx].kind != "task" {
                            flatten_conc_region(
                                model,
                                regions,
                                entry_regions,
                                target_idx,
                                seq,
                                active,
                                events,
                            );
                        }
                    }
                }
            }
        }
    }
    active.remove(&region_idx);
}

fn conc_conflicts(left: &ConcAccess, right: &ConcAccess) -> bool {
    left.name == right.name && (left.write || right.write) && !(left.atomic && right.atomic)
}

fn report_conc_data_race(
    claims: &mut Vec<Claim>,
    failed: &mut bool,
    seen: &mut BTreeSet<(String, String, String)>,
    function: &str,
    name: &str,
    actor_a: &str,
    actor_b: &str,
    loc: Location,
    task_vs_parent: bool,
) {
    let (low, high) = if actor_a <= actor_b {
        (actor_a, actor_b)
    } else {
        (actor_b, actor_a)
    };
    if !seen.insert((name.to_string(), low.to_string(), high.to_string())) {
        return;
    }
    *failed = true;
    let proposition = format!(
        "Non-atomic shared place `{}` is not ordered by a synchronization edge in function {}",
        name, function
    );
    let reason = if task_vs_parent {
        let task = if actor_a == "scope body" {
            actor_b
        } else if actor_b == "scope body" {
            actor_a
        } else {
            actor_a
        };
        format!(
            "place `{}` is accessed concurrently by task `{}` and the enclosing scope body between task_spawn and task_join",
            name, task
        )
    } else {
        format!(
            "place `{}` is accessed concurrently by tasks `{}` and `{}` with overlapping spawn-to-join intervals",
            name, low, high
        )
    };
    push_failed(
        claims,
        "VR-CONC",
        "concurrency",
        "CONC-DATA-RACE",
        proposition,
        loc,
        reason,
    );
}

#[derive(Clone, PartialEq, Eq, Default)]
struct FnConcSummary {
    param_names: Vec<String>,
    /// Per parameter: set of (write, atomic) access kinds performed by the
    /// function or its transitive callees through that parameter.
    accesses: Vec<BTreeSet<(bool, bool)>>,
    unresolved: bool,
}

fn model_param_ids(model: &FnModel) -> (Vec<String>, BTreeMap<String, usize>) {
    let mut names = Vec::new();
    let mut ids = BTreeMap::new();
    if let Some(arguments) = model.fval.get("arguments").and_then(Value::as_array) {
        for (index, argument) in arguments.iter().enumerate() {
            let id = str_field(argument, "id").unwrap_or("").to_string();
            let name = str_field(argument, "name").unwrap_or("").to_string();
            if !id.is_empty() {
                ids.insert(id, index);
                names.push(name);
            }
        }
    }
    (names, ids)
}

fn origin_param_index(
    model: &FnModel,
    param_ids: &BTreeMap<String, usize>,
    value_id: &str,
    visiting: &mut BTreeSet<String>,
) -> Option<usize> {
    if let Some(index) = param_ids.get(value_id) {
        return Some(*index);
    }
    if !visiting.insert(value_id.to_string()) {
        return None;
    }
    let result = (|| {
        let def = model.defs.get(value_id)?;
        match &def.kind {
            DefKind::Argument { .. } => param_ids.get(value_id).copied(),
            DefKind::BlockParam => {
                let incoming = block_param_incoming_values(model, value_id);
                if incoming.is_empty() {
                    return None;
                }
                let mut found: Option<usize> = None;
                for argument in incoming {
                    let origin = origin_param_index(model, param_ids, &argument, visiting)?;
                    match found {
                        None => found = Some(origin),
                        Some(previous) if previous == origin => {}
                        _ => return None,
                    }
                }
                found
            }
            DefKind::Instruction { kind } => {
                let instr = model.instruction(value_id)?;
                match kind.as_str() {
                    "let" | "borrow" | "move" => {
                        let source = str_field(instr.value, "value")?;
                        origin_param_index(model, param_ids, source, visiting)
                    }
                    _ => None,
                }
            }
        }
    })();
    visiting.remove(value_id);
    result
}

fn compute_fn_conc_summary(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    snapshot: &BTreeMap<String, FnConcSummary>,
) -> FnConcSummary {
    let (param_names, param_ids) = model_param_ids(model);
    let mut summary = FnConcSummary {
        param_names: param_names.clone(),
        accesses: vec![BTreeSet::new(); param_names.len()],
        unresolved: false,
    };
    let name_to_param: BTreeMap<&str, usize> = param_names
        .iter()
        .enumerate()
        .map(|(index, name)| (name.as_str(), index))
        .collect();
    let mut bind_names: BTreeMap<String, String> = BTreeMap::new();
    if let Some(arguments) = model.fval.get("arguments").and_then(Value::as_array) {
        for argument in arguments {
            if let (Some(id), Some(name)) = (str_field(argument, "id"), str_field(argument, "name"))
            {
                if !id.is_empty() && !name.is_empty() {
                    bind_names.insert(id.to_string(), name.to_string());
                }
            }
        }
    }
    for instr in &model.instructions {
        if instr.kind == "let" {
            if let (Some(id), Some(name)) =
                (str_field(instr.value, "id"), str_field(instr.value, "name"))
            {
                if !id.is_empty() && !name.is_empty() {
                    bind_names.insert(id.to_string(), name.to_string());
                }
            }
        }
    }
    // A callee's own parameters are the only shared places its caller can
    // observe; local `let` aliases are SSA bindings, not places.
    let origin_by_name: BTreeMap<String, usize> = name_to_param
        .iter()
        .map(|(name, index)| ((*name).to_string(), *index))
        .collect();
    let shared_names: BTreeSet<String> = origin_by_name.keys().cloned().collect();
    let apply = |accesses: Vec<ConcAccess>, summary: &mut FnConcSummary| {
        for access in accesses {
            if let Some(&index) = origin_by_name.get(&access.name) {
                summary.accesses[index].insert((access.write, access.atomic));
            }
        }
    };
    for (seq, instr) in model.instructions.iter().enumerate() {
        let event = ConcFlatEvent {
            seq,
            region_id: instr.region_id.clone(),
            kind: instr.kind.clone(),
            value: instr.value,
            is_terminator: false,
            loc: instr.loc.clone(),
        };
        apply(
            conc_event_accesses(&event, &bind_names, &shared_names),
            &mut summary,
        );
        if matches!(instr.kind.as_str(), "call" | "dispatch" | "call_indirect" | "dispatch_external") {
            let (targets, unresolved) =
                call_like_targets(model, module, models, &instr.kind, &instr.value);
            if unresolved && instr.kind == "call_indirect" {
                let callee_value = str_field(instr.value, "callee").unwrap_or("");
                if fn_ref_target(model, callee_value).is_none() {
                    summary.unresolved = true;
                }
            }
            let Some(arguments) = instr.value.get("arguments").and_then(Value::as_array) else {
                continue;
            };
            for target in targets {
                let Some(target_summary) = snapshot.get(&target) else {
                    continue;
                };
                for (index, pairs) in target_summary.accesses.iter().enumerate() {
                    if pairs.is_empty() {
                        continue;
                    }
                    let Some(argument_id) = arguments.get(index).and_then(Value::as_str) else {
                        continue;
                    };
                    if let Some(origin) =
                        origin_param_index(model, &param_ids, argument_id, &mut BTreeSet::new())
                    {
                        for pair in pairs {
                            summary.accesses[origin].insert(*pair);
                        }
                    }
                }
            }
        }
    }
    for (seq, block) in model.blocks.iter().enumerate() {
        let Some(terminator) = block.terminator else {
            continue;
        };
        let event = ConcFlatEvent {
            seq,
            region_id: block.region_id.clone(),
            kind: "terminator".to_string(),
            value: terminator,
            is_terminator: true,
            loc: block.term_loc.clone(),
        };
        apply(
            conc_event_accesses(&event, &bind_names, &shared_names),
            &mut summary,
        );
    }
    summary
}

fn build_conc_summaries(models: &[FnModel], module: &ModuleCtx) -> BTreeMap<String, FnConcSummary> {
    let mut summaries: BTreeMap<String, FnConcSummary> = BTreeMap::new();
    let limit = models.len().max(1) * 8 + 8;
    for _ in 0..limit {
        let snapshot = summaries.clone();
        let mut changed = false;
        for model in models {
            let next = compute_fn_conc_summary(model, module, models, &snapshot);
            if summaries.get(&model.id) != Some(&next) {
                summaries.insert(model.id.clone(), next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    summaries
}

fn resolve_caller_shared_name(
    model: &FnModel,
    value_id: &str,
    bind_names: &BTreeMap<String, String>,
    shared_names: &BTreeSet<String>,
    visiting: &mut BTreeSet<String>,
) -> Option<String> {
    if let Some(name) = bind_names.get(value_id) {
        if shared_names.contains(name) {
            return Some(name.clone());
        }
    }
    if !visiting.insert(value_id.to_string()) {
        return None;
    }
    let result = (|| {
        let def = model.defs.get(value_id)?;
        match &def.kind {
            DefKind::Argument { .. } => bind_names
                .get(value_id)
                .filter(|name| shared_names.contains(*name))
                .cloned(),
            DefKind::BlockParam => {
                let incoming = block_param_incoming_values(model, value_id);
                if incoming.is_empty() {
                    return None;
                }
                let mut found: Option<String> = None;
                for argument in incoming {
                    let name = resolve_caller_shared_name(
                        model,
                        &argument,
                        bind_names,
                        shared_names,
                        visiting,
                    )?;
                    match &found {
                        None => found = Some(name),
                        Some(previous) if *previous == name => {}
                        _ => return None,
                    }
                }
                found
            }
            DefKind::Instruction { kind } => {
                let instr = model.instruction(value_id)?;
                match kind.as_str() {
                    "let" | "borrow" | "move" => {
                        let source = str_field(instr.value, "value")?;
                        resolve_caller_shared_name(
                            model,
                            source,
                            bind_names,
                            shared_names,
                            visiting,
                        )
                    }
                    _ => None,
                }
            }
        }
    })();
    visiting.remove(value_id);
    result
}

fn event_callee_accesses(
    event: &ConcFlatEvent,
    caller_model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    summaries: &BTreeMap<String, FnConcSummary>,
    bind_names: &BTreeMap<String, String>,
    shared_names: &BTreeSet<String>,
) -> Vec<ConcAccess> {
    if event.is_terminator || !matches!(event.kind.as_str(), "call" | "dispatch" | "call_indirect" | "dispatch_external")
    {
        return Vec::new();
    }
    let (targets, _unresolved) =
        call_like_targets(caller_model, module, models, &event.kind, event.value);
    let Some(arguments) = event.value.get("arguments").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for target in targets {
        let Some(summary) = summaries.get(&target) else {
            continue;
        };
        for (index, pairs) in summary.accesses.iter().enumerate() {
            if pairs.is_empty() {
                continue;
            }
            let Some(argument_id) = arguments.get(index).and_then(Value::as_str) else {
                continue;
            };
            let Some(name) = resolve_caller_shared_name(
                caller_model,
                argument_id,
                bind_names,
                shared_names,
                &mut BTreeSet::new(),
            ) else {
                continue;
            };
            for (write, atomic) in pairs {
                out.push(ConcAccess {
                    name: name.clone(),
                    write: *write,
                    atomic: *atomic,
                    seq: event.seq,
                    loc: event.loc.clone(),
                });
            }
        }
    }
    out
}

fn eval_conc_happens_before(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    summaries: &BTreeMap<String, FnConcSummary>,
    claims: &mut Vec<Claim>,
    failed: &mut bool,
) {
    let mut bind_names: BTreeMap<String, String> = BTreeMap::new();
    let mut shared_names: BTreeSet<String> = BTreeSet::new();
    if let Some(arguments) = model.fval.get("arguments").and_then(Value::as_array) {
        for argument in arguments {
            if let (Some(id), Some(name)) = (str_field(argument, "id"), str_field(argument, "name"))
            {
                if !id.is_empty() && !name.is_empty() {
                    bind_names.insert(id.to_string(), name.to_string());
                    shared_names.insert(name.to_string());
                }
            }
        }
    }
    let mut regions: Vec<ConcRegion> = Vec::new();
    for region in &model.regions {
        let blocks: Vec<&Value> = region
            .get("blocks")
            .and_then(Value::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_default();
        let first_block = blocks
            .first()
            .and_then(|block| str_field(block, "id"))
            .map(str::to_string);
        for block in &blocks {
            if let Some(instructions) = block.get("instructions").and_then(Value::as_array) {
                for instr in instructions {
                    if str_field(instr, "kind") == Some("let") {
                        if let (Some(id), Some(name)) =
                            (str_field(instr, "id"), str_field(instr, "name"))
                        {
                            if !id.is_empty() && !name.is_empty() {
                                bind_names.insert(id.to_string(), name.to_string());
                                if str_field(region, "kind") != Some("task") {
                                    shared_names.insert(name.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        regions.push(ConcRegion {
            id: str_field(region, "id").unwrap_or("").to_string(),
            kind: str_field(region, "kind").unwrap_or("").to_string(),
            name: str_field(region, "name").map(str::to_string),
            blocks,
            first_block,
        });
    }
    if shared_names.is_empty() {
        return;
    }
    let mut entry_regions: BTreeMap<String, usize> = BTreeMap::new();
    let mut task_regions: BTreeMap<String, usize> = BTreeMap::new();
    for (index, region) in regions.iter().enumerate() {
        if let Some(first) = &region.first_block {
            entry_regions.entry(first.clone()).or_insert(index);
        }
        if region.kind == "task" {
            if let Some(name) = &region.name {
                task_regions.insert(name.clone(), index);
            }
        }
    }
    let mut seen_failures: BTreeSet<(String, String, String)> = BTreeSet::new();
    for region_idx in 0..regions.len() {
        let has_spawn = regions[region_idx].blocks.iter().any(|block| {
            block
                .get("instructions")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .any(|instr| str_field(instr, "kind") == Some("task_spawn"))
                })
                .unwrap_or(false)
        });
        if !has_spawn {
            continue;
        }
        let mut seq = 0usize;
        let mut events = Vec::new();
        let mut active = BTreeSet::new();
        flatten_conc_region(
            model,
            &regions,
            &entry_regions,
            region_idx,
            &mut seq,
            &mut active,
            &mut events,
        );
        let mut parent_accesses = Vec::new();
        let mut spawn_seq: BTreeMap<String, usize> = BTreeMap::new();
        let mut join_seq: BTreeMap<String, usize> = BTreeMap::new();
        for event in &events {
            parent_accesses.extend(conc_event_accesses(event, &bind_names, &shared_names));
            parent_accesses.extend(event_callee_accesses(
                event,
                model,
                module,
                models,
                summaries,
                &bind_names,
                &shared_names,
            ));
            if !event.is_terminator && event.region_id == regions[region_idx].id {
                if event.kind == "task_spawn" {
                    if let Some(task) = str_field(event.value, "task") {
                        spawn_seq.entry(task.to_string()).or_insert(event.seq);
                    }
                } else if event.kind == "task_join" {
                    if let Some(task) = str_field(event.value, "task") {
                        join_seq.entry(task.to_string()).or_insert(event.seq);
                    }
                }
            }
        }
        let mut tasks: Vec<(String, usize, Option<usize>, Vec<ConcAccess>)> = Vec::new();
        for (task_name, spawn_at) in &spawn_seq {
            let Some(&task_idx) = task_regions.get(task_name) else {
                continue;
            };
            let mut task_seq = 0usize;
            let mut task_events = Vec::new();
            let mut task_active = BTreeSet::new();
            flatten_conc_region(
                model,
                &regions,
                &entry_regions,
                task_idx,
                &mut task_seq,
                &mut task_active,
                &mut task_events,
            );
            let mut task_accesses = Vec::new();
            for event in &task_events {
                task_accesses.extend(conc_event_accesses(event, &bind_names, &shared_names));
                task_accesses.extend(event_callee_accesses(
                    event,
                    model,
                    module,
                    models,
                    summaries,
                    &bind_names,
                    &shared_names,
                ));
            }
            tasks.push((
                task_name.clone(),
                *spawn_at,
                join_seq.get(task_name).copied(),
                task_accesses,
            ));
        }
        tasks.sort_by_key(|(_, spawn_at, _, _)| *spawn_at);
        for parent_access in &parent_accesses {
            for (task_name, spawn_at, join_at, task_accesses) in &tasks {
                let active_span = *spawn_at < parent_access.seq
                    && (join_at.is_none() || parent_access.seq < join_at.unwrap_or(usize::MAX));
                if !active_span {
                    continue;
                }
                for task_access in task_accesses {
                    if conc_conflicts(parent_access, task_access) {
                        report_conc_data_race(
                            claims,
                            failed,
                            &mut seen_failures,
                            &model.id,
                            &parent_access.name,
                            task_name,
                            "scope body",
                            parent_access.loc.clone(),
                            true,
                        );
                    }
                }
            }
        }
        for left_idx in 0..tasks.len() {
            for right_idx in (left_idx + 1)..tasks.len() {
                let (left_name, left_spawn, left_join, left_accesses) = &tasks[left_idx];
                let (right_name, right_spawn, right_join, right_accesses) = &tasks[right_idx];
                let left_end = left_join.unwrap_or(usize::MAX);
                let right_end = right_join.unwrap_or(usize::MAX);
                if !(*left_spawn < right_end && *right_spawn < left_end) {
                    continue;
                }
                for left_access in left_accesses {
                    for right_access in right_accesses {
                        if conc_conflicts(left_access, right_access) {
                            report_conc_data_race(
                                claims,
                                failed,
                                &mut seen_failures,
                                &model.id,
                                &left_access.name,
                                left_name,
                                right_name,
                                left_access.loc.clone(),
                                false,
                            );
                        }
                    }
                }
            }
        }
    }
}

fn eval_conc(model: &FnModel, module: &ModuleCtx, models: &[FnModel], claims: &mut Vec<Claim>) {
    let has_tasks = model.blocks.iter().any(|block| block.region_kind == "task")
        || model
            .instructions
            .iter()
            .any(|instr| instr.kind == "task_spawn");
    let mut structural_failure = false;
    for instr in &model.instructions {
        if !matches!(instr.kind.as_str(), "call" | "dispatch" | "call_indirect" | "dispatch_external") {
            continue;
        }
        let (targets, unresolved) =
            call_like_targets(model, module, models, &instr.kind, &instr.value);
        let _ = targets;
        if unresolved && instr.kind != "call_indirect" {
            structural_failure = true;
            let callee = str_field(instr.value, "callee").unwrap_or("");
            push_unresolved_callee_failure(
                claims,
                &model.id,
                &instr.kind,
                callee,
                instr.loc.clone(),
                format!(
                    "{} callee {} does not resolve to a declared module function",
                    instr.kind, callee
                ),
            );
        } else if unresolved && instr.kind == "call_indirect" {
            let callee_value = str_field(instr.value, "callee").unwrap_or("");
            if let Some(target) = fn_ref_target(model, callee_value) {
                structural_failure = true;
                push_unresolved_callee_failure(
                    claims,
                    &model.id,
                    "call_indirect",
                    &target,
                    instr.loc.clone(),
                    format!(
                        "fn_ref target {} does not resolve to a module function",
                        target
                    ),
                );
            }
        }
    }
    let summaries = build_conc_summaries(models, module);
    let unresolved = summaries
        .get(&model.id)
        .map(|summary| summary.unresolved)
        .unwrap_or(false);
    if has_tasks && unresolved {
        push_unknown(
            claims,
            "VR-CONC",
            "concurrency",
            "CONC-INTERPROCEDURAL-UNKNOWN",
            format!(
                "Concurrency of function {} is analyzed with resolved call, dispatch and indirect call targets while tasks may run",
                model.id
            ),
            function_location(&model.id),
            "indirect call callee has a statically known fn type matching no module function while tasks may run; no closed-world V1 fn_ref can supply such a value (out-of-fragment)",
        );
        return;
    }
    let mut failed = false;
    for instr in &model.instructions {
        match instr.kind.as_str() {
            "load_atomic" | "store_atomic" | "cas" => {
                let place = str_field(instr.value, "place").unwrap_or("");
                let place_ok = model
                    .value_type(place)
                    .map(|t| type_kind(t) == Some("atomic"))
                    .unwrap_or(false);
                if !place_ok {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-CONC",
                        "concurrency",
                        "CONC-ATOMIC-PLACE-TYPE",
                        format!(
                            "Atomic place of instruction {} in function {} has atomic type",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!("place {} is not a value of atomic type", place),
                    );
                }
                let tier = str_field(instr.value, "tier").unwrap_or("");
                if tier != "seq" && tier != "relaxed" {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-CONC",
                        "concurrency",
                        "CONC-ATOMIC-PLACE-TYPE",
                        format!(
                            "Atomic tier of instruction {} in function {} is seq or relaxed",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!("tier {} is not in seq or relaxed", tier),
                    );
                }
                let element = model
                    .value_type(place)
                    .filter(|place_type| type_kind(place_type) == Some("atomic"))
                    .and_then(|place_type| place_type.get("element"));
                if let Some(element) = element {
                    let result_type = model.value_type(&instr.id);
                    let value_type = |key: &str| {
                        str_field(instr.value, key).and_then(|value_id| model.value_type(value_id))
                    };
                    let bad = match instr.kind.as_str() {
                        "load_atomic" => result_type
                            .map(|result| !types_equal(result, element))
                            .unwrap_or(true),
                        "store_atomic" => {
                            value_type("value")
                                .map(|value| !types_equal(value, element))
                                .unwrap_or(true)
                                || result_type
                                    .map(|result| type_kind(result) != Some("unit"))
                                    .unwrap_or(true)
                        }
                        "cas" => {
                            value_type("expected")
                                .map(|value| !types_equal(value, element))
                                .unwrap_or(true)
                                || value_type("desired")
                                    .map(|value| !types_equal(value, element))
                                    .unwrap_or(true)
                                || result_type
                                    .map(|result| type_kind(result) != Some("bool"))
                                    .unwrap_or(true)
                        }
                        _ => false,
                    };
                    if bad {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-CONC",
                            "concurrency",
                            "CONC-ATOMIC-OPERAND-TYPE",
                            format!(
                                "Atomic operands of instruction {} in function {} match its atomic place element type and declared result type",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            "atomic instruction operand or result type does not match the atomic place element",
                        );
                    }
                }
            }
            "atomic" => {
                let wrapped =
                    str_field(instr.value, "value").and_then(|value_id| model.value_type(value_id));
                let result_type = model.value_type(&instr.id);
                let ok = match (result_type, wrapped) {
                    (Some(t), Some(wrapped_type)) if type_kind(t) == Some("atomic") => {
                        t.get("element") == Some(wrapped_type)
                    }
                    _ => false,
                };
                if !ok {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-CONC",
                        "concurrency",
                        "CONC-ATOMIC-PLACE-TYPE",
                        format!(
                            "Atomic result type of instruction {} in function {} wraps the value type",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        "atomic instruction type does not wrap the value type",
                    );
                }
            }
            _ => {}
        }
    }
    eval_conc_happens_before(model, module, models, &summaries, claims, &mut failed);
    for (value_id, sites) in &model.uses {
        let Some(value_type) = model.value_type(value_id) else {
            continue;
        };
        if !type_is_racy(value_type) {
            continue;
        }
        let mut task_regions = BTreeSet::new();
        let mut has_non_task = false;
        let mut first_task_site: Option<&UseSite> = None;
        for site in sites {
            if site.region_kind == "task" {
                task_regions.insert(site.region_id.clone());
                if first_task_site.is_none() {
                    first_task_site = Some(site);
                }
            } else {
                has_non_task = true;
            }
        }
        if task_regions.len() > 1 || (task_regions.len() == 1 && has_non_task) {
            if let Some(site) = first_task_site {
                failed = true;
                push_failed(
                    claims,
                    "VR-CONC",
                    "concurrency",
                    "CONC-DATA-RACE",
                    format!(
                        "Shared mutable value {} does not cross task boundaries in function {}",
                        value_id, model.id
                    ),
                    site.loc.clone(),
                    format!(
                        "value {} is used across {} task region(s) and non-task use={}",
                        value_id,
                        task_regions.len(),
                        has_non_task
                    ),
                );
            }
        }
    }
    if !failed && !structural_failure {
        push_proven(
            claims,
            "VR-CONC",
            "concurrency",
            "CONC-DR-SUBSET",
            format!(
                "Atomic accesses of function {} are on declared atomic places with declared tiers and no non-atomic shared mutable value crosses a task boundary directly or through resolved calls under the declared DRF-SC subset",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "atomic accesses are well typed and no non-atomic shared mutable value crosses a task boundary",
        );
    }
}

fn type_is_racy(value_type: &Value) -> bool {
    match type_kind(value_type) {
        Some("atomic") => false,
        Some("borrow") => value_type.get("mutable").and_then(Value::as_bool) == Some(true),
        Some("record") => value_type
            .get("fields")
            .and_then(Value::as_array)
            .map(|fields| {
                fields
                    .iter()
                    .any(|field| field.get("type").map(type_is_racy).unwrap_or(false))
            })
            .unwrap_or(false),
        Some("tuple") => value_type
            .get("elements")
            .and_then(Value::as_array)
            .map(|items| items.iter().any(type_is_racy))
            .unwrap_or(false),
        Some("array") | Some("slice") => {
            value_type.get("element").map(type_is_racy).unwrap_or(false)
        }
        Some("result") => ["ok", "error"]
            .iter()
            .any(|key| value_type.get(*key).map(type_is_racy).unwrap_or(false)),
        Some("option") => value_type.get("element").map(type_is_racy).unwrap_or(false),
        Some("enum") => value_type
            .get("args")
            .and_then(Value::as_array)
            .map(|items| items.iter().any(type_is_racy))
            .unwrap_or(false),
        _ => type_contains_linear(value_type),
    }
}

fn resolve_callee_effects<'a>(module: &'a ModuleCtx, callee: &str) -> Option<&'a BTreeSet<String>> {
    if let Some(effects) = module.function_effects_by_id.get(callee) {
        return Some(effects);
    }
    if let Some(effects) = module.function_effects_by_symbol.get(callee) {
        return Some(effects);
    }
    if let Some((symbol, _)) = callee.split_once('[') {
        if let Some(effects) = module.function_effects_by_symbol.get(symbol) {
            return Some(effects);
        }
    }
    None
}

fn resolve_call_target(module: &ModuleCtx, callee: &str) -> Option<String> {
    if module.function_infos.contains_key(callee) {
        return Some(callee.to_string());
    }
    let symbol = callee.split('[').next().unwrap_or("");
    module.functions_by_symbol.get(symbol).cloned()
}

fn resolve_dispatch_target(module: &ModuleCtx, callee: &str) -> Option<String> {
    let export = module
        .exports
        .iter()
        .find(|export| export.export_name == callee && export.kind == "fn")?;
    module.functions_by_symbol.get(&export.symbol_id).cloned()
}

/// Every function value in a closed TIR module originates from a `fn_ref` (or
/// a function-typed parameter supplied by such a value). For a statically
/// known `fn` type the possible indirect callees are therefore the module
/// functions whose signature equals that type.
fn candidate_functions_for_fn_type(models: &[FnModel], fn_type: &Value) -> Vec<String> {
    let Some(fn_parts) = signature_parts(fn_type) else {
        return Vec::new();
    };
    models
        .iter()
        .filter(|model| {
            model
                .fval
                .get("signature")
                .and_then(signature_parts)
                .map(|parts| signatures_equal(&parts, &fn_parts))
                .unwrap_or(false)
        })
        .map(|model| model.id.clone())
        .collect()
}

/// Resolve the possible callee function ids of a call-like instruction.
/// Returns `(targets, unresolved)`; `unresolved` is true when the callee has
/// no statically matching module function.
fn call_like_targets(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    kind: &str,
    value: &Value,
) -> (Vec<String>, bool) {
    match kind {
        "call" => {
            let callee = str_field(value, "callee").unwrap_or("");
            match resolve_call_target(module, callee) {
                Some(target) => (vec![target], false),
                None => (Vec::new(), true),
            }
        }
        "dispatch" => {
            let callee = str_field(value, "callee").unwrap_or("");
            match resolve_dispatch_target(module, callee) {
                Some(target) => (vec![target], false),
                None => (Vec::new(), true),
            }
        }
        "dispatch_external" => (Vec::new(), false),
        "call_indirect" => {
            let callee_value = str_field(value, "callee").unwrap_or("");
            match fn_ref_target(model, callee_value) {
                Some(target) if module.function_infos.contains_key(&target) => {
                    (vec![target], false)
                }
                Some(_) => (Vec::new(), true),
                None => match model.value_type(callee_value) {
                    Some(fn_type) => {
                        let targets = candidate_functions_for_fn_type(models, fn_type);
                        let unresolved = targets.is_empty();
                        (targets, unresolved)
                    }
                    None => (Vec::new(), true),
                },
            }
        }
        _ => (Vec::new(), false),
    }
}

fn capability_class_for_instruction(
    model: &FnModel,
    module: &ModuleCtx,
    instr: &Instr,
) -> Option<String> {
    match instr.kind.as_str() {
        "capability_grant" | "capability_derive" => {
            let name = str_field(instr.value, "capability")?;
            module.capability_class(name)
        }
        "capability_revoke" => {
            let value_id = str_field(instr.value, "value")?;
            let value_type = model.value_type(value_id)?;
            let name = str_field(value_type, "name")?;
            module.capability_class(name)
        }
        _ => None,
    }
}

/// Resolve a function-typed SSA value to the function it directly references.
fn fn_ref_target(model: &FnModel, value_id: &str) -> Option<String> {
    let mut current = value_id.to_string();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    loop {
        if !seen.insert(current.clone()) {
            return None;
        }
        let def = model.defs.get(&current)?;
        let DefKind::Instruction { kind } = &def.kind else {
            return None;
        };
        let instr = model.instruction(&current)?;
        match kind.as_str() {
            "let" => {
                current = str_field(instr.value, "value")?.to_string();
            }
            "fn_ref" => {
                return str_field(instr.value, "symbol").map(str::to_string);
            }
            _ => return None,
        }
    }
}

fn eval_eff(model: &FnModel, module: &ModuleCtx, models: &[FnModel], claims: &mut Vec<Claim>) {
    // Coverage markers are compiler metadata. The verifier re-derives effects
    // from canonical TIR: an `incomplete` marker does not by itself block the
    // analysis, and a `low_level` function is analyzed with the same rules as
    // any other function. Only `unsupported_construct` (load/unload, outside
    // the checked-code fragment) makes the analysis incomplete.
    let unsupported = model
        .instructions
        .iter()
        .any(|instr| instr.kind == "unsupported_construct");
    if unsupported {
        push_unknown(
            claims,
            "VR-EFF",
            "effect",
            "EFF-ANALYSIS-INCOMPLETE",
            format!("Effects of function {} are fully analyzed", model.id),
            function_location(&model.id),
            "function contains unsupported_construct",
        );
        return;
    }
    let mut failed = false;
    let mut unknown = false;
    let mut structural_failure = false;
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let check_target = |target: &str,
                        loc: &Location,
                        failed: &mut bool,
                        structural_failure: &mut bool,
                        seen: &mut BTreeSet<(String, String)>,
                        claims: &mut Vec<Claim>| {
        let Some(effects) = resolve_callee_effects(module, target) else {
            *structural_failure = true;
            push_unresolved_callee_failure(
                claims,
                &model.id,
                "call",
                target,
                loc.clone(),
                format!(
                    "effects of callee {} are not declared in the module",
                    target
                ),
            );
            return;
        };
        for keyword in effects {
            if model.effects.contains(keyword) {
                continue;
            }
            if !seen.insert((target.to_string(), keyword.clone())) {
                continue;
            }
            *failed = true;
            push_failed(
                claims,
                "VR-EFF",
                "effect",
                "EFF-OUTSIDE-SET",
                format!(
                    "Callee {} effect {} is outside the declared effect set of function {}",
                    target, keyword, model.id
                ),
                loc.clone(),
                format!("callee {} requires effect {} not declared", target, keyword),
            );
        }
    };
    for instr in &model.instructions {
        match instr.kind.as_str() {
            "call" => {
                let callee = str_field(instr.value, "callee").unwrap_or("");
                match resolve_call_target(module, callee) {
                    Some(target) => check_target(
                        &target,
                        &instr.loc,
                        &mut failed,
                        &mut structural_failure,
                        &mut seen,
                        claims,
                    ),
                    None => {
                        structural_failure = true;
                        push_unresolved_callee_failure(
                            claims,
                            &model.id,
                            "call",
                            callee,
                            instr.loc.clone(),
                            format!(
                                "call callee {} does not resolve to a module function",
                                callee
                            ),
                        )
                    }
                }
            }
            "dispatch" => {
                let callee = str_field(instr.value, "callee").unwrap_or("");
                match resolve_dispatch_target(module, callee) {
                    Some(target) => check_target(
                        &target,
                        &instr.loc,
                        &mut failed,
                        &mut structural_failure,
                        &mut seen,
                        claims,
                    ),
                    None => {
                        structural_failure = true;
                        push_unresolved_callee_failure(
                            claims,
                            &model.id,
                            "dispatch",
                            callee,
                            instr.loc.clone(),
                            format!(
                                "dispatch callee {} does not resolve to an exported function",
                                callee
                            ),
                        )
                    }
                }
            }
            "call_indirect" => {
                let callee_value = str_field(instr.value, "callee").unwrap_or("");
                match fn_ref_target(model, callee_value) {
                    Some(target) if module.function_infos.contains_key(&target) => check_target(
                        &target,
                        &instr.loc,
                        &mut failed,
                        &mut structural_failure,
                        &mut seen,
                        claims,
                    ),
                    Some(target) => {
                        structural_failure = true;
                        push_unresolved_callee_failure(
                            claims,
                            &model.id,
                            "call_indirect",
                            &target,
                            instr.loc.clone(),
                            format!(
                                "fn_ref target {} does not resolve to a module function",
                                target
                            ),
                        )
                    }
                    None => {
                        let targets = model
                            .value_type(callee_value)
                            .map(|fn_type| candidate_functions_for_fn_type(models, fn_type))
                            .unwrap_or_default();
                        if targets.is_empty() {
                            unknown = true;
                            push_unknown(
                                claims,
                                "VR-EFF",
                                "effect",
                                "EFF-DISPATCH-UNKNOWN",
                                format!(
                                    "Effects of dynamic dispatch and indirect calls in function {} are known",
                                    model.id
                                ),
                                instr.loc.clone(),
                                format!(
                                    "indirect call callee value {} has a statically known fn type matching no module function; no closed-world V1 fn_ref can supply such a value (out-of-fragment)",
                                    callee_value
                                ),
                            );
                        } else {
                            for target in targets {
                                check_target(
                                    &target,
                                    &instr.loc,
                                    &mut failed,
                                    &mut structural_failure,
                                    &mut seen,
                                    claims,
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    for instr in &model.instructions {
        let required: Option<String> = match instr.kind.as_str() {
            "task_spawn" | "task_join" => Some("task_control".to_string()),
            "cancel" | "scope_join" => Some("cancel".to_string()),
            // A boundary `capability_grant` is host-provisioned and performs no
            // host access, so it is not covered by the capability-class effect
            // rule (THEMIS-STDLIB-001 14.4: modules may hold no host effect).
            // Attenuation and revocation remain capability operations.
            "capability_derive" | "capability_revoke" => {
                capability_class_for_instruction(model, module, instr)
                    .filter(|class| CAPABILITY_EFFECT_CLASSES.contains(&class.as_str()))
            }
            _ => None,
        };
        if let Some(keyword) = required {
            if !model.effects.contains(&keyword) {
                failed = true;
                push_failed(
                    claims,
                    "VR-EFF",
                    "effect",
                    "EFF-OUTSIDE-SET",
                    format!(
                        "Operation {} in function {} requires effect {}",
                        instr.kind, model.id, keyword
                    ),
                    instr.loc.clone(),
                    format!("{} requires effect {} not declared", instr.kind, keyword),
                );
            }
        }
    }
    if !failed && !unknown && !structural_failure {
        push_proven(
            claims,
            "VR-EFF",
            "effect",
            "EFF-INCLUSION",
            format!(
                "Declared effect set of function {} includes the effects of all operations and callees in the function",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "declared effects include all operations and callees",
        );
    }
}

fn is_non_attenuable_class(class: Option<&str>) -> bool {
    class
        .map(|class| NON_ATTENUABLE_CLASSES.contains(&class))
        .unwrap_or(false)
}

fn all_rights() -> BTreeSet<String> {
    CAPABILITY_RIGHTS
        .iter()
        .map(|right| right.to_string())
        .collect()
}

/// Component selector used to recover the rights of a capability carried
/// inside a composite value.
#[derive(Clone)]
enum ComponentStep {
    Field(String),
    Payload(String),
    VariantPayload(usize),
}

fn composite_capability_note(model: &FnModel, value_id: &str) -> Option<String> {
    let value_type = model.value_type(value_id)?;
    if type_kind(value_type) == Some("capability") {
        return None;
    }
    if type_contains_capability(value_type) {
        Some(format!(
            "capability component of composite value {} is not recorded in canonical TIR (composite-carried capability is outside the declared V1 capability flow)",
            value_id
        ))
    } else {
        None
    }
}

/// Explain an unrecoverable capability-rights query when the value is a
/// capability component selected from a composite argument or composite call
/// result. Local composite construction is followed by `rights_of_value`, so
/// reaching here from a selection instruction means the component's source
/// composite has no rights record in canonical TIR.
fn composite_extraction_note(model: &FnModel, value_id: &str) -> Option<String> {
    if let Some(note) = composite_capability_note(model, value_id) {
        return Some(note);
    }
    let mut current = value_id.to_string();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    while seen.insert(current.clone()) {
        let def = model.defs.get(&current)?;
        let DefKind::Instruction { kind } = &def.kind else {
            return composite_capability_note(model, &current);
        };
        let instr = model.instruction(&current)?;
        match kind.as_str() {
            "let" | "move" | "borrow" => {
                current = str_field(instr.value, "value")?.to_string();
            }
            "field" | "payload" | "variant_payload" | "scrutinee_field" | "propagate"
            | "convert" => {
                let base = str_field(instr.value, "base")
                    .or_else(|| str_field(instr.value, "scrutinee"))
                    .or_else(|| str_field(instr.value, "operand"));
                if let Some(base) = base {
                    let mut source = base.to_string();
                    let mut guard: BTreeSet<String> = BTreeSet::new();
                    while guard.insert(source.clone()) {
                        let Some(source_def) = model.defs.get(&source) else {
                            break;
                        };
                        match &source_def.kind {
                            DefKind::Argument { .. } => {
                                if composite_capability_note(model, &source).is_some() {
                                    return Some(format!(
                                        "capability value {} is selected from a composite argument or call result whose component rights are not recorded in canonical TIR (composite-carried capability is outside the declared V1 capability flow)",
                                        value_id
                                    ));
                                }
                                break;
                            }
                            DefKind::Instruction { kind: source_kind }
                                if matches!(source_kind.as_str(), "let" | "move" | "borrow") =>
                            {
                                let Some(source_instr) = model.instruction(&source) else {
                                    break;
                                };
                                let Some(next) = str_field(source_instr.value, "value") else {
                                    break;
                                };
                                source = next.to_string();
                            }
                            DefKind::Instruction { kind: source_kind }
                                if matches!(
                                    source_kind.as_str(),
                                    "call" | "dispatch" | "call_indirect" | "dispatch_external"
                                ) =>
                            {
                                let composite_return = model
                                    .value_type(&source)
                                    .map(|value_type| {
                                        type_kind(value_type) != Some("capability")
                                            && type_contains_capability(value_type)
                                    })
                                    .unwrap_or(false);
                                if composite_return {
                                    return Some(format!(
                                        "capability value {} is selected from a composite argument or call result whose component rights are not recorded in canonical TIR (composite-carried capability is outside the declared V1 capability flow)",
                                        value_id
                                    ));
                                }
                                break;
                            }
                            _ => break,
                        }
                    }
                }
                current = base?.to_string();
            }
            _ => return None,
        }
    }
    None
}

/// Rights statically carried by a capability value in canonical TIR:
/// - grant arguments carry their declared `requires` set (or the legacy full
///   set when absent), plain capability arguments are full-rights origins,
///   derives carry their attenuation rights, and root grants carry the rights
///   of the grant parameter of the same capability (or the legacy full set for
///   a boundary grant with no local grant parameter);
/// - `let`, `move` and block parameters preserve rights (a block parameter
///   intersects the rights of every incoming edge);
/// - a capability returned by a call/dispatch/indirect call carries the
///   intersection of the rights returned by every matching callee, computed
///   from the callee's `return` instructions;
/// - a capability selected from a composite is followed when the composite is
///   constructed locally (`record_literal`, `ok`/`err`/`some`, `variant`);
///   component rights of a composite argument or composite call result are not
///   recorded in canonical TIR and yield unknown.
fn rights_of_value(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    value_id: &str,
) -> Option<BTreeSet<String>> {
    rights_of_value_inner(
        model,
        module,
        models,
        value_id,
        &mut BTreeSet::new(),
        &mut BTreeSet::new(),
    )
}

fn block_param_edges<'a>(terminator: &'a Value) -> Vec<&'a Value> {
    match str_field(terminator, "kind") {
        Some("br") => vec![terminator],
        Some("cond_br") => ["then", "else"]
            .iter()
            .filter_map(|key| terminator.get(*key))
            .collect(),
        Some("switch") => {
            let mut edges: Vec<&Value> = terminator
                .get("arms")
                .and_then(Value::as_array)
                .map(|arms| arms.iter().collect())
                .unwrap_or_default();
            if let Some(default) = terminator.get("default") {
                edges.push(default);
            }
            edges
        }
        _ => Vec::new(),
    }
}

fn block_param_incoming_values(model: &FnModel, param_id: &str) -> Vec<String> {
    for region in &model.regions {
        let Some(blocks) = region.get("blocks").and_then(Value::as_array) else {
            continue;
        };
        for block in blocks {
            let Some(params) = block.get("params").and_then(Value::as_array) else {
                continue;
            };
            let Some(index) = params
                .iter()
                .position(|param| str_field(param, "id") == Some(param_id))
            else {
                continue;
            };
            let target = str_field(block, "id").unwrap_or("");
            let mut incoming = Vec::new();
            for region in &model.regions {
                let Some(blocks) = region.get("blocks").and_then(Value::as_array) else {
                    continue;
                };
                for block in blocks {
                    let Some(terminator) = block.get("terminator") else {
                        continue;
                    };
                    for edge in block_param_edges(terminator) {
                        if str_field(edge, "target") != Some(target) {
                            continue;
                        }
                        if let Some(arg) = edge
                            .get("args")
                            .and_then(Value::as_array)
                            .and_then(|args| args.get(index))
                            .and_then(Value::as_str)
                        {
                            incoming.push(arg.to_string());
                        }
                    }
                }
            }
            return incoming;
        }
    }
    Vec::new()
}

fn intersect_rights(current: Option<BTreeSet<String>>, next: BTreeSet<String>) -> BTreeSet<String> {
    match current {
        None => next,
        Some(previous) => previous.intersection(&next).cloned().collect(),
    }
}

fn returned_capability_rights(
    module: &ModuleCtx,
    models: &[FnModel],
    target_id: &str,
    fn_visiting: &mut BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    if !fn_visiting.insert(target_id.to_string()) {
        // Greatest fixed point: a recursive capability-returning call adds no
        // rights constraint beyond the non-recursive return paths.
        return Some(all_rights());
    }
    let result = (|| {
        let target = models.iter().find(|model| model.id == target_id)?;
        let return_type = target.result_type.as_ref()?;
        if type_kind(return_type) != Some("capability") {
            return None;
        }
        let mut rights: Option<BTreeSet<String>> = None;
        for block in &target.blocks {
            let Some(terminator) = block.terminator else {
                continue;
            };
            if str_field(terminator, "kind") != Some("return") {
                continue;
            }
            let value_id = str_field(terminator, "value")?;
            let value_rights = rights_of_value_inner(
                target,
                module,
                models,
                value_id,
                &mut BTreeSet::new(),
                fn_visiting,
            )?;
            rights = Some(intersect_rights(rights, value_rights));
        }
        rights
    })();
    fn_visiting.remove(target_id);
    result
}

fn call_result_capability_rights(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    instr: &Instr,
    fn_visiting: &mut BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    let result_type = model.value_type(&instr.id)?;
    if type_kind(result_type) != Some("capability") {
        return None;
    }
    let (targets, unresolved) = call_like_targets(model, module, models, &instr.kind, &instr.value);
    if unresolved || targets.is_empty() {
        return None;
    }
    let mut rights: Option<BTreeSet<String>> = None;
    for target in targets {
        let target_rights = returned_capability_rights(module, models, &target, fn_visiting)?;
        rights = Some(intersect_rights(rights, target_rights));
    }
    rights
}

fn component_rights(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    value_id: &str,
    step: &ComponentStep,
    visiting: &mut BTreeSet<String>,
    fn_visiting: &mut BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    if !visiting.insert(value_id.to_string()) {
        // Block-parameter loops contribute no additional rights constraint;
        // intersect the rights of the non-cyclic incoming edges.
        return Some(all_rights());
    }
    let result = (|| {
        let mut current = value_id.to_string();
        loop {
            let def = model.defs.get(&current)?;
            match &def.kind {
                DefKind::BlockParam => {
                    let incoming = block_param_incoming_values(model, &current);
                    if incoming.is_empty() {
                        return Some(all_rights());
                    }
                    let mut rights: Option<BTreeSet<String>> = None;
                    for argument in incoming {
                        let carried = component_rights(
                            model,
                            module,
                            models,
                            &argument,
                            step,
                            visiting,
                            fn_visiting,
                        )?;
                        rights = Some(intersect_rights(rights, carried));
                    }
                    return rights;
                }
                DefKind::Argument { .. } => return None,
                DefKind::Instruction { kind } => {
                    let instr = model.instruction(&current)?;
                    match kind.as_str() {
                        "let" | "move" | "borrow" => {
                            current = str_field(instr.value, "value")?.to_string();
                        }
                        "record_literal" => {
                            let ComponentStep::Field(name) = step else {
                                return None;
                            };
                            let fields = instr.value.get("fields")?.as_array()?;
                            let field = fields
                                .iter()
                                .find(|field| str_field(field, "name") == Some(name.as_str()))?;
                            let value = str_field(field, "value")?;
                            return rights_of_value_inner(
                                model,
                                module,
                                models,
                                value,
                                visiting,
                                fn_visiting,
                            );
                        }
                        "ok" | "err" | "some" => {
                            let ComponentStep::Payload(case) = step else {
                                return None;
                            };
                            let produced = match kind.as_str() {
                                "ok" => "ok",
                                "err" => "err",
                                _ => "some",
                            };
                            if case != produced {
                                return None;
                            }
                            let value = str_field(instr.value, "value")?;
                            return rights_of_value_inner(
                                model,
                                module,
                                models,
                                value,
                                visiting,
                                fn_visiting,
                            );
                        }
                        "variant" => {
                            let ComponentStep::VariantPayload(index) = step else {
                                return None;
                            };
                            let payload = instr.value.get("payload")?.as_array()?;
                            let value = payload.get(*index)?.as_str()?;
                            return rights_of_value_inner(
                                model,
                                module,
                                models,
                                value,
                                visiting,
                                fn_visiting,
                            );
                        }
                        _ => return None,
                    }
                }
            }
        }
    })();
    visiting.remove(value_id);
    result
}

fn scrutinee_path_rights(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    value_id: &str,
    path: &[String],
    visiting: &mut BTreeSet<String>,
    fn_visiting: &mut BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    if path.is_empty() {
        return rights_of_value_inner(model, module, models, value_id, visiting, fn_visiting);
    }
    let mut current = value_id.to_string();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    loop {
        if !seen.insert(current.clone()) {
            return None;
        }
        let def = model.defs.get(&current)?;
        match &def.kind {
            DefKind::BlockParam => {
                let incoming = block_param_incoming_values(model, &current);
                if incoming.is_empty() {
                    return Some(all_rights());
                }
                let mut rights: Option<BTreeSet<String>> = None;
                for argument in incoming {
                    let carried = scrutinee_path_rights(
                        model,
                        module,
                        models,
                        &argument,
                        path,
                        visiting,
                        fn_visiting,
                    )?;
                    rights = Some(intersect_rights(rights, carried));
                }
                return rights;
            }
            DefKind::Argument { .. } => return None,
            DefKind::Instruction { kind } => {
                let instr = model.instruction(&current)?;
                match kind.as_str() {
                    "let" | "move" | "borrow" => {
                        current = str_field(instr.value, "value")?.to_string();
                    }
                    "record_literal" => {
                        let first = path.first()?;
                        let fields = instr.value.get("fields")?.as_array()?;
                        let field = fields
                            .iter()
                            .find(|field| str_field(field, "name") == Some(first.as_str()))?;
                        let value = str_field(field, "value")?;
                        if path.len() == 1 {
                            return rights_of_value_inner(
                                model,
                                module,
                                models,
                                value,
                                visiting,
                                fn_visiting,
                            );
                        }
                        return scrutinee_path_rights(
                            model,
                            module,
                            models,
                            value,
                            &path[1..],
                            visiting,
                            fn_visiting,
                        );
                    }
                    _ => return None,
                }
            }
        }
    }
}

fn rights_of_value_inner(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    value_id: &str,
    visiting: &mut BTreeSet<String>,
    fn_visiting: &mut BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    if !visiting.insert(value_id.to_string()) {
        // Block-parameter loops contribute no additional rights constraint;
        // intersect the rights of the non-cyclic incoming edges.
        return Some(all_rights());
    }
    let result = (|| {
        let mut current = value_id.to_string();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        loop {
            if !seen.insert(current.clone()) {
                return None;
            }
            let def = model.defs.get(&current)?;
            match &def.kind {
                DefKind::Argument { .. } => {
                    let info = model.arguments.get(&current)?;
                    if info.capability.is_none() {
                        return None;
                    }
                    return Some(info.requires.clone().unwrap_or_else(all_rights));
                }
                DefKind::BlockParam => {
                    let incoming = block_param_incoming_values(model, &current);
                    if incoming.is_empty() {
                        return Some(all_rights());
                    }
                    let mut rights: Option<BTreeSet<String>> = None;
                    for argument in incoming {
                        let carried = rights_of_value_inner(
                            model,
                            module,
                            models,
                            &argument,
                            visiting,
                            fn_visiting,
                        )?;
                        rights = Some(intersect_rights(rights, carried));
                    }
                    return rights;
                }
                DefKind::Instruction { kind } => {
                    let instr = model.instruction(&current)?;
                    match kind.as_str() {
                        "let" | "move" | "borrow" => {
                            current = str_field(instr.value, "value")?.to_string();
                        }
                        "capability_derive" => {
                            let mut rights = BTreeSet::new();
                            if let Some(items) = instr.value.get("rights").and_then(Value::as_array)
                            {
                                for item in items {
                                    if let Some(right) = item.as_str() {
                                        rights.insert(right.to_string());
                                    }
                                }
                            }
                            return Some(rights);
                        }
                        "capability_grant" => {
                            let capability = str_field(instr.value, "capability")?;
                            let matching: Vec<&ArgumentInfo> = model
                                .arguments
                                .values()
                                .filter(|info| {
                                    info.modifier.as_deref() == Some("grant")
                                        && info.capability.as_deref() == Some(capability)
                                })
                                .collect();
                            if matching.is_empty() {
                                return Some(all_rights());
                            }
                            let mut rights = all_rights();
                            for info in matching {
                                let carried = info.requires.clone().unwrap_or_else(all_rights);
                                rights = rights.intersection(&carried).cloned().collect();
                            }
                            return Some(rights);
                        }
                        "call" | "dispatch" | "call_indirect" => {
                            return call_result_capability_rights(
                                model,
                                module,
                                models,
                                instr,
                                fn_visiting,
                            );
                        }
                        "field" => {
                            let base = str_field(instr.value, "base")?;
                            let field = str_field(instr.value, "field")?;
                            return component_rights(
                                model,
                                module,
                                models,
                                base,
                                &ComponentStep::Field(field.to_string()),
                                visiting,
                                fn_visiting,
                            );
                        }
                        "payload" => {
                            let scrutinee = str_field(instr.value, "scrutinee")?;
                            let case = str_field(instr.value, "case")?;
                            return component_rights(
                                model,
                                module,
                                models,
                                scrutinee,
                                &ComponentStep::Payload(case.to_string()),
                                visiting,
                                fn_visiting,
                            );
                        }
                        "variant_payload" => {
                            let scrutinee = str_field(instr.value, "scrutinee")?;
                            let index = instr.value.get("index").and_then(Value::as_i64)?;
                            if index < 0 {
                                return None;
                            }
                            return component_rights(
                                model,
                                module,
                                models,
                                scrutinee,
                                &ComponentStep::VariantPayload(index as usize),
                                visiting,
                                fn_visiting,
                            );
                        }
                        "scrutinee_field" => {
                            let scrutinee = str_field(instr.value, "scrutinee")?;
                            let path: Vec<String> = instr
                                .value
                                .get("path")
                                .and_then(Value::as_array)?
                                .iter()
                                .map(|item| item.as_str().map(str::to_string))
                                .collect::<Option<Vec<String>>>()?;
                            return scrutinee_path_rights(
                                model,
                                module,
                                models,
                                scrutinee,
                                &path,
                                visiting,
                                fn_visiting,
                            );
                        }
                        "propagate" => {
                            let operand = str_field(instr.value, "operand")?;
                            let operand_type = model.value_type(operand)?;
                            let case = if type_kind(operand_type) == Some("result") {
                                "ok"
                            } else {
                                "some"
                            };
                            return component_rights(
                                model,
                                module,
                                models,
                                operand,
                                &ComponentStep::Payload(case.to_string()),
                                visiting,
                                fn_visiting,
                            );
                        }
                        "convert" => {
                            let operand = str_field(instr.value, "operand")?;
                            current = operand.to_string();
                        }
                        "atomic" => {
                            let value = str_field(instr.value, "value")?;
                            current = value.to_string();
                        }
                        "load_atomic" => {
                            let place = str_field(instr.value, "place")?;
                            current = place.to_string();
                        }
                        _ => return None,
                    }
                }
            }
        }
    })();
    visiting.remove(value_id);
    result
}

/// Whether a capability-bearing value has an allowed origin for
/// `CAP-AMBIENT`: an argument, boundary grant, derive of an allowed parent,
/// a checked callee's capability result, or a composite constructed from
/// allowed values. `None` means the provenance is not derivable (unknown).
fn capability_origin_allowed(
    model: &FnModel,
    module: &ModuleCtx,
    models: &[FnModel],
    value_id: &str,
    visiting: &mut BTreeSet<String>,
    fn_visiting: &mut BTreeSet<String>,
) -> Option<bool> {
    if !visiting.insert(value_id.to_string()) {
        // Greatest fixed point: a capability loop adds no new origin.
        return Some(true);
    }
    let result = (|| {
        let value_type = model.value_type(value_id)?;
        if !type_contains_capability(value_type) {
            return Some(false);
        }
        let def = model.defs.get(value_id)?;
        match &def.kind {
            DefKind::Argument { .. } => Some(true),
            DefKind::BlockParam => {
                let incoming = block_param_incoming_values(model, value_id);
                if incoming.is_empty() {
                    return Some(true);
                }
                for argument in incoming {
                    if !capability_origin_allowed(
                        model,
                        module,
                        models,
                        &argument,
                        visiting,
                        fn_visiting,
                    )? {
                        return Some(false);
                    }
                }
                Some(true)
            }
            DefKind::Instruction { kind } => {
                let instr = model.instruction(value_id)?;
                match kind.as_str() {
                    "capability_grant" => Some(true),
                    "capability_derive" => {
                        let parent = str_field(instr.value, "parent")?;
                        capability_origin_allowed(
                            model,
                            module,
                            models,
                            parent,
                            visiting,
                            fn_visiting,
                        )
                    }
                    "let" | "move" | "borrow" => {
                        let value = str_field(instr.value, "value")?;
                        capability_origin_allowed(
                            model,
                            module,
                            models,
                            value,
                            visiting,
                            fn_visiting,
                        )
                    }
                    "call" | "dispatch" | "call_indirect" => Some(true),
                    "field" => {
                        let base = str_field(instr.value, "base")?;
                        capability_origin_allowed(
                            model,
                            module,
                            models,
                            base,
                            visiting,
                            fn_visiting,
                        )
                    }
                    "payload" | "variant_payload" | "scrutinee_field" => {
                        let scrutinee = str_field(instr.value, "scrutinee")?;
                        capability_origin_allowed(
                            model,
                            module,
                            models,
                            scrutinee,
                            visiting,
                            fn_visiting,
                        )
                    }
                    "propagate" | "convert" => {
                        let operand = str_field(instr.value, "operand")?;
                        capability_origin_allowed(
                            model,
                            module,
                            models,
                            operand,
                            visiting,
                            fn_visiting,
                        )
                    }
                    "tuple" | "record_literal" | "array_literal" | "variant" | "ok" | "err"
                    | "some" | "none" => {
                        let mut operands = Vec::new();
                        collect_capability_operands(model, instr.value, &mut operands);
                        for operand in operands {
                            if !capability_origin_allowed(
                                model,
                                module,
                                models,
                                &operand,
                                visiting,
                                fn_visiting,
                            )? {
                                return Some(false);
                            }
                        }
                        Some(true)
                    }
                    "atomic" => {
                        let value = str_field(instr.value, "value")?;
                        capability_origin_allowed(
                            model,
                            module,
                            models,
                            value,
                            visiting,
                            fn_visiting,
                        )
                    }
                    "load_atomic" => {
                        let place = str_field(instr.value, "place")?;
                        capability_origin_allowed(
                            model,
                            module,
                            models,
                            place,
                            visiting,
                            fn_visiting,
                        )
                    }
                    _ => None,
                }
            }
        }
    })();
    visiting.remove(value_id);
    result
}

fn collect_capability_operands(model: &FnModel, value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            if model
                .value_type(text)
                .map(type_contains_capability)
                .unwrap_or(false)
            {
                out.push(text.clone());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_capability_operands(model, item, out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                if key == "id" || key == "type" {
                    continue;
                }
                collect_capability_operands(model, item, out);
            }
        }
        _ => {}
    }
}

fn eval_cap(model: &FnModel, module: &ModuleCtx, models: &[FnModel], claims: &mut Vec<Claim>) {
    // A `low_level` function is analyzed with the same canonical-TIR rules as
    // any other function; only `unsupported_construct` leaves the analysis
    // incomplete.
    let unsupported = model
        .instructions
        .iter()
        .any(|instr| instr.kind == "unsupported_construct");
    if unsupported {
        push_unknown(
            claims,
            "VR-CAP",
            "capability",
            "CAP-ANALYSIS-INCOMPLETE",
            format!(
                "Capability discipline of function {} is fully analyzed",
                model.id
            ),
            function_location(&model.id),
            "function contains unsupported_construct",
        );
        return;
    }
    let mut failed = false;
    let mut incomplete = false;
    let mut structural_failure = false;
    if let Some(arguments) = model.fval.get("arguments").and_then(Value::as_array) {
        for argument in arguments {
            let Some(requires_value) = argument.get("requires") else {
                continue;
            };
            let arg_id = str_field(argument, "id").unwrap_or("");
            let mut reasons: Vec<String> = Vec::new();
            let is_grant_capability = argument.get("modifier").and_then(Value::as_str)
                == Some("grant")
                && argument.get("type").and_then(type_kind) == Some("capability");
            if !is_grant_capability {
                reasons.push("requires is allowed only on a grant capability argument".to_string());
            }
            match requires_value.as_array() {
                None => reasons.push("requires must be an array".to_string()),
                Some(items) => {
                    if items.is_empty() {
                        reasons.push("requires must be non-empty".to_string());
                    }
                    let mut seen: Vec<&str> = Vec::new();
                    let mut last_index: Option<usize> = None;
                    for item in items {
                        let Some(right) = item.as_str() else {
                            reasons.push("required right must be a string".to_string());
                            continue;
                        };
                        if !CAPABILITY_RIGHTS.contains(&right) {
                            reasons
                                .push(format!("required right {} is not in the closed set", right));
                            continue;
                        }
                        if seen.contains(&right) {
                            reasons.push(format!("duplicate required right {}", right));
                            continue;
                        }
                        let rank = CAPABILITY_RIGHTS
                            .iter()
                            .position(|candidate| *candidate == right)
                            .unwrap_or(0);
                        if let Some(previous) = last_index {
                            if rank < previous {
                                reasons.push(
                                    "required rights are not in canonical order read, write, call, attenuate"
                                        .to_string(),
                                );
                            }
                        }
                        last_index = Some(rank);
                        seen.push(right);
                    }
                }
            }
            if !reasons.is_empty() {
                failed = true;
                push_failed(
                    claims,
                    "VR-CAP",
                    "capability",
                    "CAP-REQUIRED-RIGHT",
                    format!(
                        "Grant capability argument {} of function {} declares non-empty, unique, closed required rights",
                        arg_id, model.id
                    ),
                    function_location(&model.id),
                    reasons.join("; "),
                );
            }
        }
    }
    for instr in &model.instructions {
        match instr.kind.as_str() {
            "capability_grant" => {
                let capability = str_field(instr.value, "capability").unwrap_or("");
                let boundary = str_field(instr.value, "boundary").unwrap_or("");
                let grant = module
                    .grants
                    .iter()
                    .find(|grant| grant.capability == capability && grant.boundary == boundary);
                match grant {
                    None => {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-CAP",
                            "capability",
                            "CAP-GRANT-DECLARED",
                            format!(
                                "Capability grant {} in function {} matches a declared grant boundary",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            format!(
                                "no grant declaration for capability {} boundary {}",
                                capability, boundary
                            ),
                        );
                    }
                    Some(grant) => {
                        let class = module.capability_class(capability);
                        if is_non_attenuable_class(class.as_deref()) && !grant.audit {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-CAP",
                                "capability",
                                "CAP-GRANT-DECLARED",
                                format!(
                                    "Capability grant {} in function {} carries audit for a non-attenuable class",
                                    instr.id, model.id
                                ),
                                instr.loc.clone(),
                                "non-attenuable capability grant declaration lacks audit=true",
                            );
                        }
                    }
                }
            }
            "capability_derive" | "capability_revoke" => {
                let operand_id = if instr.kind == "capability_derive" {
                    str_field(instr.value, "parent").unwrap_or("")
                } else {
                    str_field(instr.value, "value").unwrap_or("")
                };
                match capability_origin_allowed(
                    model,
                    module,
                    models,
                    operand_id,
                    &mut BTreeSet::new(),
                    &mut BTreeSet::new(),
                ) {
                    Some(true) => {}
                    Some(false) => {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-CAP",
                            "capability",
                            "CAP-AMBIENT",
                            format!(
                                "Capability operand of instruction {} in function {} is not ambient",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            format!(
                                "capability value {} does not trace to an argument, grant, derive, checked call result or locally constructed composite",
                                operand_id
                            ),
                        );
                    }
                    None => {
                        incomplete = true;
                        push_unknown(
                            claims,
                            "VR-CAP",
                            "capability",
                            "CAP-AMBIENT",
                            format!(
                                "Capability operand of instruction {} in function {} is not ambient",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            composite_extraction_note(model, operand_id).unwrap_or_else(|| {
                                format!(
                                    "capability provenance of value {} cannot be established from canonical TIR",
                                    operand_id
                                )
                            }),
                        );
                    }
                }
                if instr.kind == "capability_derive" {
                    let rights_values = instr.value.get("rights").and_then(Value::as_array);
                    let mut child_rights = BTreeSet::new();
                    let mut rights_valid = true;
                    match rights_values {
                        None => rights_valid = false,
                        Some(items) => {
                            if items.is_empty() {
                                rights_valid = false;
                            }
                            for item in items {
                                match item.as_str() {
                                    Some(right) if CAPABILITY_RIGHTS.contains(&right) => {
                                        if !child_rights.insert(right.to_string()) {
                                            rights_valid = false;
                                        }
                                    }
                                    _ => rights_valid = false,
                                }
                            }
                        }
                    }
                    if !rights_valid {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-CAP",
                            "capability",
                            "CAP-ATTENUATION",
                            format!(
                                "Attenuation rights of instruction {} in function {} are non-empty, unique and declared",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            "derive rights are empty, duplicated or outside the closed rights set",
                        );
                    }
                    let capability = str_field(instr.value, "capability").unwrap_or("");
                    if is_non_attenuable_class(module.capability_class(capability).as_deref()) {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-CAP",
                            "capability",
                            "CAP-ATTENUATION",
                            format!(
                                "Derived capability of instruction {} in function {} is attenuable",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            format!("capability {} has a non-attenuable class", capability),
                        );
                    }
                    let parent_id = str_field(instr.value, "parent").unwrap_or("");
                    if rights_valid {
                        match rights_of_value(model, module, models, parent_id) {
                            Some(parent_rights) => {
                                if !child_rights.is_subset(&parent_rights) {
                                    failed = true;
                                    push_failed(
                                        claims,
                                        "VR-CAP",
                                        "capability",
                                        "CAP-ATTENUATION",
                                        format!(
                                            "Derived rights of instruction {} in function {} are a subset of its parent rights",
                                            instr.id, model.id
                                        ),
                                        instr.loc.clone(),
                                        format!(
                                            "child rights {:?} are not a subset of parent {} rights {:?}",
                                            child_rights, parent_id, parent_rights
                                        ),
                                    );
                                }
                            }
                            None => {
                                incomplete = true;
                                push_unknown(
                                    claims,
                                    "VR-CAP",
                                    "capability",
                                    "CAP-ATTENUATION",
                                    format!(
                                        "Derived rights of instruction {} in function {} are a subset of its parent rights",
                                        instr.id, model.id
                                    ),
                                    instr.loc.clone(),
                                    composite_extraction_note(model, parent_id).unwrap_or_else(|| {
                                        format!(
                                            "parent rights of capability value {} cannot be established from canonical TIR",
                                            parent_id
                                        )
                                    }),
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    for instr in &model.instructions {
        if !matches!(instr.kind.as_str(), "call" | "dispatch" | "call_indirect" | "dispatch_external") {
            continue;
        }
        let (targets, unresolved) =
            call_like_targets(model, module, models, &instr.kind, &instr.value);
        if unresolved {
            match instr.kind.as_str() {
                "call" | "dispatch" => {
                    structural_failure = true;
                    let callee = str_field(instr.value, "callee").unwrap_or("");
                    push_unresolved_callee_failure(
                        claims,
                        &model.id,
                        &instr.kind,
                        callee,
                        instr.loc.clone(),
                        format!(
                            "{} callee {} does not resolve to a declared module function",
                            instr.kind, callee
                        ),
                    );
                }
                "call_indirect" => {
                    let callee_value = str_field(instr.value, "callee").unwrap_or("");
                    if let Some(target) = fn_ref_target(model, callee_value) {
                        structural_failure = true;
                        push_unresolved_callee_failure(
                            claims,
                            &model.id,
                            "call_indirect",
                            &target,
                            instr.loc.clone(),
                            format!(
                                "fn_ref target {} does not resolve to a module function",
                                target
                            ),
                        );
                    } else {
                        incomplete = true;
                        push_unknown(
                            claims,
                            "VR-CAP",
                            "capability",
                            "CAP-ANALYSIS-INCOMPLETE",
                            format!(
                                "Capability discipline of function {} is fully analyzed",
                                model.id
                            ),
                            function_location(&model.id),
                            format!(
                                "indirect call callee value {} has a statically known fn type matching no module function; no closed-world V1 fn_ref can supply such a value (out-of-fragment)",
                                callee_value
                            ),
                        );
                    }
                }
                _ => {}
            }
            continue;
        }
        let callee_label = if targets.len() == 1 {
            targets[0].clone()
        } else {
            targets.join(",")
        };
        let Some(arguments) = instr.value.get("arguments").and_then(Value::as_array) else {
            continue;
        };
        let mut required_by_param: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
        for target in &targets {
            let Some(info) = module.function_infos.get(target) else {
                continue;
            };
            for (index, argument) in info.arguments.iter().enumerate() {
                if argument.modifier.as_deref() != Some("grant") {
                    continue;
                }
                let Some(requires) = &argument.requires else {
                    continue;
                };
                if requires.is_empty() {
                    continue;
                }
                required_by_param
                    .entry(index)
                    .or_default()
                    .extend(requires.iter().cloned());
            }
        }
        for (index, requires) in required_by_param {
            let Some(argument_value) = arguments.get(index).and_then(Value::as_str) else {
                continue;
            };
            match rights_of_value(model, module, models, argument_value) {
                Some(held) => {
                    let missing: Vec<&String> = requires
                        .iter()
                        .filter(|right| !held.contains(*right))
                        .collect();
                    if !missing.is_empty() {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-CAP",
                            "capability",
                            "CAP-REQUIRED-RIGHT",
                            format!(
                                "Call to {} in function {} passes a capability value holding every right required by the grant parameter",
                                callee_label, model.id
                            ),
                            instr.loc.clone(),
                            format!(
                                "capability value {} holds {:?} but the grant parameter requires {:?}",
                                argument_value, held, requires
                            ),
                        );
                    }
                }
                None => {
                    incomplete = true;
                    push_unknown(
                        claims,
                        "VR-CAP",
                        "capability",
                        "CAP-REQUIRED-RIGHT",
                        format!(
                            "Call to {} in function {} passes a capability value holding every right required by the grant parameter",
                            callee_label, model.id
                        ),
                        instr.loc.clone(),
                        composite_extraction_note(model, argument_value).unwrap_or_else(|| {
                            format!(
                                "required rights of capability value {} cannot be established from canonical TIR",
                                argument_value
                            )
                        }),
                    );
                }
            }
        }
    }
    for (value_id, def) in &model.defs {
        let eligible = match &def.kind {
            DefKind::Argument { .. } => true,
            DefKind::Instruction { kind } => kind == "capability_derive",
            DefKind::BlockParam => false,
        };
        if !eligible {
            continue;
        }
        let capability_typed = model
            .value_type(value_id)
            .map(type_contains_capability)
            .unwrap_or(false);
        if !capability_typed {
            continue;
        }
        let sites = model.uses.get(value_id).map(Vec::as_slice).unwrap_or(&[]);
        if sites.len() > 1 {
            failed = true;
            push_failed(
                claims,
                "VR-CAP",
                "capability",
                "CAP-LINEAR-TWICE",
                format!(
                    "Capability value {} is used at most once in function {}",
                    value_id, model.id
                ),
                sites[1].loc.clone(),
                format!("value {} has {} uses", value_id, sites.len()),
            );
        }
    }
    if !failed && !incomplete && !structural_failure {
        push_proven(
            claims,
            "VR-CAP",
            "capability",
            "CAP-DISCIPLINE",
            format!(
                "Capabilities in function {} are granted at declared boundaries, derive only attenuated rights, are not ambient, satisfy required rights at calls and are consumed linearly",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "capabilities are declared, attenuated, non-ambient, right-sufficient at calls and consumed once",
        );
    }
}

fn eval_err(model: &FnModel, module: &ModuleCtx, claims: &mut Vec<Claim>) {
    let unsupported = model
        .instructions
        .iter()
        .any(|instr| instr.kind == "unsupported_construct");
    if unsupported {
        push_unknown(
            claims,
            "VR-ERR",
            "error",
            "ERR-LOWLEVEL-UNKNOWN",
            format!(
                "Error model of function {} is analyzed without unsupported constructs",
                model.id
            ),
            function_location(&model.id),
            "function contains unsupported_construct",
        );
        return;
    }
    let mut failed = false;
    for instr in &model.instructions {
        match instr.kind.as_str() {
            "propagate" => {
                let operand_id = str_field(instr.value, "operand").unwrap_or("");
                let operand_type = model.value_type(operand_id);
                let result_type = model.value_type(&instr.id);
                if let Some(operand_type) = operand_type {
                    let operand_kind = type_kind(operand_type);
                    let valid_kind = matches!(operand_kind, Some("result" | "option"));
                    if !valid_kind {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-ERR",
                            "error",
                            "ERR-PROPAGATE-OPERAND",
                            format!(
                                "Propagate operand of instruction {} in function {} is a Result or Option",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            "propagate operand is not a result or option type",
                        );
                    } else {
                        let expected_result = if operand_kind == Some("result") {
                            operand_type.get("ok")
                        } else {
                            operand_type.get("element")
                        };
                        if let Some(result_type) = result_type {
                            if expected_result != Some(result_type) {
                                failed = true;
                                push_failed(
                                    claims,
                                    "VR-ERR",
                                    "error",
                                    "ERR-PROPAGATE-OPERAND",
                                    format!(
                                        "Propagate result type of instruction {} in function {} is the success element type",
                                        instr.id, model.id
                                    ),
                                    instr.loc.clone(),
                                    "propagate result type is not the ok/element type",
                                );
                            }
                        } else {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-ERR",
                                "error",
                                "ERR-PROPAGATE-OPERAND",
                                format!(
                                    "Propagate result type of instruction {} in function {} is the success element type",
                                    instr.id, model.id
                                ),
                                instr.loc.clone(),
                                "propagate result type is missing",
                            );
                        }
                    }
                    let return_ok = match operand_kind {
                        Some("result") => model
                            .result_type
                            .as_ref()
                            .map(|result| {
                                type_kind(result) == Some("result")
                                    && result.get("ok") == operand_type.get("ok")
                            })
                            .unwrap_or(false),
                        Some("option") => model
                            .result_type
                            .as_ref()
                            .map(|result| result == operand_type)
                            .unwrap_or(false),
                        _ => false,
                    };
                    if !return_ok {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-ERR",
                            "error",
                            "ERR-PROPAGATE-OPERAND",
                            format!(
                                "Propagate return type of function {} matches the operand type or conversion relation",
                                model.id
                            ),
                            instr.loc.clone(),
                            "function return type does not satisfy the propagate return rule",
                        );
                    }
                }
                let relation_id = str_field(instr.value, "conversion_relation_id").unwrap_or("");
                match module.relations.get(relation_id) {
                    None => {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-ERR",
                            "error",
                            "ERR-CONVERSION-RELATION",
                            format!(
                                "Propagate conversion relation of instruction {} in function {} resolves",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            format!("conversion relation {} is not declared", relation_id),
                        );
                    }
                    Some(relation) => {
                        let operand_kind = operand_type.and_then(type_kind);
                        if operand_kind == Some("result") {
                            let from_ok = operand_type
                                .and_then(|operand| operand.get("error"))
                                .map(|error| &relation.from == error)
                                .unwrap_or(false);
                            let to_ok = model
                                .result_type
                                .as_ref()
                                .and_then(|result| result.get("error"))
                                .map(|error| &relation.to == error)
                                .unwrap_or(false);
                            if !from_ok || !to_ok {
                                failed = true;
                                push_failed(
                                    claims,
                                    "VR-ERR",
                                    "error",
                                    "ERR-CONVERSION-RELATION",
                                    format!(
                                        "Propagate conversion relation of instruction {} in function {} maps the error types",
                                        instr.id, model.id
                                    ),
                                    instr.loc.clone(),
                                    "relation from/to does not match operand and return error types",
                                );
                            }
                        } else if operand_kind == Some("option") {
                            let element = operand_type.and_then(|operand| operand.get("element"));
                            let from_ok = element
                                .map(|element| &relation.from == element)
                                .unwrap_or(false);
                            let to_ok = element
                                .map(|element| &relation.to == element)
                                .unwrap_or(false);
                            if !from_ok || !to_ok {
                                failed = true;
                                push_failed(
                                    claims,
                                    "VR-ERR",
                                    "error",
                                    "ERR-CONVERSION-RELATION",
                                    format!(
                                        "Propagate conversion relation of instruction {} in function {} maps the Option element type",
                                        instr.id, model.id
                                    ),
                                    instr.loc.clone(),
                                    "relation from/to does not match the Option element type",
                                );
                            }
                        }
                    }
                }
            }
            "convert" => {
                let operand_id = str_field(instr.value, "operand").unwrap_or("");
                let operand_type = model.value_type(operand_id);
                let result_type = model.value_type(&instr.id);
                let relation_id = str_field(instr.value, "conversion_relation_id").unwrap_or("");
                match module.relations.get(relation_id) {
                    None => {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-ERR",
                            "error",
                            "ERR-CONVERSION-RELATION",
                            format!(
                                "Convert conversion relation of instruction {} in function {} resolves",
                                instr.id, model.id
                            ),
                            instr.loc.clone(),
                            format!("conversion relation {} is not declared", relation_id),
                        );
                    }
                    Some(relation) => {
                        let from_ok = operand_type
                            .map(|operand| &relation.from == operand)
                            .unwrap_or(false);
                        let to_ok = result_type
                            .map(|result| &relation.to == result)
                            .unwrap_or(false);
                        if !from_ok || !to_ok {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-ERR",
                                "error",
                                "ERR-CONVERSION-RELATION",
                                format!(
                                    "Convert conversion relation of instruction {} in function {} maps operand to result",
                                    instr.id, model.id
                                ),
                                instr.loc.clone(),
                                "relation from/to does not match operand and result types",
                            );
                        }
                    }
                }
            }
            "panic" => {
                let class = str_field(instr.value, "class").unwrap_or("");
                if !PANIC_CLASSES.contains(&class) {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-ERR",
                        "error",
                        "ERR-PANIC-SITE",
                        format!(
                            "Panic class of instruction {} in function {} is declared",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!("panic class {} is not in the closed set", class),
                    );
                }
                let termination = str_field(instr.value, "termination").unwrap_or("");
                if termination != module.termination {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-ERR",
                        "error",
                        "ERR-PANIC-SITE",
                        format!(
                            "Panic termination of instruction {} in function {} matches the module termination",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!(
                            "panic termination {} does not match module termination {}",
                            termination, module.termination
                        ),
                    );
                }
                let check_id = str_field(instr.value, "runtime_check_id").unwrap_or("");
                let check_ok = module
                    .runtime_checks
                    .get(check_id)
                    .map(|function| function == &model.id)
                    .unwrap_or(false)
                    && model.runtime_check_ids.contains(check_id);
                if !check_ok {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-ERR",
                        "error",
                        "ERR-PANIC-SITE",
                        format!(
                            "Panic runtime check of instruction {} in function {} is attributed to the function",
                            instr.id, model.id
                        ),
                        instr.loc.clone(),
                        format!(
                            "runtime check {} is not declared, attributed to this function and listed",
                            check_id
                        ),
                    );
                }
            }
            _ => {}
        }
    }
    for block in &model.blocks {
        let Some(terminator) = block.terminator else {
            continue;
        };
        if str_field(terminator, "kind") != Some("switch") {
            continue;
        }
        let Some(arms) = terminator.get("arms").and_then(Value::as_array) else {
            continue;
        };
        for arm in arms {
            let Some(failure_path) = arm.get("failure_path") else {
                continue;
            };
            let path_id = str_field(failure_path, "path_id").unwrap_or("");
            let category = str_field(failure_path, "category").unwrap_or("");
            let exit_kind = str_field(failure_path, "exit_kind").unwrap_or("");
            let mut reasons: Vec<String> = Vec::new();
            if exit_kind == "return_error" {
                let relation_ok = str_field(failure_path, "conversion_relation_id")
                    .map(|relation_id| module.relations.contains_key(relation_id))
                    .unwrap_or(false);
                if !relation_ok {
                    reasons
                        .push("return_error requires a declared conversion relation".to_string());
                }
            }
            if let Some(node) = failure_path.get("node") {
                let node_ok = node
                    .as_str()
                    .and_then(|node_id| model.instruction_by_id(node_id))
                    .map(|instr| instr.kind == "propagate" || instr.kind == "convert")
                    .unwrap_or(false);
                if !node_ok {
                    reasons
                        .push("node does not name a propagate or convert instruction".to_string());
                }
            }
            let pair_ok = matches!(
                (category, exit_kind),
                ("result_failure_return", "return_error")
                    | ("cancellation_checkpoint", "cancel_return")
                    | ("sibling_cancellation", "cancel_return")
                    | ("timeout_failure", "return_error")
                    | ("cleanup_failure", "cleanup_failure")
                    | ("abnormal_termination", "panic_abort")
                    | ("abnormal_termination", "panic_unwind")
            );
            if !pair_ok {
                reasons.push(format!(
                    "category {} and exit_kind {} are not a declared pair",
                    category, exit_kind
                ));
            }
            if !reasons.is_empty() {
                failed = true;
                push_failed(
                    claims,
                    "VR-ERR",
                    "error",
                    "ERR-FAILURE-PATH",
                    format!(
                        "Failure path {} in function {} declares a coherent category, exit kind, node and conversion relation",
                        path_id, model.id
                    ),
                    block.term_loc.clone(),
                    reasons.join("; "),
                );
            }
        }
    }
    if !failed {
        push_proven(
            claims,
            "VR-ERR",
            "error",
            "ERR-MODEL-DISCIPLINE",
            format!(
                "Error propagation, conversion relations, panic site attribution and failure paths in function {} are coherent",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "error propagation, conversion relations, panic attribution and failure paths are coherent",
        );
    }
}

fn pattern_is_irrefutable(pattern: &Value) -> bool {
    match str_field(pattern, "kind") {
        Some("wildcard" | "ident") => true,
        Some("record") => pattern
            .get("fields")
            .and_then(Value::as_array)
            .map(|fields| {
                fields.iter().all(|field| {
                    field
                        .get("pattern")
                        .map(pattern_is_irrefutable)
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false),
        _ => false,
    }
}

fn arm_is_catch_all(arm: &Value) -> bool {
    match str_field(arm, "pattern_kind") {
        Some("wildcard" | "ident") => true,
        Some("record") => arm
            .get("fields")
            .and_then(Value::as_array)
            .map(|fields| {
                fields.iter().all(|field| {
                    field
                        .get("pattern")
                        .map(pattern_is_irrefutable)
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false),
        _ => false,
    }
}

fn pattern_kind_allowed_for_type(pattern_kind: &str, scrutinee_kind: &str) -> bool {
    match scrutinee_kind {
        "enum" => matches!(pattern_kind, "variant" | "wildcard" | "ident"),
        "bool" => matches!(pattern_kind, "bool" | "wildcard" | "ident"),
        "i64" => matches!(pattern_kind, "int" | "wildcard" | "ident"),
        "text" => matches!(pattern_kind, "text" | "wildcard" | "ident"),
        "result" => matches!(pattern_kind, "ok" | "err" | "wildcard" | "ident"),
        "option" => matches!(pattern_kind, "some" | "none" | "wildcard" | "ident"),
        "record" => matches!(pattern_kind, "record" | "wildcard" | "ident"),
        _ => matches!(pattern_kind, "wildcard" | "ident"),
    }
}

fn enum_variant_arity(module: &ModuleCtx, enum_type: &Value, variant: &str) -> Option<usize> {
    let name = str_field(enum_type, "name")?;
    module
        .enums
        .get(name)?
        .iter()
        .find(|(candidate, _)| candidate == variant)
        .map(|(_, arity)| *arity)
}

/// VR-EXH: re-derive exhaustiveness of every closed `switch` match from
/// canonical TIR declarations and arm patterns.
fn eval_exh(model: &FnModel, module: &ModuleCtx, claims: &mut Vec<Claim>) {
    let mut failed = false;
    let blocks_by_id: BTreeMap<String, &BlockInfo> = model
        .blocks
        .iter()
        .map(|block| (block.id.clone(), block))
        .collect();
    for block in &model.blocks {
        let Some(terminator) = block.terminator else {
            continue;
        };
        if str_field(terminator, "kind") != Some("switch") {
            continue;
        }
        let term_loc = block.term_loc.clone();
        let scrutinee = str_field(terminator, "scrutinee").unwrap_or("");
        let scrutinee_type = model.value_type(scrutinee);
        let scrutinee_kind = scrutinee_type.and_then(type_kind);
        let arms: Vec<&Value> = terminator
            .get("arms")
            .and_then(Value::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_default();
        let mut seen_variants: BTreeSet<String> = BTreeSet::new();
        let mut seen_literals: BTreeSet<String> = BTreeSet::new();
        let mut seen_result_option: BTreeSet<String> = BTreeSet::new();
        let mut wildcard_count = 0usize;
        let mut irrefutable_record_count = 0usize;
        let mut catch_all = false;
        let mut covered: BTreeSet<String> = BTreeSet::new();
        for arm in &arms {
            let pattern_kind = str_field(arm, "pattern_kind").unwrap_or("");
            let Some(scrutinee_kind) = scrutinee_kind else {
                failed = true;
                push_failed(
                    claims,
                    "VR-EXH",
                    "exhaustiveness",
                    "EXH-PATTERN-KIND",
                    format!(
                        "Every switch arm pattern of function {} matches the scrutinee type",
                        model.id
                    ),
                    term_loc.clone(),
                    format!("scrutinee value {} has no defined type", scrutinee),
                );
                continue;
            };
            if !pattern_kind_allowed_for_type(pattern_kind, scrutinee_kind) {
                failed = true;
                push_failed(
                    claims,
                    "VR-EXH",
                    "exhaustiveness",
                    "EXH-PATTERN-KIND",
                    format!(
                        "Every switch arm pattern of function {} matches the scrutinee type",
                        model.id
                    ),
                    term_loc.clone(),
                    format!(
                        "pattern kind {} is not valid for a {} scrutinee",
                        pattern_kind, scrutinee_kind
                    ),
                );
            }
            match pattern_kind {
                "wildcard" | "ident" => {
                    wildcard_count += 1;
                    catch_all = true;
                }
                "record" => {
                    if arm_is_catch_all(arm) {
                        irrefutable_record_count += 1;
                        catch_all = true;
                    }
                }
                "variant" => {
                    let variant = str_field(arm, "variant").unwrap_or("");
                    if !seen_variants.insert(variant.to_string()) {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-EXH",
                            "exhaustiveness",
                            "EXH-ARM-UNIQUE",
                            format!(
                                "Switch arms of function {} cover distinct closed values",
                                model.id
                            ),
                            term_loc.clone(),
                            format!("duplicate variant arm {}", variant),
                        );
                    }
                    covered.insert(format!("variant:{}", variant));
                    if let Some(enum_type) = scrutinee_type {
                        let declared = module
                            .enums
                            .get(str_field(enum_type, "name").unwrap_or(""))
                            .map(|variants| variants.iter().any(|(name, _)| name == variant));
                        if declared == Some(false) {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-PATTERN-KIND",
                                format!(
                                    "Every switch arm pattern of function {} names a declared variant",
                                    model.id
                                ),
                                term_loc.clone(),
                                format!(
                                    "variant {} is not declared by enum {}",
                                    variant,
                                    str_field(enum_type, "name").unwrap_or("")
                                ),
                            );
                        }
                        if let Some(arity) = enum_variant_arity(module, enum_type, variant) {
                            let count = arm.get("payload_count").and_then(Value::as_i64);
                            if count != Some(arity as i64) {
                                failed = true;
                                push_failed(
                                    claims,
                                    "VR-EXH",
                                    "exhaustiveness",
                                    "EXH-PATTERN-KIND",
                                    format!(
                                        "Switch variant arm payload counts of function {} match declared variant arity",
                                        model.id
                                    ),
                                    term_loc.clone(),
                                    format!(
                                        "variant {} declares payload arity {} but the arm carries {:?}",
                                        variant, arity, count
                                    ),
                                );
                            }
                        }
                    }
                }
                "ok" | "err" | "some" | "none" => {
                    if !seen_result_option.insert(pattern_kind.to_string()) {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-EXH",
                            "exhaustiveness",
                            "EXH-ARM-UNIQUE",
                            format!(
                                "Switch arms of function {} cover distinct closed values",
                                model.id
                            ),
                            term_loc.clone(),
                            format!("duplicate {} arm", pattern_kind),
                        );
                    }
                    covered.insert(pattern_kind.to_string());
                }
                "bool" => {
                    if let Some(value) = arm.get("value").and_then(Value::as_bool) {
                        let key = format!("bool:{}", value);
                        if !seen_literals.insert(key.clone()) {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-ARM-UNIQUE",
                                format!(
                                    "Switch arms of function {} cover distinct closed values",
                                    model.id
                                ),
                                term_loc.clone(),
                                format!("duplicate literal arm {}", key),
                            );
                        }
                        covered.insert(key);
                    }
                }
                "int" => {
                    if let Some(value) = arm.get("value").and_then(Value::as_i64) {
                        let key = format!("int:{}", value);
                        if !seen_literals.insert(key.clone()) {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-ARM-UNIQUE",
                                format!(
                                    "Switch arms of function {} cover distinct closed values",
                                    model.id
                                ),
                                term_loc.clone(),
                                format!("duplicate literal arm {}", key),
                            );
                        }
                    }
                }
                "text" => {
                    if let Some(value) = str_field(arm, "value") {
                        let key = format!("text:{}", value);
                        if !seen_literals.insert(key.clone()) {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-ARM-UNIQUE",
                                format!(
                                    "Switch arms of function {} cover distinct closed values",
                                    model.id
                                ),
                                term_loc.clone(),
                                format!("duplicate literal arm {}", key),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        if wildcard_count > 1 {
            failed = true;
            push_failed(
                claims,
                "VR-EXH",
                "exhaustiveness",
                "EXH-ARM-UNIQUE",
                format!(
                    "Switch arms of function {} cover distinct closed values",
                    model.id
                ),
                term_loc.clone(),
                format!(
                    "{} wildcard/ident catch-all arms are present",
                    wildcard_count
                ),
            );
        }
        if irrefutable_record_count > 1 {
            failed = true;
            push_failed(
                claims,
                "VR-EXH",
                "exhaustiveness",
                "EXH-ARM-UNIQUE",
                format!(
                    "Switch arms of function {} cover distinct closed values",
                    model.id
                ),
                term_loc.clone(),
                format!(
                    "{} irrefutable record catch-all arms are present",
                    irrefutable_record_count
                ),
            );
        }

        let has_default = terminator
            .as_object()
            .map(|map| map.contains_key("default"))
            .unwrap_or(false);
        let mut closed_complete = false;
        match scrutinee_kind {
            Some("enum") => {
                let enum_type = scrutinee_type.expect("enum scrutinee has a type");
                let enum_name = str_field(enum_type, "name").unwrap_or("");
                match module.enums.get(enum_name) {
                    None => {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-EXH",
                            "exhaustiveness",
                            "EXH-CLOSED-COVERAGE",
                            format!(
                                "Every closed match in function {} covers every value of the scrutinee type or declares a default arm",
                                model.id
                            ),
                            term_loc.clone(),
                            format!(
                                "enum declaration {} is unresolved so exhaustiveness cannot be established",
                                enum_name
                            ),
                        );
                    }
                    Some(variants) => {
                        let missing: Vec<String> = variants
                            .iter()
                            .map(|(name, _)| format!("variant:{}", name))
                            .filter(|key| !covered.contains(key))
                            .collect();
                        closed_complete = !variants.is_empty() && missing.is_empty();
                        if !closed_complete && !catch_all && !has_default {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-CLOSED-COVERAGE",
                                format!(
                                    "Every closed match in function {} covers every value of the scrutinee type or declares a default arm",
                                    model.id
                                ),
                                term_loc.clone(),
                                format!(
                                    "enum {} is missing variant arms {:?}",
                                    enum_name, missing
                                ),
                            );
                        }
                    }
                }
            }
            Some("bool") => {
                closed_complete = covered.contains("bool:true") && covered.contains("bool:false");
                if !closed_complete && !catch_all && !has_default {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-EXH",
                        "exhaustiveness",
                        "EXH-CLOSED-COVERAGE",
                        format!(
                            "Every closed match in function {} covers every value of the scrutinee type or declares a default arm",
                            model.id
                        ),
                        term_loc.clone(),
                        "bool match does not cover both true and false",
                    );
                }
            }
            Some("result") => {
                closed_complete = covered.contains("ok") && covered.contains("err");
                if !closed_complete && !catch_all && !has_default {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-EXH",
                        "exhaustiveness",
                        "EXH-CLOSED-COVERAGE",
                        format!(
                            "Every closed match in function {} covers every value of the scrutinee type or declares a default arm",
                            model.id
                        ),
                        term_loc.clone(),
                        "result match does not cover both ok and err",
                    );
                }
            }
            Some("option") => {
                closed_complete = covered.contains("some") && covered.contains("none");
                if !closed_complete && !catch_all && !has_default {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-EXH",
                        "exhaustiveness",
                        "EXH-CLOSED-COVERAGE",
                        format!(
                            "Every closed match in function {} covers every value of the scrutinee type or declares a default arm",
                            model.id
                        ),
                        term_loc.clone(),
                        "option match does not cover both some and none",
                    );
                }
            }
            _ => {}
        }
        let exhaustive = catch_all || closed_complete;
        if exhaustive && has_default {
            failed = true;
            push_failed(
                claims,
                "VR-EXH",
                "exhaustiveness",
                "EXH-DEFAULT-DISPOSITION",
                format!(
                    "Default arm of every match in function {} is present exactly when the arms are not exhaustive",
                    model.id
                ),
                term_loc.clone(),
                "default is present although the match is exhaustive or carries a catch-all arm",
            );
        }
        if !exhaustive && !has_default {
            failed = true;
            push_failed(
                claims,
                "VR-EXH",
                "exhaustiveness",
                "EXH-DEFAULT-DISPOSITION",
                format!(
                    "Default arm of every match in function {} is present exactly when the arms are not exhaustive",
                    model.id
                ),
                term_loc.clone(),
                "default is absent although the match is not exhaustive",
            );
        }

        // Payload attribution: the binders of an arm read the matched value
        // through payload instructions of the arm's own branch.
        let mut target_arm_counts: BTreeMap<String, usize> = BTreeMap::new();
        for arm in &arms {
            if let Some(target) = str_field(arm, "target") {
                *target_arm_counts.entry(target.to_string()).or_insert(0) += 1;
            }
        }
        for arm in &arms {
            let pattern_kind = str_field(arm, "pattern_kind").unwrap_or("");
            let target = str_field(arm, "target").unwrap_or("");
            // Several arms may share one target block (TIR-36); payload reads
            // in a shared block are attributed only through the binding name.
            let exclusive_target = target_arm_counts.get(target).copied().unwrap_or(0) == 1;
            let target_instrs = blocks_by_id
                .get(target)
                .map(|target_block| {
                    model.instructions[target_block.instr_range.0..target_block.instr_range.1]
                        .iter()
                })
                .into_iter()
                .flatten();
            for instr in target_instrs {
                if !exclusive_target {
                    break;
                }
                match instr.kind.as_str() {
                    "payload" => {
                        if str_field(instr.value, "scrutinee") != Some(scrutinee) {
                            continue;
                        }
                        let case = str_field(instr.value, "case").unwrap_or("");
                        if case != pattern_kind {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-PAYLOAD-ATTRIBUTION",
                                format!(
                                    "Payload reads in the arm branches of function {} match the arm pattern and switch scrutinee",
                                    model.id
                                ),
                                instr.loc.clone(),
                                format!(
                                    "payload case {} is read in a {} arm of switch on {}",
                                    case, pattern_kind, scrutinee
                                ),
                            );
                        }
                    }
                    "variant_payload" => {
                        if str_field(instr.value, "scrutinee") != Some(scrutinee) {
                            continue;
                        }
                        let expected_variant = str_field(arm, "variant").unwrap_or("");
                        let actual_variant = str_field(instr.value, "variant").unwrap_or("");
                        let payload_count = arm
                            .get("payload_count")
                            .and_then(Value::as_i64)
                            .unwrap_or(-1);
                        let index = instr
                            .value
                            .get("index")
                            .and_then(Value::as_i64)
                            .unwrap_or(-1);
                        if pattern_kind != "variant"
                            || actual_variant != expected_variant
                            || index < 0
                            || index >= payload_count
                        {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-PAYLOAD-ATTRIBUTION",
                                format!(
                                    "Payload reads in the arm branches of function {} match the arm pattern and switch scrutinee",
                                    model.id
                                ),
                                instr.loc.clone(),
                                format!(
                                    "variant_payload for {}[{}] is read in a {} arm matching variant {}",
                                    actual_variant, index, pattern_kind, expected_variant
                                ),
                            );
                        }
                    }
                    "scrutinee_field" => {
                        if str_field(instr.value, "scrutinee") != Some(scrutinee) {
                            continue;
                        }
                        let first_field = instr
                            .value
                            .get("path")
                            .and_then(Value::as_array)
                            .and_then(|path| path.first())
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let declared = arm
                            .get("fields")
                            .and_then(Value::as_array)
                            .map(|fields| {
                                fields
                                    .iter()
                                    .any(|field| str_field(field, "name") == Some(first_field))
                            })
                            .unwrap_or(false);
                        if pattern_kind != "record" || !declared {
                            failed = true;
                            push_failed(
                                claims,
                                "VR-EXH",
                                "exhaustiveness",
                                "EXH-PAYLOAD-ATTRIBUTION",
                                format!(
                                    "Payload reads in the arm branches of function {} match the arm pattern and switch scrutinee",
                                    model.id
                                ),
                                instr.loc.clone(),
                                format!(
                                    "scrutinee_field path {:?} is read in a {} arm",
                                    first_field, pattern_kind
                                ),
                            );
                        }
                    }
                    _ => {}
                }
            }
            if matches!(pattern_kind, "ok" | "err" | "some") {
                if let Some(binding) = str_field(arm, "binding") {
                    let attribute_ok = model.instructions.iter().any(|instr| {
                        instr.kind == "payload"
                            && str_field(instr.value, "name") == Some(binding)
                            && str_field(instr.value, "case") == Some(pattern_kind)
                            && str_field(instr.value, "scrutinee") == Some(scrutinee)
                    });
                    if !attribute_ok {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-EXH",
                            "exhaustiveness",
                            "EXH-PAYLOAD-ATTRIBUTION",
                            format!(
                                "Payload reads in the arm branches of function {} match the arm pattern and switch scrutinee",
                                model.id
                            ),
                            term_loc.clone(),
                            format!(
                                "binding {} of the {} arm has no payload instruction reading scrutinee {}",
                                binding, pattern_kind, scrutinee
                            ),
                        );
                    }
                }
            }
        }
    }
    if !failed {
        push_proven(
            claims,
            "VR-EXH",
            "exhaustiveness",
            "EXH-MATCH-DISCIPLINE",
            format!(
                "Every closed match in function {} is exhaustive or has a default arm and every arm pattern, default and payload binding is coherent",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "closed matches are exhaustive with coherent defaults, patterns and payload bindings",
        );
    }
}

fn signature_is_unit_i64(signature: &Value) -> bool {
    let params_empty = signature
        .get("params")
        .and_then(Value::as_array)
        .map(Vec::is_empty)
        .unwrap_or(false);
    let result_i64 = signature
        .get("result")
        .map(|result| type_kind(result) == Some("i64"))
        .unwrap_or(false);
    params_empty && result_i64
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

fn signature_parts(signature: &Value) -> Option<(Vec<Value>, Value)> {
    let params = signature.get("params").and_then(Value::as_array)?.clone();
    let result = signature.get("result")?.clone();
    Some((params, result))
}

fn signatures_equal(a: &(Vec<Value>, Value), b: &(Vec<Value>, Value)) -> bool {
    if a.0.len() != b.0.len() {
        return false;
    }
    for (left, right) in a.0.iter().zip(b.0.iter()) {
        if !types_equal(left, right) {
            return false;
        }
    }
    types_equal(&a.1, &b.1)
}

fn export_function<'a>(module: &'a ModuleCtx, symbol_id: &str) -> Option<&'a FunctionInfo> {
    module
        .functions_by_symbol
        .get(symbol_id)
        .and_then(|function_id| module.function_infos.get(function_id))
}

/// VR-ABI: re-derive the ABI and module-contract obligations from canonical TIR.
fn eval_abi(module: &Value, module_ctx: &ModuleCtx, models: &[FnModel], claims: &mut Vec<Claim>) {
    let module_location = Location::default();
    let module_id = module_ctx.module_id.clone();
    let mut failed = false;
    let mut export_names: BTreeSet<String> = BTreeSet::new();
    for export in &module_ctx.exports {
        let mut reasons: Vec<String> = Vec::new();
        if export.export_name.is_empty() {
            reasons.push("export_name is empty".to_string());
        } else if !export_names.insert(export.export_name.clone()) {
            reasons.push(format!("duplicate export name {}", export.export_name));
        }
        if export.version < 1 {
            reasons.push(format!(
                "export {} has version {} (expected >= 1)",
                export.export_name, export.version
            ));
        }
        if export.symbol_id.is_empty() {
            reasons.push(format!(
                "export {} has an empty symbol_id",
                export.export_name
            ));
        }
        match export.kind.as_str() {
            "fn" => match export.signature.as_ref() {
                None => reasons.push(format!(
                    "function export {} has no signature",
                    export.export_name
                )),
                Some(signature) => match export_function(module_ctx, &export.symbol_id) {
                    None => reasons.push(format!(
                        "function export {} does not resolve to a function symbol {}",
                        export.export_name, export.symbol_id
                    )),
                    Some(function) => {
                        let matches = match (
                            function.signature.as_ref().and_then(signature_parts),
                            signature_parts(signature),
                        ) {
                            (Some(left), Some(right)) => signatures_equal(&left, &right),
                            _ => false,
                        };
                        if !matches {
                            reasons.push(format!(
                                "function export {} signature differs from the signature of function {}",
                                export.export_name, function.id
                            ));
                        }
                    }
                },
            },
            "capability" | "const" => {
                if export.signature.is_some() {
                    reasons.push(format!(
                        "{} export {} must not carry a signature",
                        export.kind, export.export_name
                    ));
                }
                match module_ctx.declarations_by_symbol.get(&export.symbol_id) {
                    None => reasons.push(format!(
                        "{} export {} does not resolve to a declared symbol {}",
                        export.kind, export.export_name, export.symbol_id
                    )),
                    Some(declaration) => {
                        if declaration.kind != export.kind {
                            reasons.push(format!(
                                "{} export {} resolves to a {} declaration",
                                export.kind, export.export_name, declaration.kind
                            ));
                        }
                    }
                }
            }
            other => reasons.push(format!(
                "export {} has kind {} outside the closed export kind set",
                export.export_name, other
            )),
        }
        if !reasons.is_empty() {
            failed = true;
            push_failed(
                claims,
                "VR-ABI",
                "abi",
                "ABI-EXPORT-RESOLUTION",
                format!(
                    "Every export entry of module {} resolves to the declared symbol and signature of its kind",
                    module_id
                ),
                module_location.clone(),
                reasons.join("; "),
            );
        }
    }

    for export in &module_ctx.exports {
        if export.export_name == "themis_main" && export.kind != "fn" {
            failed = true;
            push_failed(
                claims,
                "VR-ABI",
                "abi",
                "ABI-ENTRY-SHAPE",
                format!(
                    "The reserved themis_main export of module {} is a function program entry",
                    module_id
                ),
                module_location.clone(),
                format!("export themis_main has kind {} instead of fn", export.kind),
            );
        }
        if export.export_name == "themis_main" && export.kind == "fn" {
            let export_signature_ok = export
                .signature
                .as_ref()
                .map(signature_is_unit_i64)
                .unwrap_or(false);
            let function_signature_ok = export_function(module_ctx, &export.symbol_id)
                .and_then(|function| function.signature.as_ref())
                .map(signature_is_unit_i64)
                .unwrap_or(false);
            if !export_signature_ok || !function_signature_ok {
                failed = true;
                push_failed(
                    claims,
                    "VR-ABI",
                    "abi",
                    "ABI-ENTRY-SIGNATURE",
                    format!(
                        "The themis_main entry of module {} has the fixed () -> i64 signature",
                        module_id
                    ),
                    module_location.clone(),
                    format!(
                        "themis_main entry export signature is valid: {}, resolved function signature is valid: {}",
                        export_signature_ok, function_signature_ok
                    ),
                );
            }
        }
    }

    for export in &module_ctx.exports {
        if export.kind != "fn" {
            continue;
        }
        let Some(function) = export_function(module_ctx, &export.symbol_id) else {
            continue;
        };
        if function.visibility != "public" {
            failed = true;
            push_failed(
                claims,
                "VR-ABI",
                "abi",
                "ABI-EXPORT-VISIBILITY",
                format!(
                    "Every function exported by module {} has public visibility",
                    module_id
                ),
                module_location.clone(),
                format!(
                    "export {} resolves to {} with visibility {}",
                    export.export_name, function.id, function.visibility
                ),
            );
        }
    }

    for export in &module_ctx.exports {
        if export.kind != "capability" {
            continue;
        }
        let Some(declaration) = module_ctx
            .declarations_by_symbol
            .get(&export.symbol_id)
            .filter(|declaration| declaration.kind == "capability")
        else {
            continue;
        };
        match module_ctx
            .grants
            .iter()
            .find(|grant| grant.capability == declaration.name)
        {
            None => {
                failed = true;
                push_failed(
                    claims,
                    "VR-ABI",
                    "abi",
                    "ABI-CAPABILITY-GRANT",
                    format!(
                        "Every capability exported by module {} carries a declared grant boundary",
                        module_id
                    ),
                    module_location.clone(),
                    format!(
                        "capability export {} names capability {} with no grant declaration",
                        export.export_name, declaration.name
                    ),
                );
            }
            Some(grant) => {
                let class = module_ctx.capability_class(&declaration.name);
                if is_non_attenuable_class(class.as_deref()) && !grant.audit {
                    failed = true;
                    push_failed(
                        claims,
                        "VR-ABI",
                        "abi",
                        "ABI-CAPABILITY-GRANT",
                        format!(
                            "Every capability exported by module {} carries a declared grant boundary",
                            module_id
                        ),
                        module_location.clone(),
                        format!(
                            "capability export {} names non-attenuable capability {} whose grant boundary {} lacks audit=true",
                            export.export_name, declaration.name, grant.boundary
                        ),
                    );
                }
            }
        }
    }

    for model in models {
        for instr in &model.instructions {
            if instr.kind != "dispatch" {
                continue;
            }
            let callee = str_field(instr.value, "callee").unwrap_or("");
            let entry = module_ctx
                .exports
                .iter()
                .find(|export| export.export_name == callee && export.kind == "fn");
            let Some(entry) = entry else {
                failed = true;
                push_failed(
                    claims,
                    "VR-ABI",
                    "abi",
                    "ABI-DISPATCH-TARGET",
                    format!(
                        "Every dispatch instruction of function {} targets an exported function with the declared signature",
                        model.id
                    ),
                    instr.loc.clone(),
                    format!("dispatch callee {} is not an exported fn", callee),
                );
                continue;
            };
            let Some(signature) = entry.signature.as_ref() else {
                failed = true;
                push_failed(
                    claims,
                    "VR-ABI",
                    "abi",
                    "ABI-DISPATCH-TARGET",
                    format!(
                        "Every dispatch instruction of function {} targets an exported function with the declared signature",
                        model.id
                    ),
                    instr.loc.clone(),
                    format!("dispatch callee {} has no export signature", callee),
                );
                continue;
            };
            let params = signature
                .get("params")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let result = signature.get("result");
            let arguments = instr
                .value
                .get("arguments")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut reasons: Vec<String> = Vec::new();
            if arguments.len() != params.len() {
                reasons.push(format!(
                    "dispatch passes {} arguments but export {} expects {}",
                    arguments.len(),
                    callee,
                    params.len()
                ));
            }
            for (index, argument) in arguments.iter().enumerate() {
                let Some(expected) = params.get(index) else {
                    break;
                };
                let actual = argument
                    .as_str()
                    .and_then(|value_id| model.value_type(value_id));
                if !actual
                    .map(|actual| types_equal(actual, expected))
                    .unwrap_or(false)
                {
                    reasons.push(format!(
                        "argument {} has type {:?} but export {} expects {:?}",
                        index, actual, callee, expected
                    ));
                }
            }
            let result_matches = match (instr.value.get("type"), result) {
                (Some(actual), Some(expected)) => types_equal(actual, expected),
                _ => false,
            };
            if !result_matches {
                reasons.push(format!(
                    "dispatch result type {:?} differs from export {} result {:?}",
                    instr.value.get("type"),
                    callee,
                    result
                ));
            }
            if !reasons.is_empty() {
                failed = true;
                push_failed(
                    claims,
                    "VR-ABI",
                    "abi",
                    "ABI-DISPATCH-TARGET",
                    format!(
                        "Every dispatch instruction of function {} targets an exported function with the declared signature",
                        model.id
                    ),
                    instr.loc.clone(),
                    reasons.join("; "),
                );
            }
        }
    }

    // Module contract: identity and function/declaration symbol correspondence.
    let mut identity_reasons: Vec<String> = Vec::new();
    if module_ctx.module_id.is_empty() {
        identity_reasons.push("module_id is empty".to_string());
    }
    if module_ctx.generation_id.is_empty() {
        identity_reasons.push("generation_id is empty".to_string());
    }
    if module_ctx.module_name.is_empty() {
        identity_reasons.push("module_name is empty".to_string());
    }
    if !crate::schema::schema_version_accepted(&module_ctx.export_schema_version) {
        identity_reasons.push(format!(
            "export_table schema_version {:?} is outside the accepted version tuple",
            module_ctx.export_schema_version
        ));
    }
    if !identity_reasons.is_empty() {
        failed = true;
        push_failed(
            claims,
            "VR-ABI",
            "abi",
            "ABI-MODULE-CONTRACT",
            format!(
                "Module {} declares a stable identity and an accepted export table schema version",
                module_id
            ),
            module_location.clone(),
            identity_reasons.join("; "),
        );
    }

    let mut symbol_reasons: Vec<String> = Vec::new();
    let mut function_symbols: BTreeSet<String> = BTreeSet::new();
    if let Some(functions) = module.get("functions").and_then(Value::as_array) {
        for function in functions {
            if let Some(symbol) = str_field(function, "symbol_id") {
                if !function_symbols.insert(symbol.to_string()) {
                    symbol_reasons.push(format!("duplicate function symbol {}", symbol));
                }
            }
        }
    }
    let mut declaration_symbols: BTreeSet<String> = BTreeSet::new();
    if let Some(declarations) = module.get("declarations").and_then(Value::as_array) {
        for declaration in declarations {
            if let Some(symbol) = str_field(declaration, "symbol_id") {
                if !declaration_symbols.insert(symbol.to_string()) {
                    symbol_reasons.push(format!("duplicate declaration symbol {}", symbol));
                }
            }
        }
    }
    for (symbol, function_id) in &module_ctx.functions_by_symbol {
        if !module_ctx.function_infos.contains_key(function_id) {
            symbol_reasons.push(format!(
                "function symbol {} names unknown function {}",
                symbol, function_id
            ));
        }
    }
    if !symbol_reasons.is_empty() {
        failed = true;
        push_failed(
            claims,
            "VR-ABI",
            "abi",
            "ABI-MODULE-CONTRACT",
            format!(
                "Symbol identifiers of module {} are unique and resolve",
                module_id
            ),
            module_location.clone(),
            symbol_reasons.join("; "),
        );
    }

    // Every function has exactly one matching fn declaration and every fn
    // declaration resolves to a function.
    let mut fn_decls: Vec<(&str, &str, &str)> = Vec::new();
    if let Some(declarations) = module.get("declarations").and_then(Value::as_array) {
        for declaration in declarations {
            if str_field(declaration, "kind") == Some("fn") {
                fn_decls.push((
                    str_field(declaration, "function_id").unwrap_or(""),
                    str_field(declaration, "symbol_id").unwrap_or(""),
                    str_field(declaration, "name").unwrap_or(""),
                ));
            }
        }
    }
    let mut declaration_reasons: Vec<String> = Vec::new();
    for (function_id, function) in &module_ctx.function_infos {
        let matches: Vec<&(&str, &str, &str)> = fn_decls
            .iter()
            .filter(|(declared_id, _, _)| *declared_id == function_id)
            .collect();
        if matches.len() != 1 {
            declaration_reasons.push(format!(
                "function {} has {} fn declarations",
                function_id,
                matches.len()
            ));
            continue;
        }
        let (_, declared_symbol, declared_name) = matches[0];
        if Some(*declared_symbol) != function.symbol_id.as_deref() {
            declaration_reasons.push(format!(
                "fn declaration of {} has symbol {} but function has {:?}",
                function_id, declared_symbol, function.symbol_id
            ));
        }
        if Some(*declared_name) != function.display_name.as_deref() {
            declaration_reasons.push(format!(
                "fn declaration of {} has name {} but function display_name is {:?}",
                function_id, declared_name, function.display_name
            ));
        }
    }
    for (function_id, symbol, name) in &fn_decls {
        if !module_ctx.function_infos.contains_key(*function_id) {
            declaration_reasons.push(format!(
                "fn declaration {} (symbol {}, name {}) names unknown function {}",
                symbol, symbol, name, function_id
            ));
        }
    }
    if !declaration_reasons.is_empty() {
        failed = true;
        push_failed(
            claims,
            "VR-ABI",
            "abi",
            "ABI-MODULE-CONTRACT",
            format!(
                "Every function of module {} has exactly one matching fn declaration",
                module_id
            ),
            module_location.clone(),
            declaration_reasons.join("; "),
        );
    }

    if !failed {
        push_proven(
            claims,
            "VR-ABI",
            "abi",
            "ABI-CONTRACT-DISCIPLINE",
            format!(
                "Export table, entry signature, function visibility, capability grants, dispatch targets and module declarations of module {} are mutually consistent",
                module_id
            ),
            module_location,
            format!("$.module"),
            "export table, entry signature, visibility, grants, dispatch targets and declarations are consistent",
        );
    }
}

/// Evaluate the closed semantic obligation rules for a structurally valid TIR document.
pub fn evaluate(document: &Value, tir_hash: Option<&str>) -> ObligationReport {
    let Some(module) = document.get("module") else {
        return finalize(Vec::new(), tir_hash);
    };
    let (ctx, functions) = build_module(module);
    let models: Vec<FnModel> = functions
        .iter()
        .map(|function| build_fn(function))
        .collect();
    let mut claims = Vec::new();
    for model in &models {
        eval_own(model, &mut claims);
        eval_life(model, &ctx, &mut claims);
        eval_rgn(model, &ctx, &mut claims);
        eval_scp(model, &mut claims);
        eval_conc(model, &ctx, &models, &mut claims);
        eval_eff(model, &ctx, &models, &mut claims);
        eval_cap(model, &ctx, &models, &mut claims);
        eval_err(model, &ctx, &mut claims);
        eval_exh(model, &ctx, &mut claims);
    }
    eval_abi(module, &ctx, &models, &mut claims);
    finalize(claims, tir_hash)
}

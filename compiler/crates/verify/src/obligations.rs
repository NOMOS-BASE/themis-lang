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
    if id == "VR-EXH" || id == "VR-ABI" {
        return "unsupported".to_string();
    }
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
    coverage_effects: String,
    coverage_capabilities: String,
    runtime_check_ids: BTreeSet<String>,
    cancel_arg_names: BTreeSet<String>,
    result_type: Option<Value>,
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
    low_level: bool,
    aliasing: String,
    termination: String,
    capabilities: BTreeMap<String, Option<String>>,
    grants: Vec<GrantDecl>,
    relations: BTreeMap<String, Relation>,
    runtime_checks: BTreeMap<String, String>,
    function_effects_by_id: BTreeMap<String, BTreeSet<String>>,
    function_effects_by_symbol: BTreeMap<String, BTreeSet<String>>,
}

struct GrantDecl {
    capability: String,
    boundary: String,
    audit: bool,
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
    let low_level = module
        .get("low_level")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let aliasing = str_field(module, "aliasing").unwrap_or("").to_string();
    let termination = str_field(module, "termination")
        .unwrap_or("abort")
        .to_string();
    let mut capabilities: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut grants = Vec::new();
    if let Some(declarations) = module.get("declarations").and_then(Value::as_array) {
        for decl in declarations {
            match str_field(decl, "kind") {
                Some("capability") => {
                    if let Some(name) = str_field(decl, "name") {
                        capabilities.insert(
                            name.to_string(),
                            str_field(decl, "class").map(str::to_string),
                        );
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
    }
    let ctx = ModuleCtx {
        low_level,
        aliasing,
        termination,
        capabilities,
        grants,
        relations,
        runtime_checks,
        function_effects_by_id,
        function_effects_by_symbol,
    };
    (ctx, functions)
}

fn build_fn<'a>(fval: &'a Value) -> FnModel<'a> {
    let id = str_field(fval, "id").unwrap_or("").to_string();
    let mut value_types: BTreeMap<String, Value> = BTreeMap::new();
    let mut defs: BTreeMap<String, Def> = BTreeMap::new();
    let mut cancel_arg_names = BTreeSet::new();
    if let Some(arguments) = fval.get("arguments").and_then(Value::as_array) {
        for argument in arguments {
            let arg_id = str_field(argument, "id").unwrap_or("").to_string();
            let arg_type = argument.get("type").cloned().unwrap_or(Value::Null);
            let modifier = str_field(argument, "modifier").map(str::to_string);
            if modifier.as_deref() == Some("cancel") {
                if let Some(name) = str_field(argument, "name") {
                    cancel_arg_names.insert(name.to_string());
                }
            }
            if !arg_id.is_empty() {
                value_types.insert(arg_id.clone(), arg_type);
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
    let coverage_effects = if fval
        .get("coverage")
        .and_then(|coverage| coverage.get("effects"))
        .and_then(Value::as_str)
        == Some("incomplete")
        || regions.iter().any(|region| {
            region
                .get("coverage")
                .and_then(|coverage| coverage.get("effects"))
                .and_then(Value::as_str)
                == Some("incomplete")
        }) {
        "incomplete".to_string()
    } else {
        "present".to_string()
    };
    let coverage_capabilities = if fval
        .get("coverage")
        .and_then(|coverage| coverage.get("capabilities"))
        .and_then(Value::as_str)
        == Some("incomplete")
        || regions.iter().any(|region| {
            region
                .get("coverage")
                .and_then(|coverage| coverage.get("capabilities"))
                .and_then(Value::as_str)
                == Some("incomplete")
        }) {
        "incomplete".to_string()
    } else {
        "present".to_string()
    };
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
        coverage_effects,
        coverage_capabilities,
        runtime_check_ids,
        cancel_arg_names,
        result_type,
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

fn eval_rgn(model: &FnModel, module: &ModuleCtx, claims: &mut Vec<Claim>) {
    let unsupported = module.low_level
        || model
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
                "Region behavior of function {} is analyzed without low-level or unsupported constructs",
                model.id
            ),
            function_location(&model.id),
            "module is low_level or function contains unsupported_construct",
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
            "alloc" | "text_slice" | "bytes_slice" | "text_concat" | "bytes_concat" => {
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
            "alloc" | "text_slice" | "bytes_slice" | "text_concat" | "bytes_concat"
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
    let mut seconds_timeout = false;
    for region in &model.regions {
        if str_field(region, "kind") == Some("scope") {
            if region
                .get("timeout")
                .and_then(|timeout| timeout.get("unit"))
                .and_then(Value::as_str)
                == Some("seconds")
            {
                seconds_timeout = true;
            }
        }
    }
    if seconds_timeout {
        push_unknown(
            claims,
            "VR-SCP",
            "scope",
            "SCP-TIMEOUT-UNIT-UNKNOWN",
            format!(
                "Scope timeouts of function {} use the modeled millisecond unit",
                model.id
            ),
            function_location(&model.id),
            "scope timeout unit seconds is outside the modeled millisecond subset",
        );
    }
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
    if !failed && !seconds_timeout {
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

fn eval_conc_happens_before(model: &FnModel, claims: &mut Vec<Claim>, failed: &mut bool) {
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

fn eval_conc(model: &FnModel, claims: &mut Vec<Claim>) {
    if model.instructions.iter().any(|instr| {
        (instr.kind == "call" || instr.kind == "dispatch") && instr.region_kind == "task"
    }) {
        push_unknown(
            claims,
            "VR-CONC",
            "concurrency",
            "CONC-INTERPROCEDURAL-UNKNOWN",
            format!(
                "Concurrency of function {} is analyzed without calls or dispatch inside task regions",
                model.id
            ),
            function_location(&model.id),
            "call or dispatch instruction occurs in a task region",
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
    eval_conc_happens_before(model, claims, &mut failed);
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
    if !failed {
        push_proven(
            claims,
            "VR-CONC",
            "concurrency",
            "CONC-DR-SUBSET",
            format!(
                "Atomic accesses of function {} are on declared atomic places with declared tiers and no non-atomic shared mutable value crosses a task boundary under the declared DRF-SC subset",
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

fn eval_eff(model: &FnModel, module: &ModuleCtx, claims: &mut Vec<Claim>) {
    if model.coverage_effects == "incomplete" {
        push_unknown(
            claims,
            "VR-EFF",
            "effect",
            "EFF-ANALYSIS-INCOMPLETE",
            format!("Effects of function {} are fully analyzed", model.id),
            function_location(&model.id),
            "coverage.effects is incomplete",
        );
        return;
    }
    if model
        .instructions
        .iter()
        .any(|instr| instr.kind == "dispatch")
    {
        push_unknown(
            claims,
            "VR-EFF",
            "effect",
            "EFF-DISPATCH-UNKNOWN",
            format!(
                "Effects of dynamic dispatch in function {} are known",
                model.id
            ),
            function_location(&model.id),
            "dispatch callee effects are unknown",
        );
        return;
    }
    let mut failed = false;
    for instr in &model.instructions {
        if instr.kind == "call" {
            let callee = str_field(instr.value, "callee").unwrap_or("");
            if let Some(effects) = resolve_callee_effects(module, callee) {
                for keyword in effects {
                    if !model.effects.contains(keyword) {
                        failed = true;
                        push_failed(
                            claims,
                            "VR-EFF",
                            "effect",
                            "EFF-OUTSIDE-SET",
                            format!(
                                "Callee {} effect {} is outside the declared effect set of function {}",
                                callee, keyword, model.id
                            ),
                            instr.loc.clone(),
                            format!("callee {} requires effect {} not declared", callee, keyword),
                        );
                    }
                }
            }
        }
        let required: Option<String> = match instr.kind.as_str() {
            "task_spawn" | "task_join" => Some("task_control".to_string()),
            "cancel" | "scope_join" => Some("cancel".to_string()),
            "capability_grant" | "capability_derive" | "capability_revoke" => {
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
    if !failed {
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

fn eval_cap(model: &FnModel, module: &ModuleCtx, claims: &mut Vec<Claim>) {
    if model.coverage_capabilities == "incomplete" {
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
            "coverage.capabilities is incomplete",
        );
        return;
    }
    let mut failed = false;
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
                let allowed = model
                    .defs
                    .get(operand_id)
                    .map(|def| match &def.kind {
                        DefKind::Argument { .. } => true,
                        DefKind::Instruction { kind } => {
                            kind == "capability_grant" || kind == "capability_derive"
                        }
                        DefKind::BlockParam => false,
                    })
                    .unwrap_or(false);
                if !allowed {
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
                            "capability value {} is not defined by an argument, grant or derive",
                            operand_id
                        ),
                    );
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
                    let parent_is_derive = model
                        .defs
                        .get(parent_id)
                        .map(|def| {
                            matches!(
                                &def.kind,
                                DefKind::Instruction { kind } if kind == "capability_derive"
                            )
                        })
                        .unwrap_or(false);
                    if parent_is_derive {
                        let mut parent_rights = BTreeSet::new();
                        if let Some(parent_instr) = model.instruction_by_id(parent_id) {
                            if let Some(items) =
                                parent_instr.value.get("rights").and_then(Value::as_array)
                            {
                                for item in items {
                                    if let Some(right) = item.as_str() {
                                        parent_rights.insert(right.to_string());
                                    }
                                }
                            }
                        }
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
                }
            }
            _ => {}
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
    if !failed {
        push_proven(
            claims,
            "VR-CAP",
            "capability",
            "CAP-DISCIPLINE",
            format!(
                "Capabilities in function {} are granted at declared boundaries, derive only attenuated rights, are not ambient and are consumed linearly",
                model.id
            ),
            function_location(&model.id),
            format!("$.module.functions[{}]", model.id),
            "capabilities are declared, attenuated, non-ambient and consumed once",
        );
    }
}

fn eval_err(model: &FnModel, module: &ModuleCtx, claims: &mut Vec<Claim>) {
    let unsupported = module.low_level
        || model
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
                "Error model of function {} is analyzed without low-level or unsupported constructs",
                model.id
            ),
            function_location(&model.id),
            "module is low_level or function contains unsupported_construct",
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

/// Evaluate the closed semantic obligation rules for a structurally valid TIR document.
pub fn evaluate(document: &Value, tir_hash: Option<&str>) -> ObligationReport {
    let Some(module) = document.get("module") else {
        return finalize(Vec::new(), tir_hash);
    };
    let (ctx, functions) = build_module(module);
    let mut claims = Vec::new();
    for function in functions {
        let model = build_fn(function);
        eval_own(&model, &mut claims);
        eval_life(&model, &ctx, &mut claims);
        eval_rgn(&model, &ctx, &mut claims);
        eval_scp(&model, &mut claims);
        eval_conc(&model, &mut claims);
        eval_eff(&model, &ctx, &mut claims);
        eval_cap(&model, &ctx, &mut claims);
        eval_err(&model, &ctx, &mut claims);
    }
    finalize(claims, tir_hash)
}

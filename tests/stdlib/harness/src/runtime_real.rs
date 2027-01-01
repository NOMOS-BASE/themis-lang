//! Real compiled-module loading for LOAD-02 / LOAD-03 / LOAD-04.
//!
//! The runtime (`themis_runtime::Runtime`) loads either a `themis_vm::Module`
//! or a bytecode container; it has no native-object body. This module builds
//! the VM module from the module's **real compiled TIR** (the document that
//! `themis-lower` produces for the same `std/` source the library object is
//! built from) through the production TIR-to-VM converter of `themis-tir-opt`
//! (`document_to_vm_db10`). Every function body executed by the runtime is
//! therefore the real compiled function body, not a synthetic constant.
//!
//! The converter's executable subset is DB-1.0: `i64`, `bool`, `unit`, `text`,
//! `bytes`, `fn` values and the closed DB-1.0 instruction set. Stdlib
//! functions that use `Result`, records, capability values, atomics, floats or
//! host-bound intrinsics are outside that subset (`Result`/records/atomics have
//! no VM value type; host intrinsics have no VM call instruction and their TIR
//! bodies are `ret 0` placeholders that the LLVM binder rewrites). A
//! `real_binding` descriptor selects real compiled functions on both sides of
//! the generation switch; a fixture without one keeps the recorded scalar
//! projection path of `runtime_load.rs`.

use std::collections::{BTreeMap, BTreeSet};

use themis_runtime::ExportSpec;
use themis_tir::Value as JsonValue;
use themis_tir_opt::eval::document_to_vm_db10;
use themis_tir_opt::function_supported_db10;
use themis_vm::{Module, Value};

use crate::metadata::ModuleMeta;

pub struct RealPlan {
    pub module: Module,
    pub gen1_exports: Vec<ExportSpec>,
    pub gen2_exports: Vec<ExportSpec>,
    pub gen1_args: Vec<Value>,
    pub gen2_args: Vec<Value>,
    pub gen1_function: String,
    pub gen2_function: String,
}

fn scalar_to_vm(value: &JsonValue) -> Result<Value, String> {
    match value {
        JsonValue::Int(number) => Ok(Value::I64(*number)),
        JsonValue::Bool(flag) => Ok(Value::Bool(*flag)),
        JsonValue::String(text) => Ok(Value::Text(text.as_bytes().to_vec())),
        JsonValue::Null => Ok(Value::Unit),
        _ => Err("argument must be an integer, boolean, string or null (unit)".to_string()),
    }
}

fn parse_arguments(entry: &JsonValue, label: &str) -> Result<Vec<Value>, String> {
    match entry.get("arguments") {
        None => Ok(Vec::new()),
        Some(JsonValue::Array(items)) => items
            .iter()
            .map(|item| {
                scalar_to_vm(item).map_err(|error| format!("{}.arguments: {}", label, error))
            })
            .collect(),
        Some(_) => Err(format!("{}.arguments must be an array", label)),
    }
}

fn function_callees(function: &JsonValue) -> Vec<String> {
    let mut callees = Vec::new();
    let Some(regions) = function.get("regions").and_then(JsonValue::as_array) else {
        return callees;
    };
    for region in regions {
        let Some(blocks) = region.get("blocks").and_then(JsonValue::as_array) else {
            continue;
        };
        for block in blocks {
            let Some(instructions) = block.get("instructions").and_then(JsonValue::as_array) else {
                continue;
            };
            for instruction in instructions {
                if instruction.get("kind").and_then(JsonValue::as_str) != Some("call") {
                    continue;
                }
                if let Some(callee) = instruction.get("callee").and_then(JsonValue::as_str) {
                    // TIR call instructions name the callee function id.
                    callees.push(callee.to_string());
                }
            }
        }
    }
    callees
}

#[derive(Clone, Debug)]
enum BoolNode {
    Emitted(String),
    And(Box<BoolNode>, Box<BoolNode>),
    Or(Box<BoolNode>, Box<BoolNode>),
    Compare {
        op: String,
        lhs: String,
        rhs: String,
        kind: String,
    },
}

fn scalar_kind(kind: &str) -> bool {
    matches!(kind, "i64" | "bool" | "unit" | "text" | "bytes" | "fn")
}

fn type_kind(value: &JsonValue) -> Option<&str> {
    value.get("kind").and_then(JsonValue::as_str)
}

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let nibble = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(text.len() / 2);
    for pair in text.as_bytes().chunks(2) {
        out.push((nibble(pair[0])? << 4) | nibble(pair[1])?);
    }
    Some(out)
}

fn const_instruction_value(instruction: &JsonValue, kind: &str) -> Result<Value, String> {
    match kind {
        "i64" => instruction
            .get("value")
            .and_then(JsonValue::as_i64)
            .map(Value::I64)
            .ok_or_else(|| "i64 const is missing an integer value".to_string()),
        "bool" => instruction
            .get("value")
            .and_then(JsonValue::as_bool)
            .map(Value::Bool)
            .ok_or_else(|| "bool const is missing a boolean value".to_string()),
        "text" => instruction
            .get("value")
            .and_then(JsonValue::as_str)
            .map(|text| Value::Text(text.as_bytes().to_vec()))
            .ok_or_else(|| "text const is missing a string value".to_string()),
        "bytes" => instruction
            .get("value")
            .and_then(JsonValue::as_str)
            .and_then(hex_bytes)
            .map(Value::Bytes)
            .ok_or_else(|| "bytes const is missing a hex value".to_string()),
        "unit" => Ok(Value::Unit),
        other => Err(format!(
            "const of type `{}` is outside the VM subset",
            other
        )),
    }
}

/// Lowers one real compiled TIR function that is a straight-line predicate
/// (constants, aliases and boolean/integer binops) into a VM function. The TIR
/// comparison and boolean operators that the VM does not provide (`ne`, `gt`,
/// `ge`, `le`, `and`, `or`) are compiled into `cond_br` control flow over the
/// VM's `eq`/`lt`/`bytes_eq` instructions. Any other shape is rejected, so the
/// function stays outside the executable subset.
fn lower_predicate(function: &JsonValue) -> Result<themis_vm::Function, String> {
    let id = function
        .get("id")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "function id missing".to_string())?
        .to_string();
    let name = function
        .get("display_name")
        .and_then(JsonValue::as_str)
        .unwrap_or(&id)
        .to_string();
    let entry_block = function
        .get("entry_block")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "entry block missing".to_string())?
        .to_string();
    let signature = function
        .get("signature")
        .ok_or_else(|| "signature missing".to_string())?;
    let result_kind = signature
        .get("result")
        .and_then(type_kind)
        .ok_or_else(|| "result type missing".to_string())?;
    if !matches!(result_kind, "i64" | "bool") {
        return Err(format!(
            "predicate lowering only covers i64 and bool results, got `{}`",
            result_kind
        ));
    }
    let regions = function
        .get("regions")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "regions missing".to_string())?;
    if regions.len() != 1
        || regions[0].get("kind").and_then(JsonValue::as_str) != Some("function_body")
    {
        return Err("only a single function_body region is lowerable".to_string());
    }
    let blocks = regions[0]
        .get("blocks")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "blocks missing".to_string())?;
    if blocks.len() != 1 {
        return Err("only a single-block predicate is lowerable".to_string());
    }
    let block = &blocks[0];
    if block.get("id").and_then(JsonValue::as_str) != Some(entry_block.as_str()) {
        return Err("single block must be the entry block".to_string());
    }
    if block
        .get("params")
        .and_then(JsonValue::as_array)
        .is_some_and(|params| !params.is_empty())
    {
        return Err("block parameters are not lowerable".to_string());
    }

    let arguments = function
        .get("arguments")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "arguments missing".to_string())?;
    let signature_params = signature
        .get("params")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "signature params missing".to_string())?;
    let mut params = Vec::with_capacity(arguments.len());
    let mut kinds: BTreeMap<String, String> = BTreeMap::new();
    for (argument, signature_param) in arguments.iter().zip(signature_params.iter()) {
        let param_id = argument
            .get("id")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| "parameter id missing".to_string())?
            .to_string();
        let kind = signature_param
            .as_object()
            .and_then(|_| type_kind(signature_param))
            .ok_or_else(|| "parameter type missing".to_string())?;
        if !scalar_kind(kind) {
            return Err(format!(
                "parameter type `{}` is outside the VM subset",
                kind
            ));
        }
        params.push(themis_vm::Param {
            id: param_id.clone(),
            ty: vm_type(kind)?,
        });
        kinds.insert(param_id, kind.to_string());
    }
    if params.len() != signature_params.len() {
        return Err("argument and signature parameter counts differ".to_string());
    }

    let mut instructions: Vec<themis_vm::Instr> = Vec::new();
    let mut emitted: BTreeSet<String> = BTreeSet::new();
    let mut emitted_bool: BTreeSet<String> = BTreeSet::new();
    let mut nodes: BTreeMap<String, BoolNode> = BTreeMap::new();
    let temp_counter: usize = 0;

    for instruction in block
        .get("instructions")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "instructions missing".to_string())?
    {
        let kind = instruction
            .get("kind")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| "instruction kind missing".to_string())?;
        let instr_id = instruction
            .get("id")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| "instruction id missing".to_string())?
            .to_string();
        match kind {
            "const" => {
                let value_kind = instruction
                    .get("type")
                    .and_then(type_kind)
                    .ok_or_else(|| "const type missing".to_string())?;
                let value = const_instruction_value(instruction, value_kind)?;
                instructions.push(themis_vm::Instr::Const {
                    id: instr_id.clone(),
                    value,
                });
                emitted.insert(instr_id.clone());
                if value_kind == "bool" {
                    emitted_bool.insert(instr_id.clone());
                }
                kinds.insert(instr_id, value_kind.to_string());
            }
            "let" => {
                let source = instruction
                    .get("value")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| "let value missing".to_string())?
                    .to_string();
                let kind = kinds
                    .get(&source)
                    .cloned()
                    .ok_or_else(|| "let source type unknown".to_string())?;
                instructions.push(themis_vm::Instr::Let {
                    id: instr_id.clone(),
                    value: source.clone(),
                });
                emitted.insert(instr_id.clone());
                if emitted_bool.contains(&source) {
                    emitted_bool.insert(instr_id.clone());
                }
                kinds.insert(instr_id, kind);
            }
            "binop" => {
                let op = instruction
                    .get("op")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| "binop op missing".to_string())?;
                let operands = instruction
                    .get("operands")
                    .and_then(JsonValue::as_array)
                    .ok_or_else(|| "binop operands missing".to_string())?;
                if operands.len() != 2 {
                    return Err("binop must have two operands".to_string());
                }
                let lhs = operands[0]
                    .as_str()
                    .ok_or_else(|| "binop operand must be a value id".to_string())?
                    .to_string();
                let rhs = operands[1]
                    .as_str()
                    .ok_or_else(|| "binop operand must be a value id".to_string())?
                    .to_string();
                let lhs_kind = kinds
                    .get(&lhs)
                    .cloned()
                    .ok_or_else(|| format!("operand `{}` has no known type", lhs))?;
                let rhs_kind = kinds
                    .get(&rhs)
                    .cloned()
                    .ok_or_else(|| format!("operand `{}` has no known type", rhs))?;
                match op {
                    "add" | "sub" | "mul" => {
                        if lhs_kind != "i64" || rhs_kind != "i64" {
                            return Err("arithmetic binop requires i64 operands".to_string());
                        }
                        let vm_op = match op {
                            "add" => themis_vm::BinOp::Add,
                            "sub" => themis_vm::BinOp::Sub,
                            _ => themis_vm::BinOp::Mul,
                        };
                        instructions.push(themis_vm::Instr::BinOp {
                            id: instr_id.clone(),
                            op: vm_op,
                            operands: [lhs, rhs],
                        });
                        emitted.insert(instr_id.clone());
                        kinds.insert(instr_id, "i64".to_string());
                    }
                    "eq" | "lt" if lhs_kind == "i64" && rhs_kind == "i64" => {
                        let vm_op = if op == "eq" {
                            themis_vm::BinOp::Eq
                        } else {
                            themis_vm::BinOp::Lt
                        };
                        instructions.push(themis_vm::Instr::BinOp {
                            id: instr_id.clone(),
                            op: vm_op,
                            operands: [lhs, rhs],
                        });
                        emitted.insert(instr_id.clone());
                        emitted_bool.insert(instr_id.clone());
                        kinds.insert(instr_id, "bool".to_string());
                    }
                    "and" | "or" => {
                        let lhs_node = bool_node(&lhs, &nodes, &emitted_bool)?;
                        let rhs_node = bool_node(&rhs, &nodes, &emitted_bool)?;
                        let node = if op == "and" {
                            BoolNode::And(Box::new(lhs_node), Box::new(rhs_node))
                        } else {
                            BoolNode::Or(Box::new(lhs_node), Box::new(rhs_node))
                        };
                        nodes.insert(instr_id.clone(), node);
                        kinds.insert(instr_id, "bool".to_string());
                    }
                    "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
                        if lhs_kind != rhs_kind {
                            return Err("comparison operands have different types".to_string());
                        }
                        nodes.insert(
                            instr_id.clone(),
                            BoolNode::Compare {
                                op: op.to_string(),
                                lhs,
                                rhs,
                                kind: lhs_kind,
                            },
                        );
                        kinds.insert(instr_id, "bool".to_string());
                    }
                    other => {
                        return Err(format!("binop `{}` is outside the predicate subset", other));
                    }
                }
            }
            other => {
                return Err(format!(
                    "instruction kind `{}` is outside the predicate subset",
                    other
                ));
            }
        }
    }

    let terminator = block
        .get("terminator")
        .ok_or_else(|| "terminator missing".to_string())?;
    if terminator.get("kind").and_then(JsonValue::as_str) != Some("return") {
        return Err("predicate must end in return".to_string());
    }
    let returned = terminator
        .get("value")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "return value missing".to_string())?
        .to_string();

    if result_kind == "i64" {
        if !emitted.contains(&returned) || kinds.get(&returned).map(String::as_str) != Some("i64") {
            return Err("i64 predicate must return an emitted i64 value".to_string());
        }
        return Ok(themis_vm::Function {
            id,
            name,
            params,
            result: themis_vm::ValueType::I64,
            entry_block: entry_block.clone(),
            blocks: vec![themis_vm::Block {
                id: entry_block,
                instructions,
                terminator: themis_vm::Terminator::Return(returned),
            }],
        });
    }

    // Boolean result: a directly emitted bool can be returned straight away.
    if emitted_bool.contains(&returned) {
        return Ok(themis_vm::Function {
            id,
            name,
            params,
            result: themis_vm::ValueType::Bool,
            entry_block: entry_block.clone(),
            blocks: vec![themis_vm::Block {
                id: entry_block,
                instructions,
                terminator: themis_vm::Terminator::Return(returned),
            }],
        });
    }
    let root = bool_node(&returned, &nodes, &emitted_bool)?;
    let lowerer = PredicateCfg {
        function_id: id.clone(),
        blocks: vec![themis_vm::Block {
            id: entry_block.clone(),
            instructions,
            terminator: themis_vm::Terminator::Return(String::new()),
        }],
        next_block: 0,
        next_temp: temp_counter,
    };
    let (blocks, terminator) = lowerer.emit_decision(root, entry_block.clone())?;
    let mut output_blocks = blocks;
    output_blocks[0].terminator = terminator;
    Ok(themis_vm::Function {
        id,
        name,
        params,
        result: themis_vm::ValueType::Bool,
        entry_block,
        blocks: output_blocks,
    })
}

fn vm_type(kind: &str) -> Result<themis_vm::ValueType, String> {
    match kind {
        "i64" => Ok(themis_vm::ValueType::I64),
        "bool" => Ok(themis_vm::ValueType::Bool),
        "unit" => Ok(themis_vm::ValueType::Unit),
        "text" => Ok(themis_vm::ValueType::Text),
        "bytes" => Ok(themis_vm::ValueType::Bytes),
        "fn" => Ok(themis_vm::ValueType::Fn),
        other => Err(format!("type `{}` is outside the VM subset", other)),
    }
}

fn bool_node(
    id: &str,
    nodes: &BTreeMap<String, BoolNode>,
    emitted_bool: &BTreeSet<String>,
) -> Result<BoolNode, String> {
    if let Some(node) = nodes.get(id) {
        return Ok(node.clone());
    }
    if emitted_bool.contains(id) {
        return Ok(BoolNode::Emitted(id.to_string()));
    }
    Err(format!(
        "boolean value `{}` has no predicate expression",
        id
    ))
}

struct PredicateCfg {
    function_id: String,
    blocks: Vec<themis_vm::Block>,
    next_block: usize,
    next_temp: usize,
}

impl PredicateCfg {
    fn fresh_block(&mut self) -> String {
        let id = format!("__pred_{}_b{}", self.function_id, self.next_block);
        self.next_block += 1;
        self.blocks.push(themis_vm::Block {
            id: id.clone(),
            instructions: Vec::new(),
            terminator: themis_vm::Terminator::Return(String::new()),
        });
        id
    }

    fn fresh_temp(&mut self, label: &str) -> String {
        let id = format!("__pred_{}_{}_{}", self.function_id, label, self.next_temp);
        self.next_temp += 1;
        id
    }

    fn position(&self, block: &str) -> Result<usize, String> {
        self.blocks
            .iter()
            .position(|candidate| candidate.id == block)
            .ok_or_else(|| format!("predicate block `{}` is missing", block))
    }

    fn push_instr(&mut self, block: &str, instruction: themis_vm::Instr) -> Result<(), String> {
        let index = self.position(block)?;
        self.blocks[index].instructions.push(instruction);
        Ok(())
    }

    fn set_terminator(
        &mut self,
        block: &str,
        terminator: themis_vm::Terminator,
    ) -> Result<(), String> {
        let index = self.position(block)?;
        self.blocks[index].terminator = terminator;
        Ok(())
    }

    fn emit_decision(
        mut self,
        root: BoolNode,
        entry: String,
    ) -> Result<(Vec<themis_vm::Block>, themis_vm::Terminator), String> {
        let true_block = self.fresh_block();
        let false_block = self.fresh_block();
        let true_id = self.fresh_temp("true");
        let false_id = self.fresh_temp("false");
        self.push_instr(
            &true_block,
            themis_vm::Instr::Const {
                id: true_id.clone(),
                value: Value::Bool(true),
            },
        )?;
        self.set_terminator(&true_block, themis_vm::Terminator::Return(true_id))?;
        self.push_instr(
            &false_block,
            themis_vm::Instr::Const {
                id: false_id.clone(),
                value: Value::Bool(false),
            },
        )?;
        self.set_terminator(&false_block, themis_vm::Terminator::Return(false_id))?;

        let entry_terminator = self.compile_into(&entry, &root, &true_block, &false_block)?;
        Ok((self.blocks, entry_terminator))
    }

    fn compile_into(
        &mut self,
        block: &str,
        node: &BoolNode,
        t_label: &str,
        f_label: &str,
    ) -> Result<themis_vm::Terminator, String> {
        match node {
            BoolNode::Emitted(cond) => Ok(themis_vm::Terminator::CondBr {
                cond: cond.clone(),
                then_block: t_label.to_string(),
                else_block: f_label.to_string(),
            }),
            BoolNode::And(lhs, rhs) => {
                let mid = self.fresh_block();
                let lhs_term = self.compile_into(block, lhs, &mid, f_label)?;
                let rhs_term = self.compile_into(&mid, rhs, t_label, f_label)?;
                self.set_terminator(&mid, rhs_term)?;
                Ok(lhs_term)
            }
            BoolNode::Or(lhs, rhs) => {
                let mid = self.fresh_block();
                let lhs_term = self.compile_into(block, lhs, t_label, &mid)?;
                let rhs_term = self.compile_into(&mid, rhs, t_label, f_label)?;
                self.set_terminator(&mid, rhs_term)?;
                Ok(lhs_term)
            }
            BoolNode::Compare { op, lhs, rhs, kind } => {
                self.compare_terminator(block, op, lhs, rhs, kind, t_label, f_label)
            }
        }
    }

    fn compare_terminator(
        &mut self,
        block: &str,
        op: &str,
        lhs: &str,
        rhs: &str,
        kind: &str,
        t_label: &str,
        f_label: &str,
    ) -> Result<themis_vm::Terminator, String> {
        match kind {
            "i64" => {
                let lt = |cfg: &mut PredicateCfg,
                          target: &str,
                          left: &str,
                          right: &str|
                 -> Result<String, String> {
                    let temp = cfg.fresh_temp("lt");
                    cfg.push_instr(
                        target,
                        themis_vm::Instr::BinOp {
                            id: temp.clone(),
                            op: themis_vm::BinOp::Lt,
                            operands: [left.to_string(), right.to_string()],
                        },
                    )?;
                    Ok(temp)
                };
                match op {
                    "eq" => {
                        let temp = self.fresh_temp("eq");
                        self.push_instr(
                            block,
                            themis_vm::Instr::BinOp {
                                id: temp.clone(),
                                op: themis_vm::BinOp::Eq,
                                operands: [lhs.to_string(), rhs.to_string()],
                            },
                        )?;
                        Ok(themis_vm::Terminator::CondBr {
                            cond: temp,
                            then_block: t_label.to_string(),
                            else_block: f_label.to_string(),
                        })
                    }
                    "lt" => {
                        let temp = lt(self, block, lhs, rhs)?;
                        Ok(themis_vm::Terminator::CondBr {
                            cond: temp,
                            then_block: t_label.to_string(),
                            else_block: f_label.to_string(),
                        })
                    }
                    "gt" => {
                        let temp = lt(self, block, rhs, lhs)?;
                        Ok(themis_vm::Terminator::CondBr {
                            cond: temp,
                            then_block: t_label.to_string(),
                            else_block: f_label.to_string(),
                        })
                    }
                    "ge" => {
                        let temp = lt(self, block, lhs, rhs)?;
                        Ok(themis_vm::Terminator::CondBr {
                            cond: temp,
                            then_block: f_label.to_string(),
                            else_block: t_label.to_string(),
                        })
                    }
                    "le" => {
                        let temp = lt(self, block, rhs, lhs)?;
                        Ok(themis_vm::Terminator::CondBr {
                            cond: temp,
                            then_block: f_label.to_string(),
                            else_block: t_label.to_string(),
                        })
                    }
                    "ne" => {
                        let mid = self.fresh_block();
                        let first = lt(self, block, lhs, rhs)?;
                        let mid_second = lt(self, &mid, rhs, lhs)?;
                        let mid_term = themis_vm::Terminator::CondBr {
                            cond: mid_second,
                            then_block: t_label.to_string(),
                            else_block: f_label.to_string(),
                        };
                        self.set_terminator(&mid, mid_term)?;
                        Ok(themis_vm::Terminator::CondBr {
                            cond: first,
                            then_block: t_label.to_string(),
                            else_block: mid,
                        })
                    }
                    other => Err(format!("i64 comparison `{}` is not lowerable", other)),
                }
            }
            "text" | "bytes" | "bool" => {
                if op != "eq" && op != "ne" {
                    return Err(format!(
                        "{} comparison `{}` is not lowerable in the predicate subset",
                        kind, op
                    ));
                }
                if kind == "bool" {
                    let (true_branch, false_branch) = if op == "eq" {
                        (t_label.to_string(), f_label.to_string())
                    } else {
                        (f_label.to_string(), t_label.to_string())
                    };
                    let mid_true = self.fresh_block();
                    let mid_false = self.fresh_block();
                    let lhs_id = self.fresh_temp("bl");
                    self.push_instr(
                        block,
                        themis_vm::Instr::Let {
                            id: lhs_id.clone(),
                            value: lhs.to_string(),
                        },
                    )?;
                    let rhs_true = self.fresh_temp("bt");
                    self.push_instr(
                        &mid_true,
                        themis_vm::Instr::Let {
                            id: rhs_true.clone(),
                            value: rhs.to_string(),
                        },
                    )?;
                    let rhs_false = self.fresh_temp("bf");
                    self.push_instr(
                        &mid_false,
                        themis_vm::Instr::Let {
                            id: rhs_false.clone(),
                            value: rhs.to_string(),
                        },
                    )?;
                    self.set_terminator(
                        &mid_true,
                        themis_vm::Terminator::CondBr {
                            cond: rhs_true,
                            then_block: true_branch.clone(),
                            else_block: false_branch.clone(),
                        },
                    )?;
                    self.set_terminator(
                        &mid_false,
                        themis_vm::Terminator::CondBr {
                            cond: rhs_false,
                            then_block: false_branch,
                            else_block: true_branch,
                        },
                    )?;
                    return Ok(themis_vm::Terminator::CondBr {
                        cond: lhs_id,
                        then_block: mid_true,
                        else_block: mid_false,
                    });
                }
                let (lhs_id, rhs_id) = if kind == "text" {
                    let left = self.fresh_temp("tb_l");
                    let right = self.fresh_temp("tb_r");
                    self.push_instr(
                        block,
                        themis_vm::Instr::BytesFromText {
                            id: left.clone(),
                            text: lhs.to_string(),
                        },
                    )?;
                    self.push_instr(
                        block,
                        themis_vm::Instr::BytesFromText {
                            id: right.clone(),
                            text: rhs.to_string(),
                        },
                    )?;
                    (left, right)
                } else {
                    (lhs.to_string(), rhs.to_string())
                };
                let result = self.fresh_temp("beq");
                self.push_instr(
                    block,
                    themis_vm::Instr::BytesEq {
                        id: result.clone(),
                        op: if op == "eq" {
                            themis_vm::BytesEqOp::Eq
                        } else {
                            themis_vm::BytesEqOp::Ne
                        },
                        operands: [lhs_id, rhs_id],
                    },
                )?;
                Ok(themis_vm::Terminator::CondBr {
                    cond: result,
                    then_block: t_label.to_string(),
                    else_block: f_label.to_string(),
                })
            }
            other => Err(format!("comparison kind `{}` is not lowerable", other)),
        }
    }
}

/// Builds a VM module from the real compiled TIR. Executable functions are the
/// production DB-1.0 subset plus single-block predicates lowered to VM control
/// flow by `lower_predicate`; all other functions stay outside the VM subset.
/// Returns the VM module and the display-name to function-id map.
fn build_real_module(
    tir: &JsonValue,
    wanted: &[String],
) -> Result<(Module, BTreeMap<String, String>), String> {
    let module = tir
        .get("module")
        .ok_or_else(|| "compiled TIR document has no module object".to_string())?;
    let functions = module
        .get("functions")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "compiled TIR module has no functions array".to_string())?;
    let mut by_id: BTreeMap<String, &JsonValue> = BTreeMap::new();
    let mut display_to_id: BTreeMap<String, String> = BTreeMap::new();
    for function in functions {
        let Some(id) = function.get("id").and_then(JsonValue::as_str) else {
            continue;
        };
        by_id.insert(id.to_string(), function);
        if let Some(display) = function.get("display_name").and_then(JsonValue::as_str) {
            display_to_id.insert(display.to_string(), id.to_string());
        }
    }

    // Production DB-1.0 admission plus the harness predicate lowering.
    let mut db_supported: BTreeSet<String> = by_id
        .iter()
        .filter(|(_, function)| function_supported_db10(function, &by_id))
        .map(|(id, _)| id.clone())
        .collect();
    let mut predicate_supported: BTreeSet<String> = BTreeSet::new();
    for (id, function) in &by_id {
        if db_supported.contains(id) {
            continue;
        }
        if lower_predicate(function).is_ok() {
            predicate_supported.insert(id.clone());
        }
    }
    let mut executable: BTreeSet<String> =
        db_supported.union(&predicate_supported).cloned().collect();
    loop {
        let mut removed = Vec::new();
        for id in &executable {
            let Some(function) = by_id.get(id) else {
                removed.push(id.clone());
                continue;
            };
            if function_callees(function)
                .iter()
                .any(|callee| !executable.contains(callee))
            {
                removed.push(id.clone());
            }
        }
        if removed.is_empty() {
            break;
        }
        for id in removed {
            executable.remove(&id);
            db_supported.remove(&id);
            predicate_supported.remove(&id);
        }
    }

    let mut selected: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<String> = Vec::new();
    for name in wanted {
        let id = display_to_id.get(name).ok_or_else(|| {
            format!(
                "real binding function `{}` is not present in the compiled TIR of `{}`",
                name,
                module
                    .get("module_id")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("?")
            )
        })?;
        if !executable.contains(id) {
            return Err(format!(
                "real binding function `{}` (function id `{}`) is outside the VM executable subset of the compiled TIR",
                name, id
            ));
        }
        stack.push(id.clone());
    }
    while let Some(id) = stack.pop() {
        if !selected.insert(id.clone()) {
            continue;
        }
        if let Some(function) = by_id.get(&id) {
            for callee in function_callees(function) {
                if !selected.contains(&callee) {
                    stack.push(callee);
                }
            }
        }
    }
    if selected.is_empty() {
        return Err("no executable function selected from the compiled TIR".to_string());
    }

    let mut vm_functions: BTreeMap<String, themis_vm::Function> = BTreeMap::new();
    let db_selected: BTreeSet<String> = selected
        .iter()
        .filter(|id| db_supported.contains(*id))
        .cloned()
        .collect();
    if !db_selected.is_empty() {
        let db_functions: Vec<JsonValue> = functions
            .iter()
            .filter(|function| {
                function
                    .get("id")
                    .and_then(JsonValue::as_str)
                    .is_some_and(|id| db_selected.contains(id))
            })
            .cloned()
            .collect();
        let mut module_map = module
            .as_object()
            .ok_or_else(|| "compiled TIR module is not an object".to_string())?
            .clone();
        module_map.insert("functions".to_string(), JsonValue::Array(db_functions));
        if let Some(declarations) = module.get("declarations").and_then(JsonValue::as_array) {
            let kept: Vec<JsonValue> = declarations
                .iter()
                .filter(|declaration| {
                    declaration
                        .get("function_id")
                        .and_then(JsonValue::as_str)
                        .is_some_and(|id| db_selected.contains(id))
                })
                .cloned()
                .collect();
            module_map.insert("declarations".to_string(), JsonValue::Array(kept));
        }
        // Runtime check records are verifier metadata; the VM does not
        // interpret them. Function bodies stay exactly as compiled.
        module_map.insert("runtime_checks".to_string(), JsonValue::Array(Vec::new()));
        let mut document_map = tir
            .as_object()
            .ok_or_else(|| "compiled TIR document is not an object".to_string())?
            .clone();
        document_map.insert("module".to_string(), JsonValue::Object(module_map));
        let executable =
            document_to_vm_db10(&JsonValue::Object(document_map)).map_err(|error| {
                format!(
                    "TIR-to-VM conversion rejected the real compiled module: {}",
                    error
                )
            })?;
        for function in executable.module.functions {
            vm_functions.insert(function.id.clone(), function);
        }
    }
    for id in &predicate_supported {
        if !selected.contains(id) {
            continue;
        }
        let function = lower_predicate(by_id[id])?;
        vm_functions.insert(id.clone(), function);
    }
    let mut ordered: Vec<themis_vm::Function> = Vec::new();
    for function in functions {
        if let Some(id) = function.get("id").and_then(JsonValue::as_str) {
            if let Some(vm_function) = vm_functions.remove(id) {
                ordered.push(vm_function);
            }
        }
    }
    if ordered.len() != selected.len() {
        return Err(format!(
            "VM module function count {} does not match the selected real function count {}",
            ordered.len(),
            selected.len()
        ));
    }
    let module_id = module
        .get("module_id")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "compiled TIR module has no module_id".to_string())?
        .to_string();
    Ok((
        Module {
            module_id,
            functions: ordered,
        },
        display_to_id,
    ))
}

fn build_exports(
    meta: &ModuleMeta,
    module: &Module,
    display_to_id: &BTreeMap<String, String>,
    fixture_export: &str,
    fixture_function: &str,
) -> Vec<ExportSpec> {
    let mut functions: BTreeMap<String, String> = BTreeMap::new();
    for export in meta.exports.iter().filter(|export| export.kind == "fn") {
        if let Some(function_id) = display_to_id.get(&export.export_name) {
            if module.function(function_id).is_some() {
                functions.insert(export.export_name.clone(), function_id.clone());
            }
        }
    }
    // The fixture export name is bound to the selected real compiled function
    // of this generation. For the modules whose real exported function is
    // inside DB-1.0 this is the real export binding; for the rich-typed
    // modules it is the documented export-table projection over real compiled
    // module functions.
    functions.insert(fixture_export.to_string(), fixture_function.to_string());
    functions
        .into_iter()
        .map(|(name, function)| ExportSpec { name, function })
        .collect()
}

fn binding_pair(expected: &JsonValue, label: &str) -> Result<(String, Vec<Value>), String> {
    let entry = expected
        .get("real_binding")
        .and_then(|binding| binding.get(label))
        .ok_or_else(|| format!("real_binding.{} missing", label))?;
    let function = entry
        .get("function")
        .and_then(JsonValue::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("real_binding.{}.function must be a non-empty string", label))?
        .to_string();
    let arguments = parse_arguments(entry, &format!("real_binding.{}", label))?;
    Ok((function, arguments))
}

/// Builds the real compiled-module plan for a descriptor that carries a
/// `real_binding`. Returns `Ok(None)` when the descriptor has no real binding
/// (the recorded scalar projection path applies), and `Err` when a binding is
/// present but cannot be honoured (a real failure, never silently projected).
pub fn build_plan(
    meta: &ModuleMeta,
    tir: &JsonValue,
    expected: &JsonValue,
    fixture_export: &str,
) -> Result<Option<RealPlan>, String> {
    if expected.get("real_binding").is_none() {
        return Ok(None);
    }
    let (gen1_function, gen1_args) = binding_pair(expected, "gen1")?;
    let (gen2_function, gen2_args) = binding_pair(expected, "gen2")?;
    if gen1_function == gen2_function {
        return Err(
            "real_binding must select different compiled functions for generation 1 and generation 2"
                .to_string(),
        );
    }
    let wanted = vec![gen1_function.clone(), gen2_function.clone()];
    let (module, display_to_id) = build_real_module(tir, &wanted)?;
    let id1 = display_to_id.get(&gen1_function).cloned().ok_or_else(|| {
        format!(
            "real binding function `{}` has no function id",
            gen1_function
        )
    })?;
    let id2 = display_to_id.get(&gen2_function).cloned().ok_or_else(|| {
        format!(
            "real binding function `{}` has no function id",
            gen2_function
        )
    })?;
    if module.function(&id1).is_none() || module.function(&id2).is_none() {
        return Err("selected real compiled functions are absent from the VM module".to_string());
    }
    let gen1_exports = build_exports(meta, &module, &display_to_id, fixture_export, &id1);
    let gen2_exports = build_exports(meta, &module, &display_to_id, fixture_export, &id2);
    Ok(Some(RealPlan {
        module,
        gen1_exports,
        gen2_exports,
        gen1_args,
        gen2_args,
        gen1_function,
        gen2_function,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use themis_vm::eval;
    use themis_vm::Value as VmValue;

    fn tracked_tir(text: &str) -> JsonValue {
        themis_tir::parse_json_strict(text.as_bytes()).expect("tracked TIR parses")
    }

    #[test]
    fn real_integer_comparison_functions_execute_from_compiled_tir() {
        let document = tracked_tir(include_str!(
            "../../modules/std.core.types/reloadable/load_05/gen1.tir.json"
        ));
        let (module, names) =
            build_real_module(&document, &["int_eq".to_string(), "int_lt".to_string()])
                .expect("int_eq and int_lt are real compiled DB-1.0 functions");
        let eq = &names["int_eq"];
        let lt = &names["int_lt"];
        assert_eq!(
            eval(&module, eq, &[VmValue::I64(1), VmValue::I64(1)]),
            Ok(VmValue::Bool(true))
        );
        assert_eq!(
            eval(&module, lt, &[VmValue::I64(1), VmValue::I64(1)]),
            Ok(VmValue::Bool(false))
        );
        assert_eq!(
            eval(&module, lt, &[VmValue::I64(1), VmValue::I64(2)]),
            Ok(VmValue::Bool(true))
        );
    }

    #[test]
    fn real_predicate_functions_are_lowered_from_compiled_tir() {
        let document = tracked_tir(include_str!(
            "../../modules/std.agent.policy/reloadable/load_05/gen1.tir.json"
        ));
        let (module, names) = build_real_module(
            &document,
            &[
                "policy_audit_required".to_string(),
                "policy_class_ok".to_string(),
                "policy_audit_ok".to_string(),
            ],
        )
        .expect("predicate helpers are real compiled functions within the lowered subset");
        let required = &names["policy_audit_required"];
        let class_ok = &names["policy_class_ok"];
        let audit_ok = &names["policy_audit_ok"];
        assert_eq!(
            eval(&module, required, &[VmValue::I64(3)]),
            Ok(VmValue::Bool(true))
        );
        assert_eq!(
            eval(&module, required, &[VmValue::I64(2)]),
            Ok(VmValue::Bool(false))
        );
        assert_eq!(
            eval(&module, class_ok, &[VmValue::I64(2)]),
            Ok(VmValue::Bool(true))
        );
        assert_eq!(
            eval(&module, audit_ok, &[VmValue::I64(2)]),
            Ok(VmValue::Bool(false))
        );
        assert_eq!(
            eval(&module, audit_ok, &[VmValue::I64(1)]),
            Ok(VmValue::Bool(true))
        );
    }

    #[test]
    fn real_predicate_lowering_handles_text_inequality() {
        let document = tracked_tir(include_str!(
            "../../modules/std.log.trace/reloadable/load_05/gen1.tir.json"
        ));
        let (module, names) = build_real_module(&document, &["field_name_valid".to_string()])
            .expect("field_name_valid is lowerable through text bytes equality");
        let function = &names["field_name_valid"];
        assert_eq!(
            eval(&module, function, &[VmValue::Text(b"field".to_vec())]),
            Ok(VmValue::Bool(true))
        );
        assert_eq!(
            eval(&module, function, &[VmValue::Text(Vec::new())]),
            Ok(VmValue::Bool(false))
        );
    }

    #[test]
    fn real_module_rejects_rich_typed_export() {
        let document = tracked_tir(include_str!(
            "../../modules/std.core.types/reloadable/load_05/gen1.tir.json"
        ));
        let error = build_real_module(&document, &["int_to_bool".to_string()])
            .expect_err("a Result-returning function is outside the VM subset");
        assert!(
            error.contains("outside the VM executable subset"),
            "unexpected error: {}",
            error
        );
    }
}

use std::collections::BTreeMap;

use themis_tir::Value;
use themis_vm as vm;

use crate::pass::{function_supported, module_outside_db01};

pub struct Executable {
    pub module: vm::Module,
    pub entry_function: String,
}

fn value_type(type_value: &Value) -> Option<vm::ValueType> {
    match type_value.get("kind").and_then(Value::as_str) {
        Some("i64") => Some(vm::ValueType::I64),
        Some("bool") => Some(vm::ValueType::Bool),
        Some("unit") => Some(vm::ValueType::Unit),
        _ => None,
    }
}

fn const_value(instruction: &Value) -> Result<vm::Value, String> {
    let type_kind = instruction
        .get("type")
        .and_then(|value| value.get("kind"))
        .and_then(Value::as_str);
    match type_kind {
        Some("i64") => instruction
            .get("value")
            .and_then(Value::as_i64)
            .map(vm::Value::I64)
            .ok_or_else(|| "unsupported".to_string()),
        Some("bool") => instruction
            .get("value")
            .and_then(Value::as_bool)
            .map(vm::Value::Bool)
            .ok_or_else(|| "unsupported".to_string()),
        Some("unit") => Ok(vm::Value::Unit),
        _ => Err("unsupported".to_string()),
    }
}

fn convert_instruction(instruction: &Value) -> Result<vm::Instr, String> {
    let kind = instruction
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "unsupported".to_string())?;
    let id = instruction
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "unsupported".to_string())?
        .to_string();
    match kind {
        "const" => Ok(vm::Instr::Const {
            id,
            value: const_value(instruction)?,
        }),
        "let" => {
            let value = instruction
                .get("value")
                .and_then(Value::as_str)
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            Ok(vm::Instr::Let { id, value })
        }
        "binop" => {
            let op = match instruction.get("op").and_then(Value::as_str) {
                Some("add") => vm::BinOp::Add,
                Some("sub") => vm::BinOp::Sub,
                Some("mul") => vm::BinOp::Mul,
                Some("eq") => vm::BinOp::Eq,
                Some("lt") => vm::BinOp::Lt,
                _ => return Err("unsupported".to_string()),
            };
            let operands = instruction
                .get("operands")
                .and_then(Value::as_array)
                .ok_or_else(|| "unsupported".to_string())?;
            if operands.len() != 2 {
                return Err("unsupported".to_string());
            }
            let left = operands[0]
                .as_str()
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            let right = operands[1]
                .as_str()
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            Ok(vm::Instr::BinOp {
                id,
                op,
                operands: [left, right],
            })
        }
        "call" => {
            let callee = instruction
                .get("callee")
                .and_then(Value::as_str)
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            let arguments = instruction
                .get("arguments")
                .and_then(Value::as_array)
                .ok_or_else(|| "unsupported".to_string())?
                .iter()
                .map(|argument| {
                    argument
                        .as_str()
                        .map(|text| text.to_string())
                        .ok_or_else(|| "unsupported".to_string())
                })
                .collect::<Result<Vec<String>, String>>()?;
            Ok(vm::Instr::Call {
                id,
                callee,
                arguments,
            })
        }
        _ => Err("unsupported".to_string()),
    }
}

fn convert_terminator(terminator: &Value) -> Result<vm::Terminator, String> {
    match terminator.get("kind").and_then(Value::as_str) {
        Some("return") => {
            let value = terminator
                .get("value")
                .and_then(Value::as_str)
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            Ok(vm::Terminator::Return(value))
        }
        Some("cond_br") => {
            let cond = terminator
                .get("cond")
                .and_then(Value::as_str)
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            let then_edge = terminator
                .get("then")
                .ok_or_else(|| "unsupported".to_string())?;
            let else_edge = terminator
                .get("else")
                .ok_or_else(|| "unsupported".to_string())?;
            for edge in [then_edge, else_edge] {
                let args = edge
                    .get("args")
                    .and_then(Value::as_array)
                    .ok_or_else(|| "unsupported".to_string())?;
                if !args.is_empty() {
                    return Err("unsupported".to_string());
                }
            }
            let then_block = then_edge
                .get("target")
                .and_then(Value::as_str)
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            let else_block = else_edge
                .get("target")
                .and_then(Value::as_str)
                .ok_or_else(|| "unsupported".to_string())?
                .to_string();
            Ok(vm::Terminator::CondBr {
                cond,
                then_block,
                else_block,
            })
        }
        _ => Err("unsupported".to_string()),
    }
}

fn convert_function(function: &Value) -> Result<vm::Function, String> {
    let id = function
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "unsupported".to_string())?
        .to_string();
    let name = function
        .get("display_name")
        .and_then(Value::as_str)
        .ok_or_else(|| "unsupported".to_string())?
        .to_string();
    let entry_block = function
        .get("entry_block")
        .and_then(Value::as_str)
        .ok_or_else(|| "unsupported".to_string())?
        .to_string();
    let result = function
        .get("signature")
        .and_then(|signature| signature.get("result"))
        .and_then(value_type)
        .ok_or_else(|| "unsupported".to_string())?;
    let arguments = function
        .get("arguments")
        .and_then(Value::as_array)
        .ok_or_else(|| "unsupported".to_string())?;
    let signature_params = function
        .get("signature")
        .and_then(|signature| signature.get("params"))
        .and_then(Value::as_array)
        .ok_or_else(|| "unsupported".to_string())?;
    if arguments.len() != signature_params.len() {
        return Err("unsupported".to_string());
    }
    let mut params = Vec::with_capacity(arguments.len());
    for (argument, signature_param) in arguments.iter().zip(signature_params.iter()) {
        let param_id = argument
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "unsupported".to_string())?
            .to_string();
        let argument_type = argument
            .get("type")
            .and_then(value_type)
            .ok_or_else(|| "unsupported".to_string())?;
        let signature_type =
            value_type(signature_param).ok_or_else(|| "unsupported".to_string())?;
        if argument_type != signature_type {
            return Err("unsupported".to_string());
        }
        params.push(vm::Param {
            id: param_id,
            ty: argument_type,
        });
    }
    let region = function
        .get("regions")
        .and_then(Value::as_array)
        .and_then(|regions| regions.first())
        .ok_or_else(|| "unsupported".to_string())?;
    if region.get("kind").and_then(Value::as_str) != Some("function_body") {
        return Err("unsupported".to_string());
    }
    let blocks_values = region
        .get("blocks")
        .and_then(Value::as_array)
        .ok_or_else(|| "unsupported".to_string())?;
    let mut blocks = Vec::with_capacity(blocks_values.len());
    for block in blocks_values {
        if let Some(block_params) = block.get("params") {
            let Some(items) = block_params.as_array() else {
                return Err("unsupported".to_string());
            };
            if !items.is_empty() {
                return Err("unsupported".to_string());
            }
        }
        let block_id = block
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "unsupported".to_string())?
            .to_string();
        let instructions = block
            .get("instructions")
            .and_then(Value::as_array)
            .ok_or_else(|| "unsupported".to_string())?
            .iter()
            .map(convert_instruction)
            .collect::<Result<Vec<vm::Instr>, String>>()?;
        let terminator = convert_terminator(
            block
                .get("terminator")
                .ok_or_else(|| "unsupported".to_string())?,
        )?;
        blocks.push(vm::Block {
            id: block_id,
            instructions,
            terminator,
        });
    }
    Ok(vm::Function {
        id,
        name,
        params,
        result,
        entry_block,
        blocks,
    })
}

fn select_entry(module_value: &Value, module: &vm::Module) -> Option<String> {
    if let Some(exports) = module_value
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
    {
        let declarations = module_value
            .get("declarations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for export in exports {
            if export.get("kind").and_then(Value::as_str) != Some("fn") {
                continue;
            }
            let Some(symbol_id) = export.get("symbol_id").and_then(Value::as_str) else {
                continue;
            };
            for declaration in &declarations {
                if declaration.get("kind").and_then(Value::as_str) != Some("fn") {
                    continue;
                }
                if declaration.get("symbol_id").and_then(Value::as_str) != Some(symbol_id) {
                    continue;
                }
                if let Some(function_id) = declaration.get("function_id").and_then(Value::as_str) {
                    if module.function(function_id).is_some() {
                        return Some(function_id.to_string());
                    }
                }
            }
        }
    }
    if let Some(function) = module
        .functions
        .iter()
        .find(|function| function.name == "main")
    {
        return Some(function.id.clone());
    }
    module.functions.first().map(|function| function.id.clone())
}

pub fn document_to_vm(document: &Value) -> Result<Executable, String> {
    let module_value = document
        .get("module")
        .ok_or_else(|| "unsupported".to_string())?;
    if module_outside_db01(module_value) {
        return Err("unsupported".to_string());
    }
    let functions_values = module_value
        .get("functions")
        .and_then(Value::as_array)
        .ok_or_else(|| "unsupported".to_string())?;
    if functions_values.is_empty() {
        return Err("unsupported".to_string());
    }
    let functions_by_id: BTreeMap<String, &Value> = functions_values
        .iter()
        .filter_map(|function| {
            function
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_string(), function))
        })
        .collect();
    for function in functions_values {
        if !function_supported(function, &functions_by_id) {
            return Err("unsupported".to_string());
        }
    }
    let functions = functions_values
        .iter()
        .map(convert_function)
        .collect::<Result<Vec<vm::Function>, String>>()?;
    let module_id = module_value
        .get("module_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "unsupported".to_string())?
        .to_string();
    let module = vm::Module {
        module_id,
        functions,
    };
    let entry_function =
        select_entry(module_value, &module).ok_or_else(|| "unsupported".to_string())?;
    Ok(Executable {
        module,
        entry_function,
    })
}

pub fn arg_vectors(params: &[(String, vm::ValueType)]) -> Vec<Vec<vm::Value>> {
    if params.is_empty() {
        return vec![vec![]];
    }
    const POOL: [i64; 8] = [0, 1, -1, 7, i64::MAX, i64::MIN, 3, -5];
    let mut vectors = Vec::with_capacity(6);
    for k in 0..6usize {
        let mut values = Vec::with_capacity(params.len());
        for (index, (_name, ty)) in params.iter().enumerate() {
            match ty {
                vm::ValueType::I64 => {
                    values.push(vm::Value::I64(POOL[(k + 2 * index) % 8]));
                }
                vm::ValueType::Bool => {
                    values.push(vm::Value::Bool((k + index) % 2 != 0));
                }
                vm::ValueType::Unit => values.push(vm::Value::Unit),
            }
        }
        vectors.push(values);
    }
    vectors
}

pub fn outcome_string(result: &Result<vm::Value, vm::VmError>) -> String {
    match result {
        Ok(vm::Value::I64(value)) => format!("value:i64:{}", value),
        Ok(vm::Value::Bool(value)) => {
            if *value {
                "value:bool:true".to_string()
            } else {
                "value:bool:false".to_string()
            }
        }
        Ok(vm::Value::Unit) => "value:unit".to_string(),
        Err(error) => format!("trap:{}", error.code.as_str()),
    }
}

pub fn evaluate(exec: &Executable) -> Result<Vec<String>, String> {
    let function = exec
        .module
        .function(&exec.entry_function)
        .ok_or_else(|| "unsupported".to_string())?;
    let params: Vec<(String, vm::ValueType)> = function
        .params
        .iter()
        .map(|param| (param.id.clone(), param.ty))
        .collect();
    let mut outcomes = Vec::new();
    for args in arg_vectors(&params) {
        let result = vm::eval(&exec.module, &exec.entry_function, &args);
        outcomes.push(outcome_string(&result));
    }
    Ok(outcomes)
}

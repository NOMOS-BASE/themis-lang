#![forbid(unsafe_code)]

//! Deterministic evaluator for the DB-1.0 execution subset of TIR 0.0.9.
//!
//! DB-0.1 (kept as the older subset identifier): types `i64`, `bool` and
//! `unit`; instructions `const`, `let`, `binop` (`add`, `sub`, `mul`, `eq`,
//! `lt`) and `call`; terminators `return` and `cond_br` (if/else).
//! DB-1.0 adds the TIR 0.0.9 WP-27 constructs: `text` and `bytes` constants,
//! `bytes_from_text`, `text_from_bytes`, `bytes_eq`, first-class function
//! values (`fn_ref`) and `call_indirect` ([THEMIS-PRES-001 §5]). `br` and
//! `unreachable` remain omitted from this execution subset.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub mod e9;
pub mod interp;
pub mod resource;
pub use interp::{execute_container, run_bytes, ExecError};

pub const MAX_CALL_DEPTH: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValueType {
    I64,
    Bool,
    Unit,
    Text,
    Bytes,
    Fn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    I64(i64),
    Bool(bool),
    Unit,
    /// A `text` value is a finite byte sequence (THEMIS-LANG-LDS-001 §4.5):
    /// byte-oriented, no UTF-8 validation. Text constants are the UTF-8 bytes
    /// of the TIR canonical text literal.
    Text(Vec<u8>),
    /// A `bytes` value is a finite byte sequence; the TIR literal is lowercase
    /// hexadecimal.
    Bytes(Vec<u8>),
    /// A first-class function value: the TIR function id `f<n>` it references.
    Fn(String),
}

impl Value {
    pub fn value_type(&self) -> ValueType {
        match self {
            Value::I64(_) => ValueType::I64,
            Value::Bool(_) => ValueType::Bool,
            Value::Unit => ValueType::Unit,
            Value::Text(_) => ValueType::Text,
            Value::Bytes(_) => ValueType::Bytes,
            Value::Fn(_) => ValueType::Fn,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BytesEqOp {
    Eq,
    Ne,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Eq,
    Lt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instr {
    Const {
        id: String,
        value: Value,
    },
    Let {
        id: String,
        value: String,
    },
    BinOp {
        id: String,
        op: BinOp,
        operands: [String; 2],
    },
    Call {
        id: String,
        callee: String,
        arguments: Vec<String>,
    },
    /// `bytes_from_text`: copy the bytes of a `text` value into a fresh `bytes`
    /// value (byte-for-byte, no encoding validation).
    BytesFromText {
        id: String,
        text: String,
    },
    /// `text_from_bytes`: copy the bytes of a `bytes` value into a fresh
    /// `text` value (total, byte-oriented, no UTF-8 validation).
    TextFromBytes {
        id: String,
        bytes: String,
    },
    /// `bytes_eq`: byte-wise equality (`eq`) or inequality (`ne`) of two
    /// `bytes` values, yielding `bool`.
    BytesEq {
        id: String,
        op: BytesEqOp,
        operands: [String; 2],
    },
    /// `fn_ref`: the first-class function value of the TIR function `symbol`.
    FnRef {
        id: String,
        symbol: String,
    },
    /// `call_indirect`: call through a value of `Fn` type.
    CallIndirect {
        id: String,
        callee: String,
        arguments: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terminator {
    Return(String),
    CondBr {
        cond: String,
        then_block: String,
        else_block: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: String,
    pub instructions: Vec<Instr>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub id: String,
    pub ty: ValueType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub id: String,
    pub name: String,
    pub params: Vec<Param>,
    pub result: ValueType,
    pub entry_block: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub module_id: String,
    pub functions: Vec<Function>,
}

impl Module {
    pub fn function(&self, id: &str) -> Option<&Function> {
        self.functions.iter().find(|function| function.id == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmErrorCode {
    UnknownFunction,
    UnknownBlock,
    UndefinedValue,
    DuplicateDefinition,
    TypeMismatch,
    ArityMismatch,
    ArithmeticOverflow,
    CallDepthExceeded,
    InvalidModule,
}

impl VmErrorCode {
    pub const ALL: [VmErrorCode; 9] = [
        VmErrorCode::UnknownFunction,
        VmErrorCode::UnknownBlock,
        VmErrorCode::UndefinedValue,
        VmErrorCode::DuplicateDefinition,
        VmErrorCode::TypeMismatch,
        VmErrorCode::ArityMismatch,
        VmErrorCode::ArithmeticOverflow,
        VmErrorCode::CallDepthExceeded,
        VmErrorCode::InvalidModule,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            VmErrorCode::UnknownFunction => "VM-01",
            VmErrorCode::UnknownBlock => "VM-02",
            VmErrorCode::UndefinedValue => "VM-03",
            VmErrorCode::DuplicateDefinition => "VM-04",
            VmErrorCode::TypeMismatch => "VM-05",
            VmErrorCode::ArityMismatch => "VM-06",
            VmErrorCode::ArithmeticOverflow => "VM-07",
            VmErrorCode::CallDepthExceeded => "VM-08",
            VmErrorCode::InvalidModule => "VM-09",
        }
    }
}

impl fmt::Display for VmErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmError {
    pub code: VmErrorCode,
    pub message: String,
}

impl VmError {
    fn new(code: VmErrorCode, message: impl Into<String>) -> VmError {
        VmError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for VmError {}

/// Evaluate one function call on the module with the given arguments.
pub fn eval(module: &Module, function_id: &str, args: &[Value]) -> Result<Value, VmError> {
    resource::init();
    let _module_guard = resource::ModuleGuard::new(module);
    validate_module(module)?;
    if function_id.is_empty() {
        return Err(VmError::new(
            VmErrorCode::InvalidModule,
            "function id must not be empty",
        ));
    }
    eval_function(module, function_id, args, 0)
}

fn validate_module(module: &Module) -> Result<(), VmError> {
    if module.module_id.is_empty() {
        return Err(VmError::new(
            VmErrorCode::InvalidModule,
            "module id must not be empty",
        ));
    }
    let mut seen = BTreeSet::new();
    for function in &module.functions {
        if function.id.is_empty() {
            return Err(VmError::new(
                VmErrorCode::InvalidModule,
                "function id must not be empty",
            ));
        }
        if !seen.insert(function.id.as_str()) {
            return Err(VmError::new(
                VmErrorCode::DuplicateDefinition,
                format!("function `{}` is defined more than once", function.id),
            ));
        }
    }
    Ok(())
}

fn validate_function(function: &Function) -> Result<(), VmError> {
    if function.id.is_empty() {
        return Err(VmError::new(
            VmErrorCode::InvalidModule,
            "function id must not be empty",
        ));
    }
    if function.entry_block.is_empty() {
        return Err(VmError::new(
            VmErrorCode::InvalidModule,
            "entry block id must not be empty",
        ));
    }
    let mut block_ids = BTreeSet::new();
    let mut value_ids = BTreeSet::new();
    for param in &function.params {
        if param.id.is_empty() {
            return Err(VmError::new(
                VmErrorCode::InvalidModule,
                "parameter id must not be empty",
            ));
        }
        if !value_ids.insert(param.id.as_str()) {
            return Err(VmError::new(
                VmErrorCode::DuplicateDefinition,
                format!("value `{}` is defined more than once", param.id),
            ));
        }
    }
    for block in &function.blocks {
        if block.id.is_empty() {
            return Err(VmError::new(
                VmErrorCode::InvalidModule,
                "block id must not be empty",
            ));
        }
        if !block_ids.insert(block.id.as_str()) {
            return Err(VmError::new(
                VmErrorCode::DuplicateDefinition,
                format!("block `{}` is defined more than once", block.id),
            ));
        }
        for instr in &block.instructions {
            let id = match instr {
                Instr::Const { id, .. }
                | Instr::Let { id, .. }
                | Instr::BinOp { id, .. }
                | Instr::Call { id, .. }
                | Instr::BytesFromText { id, .. }
                | Instr::TextFromBytes { id, .. }
                | Instr::BytesEq { id, .. }
                | Instr::FnRef { id, .. }
                | Instr::CallIndirect { id, .. } => id,
            };
            if id.is_empty() {
                return Err(VmError::new(
                    VmErrorCode::InvalidModule,
                    "value id must not be empty",
                ));
            }
            if !value_ids.insert(id.as_str()) {
                return Err(VmError::new(
                    VmErrorCode::DuplicateDefinition,
                    format!("value `{}` is defined more than once", id),
                ));
            }
        }
    }
    Ok(())
}

/// One evaluated instruction that does not recurse into a call. A call
/// (`call` or `call_indirect`) is returned to `eval_function`, which performs
/// the recursive call after this frame has returned: only the small
/// `eval_function` frame accumulates per call-depth level.
enum Step {
    Continue,
    Call {
        id: String,
        callee: String,
        values: Vec<Value>,
    },
}

fn step_instruction(
    module: &Module,
    env: &mut BTreeMap<String, Value>,
    instr: &Instr,
) -> Result<Step, VmError> {
    match instr {
        Instr::Const { id, value } => {
            env.insert(id.clone(), value.clone());
        }
        Instr::Let { id, value } => {
            let bound = lookup(env, value)?;
            env.insert(id.clone(), bound);
        }
        Instr::BinOp { id, op, operands } => {
            let [lhs_id, rhs_id] = operands;
            let lhs = lookup(env, lhs_id)?;
            let rhs = lookup(env, rhs_id)?;
            let (lhs, rhs) = match (lhs, rhs) {
                (Value::I64(l), Value::I64(r)) => (l, r),
                _ => {
                    return Err(VmError::new(
                        VmErrorCode::TypeMismatch,
                        format!("binop operands `{}` and `{}` must be i64", lhs_id, rhs_id),
                    ))
                }
            };
            let result = match op {
                BinOp::Add => Value::I64(
                    lhs.checked_add(rhs)
                        .ok_or_else(|| overflow_error("add", lhs, rhs))?,
                ),
                BinOp::Sub => Value::I64(
                    lhs.checked_sub(rhs)
                        .ok_or_else(|| overflow_error("sub", lhs, rhs))?,
                ),
                BinOp::Mul => Value::I64(
                    lhs.checked_mul(rhs)
                        .ok_or_else(|| overflow_error("mul", lhs, rhs))?,
                ),
                BinOp::Eq => Value::Bool(lhs == rhs),
                BinOp::Lt => Value::Bool(lhs < rhs),
            };
            env.insert(id.clone(), result);
        }
        Instr::Call {
            id,
            callee,
            arguments,
        } => {
            if callee.is_empty() {
                return Err(VmError::new(
                    VmErrorCode::InvalidModule,
                    "callee function id must not be empty",
                ));
            }
            let mut values = Vec::with_capacity(arguments.len());
            for argument in arguments {
                values.push(lookup(env, argument)?);
            }
            return Ok(Step::Call {
                id: id.clone(),
                callee: callee.clone(),
                values,
            });
        }
        Instr::BytesFromText { id, text } => {
            let value = match lookup(env, text)? {
                Value::Text(bytes) => Value::Bytes(bytes),
                _ => {
                    return Err(VmError::new(
                        VmErrorCode::TypeMismatch,
                        format!("bytes_from_text operand `{}` must be text", text),
                    ))
                }
            };
            env.insert(id.clone(), value);
        }
        Instr::TextFromBytes { id, bytes } => {
            let value = match lookup(env, bytes)? {
                Value::Bytes(bytes) => Value::Text(bytes),
                _ => {
                    return Err(VmError::new(
                        VmErrorCode::TypeMismatch,
                        format!("text_from_bytes operand `{}` must be bytes", bytes),
                    ))
                }
            };
            env.insert(id.clone(), value);
        }
        Instr::BytesEq { id, op, operands } => {
            let [left_id, right_id] = operands;
            let (left, right) = match (lookup(env, left_id)?, lookup(env, right_id)?) {
                (Value::Bytes(left), Value::Bytes(right)) => (left, right),
                _ => {
                    return Err(VmError::new(
                        VmErrorCode::TypeMismatch,
                        format!(
                            "bytes_eq operands `{}` and `{}` must be bytes",
                            left_id, right_id
                        ),
                    ))
                }
            };
            let equal = left == right;
            let result = match op {
                BytesEqOp::Eq => equal,
                BytesEqOp::Ne => !equal,
            };
            env.insert(id.clone(), Value::Bool(result));
        }
        Instr::FnRef { id, symbol } => {
            if symbol.is_empty() || module.function(symbol).is_none() {
                return Err(VmError::new(
                    VmErrorCode::UnknownFunction,
                    format!("fn_ref target `{}` is not a module function", symbol),
                ));
            }
            env.insert(id.clone(), Value::Fn(symbol.clone()));
        }
        Instr::CallIndirect {
            id,
            callee,
            arguments,
        } => {
            let target = match lookup(env, callee)? {
                Value::Fn(target) => target,
                _ => {
                    return Err(VmError::new(
                        VmErrorCode::TypeMismatch,
                        format!("call_indirect callee `{}` must be a function value", callee),
                    ))
                }
            };
            let mut values = Vec::with_capacity(arguments.len());
            for argument in arguments {
                values.push(lookup(env, argument)?);
            }
            return Ok(Step::Call {
                id: id.clone(),
                callee: target,
                values,
            });
        }
    }
    Ok(Step::Continue)
}

fn eval_function(
    module: &Module,
    function_id: &str,
    args: &[Value],
    depth: usize,
) -> Result<Value, VmError> {
    if depth >= MAX_CALL_DEPTH {
        return Err(VmError::new(
            VmErrorCode::CallDepthExceeded,
            format!("call depth limit {} exceeded", MAX_CALL_DEPTH),
        ));
    }
    let function = module.function(function_id).ok_or_else(|| {
        VmError::new(
            VmErrorCode::UnknownFunction,
            format!("unknown function `{}`", function_id),
        )
    })?;
    validate_function(function)?;
    if function.params.len() != args.len() {
        return Err(VmError::new(
            VmErrorCode::ArityMismatch,
            format!(
                "function `{}` expects {} argument(s), got {}",
                function.id,
                function.params.len(),
                args.len()
            ),
        ));
    }
    let mut env: BTreeMap<String, Value> = BTreeMap::new();
    for (param, arg) in function.params.iter().zip(args.iter()) {
        if arg.value_type() != param.ty {
            return Err(VmError::new(
                VmErrorCode::TypeMismatch,
                format!(
                    "argument `{}` of function `{}` has wrong type",
                    param.id, function.id
                ),
            ));
        }
        env.insert(param.id.clone(), arg.clone());
    }
    let mut frame = resource::FrameGuard::new(resource::frame_bytes_for_args(args));

    let mut block_id: &str = function.entry_block.as_str();
    loop {
        let block = function
            .blocks
            .iter()
            .find(|block| block.id == block_id)
            .ok_or_else(|| {
                VmError::new(
                    VmErrorCode::UnknownBlock,
                    format!("unknown block `{}`", block_id),
                )
            })?;

        for instr in &block.instructions {
            resource::tick();
            if let Step::Call { id, callee, values } = step_instruction(module, &mut env, instr)? {
                let result = eval_function(module, &callee, &values, depth + 1)?;
                env.insert(id, result);
            }
            frame.track_env(&env);
        }

        match &block.terminator {
            Terminator::Return(value_id) => {
                let value = lookup(&env, value_id)?;
                if value.value_type() != function.result {
                    return Err(VmError::new(
                        VmErrorCode::TypeMismatch,
                        format!(
                            "function `{}` returns {:?}, got {:?}",
                            function.id,
                            function.result,
                            value.value_type()
                        ),
                    ));
                }
                return Ok(value);
            }
            Terminator::CondBr {
                cond,
                then_block,
                else_block,
            } => {
                if then_block.is_empty() || else_block.is_empty() {
                    return Err(VmError::new(
                        VmErrorCode::InvalidModule,
                        "branch target block id must not be empty",
                    ));
                }
                let cond = lookup(&env, cond)?;
                let flag = match cond {
                    Value::Bool(flag) => flag,
                    _ => {
                        return Err(VmError::new(
                            VmErrorCode::TypeMismatch,
                            "cond_br condition must be bool",
                        ))
                    }
                };
                for target in [then_block, else_block] {
                    if !function.blocks.iter().any(|block| block.id == *target) {
                        return Err(VmError::new(
                            VmErrorCode::UnknownBlock,
                            format!("unknown block `{}`", target),
                        ));
                    }
                }
                block_id = if flag { then_block } else { else_block };
            }
        }
    }
}

fn overflow_error(op: &str, lhs: i64, rhs: i64) -> VmError {
    VmError::new(
        VmErrorCode::ArithmeticOverflow,
        format!("{} overflow for {} and {}", op, lhs, rhs),
    )
}

fn lookup(env: &BTreeMap<String, Value>, id: &str) -> Result<Value, VmError> {
    if id.is_empty() {
        return Err(VmError::new(
            VmErrorCode::InvalidModule,
            "value id must not be empty",
        ));
    }
    env.get(id).cloned().ok_or_else(|| {
        VmError::new(
            VmErrorCode::UndefinedValue,
            format!("value `{}` is not defined", id),
        )
    })
}

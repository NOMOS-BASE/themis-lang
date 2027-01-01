//! Interpreter for load-time validated THEMIS-BYTECODE-001 payloads.
//!
//! `execute_container` always calls `themis_bytecode::validate` before parsing
//! the module and code payload JSON into the internal execution form. The
//! compiled form is deliberately not cached: one container validates and
//! parses per call. The debug section is ignored (it carries no validation
//! authority and no execution meaning).

use std::collections::BTreeMap;
use std::fmt;

use themis_bytecode::{
    validate, Container, DecodeError, ValidationCode, ValidationError, CODE_TAG, REQUIRED_TAG,
};

use crate::{BinOp, BytesEqOp, Value, ValueType, VmError, VmErrorCode, MAX_CALL_DEPTH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    Decode(DecodeError),
    Validation(ValidationError),
    Vm(VmError),
}

impl ExecError {
    pub fn code(&self) -> &'static str {
        match self {
            ExecError::Decode(error) => error.code.as_str(),
            ExecError::Validation(error) => error.code.as_str(),
            ExecError::Vm(error) => error.code.as_str(),
        }
    }
}

impl fmt::Display for ExecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExecError::Decode(error) => write!(f, "{}", error),
            ExecError::Validation(error) => write!(f, "{}", error),
            ExecError::Vm(error) => write!(f, "{}", error),
        }
    }
}

impl std::error::Error for ExecError {}

/// Decode bytes and execute one function of the validated container.
pub fn run_bytes(bytes: &[u8], function_id: &str, args: &[Value]) -> Result<Value, ExecError> {
    let container = themis_bytecode::decode(bytes).map_err(ExecError::Decode)?;
    execute_container(&container, function_id, args)
}

/// Validate `container`, then execute `function_id` with `args`.
pub fn execute_container(
    container: &Container,
    function_id: &str,
    args: &[Value],
) -> Result<Value, ExecError> {
    crate::resource::init();
    validate(container).map_err(ExecError::Validation)?;
    let module = parse_module(container)
        .map_err(|()| ValidationError {
            code: ValidationCode::PayloadForm,
        })
        .map_err(ExecError::Validation)?;
    let image_estimate = 1024u64
        + container
            .sections
            .iter()
            .map(|section| {
                (section.payload.len() as u64)
                    .saturating_mul(2)
                    .saturating_add(64)
            })
            .sum::<u64>();
    let _module_guard = crate::resource::ModuleGuard::from_estimate(image_estimate);
    if function_id.is_empty() {
        return Err(ExecError::Vm(vm_err(
            VmErrorCode::InvalidModule,
            "function id must not be empty",
        )));
    }
    execute_function(&module, function_id, args, 0).map_err(ExecError::Vm)
}

struct ExecModule {
    functions: BTreeMap<String, ExecFunction>,
    exports: BTreeMap<String, String>,
}

struct ExecFunction {
    id: String,
    params: Vec<(String, ValueType)>,
    result: ValueType,
    body: Body,
}

#[derive(Clone)]
struct Body {
    items: Vec<Item>,
    term: Option<Term>,
}

#[derive(Clone)]
enum Item {
    Const {
        id: String,
        value: Value,
    },
    Let {
        id: String,
        value: String,
    },
    Binop {
        id: String,
        op: BinOp,
        lhs: String,
        rhs: String,
    },
    Call {
        id: String,
        callee: String,
        args: Vec<String>,
    },
    BytesFromText {
        id: String,
        text: String,
    },
    TextFromBytes {
        id: String,
        bytes: String,
    },
    BytesEq {
        id: String,
        op: BytesEqOp,
        lhs: String,
        rhs: String,
    },
    FnRef {
        id: String,
        symbol: String,
    },
    CallIndirect {
        id: String,
        callee: String,
        args: Vec<String>,
    },
    Block {
        label: String,
        body: Body,
    },
    Loop {
        label: String,
        body: Body,
    },
    If {
        label: String,
        cond: String,
        then_body: Body,
        else_body: Body,
    },
}

#[derive(Clone)]
enum Term {
    Return {
        value: String,
    },
    CondBr {
        cond: String,
        if_label: String,
        else_label: String,
    },
}

#[derive(Debug)]
enum Flow {
    Return(Value),
    Branch(String),
    Fallthrough,
}

fn vm_err(code: VmErrorCode, message: impl Into<String>) -> VmError {
    VmError {
        code,
        message: message.into(),
    }
}

fn lookup(env: &BTreeMap<String, Value>, id: &str) -> Result<Value, VmError> {
    if id.is_empty() {
        return Err(vm_err(
            VmErrorCode::InvalidModule,
            "value id must not be empty",
        ));
    }
    env.get(id).cloned().ok_or_else(|| {
        vm_err(
            VmErrorCode::UndefinedValue,
            format!("value `{}` is not defined", id),
        )
    })
}

fn lookup_bool(env: &BTreeMap<String, Value>, id: &str) -> Result<bool, VmError> {
    match lookup(env, id)? {
        Value::Bool(flag) => Ok(flag),
        _ => Err(vm_err(
            VmErrorCode::TypeMismatch,
            "cond_br condition must be bool",
        )),
    }
}

fn overflow_error(op: &str, lhs: i64, rhs: i64) -> VmError {
    vm_err(
        VmErrorCode::ArithmeticOverflow,
        format!("{} overflow for {} and {}", op, lhs, rhs),
    )
}

fn depth_error() -> VmError {
    vm_err(
        VmErrorCode::CallDepthExceeded,
        format!("call depth limit {} exceeded", MAX_CALL_DEPTH),
    )
}

fn unknown_function_error(id: &str) -> VmError {
    vm_err(
        VmErrorCode::UnknownFunction,
        format!("unknown function `{}`", id),
    )
}

fn arity_error(function: &ExecFunction, got: usize) -> VmError {
    vm_err(
        VmErrorCode::ArityMismatch,
        format!(
            "function `{}` expects {} argument(s), got {}",
            function.id,
            function.params.len(),
            got
        ),
    )
}

fn arg_type_error(param: &str, function: &str) -> VmError {
    vm_err(
        VmErrorCode::TypeMismatch,
        format!(
            "argument `{}` of function `{}` has wrong type",
            param, function
        ),
    )
}

fn binop_type_error(lhs: &str, rhs: &str) -> VmError {
    vm_err(
        VmErrorCode::TypeMismatch,
        format!("binop operands `{}` and `{}` must be i64", lhs, rhs),
    )
}

fn return_type_error(function: &ExecFunction, got: ValueType) -> VmError {
    vm_err(
        VmErrorCode::TypeMismatch,
        format!(
            "function `{}` returns {:?}, got {:?}",
            function.id, function.result, got
        ),
    )
}

fn execute_function(
    module: &ExecModule,
    function_id: &str,
    args: &[Value],
    depth: usize,
) -> Result<Value, VmError> {
    if depth >= MAX_CALL_DEPTH {
        return Err(depth_error());
    }
    let function = match module.functions.get(function_id) {
        Some(function) => function,
        None => return Err(unknown_function_error(function_id)),
    };
    if function.params.len() != args.len() {
        return Err(arity_error(function, args.len()));
    }
    // Flat per-frame environment keyed by value id. Ids are unique within a
    // function, and loop bodies re-declare their ids on each entry by
    // overwriting the old binding.
    let mut env: BTreeMap<String, Value> = BTreeMap::new();
    for (param, arg) in function.params.iter().zip(args.iter()) {
        if arg.value_type() != param.1 {
            return Err(arg_type_error(&param.0, &function.id));
        }
        env.insert(param.0.clone(), arg.clone());
    }

    let mut frame = crate::resource::FrameGuard::new(crate::resource::frame_bytes_for_args(args));
    match exec_body(
        module,
        function,
        &function.body,
        &mut env,
        depth,
        &mut frame,
    )? {
        Flow::Return(value) => Ok(value),
        Flow::Fallthrough => Err(vm_err(
            VmErrorCode::InvalidModule,
            "function body fell through without a terminator",
        )),
        Flow::Branch(label) => Err(vm_err(
            VmErrorCode::UnknownBlock,
            format!("unknown block `{}`", label),
        )),
    }
}

fn exec_binop(
    env: &mut BTreeMap<String, Value>,
    id: &str,
    op: BinOp,
    lhs: &str,
    rhs: &str,
) -> Result<(), VmError> {
    let left = lookup(env, lhs)?;
    let right = lookup(env, rhs)?;
    let (left, right) = match (left, right) {
        (Value::I64(left), Value::I64(right)) => (left, right),
        _ => return Err(binop_type_error(lhs, rhs)),
    };
    let result = match op {
        BinOp::Add => Value::I64(
            left.checked_add(right)
                .ok_or_else(|| overflow_error("add", left, right))?,
        ),
        BinOp::Sub => Value::I64(
            left.checked_sub(right)
                .ok_or_else(|| overflow_error("sub", left, right))?,
        ),
        BinOp::Mul => Value::I64(
            left.checked_mul(right)
                .ok_or_else(|| overflow_error("mul", left, right))?,
        ),
        BinOp::Eq => Value::Bool(left == right),
        BinOp::Lt => Value::Bool(left < right),
    };
    env.insert(id.to_string(), result);
    Ok(())
}

fn exec_call(
    module: &ExecModule,
    env: &mut BTreeMap<String, Value>,
    id: &str,
    callee: &str,
    args: &[String],
    depth: usize,
) -> Result<(), VmError> {
    let target = match module.exports.get(callee) {
        Some(target) => target,
        None => return Err(unknown_function_error(callee)),
    };
    let mut values = Vec::with_capacity(args.len());
    for argument in args {
        values.push(lookup(env, argument)?);
    }
    let result = execute_function(module, target, &values, depth + 1)?;
    env.insert(id.to_string(), result);
    Ok(())
}

fn exec_body(
    module: &ExecModule,
    function: &ExecFunction,
    body: &Body,
    env: &mut BTreeMap<String, Value>,
    depth: usize,
    frame: &mut crate::resource::FrameGuard,
) -> Result<Flow, VmError> {
    for item in &body.items {
        crate::resource::tick();
        match item {
            Item::Const { id, value } => {
                env.insert(id.clone(), value.clone());
            }
            Item::Let { id, value } => {
                let bound = lookup(env, value)?;
                env.insert(id.clone(), bound);
            }
            Item::Binop { id, op, lhs, rhs } => {
                exec_binop(env, id, *op, lhs, rhs)?;
            }
            Item::Call { id, callee, args } => {
                exec_call(module, env, id, callee, args, depth)?;
            }
            Item::BytesFromText { id, text } => {
                let value = match lookup(env, text)? {
                    Value::Text(bytes) => Value::Bytes(bytes),
                    _ => {
                        return Err(vm_err(
                            VmErrorCode::TypeMismatch,
                            format!("bytes_from_text operand `{}` must be text", text),
                        ))
                    }
                };
                env.insert(id.clone(), value);
            }
            Item::TextFromBytes { id, bytes } => {
                let value = match lookup(env, bytes)? {
                    Value::Bytes(bytes) => Value::Text(bytes),
                    _ => {
                        return Err(vm_err(
                            VmErrorCode::TypeMismatch,
                            format!("text_from_bytes operand `{}` must be bytes", bytes),
                        ))
                    }
                };
                env.insert(id.clone(), value);
            }
            Item::BytesEq { id, op, lhs, rhs } => {
                let (left, right) = match (lookup(env, lhs)?, lookup(env, rhs)?) {
                    (Value::Bytes(left), Value::Bytes(right)) => (left, right),
                    _ => {
                        return Err(vm_err(
                            VmErrorCode::TypeMismatch,
                            format!("bytes_eq operands `{}` and `{}` must be bytes", lhs, rhs),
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
            Item::FnRef { id, symbol } => {
                if !module.functions.contains_key(symbol) {
                    return Err(unknown_function_error(symbol));
                }
                env.insert(id.clone(), Value::Fn(symbol.clone()));
            }
            Item::CallIndirect { id, callee, args } => {
                let target = match lookup(env, callee)? {
                    Value::Fn(target) => target,
                    _ => {
                        return Err(vm_err(
                            VmErrorCode::TypeMismatch,
                            format!("call_indirect callee `{}` must be a function value", callee),
                        ))
                    }
                };
                let mut values = Vec::with_capacity(args.len());
                for argument in args {
                    values.push(lookup(env, argument)?);
                }
                let result = execute_function(module, &target, &values, depth + 1)?;
                env.insert(id.clone(), result);
            }
            Item::Block { label, body } => {
                match exec_body(module, function, body, env, depth, frame)? {
                    Flow::Return(value) => return Ok(Flow::Return(value)),
                    Flow::Fallthrough => {}
                    Flow::Branch(target) => {
                        if target != *label {
                            return Ok(Flow::Branch(target));
                        }
                    }
                }
            }
            Item::Loop { label, body } => loop {
                match exec_body(module, function, body, env, depth, frame)? {
                    Flow::Return(value) => return Ok(Flow::Return(value)),
                    Flow::Fallthrough => break,
                    Flow::Branch(target) => {
                        if target != *label {
                            return Ok(Flow::Branch(target));
                        }
                    }
                }
            },
            Item::If {
                label,
                cond,
                then_body,
                else_body,
            } => {
                let flag = lookup_bool(env, cond)?;
                let arm = if flag { then_body } else { else_body };
                match exec_body(module, function, arm, env, depth, frame)? {
                    Flow::Return(value) => return Ok(Flow::Return(value)),
                    Flow::Fallthrough => {}
                    Flow::Branch(target) => {
                        if target != *label {
                            return Ok(Flow::Branch(target));
                        }
                    }
                }
            }
        }
        frame.track_env(env);
    }

    match &body.term {
        None => Ok(Flow::Fallthrough),
        Some(Term::Return { value }) => {
            let value = lookup(env, value)?;
            if value.value_type() != function.result {
                return Err(return_type_error(function, value.value_type()));
            }
            Ok(Flow::Return(value))
        }
        Some(Term::CondBr {
            cond,
            if_label,
            else_label,
        }) => {
            let flag = lookup_bool(env, cond)?;
            Ok(Flow::Branch(if flag {
                if_label.clone()
            } else {
                else_label.clone()
            }))
        }
    }
}

fn parse_module(container: &Container) -> Result<ExecModule, ()> {
    let module_json = parse_json(module_section(container)?)?;
    let module_map = module_json.as_obj().ok_or(())?;
    let exports_json = module_map.get("exports").and_then(Json::as_arr).ok_or(())?;
    let mut exports = BTreeMap::new();
    for entry in exports_json {
        let entry = entry.as_obj().ok_or(())?;
        let symbol = required_str(entry, "symbol")?;
        let function_id = required_str(entry, "function_id")?;
        exports.insert(symbol, function_id);
    }

    let code_bodies = match container.section(CODE_TAG) {
        None => BTreeMap::new(),
        Some(section) => parse_code_payload(section.payload.as_slice())?,
    };

    let functions_json = module_map
        .get("functions")
        .and_then(Json::as_arr)
        .ok_or(())?;
    let mut functions = BTreeMap::new();
    for entry in functions_json {
        let entry = entry.as_obj().ok_or(())?;
        let function_id = required_str(entry, "function_id")?;
        let params_json = entry.get("params").and_then(Json::as_arr).ok_or(())?;
        let mut params = Vec::with_capacity(params_json.len());
        for param in params_json {
            let param = param.as_obj().ok_or(())?;
            let id = required_str(param, "id")?;
            let ty = parse_type(param.get("type").ok_or(())?)?;
            params.push((id, ty));
        }
        let result = parse_type(entry.get("result").ok_or(())?)?;
        let body = code_bodies.get(&function_id).ok_or(())?.clone();
        functions.insert(
            function_id.clone(),
            ExecFunction {
                id: function_id,
                params,
                result,
                body,
            },
        );
    }

    Ok(ExecModule { functions, exports })
}

fn module_section(container: &Container) -> Result<&[u8], ()> {
    container
        .section(REQUIRED_TAG)
        .map(|section| section.payload.as_slice())
        .ok_or(())
}

fn parse_code_payload(payload: &[u8]) -> Result<BTreeMap<String, Body>, ()> {
    let json = parse_json(payload)?;
    let map = json.as_obj().ok_or(())?;
    let functions = map.get("functions").and_then(Json::as_arr).ok_or(())?;
    let mut bodies = BTreeMap::new();
    for entry in functions {
        let entry = entry.as_obj().ok_or(())?;
        let function_id = required_str(entry, "function_id")?;
        let body = parse_body(entry.get("body").ok_or(())?)?;
        bodies.insert(function_id, body);
    }
    Ok(bodies)
}

fn required_str(map: &BTreeMap<String, Json>, key: &str) -> Result<String, ()> {
    map.get(key)
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or(())
}

fn parse_type(value: &Json) -> Result<ValueType, ()> {
    match value.as_str().ok_or(())? {
        "i64" => Ok(ValueType::I64),
        "bool" => Ok(ValueType::Bool),
        "unit" => Ok(ValueType::Unit),
        "text" => Ok(ValueType::Text),
        "bytes" => Ok(ValueType::Bytes),
        "fn" => Ok(ValueType::Fn),
        _ => Err(()),
    }
}

fn parse_hex_bytes(text: &str) -> Result<Vec<u8>, ()> {
    if text.len() % 2 != 0 {
        return Err(());
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(text.len() / 2);
    let nibble = |byte: u8| -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    };
    for pair in bytes.chunks(2) {
        let high = nibble(pair[0]).ok_or(())?;
        let low = nibble(pair[1]).ok_or(())?;
        out.push((high << 4) | low);
    }
    Ok(out)
}

fn parse_binop(name: &str) -> Result<BinOp, ()> {
    match name {
        "add" => Ok(BinOp::Add),
        "sub" => Ok(BinOp::Sub),
        "mul" => Ok(BinOp::Mul),
        "eq" => Ok(BinOp::Eq),
        "lt" => Ok(BinOp::Lt),
        _ => Err(()),
    }
}

fn parse_literal(ty: ValueType, value: &Json) -> Result<Value, ()> {
    match ty {
        ValueType::I64 => match value {
            Json::Num(raw) => raw.parse::<i64>().map(Value::I64).map_err(|_| ()),
            _ => Err(()),
        },
        ValueType::Bool => match value {
            Json::Bool(flag) => Ok(Value::Bool(*flag)),
            _ => Err(()),
        },
        ValueType::Unit => match value {
            Json::Str(text) if text == "unit" => Ok(Value::Unit),
            _ => Err(()),
        },
        ValueType::Text => match value {
            Json::Str(text) => Ok(Value::Text(text.as_bytes().to_vec())),
            _ => Err(()),
        },
        ValueType::Bytes => match value {
            Json::Str(text) => Ok(Value::Bytes(parse_hex_bytes(text)?)),
            _ => Err(()),
        },
        ValueType::Fn => Err(()),
    }
}

fn parse_body(value: &Json) -> Result<Body, ()> {
    let map = value.as_obj().ok_or(())?;
    let items_json = map.get("items").and_then(Json::as_arr).ok_or(())?;
    let mut items = Vec::with_capacity(items_json.len());
    for item in items_json {
        items.push(parse_item(item)?);
    }
    let term = match map.get("term") {
        None => None,
        Some(term) => Some(parse_term(term)?),
    };
    Ok(Body { items, term })
}

fn parse_item(value: &Json) -> Result<Item, ()> {
    let map = value.as_obj().ok_or(())?;
    match map.get("op").and_then(Json::as_str).ok_or(())? {
        "const" => {
            let id = required_str(map, "id")?;
            let ty = parse_type(map.get("type").ok_or(())?)?;
            let literal = parse_literal(ty, map.get("literal").ok_or(())?)?;
            Ok(Item::Const { id, value: literal })
        }
        "let" => Ok(Item::Let {
            id: required_str(map, "id")?,
            value: required_str(map, "value")?,
        }),
        "binop" => Ok(Item::Binop {
            id: required_str(map, "id")?,
            op: parse_binop(map.get("binop").and_then(Json::as_str).ok_or(())?)?,
            lhs: required_str(map, "lhs")?,
            rhs: required_str(map, "rhs")?,
        }),
        "call" => {
            let args_json = map.get("args").and_then(Json::as_arr).ok_or(())?;
            let mut args = Vec::with_capacity(args_json.len());
            for arg in args_json {
                args.push(arg.as_str().ok_or(())?.to_string());
            }
            Ok(Item::Call {
                id: required_str(map, "id")?,
                callee: required_str(map, "callee")?,
                args,
            })
        }
        "bytes_from_text" => Ok(Item::BytesFromText {
            id: required_str(map, "id")?,
            text: required_str(map, "text")?,
        }),
        "text_from_bytes" => Ok(Item::TextFromBytes {
            id: required_str(map, "id")?,
            bytes: required_str(map, "bytes")?,
        }),
        "bytes_eq" => Ok(Item::BytesEq {
            id: required_str(map, "id")?,
            op: match map.get("cmp").and_then(Json::as_str).ok_or(())? {
                "eq" => BytesEqOp::Eq,
                "ne" => BytesEqOp::Ne,
                _ => return Err(()),
            },
            lhs: required_str(map, "lhs")?,
            rhs: required_str(map, "rhs")?,
        }),
        "fn_ref" => Ok(Item::FnRef {
            id: required_str(map, "id")?,
            symbol: required_str(map, "symbol")?,
        }),
        "call_indirect" => {
            let args_json = map.get("args").and_then(Json::as_arr).ok_or(())?;
            let mut args = Vec::with_capacity(args_json.len());
            for arg in args_json {
                args.push(arg.as_str().ok_or(())?.to_string());
            }
            Ok(Item::CallIndirect {
                id: required_str(map, "id")?,
                callee: required_str(map, "callee")?,
                args,
            })
        }
        "block" => Ok(Item::Block {
            label: required_str(map, "label")?,
            body: parse_body(map.get("body").ok_or(())?)?,
        }),
        "loop" => Ok(Item::Loop {
            label: required_str(map, "label")?,
            body: parse_body(map.get("body").ok_or(())?)?,
        }),
        "if" => Ok(Item::If {
            label: required_str(map, "label")?,
            cond: required_str(map, "cond")?,
            then_body: parse_body(map.get("then").ok_or(())?)?,
            else_body: parse_body(map.get("else").ok_or(())?)?,
        }),
        _ => Err(()),
    }
}

fn parse_term(value: &Json) -> Result<Term, ()> {
    let map = value.as_obj().ok_or(())?;
    match map.get("op").and_then(Json::as_str).ok_or(())? {
        "return" => Ok(Term::Return {
            value: required_str(map, "value")?,
        }),
        "cond_br" => Ok(Term::CondBr {
            cond: required_str(map, "cond")?,
            if_label: required_str(map, "if")?,
            else_label: required_str(map, "else")?,
        }),
        _ => Err(()),
    }
}

const MAX_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Json {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    fn as_obj(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Json::Obj(map) => Some(map),
            _ => None,
        }
    }
}

fn parse_json(bytes: &[u8]) -> Result<Json, ()> {
    let text = std::str::from_utf8(bytes).map_err(|_| ())?;
    let mut parser = Parser { text, position: 0 };
    parser.skip_whitespace();
    let value = parser.parse_value(0)?;
    parser.skip_whitespace();
    if parser.position != parser.text.len() {
        return Err(());
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> Parser<'a> {
    fn bytes(&self) -> &'a [u8] {
        self.text.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.position).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                self.position += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Json, ()> {
        if depth > MAX_DEPTH {
            return Err(());
        }
        match self.peek() {
            Some(b'{') => self.parse_object(depth),
            Some(b'[') => self.parse_array(depth),
            Some(b'"') => Ok(Json::Str(self.parse_string()?)),
            Some(b't') => {
                self.expect_bytes(b"true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.expect_bytes(b"false")?;
                Ok(Json::Bool(false))
            }
            Some(b'n') => {
                self.expect_bytes(b"null")?;
                Ok(Json::Null)
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            _ => Err(()),
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> Result<(), ()> {
        let end = self.position + expected.len();
        if end <= self.bytes().len() && &self.bytes()[self.position..end] == expected {
            self.position = end;
            Ok(())
        } else {
            Err(())
        }
    }

    fn parse_number(&mut self) -> Result<Json, ()> {
        let start = self.position;
        if self.peek() == Some(b'-') {
            self.position += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.position += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(());
                }
            }
            Some(b'1'..=b'9') => {
                self.position += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.position += 1;
                }
            }
            _ => return Err(()),
        }
        if self.peek() == Some(b'.') {
            self.position += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.position += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.position += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.position += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.position += 1;
            }
        }
        let raw = &self.text[start..self.position];
        Ok(Json::Num(raw.to_string()))
    }

    fn parse_array(&mut self, depth: usize) -> Result<Json, ()> {
        self.position += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            self.skip_whitespace();
            items.push(self.parse_value(depth + 1)?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.position += 1,
                Some(b']') => {
                    self.position += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return Err(()),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Json, ()> {
        self.position += 1;
        let mut map = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(Json::Obj(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(());
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(());
            }
            self.position += 1;
            self.skip_whitespace();
            let value = self.parse_value(depth + 1)?;
            if map.contains_key(&key) {
                return Err(());
            }
            map.insert(key, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.position += 1,
                Some(b'}') => {
                    self.position += 1;
                    return Ok(Json::Obj(map));
                }
                _ => return Err(()),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, ()> {
        self.position += 1;
        let mut out = String::new();
        loop {
            let byte = self.peek().ok_or(())?;
            if byte == b'"' {
                self.position += 1;
                return Ok(out);
            }
            if byte == b'\\' {
                self.position += 1;
                let escape = self.peek().ok_or(())?;
                self.position += 1;
                match escape {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.peek() != Some(b'\\') {
                                return Err(());
                            }
                            self.position += 1;
                            if self.peek() != Some(b'u') {
                                return Err(());
                            }
                            self.position += 1;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(());
                            }
                            let combined = 0x10000
                                + (((code as u32) - 0xD800) << 10)
                                + ((low as u32) - 0xDC00);
                            out.push(char::from_u32(combined).ok_or(())?);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(());
                        } else {
                            out.push(char::from_u32(code as u32).ok_or(())?);
                        }
                    }
                    _ => return Err(()),
                }
            } else if byte < 0x20 {
                return Err(());
            } else {
                let ch = self.text[self.position..].chars().next().ok_or(())?;
                self.position += ch.len_utf8();
                out.push(ch);
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, ()> {
        if self.position + 4 > self.bytes().len() {
            return Err(());
        }
        let mut value: u16 = 0;
        for _ in 0..4 {
            let byte = self.bytes()[self.position];
            let digit = match byte {
                b'0'..=b'9' => (byte - b'0') as u16,
                b'a'..=b'f' => (byte - b'a' + 10) as u16,
                b'A'..=b'F' => (byte - b'A' + 10) as u16,
                _ => return Err(()),
            };
            value = (value << 4) | digit;
            self.position += 1;
        }
        Ok(value)
    }
}

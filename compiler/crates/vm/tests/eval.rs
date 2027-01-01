use themis_vm::{
    eval, BinOp, Block, BytesEqOp, Function, Instr, Module, Param, Terminator, Value, ValueType,
    VmErrorCode,
};

fn block(id: &str, instructions: Vec<Instr>, terminator: Terminator) -> Block {
    Block {
        id: id.to_string(),
        instructions,
        terminator,
    }
}

fn function(id: &str, params: Vec<Param>, result: ValueType, blocks: Vec<Block>) -> Function {
    Function {
        id: id.to_string(),
        name: id.to_string(),
        params,
        result,
        entry_block: blocks
            .first()
            .map(|block| block.id.clone())
            .unwrap_or_default(),
        blocks,
    }
}

fn module(functions: Vec<Function>) -> Module {
    Module {
        module_id: "test".to_string(),
        functions,
    }
}

fn const_block(id: &str, value_id: &str, value: Value) -> Block {
    block(
        id,
        vec![Instr::Const {
            id: value_id.to_string(),
            value,
        }],
        Terminator::Return(value_id.to_string()),
    )
}

fn binop_module(op: BinOp, lhs: i64, rhs: i64) -> Module {
    module(vec![function(
        "f0",
        vec![],
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => ValueType::I64,
            BinOp::Eq | BinOp::Lt => ValueType::Bool,
        },
        vec![block(
            "b0",
            vec![
                Instr::Const {
                    id: "v0".to_string(),
                    value: Value::I64(lhs),
                },
                Instr::Const {
                    id: "v1".to_string(),
                    value: Value::I64(rhs),
                },
                Instr::BinOp {
                    id: "v2".to_string(),
                    op,
                    operands: ["v0".to_string(), "v1".to_string()],
                },
            ],
            Terminator::Return("v2".to_string()),
        )],
    )])
}

#[test]
fn i64_add_sub_mul() {
    assert_eq!(
        eval(&binop_module(BinOp::Add, 2, 3), "f0", &[]),
        Ok(Value::I64(5))
    );
    assert_eq!(
        eval(&binop_module(BinOp::Sub, 2, 5), "f0", &[]),
        Ok(Value::I64(-3))
    );
    assert_eq!(
        eval(&binop_module(BinOp::Mul, 6, 7), "f0", &[]),
        Ok(Value::I64(42))
    );
}

#[test]
fn eq_and_lt_yield_bool() {
    assert_eq!(
        eval(&binop_module(BinOp::Eq, 4, 4), "f0", &[]),
        Ok(Value::Bool(true))
    );
    assert_eq!(
        eval(&binop_module(BinOp::Eq, 4, 5), "f0", &[]),
        Ok(Value::Bool(false))
    );
    assert_eq!(
        eval(&binop_module(BinOp::Lt, 4, 5), "f0", &[]),
        Ok(Value::Bool(true))
    );
    assert_eq!(
        eval(&binop_module(BinOp::Lt, 5, 5), "f0", &[]),
        Ok(Value::Bool(false))
    );
}

#[test]
fn bool_const_and_cond_br_both_branches() {
    let m = module(vec![function(
        "choose",
        vec![Param {
            id: "v0".to_string(),
            ty: ValueType::Bool,
        }],
        ValueType::I64,
        vec![
            block(
                "b0",
                vec![Instr::Const {
                    id: "v1".to_string(),
                    value: Value::Bool(true),
                }],
                Terminator::CondBr {
                    cond: "v0".to_string(),
                    then_block: "b1".to_string(),
                    else_block: "b2".to_string(),
                },
            ),
            const_block("b1", "v2", Value::I64(1)),
            const_block("b2", "v3", Value::I64(2)),
        ],
    )]);
    assert_eq!(eval(&m, "choose", &[Value::Bool(true)]), Ok(Value::I64(1)));
    assert_eq!(eval(&m, "choose", &[Value::Bool(false)]), Ok(Value::I64(2)));
}

#[test]
fn unit_return() {
    let m = module(vec![function(
        "f0",
        vec![],
        ValueType::Unit,
        vec![const_block("b0", "v0", Value::Unit)],
    )]);
    assert_eq!(eval(&m, "f0", &[]), Ok(Value::Unit));
}

#[test]
fn let_binding_used_in_return() {
    let m = module(vec![function(
        "f0",
        vec![],
        ValueType::I64,
        vec![block(
            "b0",
            vec![
                Instr::Const {
                    id: "v0".to_string(),
                    value: Value::I64(7),
                },
                Instr::Let {
                    id: "v1".to_string(),
                    value: "v0".to_string(),
                },
            ],
            Terminator::Return("v1".to_string()),
        )],
    )]);
    assert_eq!(eval(&m, "f0", &[]), Ok(Value::I64(7)));
}

#[test]
fn call_to_another_function_in_same_module() {
    let m = module(vec![
        function(
            "caller",
            vec![Param {
                id: "v0".to_string(),
                ty: ValueType::I64,
            }],
            ValueType::I64,
            vec![block(
                "b0",
                vec![Instr::Call {
                    id: "v1".to_string(),
                    callee: "add_one".to_string(),
                    arguments: vec!["v0".to_string()],
                }],
                Terminator::Return("v1".to_string()),
            )],
        ),
        function(
            "add_one",
            vec![Param {
                id: "v0".to_string(),
                ty: ValueType::I64,
            }],
            ValueType::I64,
            vec![block(
                "b0",
                vec![
                    Instr::Const {
                        id: "v1".to_string(),
                        value: Value::I64(1),
                    },
                    Instr::BinOp {
                        id: "v2".to_string(),
                        op: BinOp::Add,
                        operands: ["v0".to_string(), "v1".to_string()],
                    },
                ],
                Terminator::Return("v2".to_string()),
            )],
        ),
    ]);
    assert_eq!(eval(&m, "caller", &[Value::I64(41)]), Ok(Value::I64(42)));
}

#[test]
fn recursive_call_terminates() {
    // fact(n) = if n < 2 { 1 } else { n * fact(n - 1) }
    let m = module(vec![function(
        "fact",
        vec![Param {
            id: "v0".to_string(),
            ty: ValueType::I64,
        }],
        ValueType::I64,
        vec![
            block(
                "b0",
                vec![
                    Instr::Const {
                        id: "v1".to_string(),
                        value: Value::I64(2),
                    },
                    Instr::BinOp {
                        id: "v2".to_string(),
                        op: BinOp::Lt,
                        operands: ["v0".to_string(), "v1".to_string()],
                    },
                ],
                Terminator::CondBr {
                    cond: "v2".to_string(),
                    then_block: "base".to_string(),
                    else_block: "rec".to_string(),
                },
            ),
            const_block("base", "v3", Value::I64(1)),
            block(
                "rec",
                vec![
                    Instr::Const {
                        id: "v4".to_string(),
                        value: Value::I64(1),
                    },
                    Instr::BinOp {
                        id: "v5".to_string(),
                        op: BinOp::Sub,
                        operands: ["v0".to_string(), "v4".to_string()],
                    },
                    Instr::Call {
                        id: "v6".to_string(),
                        callee: "fact".to_string(),
                        arguments: vec!["v5".to_string()],
                    },
                    Instr::BinOp {
                        id: "v7".to_string(),
                        op: BinOp::Mul,
                        operands: ["v0".to_string(), "v6".to_string()],
                    },
                ],
                Terminator::Return("v7".to_string()),
            ),
        ],
    )]);
    assert_eq!(eval(&m, "fact", &[Value::I64(5)]), Ok(Value::I64(120)));
}

#[test]
fn call_depth_exceeded_on_runaway_recursion() {
    // DB-1.0 adds byte-sequence and function values to `Value`, so a debug
    // VM frame is larger; the 256-frame limit is exercised on a thread with a
    // declared stack (the harness binary runs on the main thread stack).
    let handle = std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let m = module(vec![function(
                "loop",
                vec![],
                ValueType::Unit,
                vec![block(
                    "b0",
                    vec![Instr::Call {
                        id: "v0".to_string(),
                        callee: "loop".to_string(),
                        arguments: vec![],
                    }],
                    Terminator::Return("v0".to_string()),
                )],
            )]);
            let error = eval(&m, "loop", &[]).expect_err("recursion must hit the depth limit");
            assert_eq!(error.code, VmErrorCode::CallDepthExceeded);
        })
        .expect("spawn test thread");
    handle.join().expect("recursion test thread panicked");
}

#[test]
fn deterministic_same_input_twice() {
    let m = module(vec![function(
        "f0",
        vec![Param {
            id: "v0".to_string(),
            ty: ValueType::I64,
        }],
        ValueType::I64,
        vec![block(
            "b0",
            vec![
                Instr::Const {
                    id: "v1".to_string(),
                    value: Value::I64(3),
                },
                Instr::BinOp {
                    id: "v2".to_string(),
                    op: BinOp::Mul,
                    operands: ["v0".to_string(), "v1".to_string()],
                },
            ],
            Terminator::Return("v2".to_string()),
        )],
    )]);
    let first = eval(&m, "f0", &[Value::I64(14)]);
    let second = eval(&m, "f0", &[Value::I64(14)]);
    assert_eq!(first, Ok(Value::I64(42)));
    assert_eq!(first, second);
}

#[test]
fn error_unknown_function() {
    let m = module(vec![function(
        "f0",
        vec![],
        ValueType::Unit,
        vec![const_block("b0", "v0", Value::Unit)],
    )]);
    let error = eval(&m, "missing", &[]).expect_err("unknown function");
    assert_eq!(error.code, VmErrorCode::UnknownFunction);
    assert_eq!(error.code.as_str(), "VM-01");
}

#[test]
fn error_unknown_block() {
    let m = Module {
        module_id: "test".to_string(),
        functions: vec![Function {
            id: "f0".to_string(),
            name: "f0".to_string(),
            params: vec![],
            result: ValueType::Unit,
            entry_block: "b0".to_string(),
            blocks: vec![Block {
                id: "b0".to_string(),
                instructions: vec![Instr::Const {
                    id: "v0".to_string(),
                    value: Value::Bool(true),
                }],
                terminator: Terminator::CondBr {
                    cond: "v0".to_string(),
                    then_block: "missing".to_string(),
                    else_block: "b0".to_string(),
                },
            }],
        }],
    };
    let error = eval(&m, "f0", &[]).expect_err("unknown block");
    assert_eq!(error.code, VmErrorCode::UnknownBlock);
    assert_eq!(error.code.as_str(), "VM-02");
}

#[test]
fn error_undefined_value() {
    let m = module(vec![function(
        "f0",
        vec![],
        ValueType::I64,
        vec![block("b0", vec![], Terminator::Return("v9".to_string()))],
    )]);
    let error = eval(&m, "f0", &[]).expect_err("undefined value");
    assert_eq!(error.code, VmErrorCode::UndefinedValue);
    assert_eq!(error.code.as_str(), "VM-03");
}

#[test]
fn error_duplicate_definition() {
    let m = module(vec![function(
        "f0",
        vec![],
        ValueType::I64,
        vec![block(
            "b0",
            vec![
                Instr::Const {
                    id: "v0".to_string(),
                    value: Value::I64(1),
                },
                Instr::Const {
                    id: "v0".to_string(),
                    value: Value::I64(2),
                },
            ],
            Terminator::Return("v0".to_string()),
        )],
    )]);
    let error = eval(&m, "f0", &[]).expect_err("duplicate definition");
    assert_eq!(error.code, VmErrorCode::DuplicateDefinition);
    assert_eq!(error.code.as_str(), "VM-04");
}

#[test]
fn error_type_mismatch() {
    let m = module(vec![function(
        "f0",
        vec![],
        ValueType::I64,
        vec![block(
            "b0",
            vec![
                Instr::Const {
                    id: "v0".to_string(),
                    value: Value::Bool(true),
                },
                Instr::Const {
                    id: "v1".to_string(),
                    value: Value::I64(1),
                },
                Instr::BinOp {
                    id: "v2".to_string(),
                    op: BinOp::Add,
                    operands: ["v0".to_string(), "v1".to_string()],
                },
            ],
            Terminator::Return("v2".to_string()),
        )],
    )]);
    let error = eval(&m, "f0", &[]).expect_err("type mismatch");
    assert_eq!(error.code, VmErrorCode::TypeMismatch);
    assert_eq!(error.code.as_str(), "VM-05");
}

#[test]
fn error_type_mismatch_on_argument() {
    let m = module(vec![function(
        "f0",
        vec![Param {
            id: "v0".to_string(),
            ty: ValueType::I64,
        }],
        ValueType::I64,
        vec![block("b0", vec![], Terminator::Return("v0".to_string()))],
    )]);
    let error = eval(&m, "f0", &[Value::Bool(true)]).expect_err("argument type mismatch");
    assert_eq!(error.code, VmErrorCode::TypeMismatch);
}

#[test]
fn error_arity_mismatch() {
    let m = module(vec![function(
        "f0",
        vec![Param {
            id: "v0".to_string(),
            ty: ValueType::I64,
        }],
        ValueType::I64,
        vec![block("b0", vec![], Terminator::Return("v0".to_string()))],
    )]);
    let error = eval(&m, "f0", &[]).expect_err("arity mismatch");
    assert_eq!(error.code, VmErrorCode::ArityMismatch);
    assert_eq!(error.code.as_str(), "VM-06");
}

#[test]
fn error_arithmetic_overflow() {
    let overflow_module = module(vec![function(
        "f0",
        vec![],
        ValueType::I64,
        vec![block(
            "b0",
            vec![
                Instr::Const {
                    id: "v0".to_string(),
                    value: Value::I64(i64::MAX),
                },
                Instr::Const {
                    id: "v1".to_string(),
                    value: Value::I64(1),
                },
                Instr::BinOp {
                    id: "v2".to_string(),
                    op: BinOp::Add,
                    operands: ["v0".to_string(), "v1".to_string()],
                },
            ],
            Terminator::Return("v2".to_string()),
        )],
    )]);
    let error = eval(&overflow_module, "f0", &[]).expect_err("overflow");
    assert_eq!(error.code, VmErrorCode::ArithmeticOverflow);
    assert_eq!(error.code.as_str(), "VM-07");
}

#[test]
fn error_invalid_module() {
    let m = Module {
        module_id: String::new(),
        functions: vec![],
    };
    let error = eval(&m, "f0", &[]).expect_err("empty module id");
    assert_eq!(error.code, VmErrorCode::InvalidModule);
    assert_eq!(error.code.as_str(), "VM-09");
}

#[test]
fn db10_bytes_conversions_and_equality() {
    let i64_ty = ValueType::I64;
    let m = module(vec![function(
        "f0",
        vec![],
        i64_ty,
        vec![
            block(
                "b0",
                vec![
                    Instr::Const {
                        id: "v0".to_string(),
                        value: Value::Text(b"ab".to_vec()),
                    },
                    Instr::BytesFromText {
                        id: "v1".to_string(),
                        text: "v0".to_string(),
                    },
                    Instr::TextFromBytes {
                        id: "v2".to_string(),
                        bytes: "v1".to_string(),
                    },
                    Instr::BytesFromText {
                        id: "v3".to_string(),
                        text: "v2".to_string(),
                    },
                    Instr::BytesEq {
                        id: "v4".to_string(),
                        op: BytesEqOp::Eq,
                        operands: ["v1".to_string(), "v3".to_string()],
                    },
                    Instr::BytesEq {
                        id: "v5".to_string(),
                        op: BytesEqOp::Ne,
                        operands: ["v1".to_string(), "v1".to_string()],
                    },
                ],
                Terminator::CondBr {
                    cond: "v4".to_string(),
                    then_block: "b1".to_string(),
                    else_block: "b2".to_string(),
                },
            ),
            block(
                "b1",
                vec![],
                Terminator::CondBr {
                    cond: "v5".to_string(),
                    then_block: "b2".to_string(),
                    else_block: "b3".to_string(),
                },
            ),
            const_block("b2", "v6", Value::I64(99)),
            const_block("b3", "v7", Value::I64(16)),
        ],
    )]);
    assert_eq!(eval(&m, "f0", &[]), Ok(Value::I64(16)));
}

#[test]
fn db10_fn_ref_and_call_indirect() {
    let m = module(vec![
        function(
            "f0",
            vec![],
            ValueType::I64,
            vec![block(
                "b0",
                vec![
                    Instr::FnRef {
                        id: "v0".to_string(),
                        symbol: "f1".to_string(),
                    },
                    Instr::Const {
                        id: "v1".to_string(),
                        value: Value::I64(41),
                    },
                    Instr::CallIndirect {
                        id: "v2".to_string(),
                        callee: "v0".to_string(),
                        arguments: vec!["v1".to_string()],
                    },
                ],
                Terminator::Return("v2".to_string()),
            )],
        ),
        function(
            "f1",
            vec![Param {
                id: "v0".to_string(),
                ty: ValueType::I64,
            }],
            ValueType::I64,
            vec![block(
                "b0",
                vec![
                    Instr::Const {
                        id: "v1".to_string(),
                        value: Value::I64(1),
                    },
                    Instr::BinOp {
                        id: "v2".to_string(),
                        op: BinOp::Add,
                        operands: ["v0".to_string(), "v1".to_string()],
                    },
                ],
                Terminator::Return("v2".to_string()),
            )],
        ),
    ]);
    assert_eq!(eval(&m, "f0", &[]), Ok(Value::I64(42)));

    // A non-function callee is a deterministic type error (VM-05).
    let bad = module(vec![function(
        "f0",
        vec![],
        ValueType::I64,
        vec![block(
            "b0",
            vec![
                Instr::Const {
                    id: "v0".to_string(),
                    value: Value::I64(1),
                },
                Instr::CallIndirect {
                    id: "v1".to_string(),
                    callee: "v0".to_string(),
                    arguments: vec![],
                },
            ],
            Terminator::Return("v1".to_string()),
        )],
    )]);
    let error = eval(&bad, "f0", &[]).expect_err("non-fn callee must fail");
    assert_eq!(error.code, VmErrorCode::TypeMismatch);
}

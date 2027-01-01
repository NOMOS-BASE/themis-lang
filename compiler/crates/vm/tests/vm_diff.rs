use themis_bytecode::{
    encode, Container, ErrorCode, Header, Provenance, Section, TirHash, ValidationCode, CODE_TAG,
    FORMAT_VERSION, MAGIC, REQUIRED_BIT, REQUIRED_TAG, SCHEMA_VERSION,
};
use themis_vm::{
    eval, execute_container, run_bytes, BinOp, Block, ExecError, Function, Instr, Module, Param,
    Terminator, Value, ValueType, VmErrorCode,
};

const MODULE_ID: &str = "m.diff";
const GENERATION_ID: &str = "g.diff";

fn q(text: &str) -> String {
    format!("\"{}\"", text)
}

fn type_token(ty: ValueType) -> &'static str {
    match ty {
        ValueType::I64 => "i64",
        ValueType::Bool => "bool",
        ValueType::Unit => "unit",
        ValueType::Text => "text",
        ValueType::Bytes => "bytes",
        ValueType::Fn => "fn",
    }
}

fn op_token(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "add",
        BinOp::Sub => "sub",
        BinOp::Mul => "mul",
        BinOp::Eq => "eq",
        BinOp::Lt => "lt",
    }
}

fn literal_json(value: &Value) -> String {
    match value {
        Value::I64(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Unit => q("unit"),
        Value::Text(bytes) => q(&String::from_utf8_lossy(bytes)),
        Value::Bytes(bytes) => q(&bytes
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect::<String>()),
        Value::Fn(id) => q(id),
    }
}

struct FuncSpec {
    id: String,
    params: Vec<(String, ValueType)>,
    result: ValueType,
}

fn func(id: &str, params: &[(&str, ValueType)], result: ValueType) -> FuncSpec {
    FuncSpec {
        id: id.to_string(),
        params: params
            .iter()
            .map(|(id, ty)| (id.to_string(), *ty))
            .collect(),
        result,
    }
}

struct BBody {
    items: Vec<BItem>,
    term: Option<BTerm>,
}

enum BTerm {
    Return(String),
    CondBr {
        cond: String,
        if_label: String,
        else_label: String,
    },
}

enum BItem {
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
        cmp: &'static str,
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
        body: BBody,
    },
    Loop {
        label: String,
        body: BBody,
    },
    If {
        label: String,
        cond: String,
        then_body: BBody,
        else_body: BBody,
    },
}

fn body_json(body: &BBody) -> String {
    let items = body
        .items
        .iter()
        .map(item_json)
        .collect::<Vec<_>>()
        .join(",");
    let mut out = format!("{{\"items\":[{}]", items);
    if let Some(term) = &body.term {
        out.push_str(",\"term\":");
        out.push_str(&term_json(term));
    }
    out.push('}');
    out
}

fn item_json(item: &BItem) -> String {
    match item {
        BItem::Const { id, value } => format!(
            "{{\"op\":\"const\",\"id\":{},\"type\":{},\"literal\":{}}}",
            q(id),
            q(type_token(value.value_type())),
            literal_json(value)
        ),
        BItem::Let { id, value } => {
            format!("{{\"op\":\"let\",\"id\":{},\"value\":{}}}", q(id), q(value))
        }
        BItem::Binop { id, op, lhs, rhs } => format!(
            "{{\"op\":\"binop\",\"id\":{},\"binop\":{},\"lhs\":{},\"rhs\":{}}}",
            q(id),
            q(op_token(*op)),
            q(lhs),
            q(rhs)
        ),
        BItem::Call { id, callee, args } => {
            let args = args.iter().map(|arg| q(arg)).collect::<Vec<_>>().join(",");
            format!(
                "{{\"op\":\"call\",\"id\":{},\"callee\":{},\"args\":[{}]}}",
                q(id),
                q(callee),
                args
            )
        }
        BItem::BytesFromText { id, text } => format!(
            "{{\"op\":\"bytes_from_text\",\"id\":{},\"text\":{}}}",
            q(id),
            q(text)
        ),
        BItem::TextFromBytes { id, bytes } => format!(
            "{{\"op\":\"text_from_bytes\",\"id\":{},\"bytes\":{}}}",
            q(id),
            q(bytes)
        ),
        BItem::BytesEq { id, cmp, lhs, rhs } => format!(
            "{{\"op\":\"bytes_eq\",\"id\":{},\"cmp\":{},\"lhs\":{},\"rhs\":{}}}",
            q(id),
            q(cmp),
            q(lhs),
            q(rhs)
        ),
        BItem::FnRef { id, symbol } => format!(
            "{{\"op\":\"fn_ref\",\"id\":{},\"symbol\":{}}}",
            q(id),
            q(symbol)
        ),
        BItem::CallIndirect { id, callee, args } => {
            let args = args.iter().map(|arg| q(arg)).collect::<Vec<_>>().join(",");
            format!(
                "{{\"op\":\"call_indirect\",\"id\":{},\"callee\":{},\"args\":[{}]}}",
                q(id),
                q(callee),
                args
            )
        }
        BItem::Block { label, body } => {
            format!(
                "{{\"op\":\"block\",\"label\":{},\"body\":{}}}",
                q(label),
                body_json(body)
            )
        }
        BItem::Loop { label, body } => {
            format!(
                "{{\"op\":\"loop\",\"label\":{},\"body\":{}}}",
                q(label),
                body_json(body)
            )
        }
        BItem::If {
            label,
            cond,
            then_body,
            else_body,
        } => format!(
            "{{\"op\":\"if\",\"label\":{},\"cond\":{},\"then\":{},\"else\":{}}}",
            q(label),
            q(cond),
            body_json(then_body),
            body_json(else_body)
        ),
    }
}

fn term_json(term: &BTerm) -> String {
    match term {
        BTerm::Return(value) => format!("{{\"op\":\"return\",\"value\":{}}}", q(value)),
        BTerm::CondBr {
            cond,
            if_label,
            else_label,
        } => format!(
            "{{\"op\":\"cond_br\",\"cond\":{},\"if\":{},\"else\":{}}}",
            q(cond),
            q(if_label),
            q(else_label)
        ),
    }
}

fn module_json(funcs: &[FuncSpec], exports: &[(&str, &str)]) -> String {
    let exports = exports
        .iter()
        .map(|(symbol, function_id)| {
            format!(
                "{{\"symbol\":{},\"function_id\":{}}}",
                q(symbol),
                q(function_id)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let functions = funcs
        .iter()
        .map(|spec| {
            let params = spec
                .params
                .iter()
                .map(|(id, ty)| format!("{{\"id\":{},\"type\":{}}}", q(id), q(type_token(*ty))))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"function_id\":{},\"params\":[{}],\"result\":{}}}",
                q(&spec.id),
                params,
                q(type_token(spec.result))
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let mut facts = Vec::new();
    for spec in funcs {
        for obligation in ["ownership", "lifetime", "effect", "capability"] {
            facts.push(format!(
                "{{\"obligation\":\"{}\",\"subject\":{},\"fragment\":\"in\",\"analysis\":\"complete\",\"coverage\":\"absent\"}}",
                obligation,
                q(&spec.id)
            ));
        }
    }
    format!(
        "{{\"kind\":\"module\",\"module_id\":{},\"generation_id\":{},\"exports\":[{}],\"functions\":[{}],\"facts\":[{}]}}",
        q(MODULE_ID),
        q(GENERATION_ID),
        exports,
        functions,
        facts.join(",")
    )
}

fn code_json(bodies: &[(&str, BBody)]) -> String {
    let functions = bodies
        .iter()
        .map(|(function_id, body)| {
            format!(
                "{{\"function_id\":{},\"body\":{}}}",
                q(function_id),
                body_json(body)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{{\"kind\":\"code\",\"functions\":[{}]}}", functions)
}

fn build_container(
    funcs: &[FuncSpec],
    exports: &[(&str, &str)],
    bodies: &[(&str, BBody)],
) -> Container {
    let module_payload = module_json(funcs, exports);
    let code_payload = code_json(bodies);
    Container {
        magic: MAGIC.to_string(),
        format_version: FORMAT_VERSION.to_string(),
        schema_version: SCHEMA_VERSION.to_string(),
        header: Header {
            module_id: MODULE_ID.to_string(),
            generation_id: GENERATION_ID.to_string(),
            tir_hash: TirHash {
                canonicalization_version: "0.0.5".to_string(),
                hash_algorithm: "sha-256".to_string(),
                digest: "a".repeat(64),
            },
            provenance: Provenance {
                compiler_version: "0.0.1".to_string(),
                toolchain_pin: None,
            },
        },
        sections: vec![
            Section {
                tag: REQUIRED_TAG,
                flags: REQUIRED_BIT,
                payload: module_payload.into_bytes(),
            },
            Section {
                tag: CODE_TAG,
                flags: 0,
                payload: code_payload.into_bytes(),
            },
        ],
    }
}

fn tir_block(id: &str, instructions: Vec<Instr>, terminator: Terminator) -> Block {
    Block {
        id: id.to_string(),
        instructions,
        terminator,
    }
}

fn tir_fn(id: &str, params: Vec<Param>, result: ValueType, blocks: Vec<Block>) -> Function {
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

fn tir_module(functions: Vec<Function>) -> Module {
    Module {
        module_id: MODULE_ID.to_string(),
        functions,
    }
}

fn param(id: &str, ty: ValueType) -> Param {
    Param {
        id: id.to_string(),
        ty,
    }
}

fn cst(id: &str, value: Value) -> BItem {
    BItem::Const {
        id: id.to_string(),
        value,
    }
}

fn tir_cst(id: &str, value: Value) -> Instr {
    Instr::Const {
        id: id.to_string(),
        value,
    }
}

fn assert_diff(tir: &Module, container: &Container, entry: &str, args: &[Value]) {
    let tir_result = eval(tir, entry, args);
    let vm_result = execute_container(container, entry, args);
    match (&tir_result, &vm_result) {
        (Ok(left), Ok(right)) => assert_eq!(left, right),
        (Err(left), Err(right)) => {
            assert!(matches!(right, ExecError::Vm(_)));
            assert_eq!(left.code.as_str(), right.code());
        }
        _ => panic!(
            "VM-DIFF-01 mismatch for {}: tir={:?} vm={:?}",
            entry, tir_result, vm_result
        ),
    }
}

fn expect_vm_code(result: Result<Value, ExecError>, expected: &str) {
    match result {
        Err(error @ ExecError::Vm(_)) => {
            assert_eq!(error.code(), expected);
        }
        other => panic!("expected VM error {}, got {:?}", expected, other),
    }
}

fn rec_tir() -> Module {
    tir_module(vec![tir_fn(
        "fn.rec",
        vec![param("v0", ValueType::I64)],
        ValueType::I64,
        vec![
            tir_block(
                "b0",
                vec![
                    tir_cst("vbase", Value::I64(1)),
                    Instr::BinOp {
                        id: "vcond".to_string(),
                        op: BinOp::Lt,
                        operands: ["v0".to_string(), "vbase".to_string()],
                    },
                ],
                Terminator::CondBr {
                    cond: "vcond".to_string(),
                    then_block: "base".to_string(),
                    else_block: "rec".to_string(),
                },
            ),
            tir_block(
                "base",
                vec![tir_cst("vone", Value::I64(0))],
                Terminator::Return("vone".to_string()),
            ),
            tir_block(
                "rec",
                vec![
                    tir_cst("v1", Value::I64(1)),
                    Instr::BinOp {
                        id: "v2".to_string(),
                        op: BinOp::Sub,
                        operands: ["v0".to_string(), "v1".to_string()],
                    },
                    Instr::Call {
                        id: "v3".to_string(),
                        callee: "fn.rec".to_string(),
                        arguments: vec!["v2".to_string()],
                    },
                ],
                Terminator::Return("v3".to_string()),
            ),
        ],
    )])
}

fn rec_container() -> Container {
    build_container(
        &[func("fn.rec", &[("v0", ValueType::I64)], ValueType::I64)],
        &[("sym.rec", "fn.rec")],
        &[(
            "fn.rec",
            BBody {
                items: vec![
                    cst("vbase", Value::I64(1)),
                    BItem::Binop {
                        id: "vcond".to_string(),
                        op: BinOp::Lt,
                        lhs: "v0".to_string(),
                        rhs: "vbase".to_string(),
                    },
                    BItem::If {
                        label: "if0".to_string(),
                        cond: "vcond".to_string(),
                        then_body: BBody {
                            items: vec![cst("vone", Value::I64(0))],
                            term: Some(BTerm::Return("vone".to_string())),
                        },
                        else_body: BBody {
                            items: vec![
                                cst("v1", Value::I64(1)),
                                BItem::Binop {
                                    id: "v2".to_string(),
                                    op: BinOp::Sub,
                                    lhs: "v0".to_string(),
                                    rhs: "v1".to_string(),
                                },
                                BItem::Call {
                                    id: "v3".to_string(),
                                    callee: "sym.rec".to_string(),
                                    args: vec!["v2".to_string()],
                                },
                            ],
                            term: Some(BTerm::Return("v3".to_string())),
                        },
                    },
                ],
                term: Some(BTerm::Return("vbase".to_string())),
            },
        )],
    )
}

#[test]
fn vm_diff_01() {
    for (value, ty) in [
        (Value::I64(42), ValueType::I64),
        (Value::Bool(true), ValueType::Bool),
        (Value::Unit, ValueType::Unit),
    ] {
        let tir = tir_module(vec![tir_fn(
            "f0",
            vec![],
            ty,
            vec![tir_block(
                "b0",
                vec![tir_cst("v0", value.clone())],
                Terminator::Return("v0".to_string()),
            )],
        )]);
        let container = build_container(
            &[func("f0", &[], ty)],
            &[("sym.f0", "f0")],
            &[(
                "f0",
                BBody {
                    items: vec![cst("v0", value.clone())],
                    term: Some(BTerm::Return("v0".to_string())),
                },
            )],
        );
        assert_diff(&tir, &container, "f0", &[]);
        assert_eq!(execute_container(&container, "f0", &[]), Ok(value.clone()));
    }

    let let_tir = tir_module(vec![tir_fn(
        "f0",
        vec![],
        ValueType::I64,
        vec![tir_block(
            "b0",
            vec![
                tir_cst("v0", Value::I64(7)),
                Instr::Let {
                    id: "v1".to_string(),
                    value: "v0".to_string(),
                },
            ],
            Terminator::Return("v1".to_string()),
        )],
    )]);
    let let_container = build_container(
        &[func("f0", &[], ValueType::I64)],
        &[("sym.f0", "f0")],
        &[(
            "f0",
            BBody {
                items: vec![
                    cst("v0", Value::I64(7)),
                    BItem::Let {
                        id: "v1".to_string(),
                        value: "v0".to_string(),
                    },
                ],
                term: Some(BTerm::Return("v1".to_string())),
            },
        )],
    );
    assert_diff(&let_tir, &let_container, "f0", &[]);

    for (op, result_ty, lhs, rhs, expected) in [
        (BinOp::Add, ValueType::I64, 2, 3, Value::I64(5)),
        (BinOp::Sub, ValueType::I64, 2, 5, Value::I64(-3)),
        (BinOp::Mul, ValueType::I64, 6, 7, Value::I64(42)),
        (BinOp::Eq, ValueType::Bool, 4, 4, Value::Bool(true)),
        (BinOp::Eq, ValueType::Bool, 4, 5, Value::Bool(false)),
        (BinOp::Lt, ValueType::Bool, 4, 5, Value::Bool(true)),
        (BinOp::Lt, ValueType::Bool, 5, 5, Value::Bool(false)),
    ] {
        let tir = tir_module(vec![tir_fn(
            "f0",
            vec![],
            result_ty,
            vec![tir_block(
                "b0",
                vec![
                    tir_cst("v0", Value::I64(lhs)),
                    tir_cst("v1", Value::I64(rhs)),
                    Instr::BinOp {
                        id: "v2".to_string(),
                        op,
                        operands: ["v0".to_string(), "v1".to_string()],
                    },
                ],
                Terminator::Return("v2".to_string()),
            )],
        )]);
        let container = build_container(
            &[func("f0", &[], result_ty)],
            &[("sym.f0", "f0")],
            &[(
                "f0",
                BBody {
                    items: vec![
                        cst("v0", Value::I64(lhs)),
                        cst("v1", Value::I64(rhs)),
                        BItem::Binop {
                            id: "v2".to_string(),
                            op,
                            lhs: "v0".to_string(),
                            rhs: "v1".to_string(),
                        },
                    ],
                    term: Some(BTerm::Return("v2".to_string())),
                },
            )],
        );
        assert_diff(&tir, &container, "f0", &[]);
        assert_eq!(execute_container(&container, "f0", &[]), Ok(expected));
    }

    let if_tir = tir_module(vec![tir_fn(
        "choose",
        vec![param("v0", ValueType::Bool)],
        ValueType::I64,
        vec![
            tir_block(
                "b0",
                vec![],
                Terminator::CondBr {
                    cond: "v0".to_string(),
                    then_block: "b_then".to_string(),
                    else_block: "b_else".to_string(),
                },
            ),
            tir_block(
                "b_then",
                vec![tir_cst("v1", Value::I64(1))],
                Terminator::Return("v1".to_string()),
            ),
            tir_block(
                "b_else",
                vec![tir_cst("v2", Value::I64(2))],
                Terminator::Return("v2".to_string()),
            ),
        ],
    )]);
    let if_container = build_container(
        &[func("choose", &[("v0", ValueType::Bool)], ValueType::I64)],
        &[("sym.choose", "choose")],
        &[(
            "choose",
            BBody {
                items: vec![
                    cst("v3", Value::I64(0)),
                    BItem::If {
                        label: "if0".to_string(),
                        cond: "v0".to_string(),
                        then_body: BBody {
                            items: vec![cst("v1", Value::I64(1))],
                            term: Some(BTerm::Return("v1".to_string())),
                        },
                        else_body: BBody {
                            items: vec![cst("v2", Value::I64(2))],
                            term: Some(BTerm::Return("v2".to_string())),
                        },
                    },
                ],
                term: Some(BTerm::Return("v3".to_string())),
            },
        )],
    );
    assert_diff(&if_tir, &if_container, "choose", &[Value::Bool(true)]);
    assert_diff(&if_tir, &if_container, "choose", &[Value::Bool(false)]);
    assert_eq!(
        execute_container(&if_container, "choose", &[Value::Bool(true)]),
        Ok(Value::I64(1))
    );
    assert_eq!(
        execute_container(&if_container, "choose", &[Value::Bool(false)]),
        Ok(Value::I64(2))
    );

    let call_tir = tir_module(vec![
        tir_fn(
            "fn.caller",
            vec![param("v0", ValueType::I64)],
            ValueType::I64,
            vec![tir_block(
                "b0",
                vec![Instr::Call {
                    id: "v1".to_string(),
                    callee: "fn.add_one".to_string(),
                    arguments: vec!["v0".to_string()],
                }],
                Terminator::Return("v1".to_string()),
            )],
        ),
        tir_fn(
            "fn.add_one",
            vec![param("v0", ValueType::I64)],
            ValueType::I64,
            vec![tir_block(
                "b0",
                vec![
                    tir_cst("v1", Value::I64(1)),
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
    let call_container = build_container(
        &[
            func("fn.caller", &[("v0", ValueType::I64)], ValueType::I64),
            func("fn.add_one", &[("v0", ValueType::I64)], ValueType::I64),
        ],
        &[("sym.add_one", "fn.add_one"), ("sym.caller", "fn.caller")],
        &[
            (
                "fn.caller",
                BBody {
                    items: vec![BItem::Call {
                        id: "v1".to_string(),
                        callee: "sym.add_one".to_string(),
                        args: vec!["v0".to_string()],
                    }],
                    term: Some(BTerm::Return("v1".to_string())),
                },
            ),
            (
                "fn.add_one",
                BBody {
                    items: vec![
                        cst("v1", Value::I64(1)),
                        BItem::Binop {
                            id: "v2".to_string(),
                            op: BinOp::Add,
                            lhs: "v0".to_string(),
                            rhs: "v1".to_string(),
                        },
                    ],
                    term: Some(BTerm::Return("v2".to_string())),
                },
            ),
        ],
    );
    assert_diff(&call_tir, &call_container, "fn.caller", &[Value::I64(41)]);
    assert_eq!(
        execute_container(&call_container, "fn.caller", &[Value::I64(41)]),
        Ok(Value::I64(42))
    );

    let nested_tir = tir_module(vec![tir_fn(
        "fn.nested",
        vec![],
        ValueType::I64,
        vec![tir_block(
            "b0",
            vec![tir_cst("v0", Value::I64(2))],
            Terminator::Return("v0".to_string()),
        )],
    )]);
    let nested_container = build_container(
        &[func("fn.nested", &[], ValueType::I64)],
        &[("sym.nested", "fn.nested")],
        &[(
            "fn.nested",
            BBody {
                items: vec![
                    cst("v0", Value::I64(2)),
                    BItem::Block {
                        label: "outer".to_string(),
                        body: BBody {
                            items: vec![
                                cst("v9", Value::I64(99)),
                                BItem::Block {
                                    label: "inner".to_string(),
                                    body: BBody {
                                        items: vec![cst("v10", Value::I64(100))],
                                        term: None,
                                    },
                                },
                            ],
                            term: None,
                        },
                    },
                ],
                term: Some(BTerm::Return("v0".to_string())),
            },
        )],
    );
    assert_diff(&nested_tir, &nested_container, "fn.nested", &[]);
    assert_eq!(
        execute_container(&nested_container, "fn.nested", &[]),
        Ok(Value::I64(2))
    );

    let nested_ret_tir = tir_module(vec![tir_fn(
        "fn.nested_ret",
        vec![],
        ValueType::I64,
        vec![tir_block(
            "b0",
            vec![
                tir_cst("v0", Value::I64(2)),
                tir_cst("v1", Value::I64(3)),
                Instr::BinOp {
                    id: "v2".to_string(),
                    op: BinOp::Add,
                    operands: ["v0".to_string(), "v1".to_string()],
                },
            ],
            Terminator::Return("v2".to_string()),
        )],
    )]);
    let nested_ret_container = build_container(
        &[func("fn.nested_ret", &[], ValueType::I64)],
        &[("sym.nested_ret", "fn.nested_ret")],
        &[(
            "fn.nested_ret",
            BBody {
                items: vec![
                    cst("v9", Value::I64(0)),
                    BItem::Block {
                        label: "outer".to_string(),
                        body: BBody {
                            items: vec![
                                cst("v0", Value::I64(2)),
                                BItem::Block {
                                    label: "inner".to_string(),
                                    body: BBody {
                                        items: vec![
                                            cst("v1", Value::I64(3)),
                                            BItem::Binop {
                                                id: "v2".to_string(),
                                                op: BinOp::Add,
                                                lhs: "v0".to_string(),
                                                rhs: "v1".to_string(),
                                            },
                                        ],
                                        term: Some(BTerm::Return("v2".to_string())),
                                    },
                                },
                            ],
                            term: None,
                        },
                    },
                ],
                term: Some(BTerm::Return("v9".to_string())),
            },
        )],
    );
    assert_diff(&nested_ret_tir, &nested_ret_container, "fn.nested_ret", &[]);
    assert_eq!(
        execute_container(&nested_ret_container, "fn.nested_ret", &[]),
        Ok(Value::I64(5))
    );

    let branch_tir = tir_module(vec![tir_fn(
        "fn.branch",
        vec![param("c", ValueType::Bool)],
        ValueType::I64,
        vec![
            tir_block(
                "b0",
                vec![
                    tir_cst("vret", Value::I64(10)),
                    tir_cst("v1", Value::I64(1)),
                    Instr::Let {
                        id: "v2".to_string(),
                        value: "v1".to_string(),
                    },
                ],
                Terminator::CondBr {
                    cond: "c".to_string(),
                    then_block: "cont".to_string(),
                    else_block: "cont".to_string(),
                },
            ),
            tir_block("cont", vec![], Terminator::Return("vret".to_string())),
        ],
    )]);
    let branch_container = build_container(
        &[func("fn.branch", &[("c", ValueType::Bool)], ValueType::I64)],
        &[("sym.branch", "fn.branch")],
        &[(
            "fn.branch",
            BBody {
                items: vec![
                    cst("vret", Value::I64(10)),
                    BItem::Block {
                        label: "blk".to_string(),
                        body: BBody {
                            items: vec![
                                cst("v1", Value::I64(1)),
                                BItem::Let {
                                    id: "v2".to_string(),
                                    value: "v1".to_string(),
                                },
                            ],
                            term: Some(BTerm::CondBr {
                                cond: "c".to_string(),
                                if_label: "blk".to_string(),
                                else_label: "blk".to_string(),
                            }),
                        },
                    },
                ],
                term: Some(BTerm::Return("vret".to_string())),
            },
        )],
    );
    assert_diff(
        &branch_tir,
        &branch_container,
        "fn.branch",
        &[Value::Bool(true)],
    );
    assert_diff(
        &branch_tir,
        &branch_container,
        "fn.branch",
        &[Value::Bool(false)],
    );

    let loop_tir = tir_module(vec![tir_fn(
        "fn.loop",
        vec![param("c", ValueType::Bool)],
        ValueType::I64,
        vec![
            tir_block(
                "b0",
                vec![tir_cst("vret", Value::I64(5)), tir_cst("v1", Value::I64(1))],
                Terminator::CondBr {
                    cond: "c".to_string(),
                    then_block: "cont".to_string(),
                    else_block: "cont".to_string(),
                },
            ),
            tir_block("cont", vec![], Terminator::Return("vret".to_string())),
        ],
    )]);
    let loop_container = build_container(
        &[func("fn.loop", &[("c", ValueType::Bool)], ValueType::I64)],
        &[("sym.loop", "fn.loop")],
        &[(
            "fn.loop",
            BBody {
                items: vec![
                    cst("vret", Value::I64(5)),
                    BItem::Block {
                        label: "outer".to_string(),
                        body: BBody {
                            items: vec![BItem::Loop {
                                label: "lp".to_string(),
                                body: BBody {
                                    items: vec![cst("v1", Value::I64(1))],
                                    term: Some(BTerm::CondBr {
                                        cond: "c".to_string(),
                                        if_label: "outer".to_string(),
                                        else_label: "outer".to_string(),
                                    }),
                                },
                            }],
                            term: None,
                        },
                    },
                ],
                term: Some(BTerm::Return("vret".to_string())),
            },
        )],
    );
    assert_diff(&loop_tir, &loop_container, "fn.loop", &[Value::Bool(true)]);
    assert_diff(&loop_tir, &loop_container, "fn.loop", &[Value::Bool(false)]);

    // DB-1.0 widens `Value`, so the 256-frame recursion check runs on a
    // thread with a declared stack (the release harness runs on the main
    // thread stack).
    let handle = std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let rec_tir = rec_tir();
            let rec_bytes = rec_container();
            for depth in [0, 1, 5, 255] {
                assert_diff(&rec_tir, &rec_bytes, "fn.rec", &[Value::I64(depth)]);
                assert_eq!(
                    execute_container(&rec_bytes, "fn.rec", &[Value::I64(depth)]),
                    Ok(Value::I64(0))
                );
            }
            assert_diff(&rec_tir, &rec_bytes, "fn.rec", &[Value::I64(256)]);
            let tir_error =
                eval(&rec_tir, "fn.rec", &[Value::I64(256)]).expect_err("tir depth trap");
            assert_eq!(tir_error.code, VmErrorCode::CallDepthExceeded);
            expect_vm_code(
                execute_container(&rec_bytes, "fn.rec", &[Value::I64(256)]),
                "VM-08",
            );
            expect_vm_code(
                run_bytes(&encode(&rec_bytes), "fn.rec", &[Value::I64(256)]),
                "VM-08",
            );
        })
        .expect("spawn recursion test thread");
    handle
        .join()
        .expect("recursion differential thread panicked");
}

#[test]
fn rejects_unvalidated_container() {
    let bad_type_container = build_container(
        &[func("fn.bad", &[], ValueType::I64)],
        &[("sym.bad", "fn.bad")],
        &[(
            "fn.bad",
            BBody {
                items: vec![
                    cst("v0", Value::Bool(true)),
                    cst("v1", Value::Bool(false)),
                    BItem::Binop {
                        id: "v2".to_string(),
                        op: BinOp::Add,
                        lhs: "v0".to_string(),
                        rhs: "v1".to_string(),
                    },
                ],
                term: Some(BTerm::Return("v2".to_string())),
            },
        )],
    );
    for result in [
        execute_container(&bad_type_container, "does.not.exist", &[]),
        execute_container(&bad_type_container, "fn.bad", &[]),
        run_bytes(&encode(&bad_type_container), "does.not.exist", &[]),
    ] {
        let error = result.expect_err("invalid type must be rejected before execution");
        assert!(matches!(
            error,
            ExecError::Validation(ref validation)
                if validation.code == ValidationCode::TypeMismatch
        ));
        assert_eq!(error.code(), "BV-TYPE-MISMATCH");
    }

    let mut bad_identity = build_container(
        &[func("fn.ok", &[], ValueType::I64)],
        &[("sym.ok", "fn.ok")],
        &[(
            "fn.ok",
            BBody {
                items: vec![cst("v0", Value::I64(1))],
                term: Some(BTerm::Return("v0".to_string())),
            },
        )],
    );
    bad_identity.header.module_id = "header.other".to_string();
    for result in [
        execute_container(&bad_identity, "does.not.exist", &[]),
        run_bytes(&encode(&bad_identity), "does.not.exist", &[]),
    ] {
        let error = result.expect_err("identity mismatch must be rejected before execution");
        assert!(matches!(
            error,
            ExecError::Validation(ref validation)
                if validation.code == ValidationCode::IdentityMismatch
        ));
        assert_eq!(error.code(), "BV-IDENTITY-MISMATCH");
    }

    let mut bad_magic = build_container(
        &[func("fn.ok", &[], ValueType::I64)],
        &[("sym.ok", "fn.ok")],
        &[(
            "fn.ok",
            BBody {
                items: vec![cst("v0", Value::I64(1))],
                term: Some(BTerm::Return("v0".to_string())),
            },
        )],
    );
    bad_magic.magic = "NOTTHEVM".to_string();
    let error = run_bytes(&encode(&bad_magic), "fn.ok", &[]).expect_err("bad magic");
    assert!(matches!(
        error,
        ExecError::Decode(ref decode) if decode.code == ErrorCode::Magic
    ));
    assert_eq!(error.code(), "BC-MAGIC");
}

#[test]
fn runtime_error_codes_stable_over_bytecode() {
    let overflow_container = build_container(
        &[func("fn.overflow", &[], ValueType::I64)],
        &[("sym.overflow", "fn.overflow")],
        &[(
            "fn.overflow",
            BBody {
                items: vec![
                    cst("v0", Value::I64(i64::MAX)),
                    cst("v1", Value::I64(1)),
                    BItem::Binop {
                        id: "v2".to_string(),
                        op: BinOp::Add,
                        lhs: "v0".to_string(),
                        rhs: "v1".to_string(),
                    },
                ],
                term: Some(BTerm::Return("v2".to_string())),
            },
        )],
    );
    expect_vm_code(
        execute_container(&overflow_container, "fn.overflow", &[]),
        "VM-07",
    );

    let depth_container = build_container(
        &[func("fn.loop", &[], ValueType::Unit)],
        &[("sym.loop", "fn.loop")],
        &[(
            "fn.loop",
            BBody {
                items: vec![BItem::Call {
                    id: "v0".to_string(),
                    callee: "sym.loop".to_string(),
                    args: vec![],
                }],
                term: Some(BTerm::Return("v0".to_string())),
            },
        )],
    );
    let depth_result = std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || execute_container(&depth_container, "fn.loop", &[]))
        .expect("spawn depth test thread")
        .join()
        .expect("depth test thread panicked");
    expect_vm_code(depth_result, "VM-08");

    let ok_container = build_container(
        &[func("fn.ok", &[("v0", ValueType::I64)], ValueType::I64)],
        &[("sym.ok", "fn.ok")],
        &[(
            "fn.ok",
            BBody {
                items: vec![],
                term: Some(BTerm::Return("v0".to_string())),
            },
        )],
    );
    expect_vm_code(execute_container(&ok_container, "fn.missing", &[]), "VM-01");
    expect_vm_code(execute_container(&ok_container, "fn.ok", &[]), "VM-06");
    expect_vm_code(
        execute_container(&ok_container, "fn.ok", &[Value::Bool(true)]),
        "VM-05",
    );
}

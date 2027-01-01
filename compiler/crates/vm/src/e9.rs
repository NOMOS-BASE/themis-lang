//! E9 measurement harness: fixed corpus, static instruction count, container
//! byte size and dispatch cost on the stack-based prototype (DR-ARCH-D02).
//!
//! The corpus is fixed in source. Instruction count is derived from the encoded
//! `code` section payload (each `"op":` record is one instruction or
//! terminator record, including structured `block`/`if` construct records).
//! Byte size is the exact length of `themis_bytecode::encode` output. Dispatch
//! cost is the wall time of `ITERATIONS` calls to `execute_container` (which,
//! per C-10, validates and re-parses the container on every call); it is run
//! `REPEATS` times and the median is reported. There is no register-based arm
//! in V1, so this is a stack-side baseline only.

use std::time::Instant;

use themis_bytecode::{
    encode, Container, Header, Provenance, Section, TirHash, CODE_TAG, FORMAT_VERSION, MAGIC,
    REQUIRED_BIT, REQUIRED_TAG, SCHEMA_VERSION,
};

use crate::{execute_container, BinOp, Value, ValueType};

/// Seed for the deterministic argument generator used across dispatch rounds.
pub const SEED: u64 = 0xE9D2C12_0261230;
/// Fixed number of executions of each corpus program per timed repeat.
pub const ITERATIONS: u64 = 10_000;
/// Timed repeats per program; the median is reported.
pub const REPEATS: usize = 5;

const MODULE_ID: &str = "m.e9";
const GENERATION_ID: &str = "g.e9";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    None,
    Bool,
    I64,
}

pub struct Program {
    pub name: &'static str,
    pub container: Container,
    pub entry: &'static str,
    pub arg: ArgKind,
}

pub struct StaticMetrics {
    pub name: &'static str,
    pub instruction_count: usize,
    pub byte_size: usize,
}

pub struct ProgramMeasurement {
    pub name: &'static str,
    pub instruction_count: usize,
    pub byte_size: usize,
    pub median_ns: u64,
}

pub struct Measurement {
    pub programs: Vec<ProgramMeasurement>,
    pub total_instruction_count: usize,
    pub total_byte_size: usize,
    pub median_corpus_ns: u64,
}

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

fn literal_json(value: &Value) -> String {
    match value {
        Value::I64(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Unit => q("unit"),
        Value::Text(bytes) => q(&String::from_utf8_lossy(bytes)),
        Value::Bytes(bytes) => q(&bytes
            .iter()
            .map(|byte| format!("{:02x}", byte))
            .collect::<String>()),
        Value::Fn(id) => q(id),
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

struct Body {
    items: Vec<Item>,
    term: Option<Term>,
}

enum Term {
    Return(String),
    CondBr {
        cond: String,
        if_label: String,
        else_label: String,
    },
}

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
    Block {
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

fn c(id: &str, value: Value) -> Item {
    Item::Const {
        id: id.to_string(),
        value,
    }
}

fn leti(id: &str, value: &str) -> Item {
    Item::Let {
        id: id.to_string(),
        value: value.to_string(),
    }
}

fn binop(id: &str, op: BinOp, lhs: &str, rhs: &str) -> Item {
    Item::Binop {
        id: id.to_string(),
        op,
        lhs: lhs.to_string(),
        rhs: rhs.to_string(),
    }
}

fn call(id: &str, callee: &str, args: &[&str]) -> Item {
    Item::Call {
        id: id.to_string(),
        callee: callee.to_string(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
    }
}

fn block(label: &str, body: Body) -> Item {
    Item::Block {
        label: label.to_string(),
        body,
    }
}

fn ifi(label: &str, cond: &str, then_body: Body, else_body: Body) -> Item {
    Item::If {
        label: label.to_string(),
        cond: cond.to_string(),
        then_body,
        else_body,
    }
}

fn ret(value: &str) -> Option<Term> {
    Some(Term::Return(value.to_string()))
}

fn cond_br(cond: &str, if_label: &str, else_label: &str) -> Option<Term> {
    Some(Term::CondBr {
        cond: cond.to_string(),
        if_label: if_label.to_string(),
        else_label: else_label.to_string(),
    })
}

fn body(items: Vec<Item>, term: Option<Term>) -> Body {
    Body { items, term }
}

fn body_json(body: &Body) -> String {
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

fn item_json(item: &Item) -> String {
    match item {
        Item::Const { id, value } => format!(
            "{{\"op\":\"const\",\"id\":{},\"type\":{},\"literal\":{}}}",
            q(id),
            q(type_token(value.value_type())),
            literal_json(value)
        ),
        Item::Let { id, value } => {
            format!("{{\"op\":\"let\",\"id\":{},\"value\":{}}}", q(id), q(value))
        }
        Item::Binop { id, op, lhs, rhs } => format!(
            "{{\"op\":\"binop\",\"id\":{},\"binop\":{},\"lhs\":{},\"rhs\":{}}}",
            q(id),
            q(op_token(*op)),
            q(lhs),
            q(rhs)
        ),
        Item::Call { id, callee, args } => {
            let args = args.iter().map(|arg| q(arg)).collect::<Vec<_>>().join(",");
            format!(
                "{{\"op\":\"call\",\"id\":{},\"callee\":{},\"args\":[{}]}}",
                q(id),
                q(callee),
                args
            )
        }
        Item::Block { label, body } => format!(
            "{{\"op\":\"block\",\"label\":{},\"body\":{}}}",
            q(label),
            body_json(body)
        ),
        Item::If {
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

fn term_json(term: &Term) -> String {
    match term {
        Term::Return(value) => format!("{{\"op\":\"return\",\"value\":{}}}", q(value)),
        Term::CondBr {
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

fn code_json(bodies: &[(&str, Body)]) -> String {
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
    bodies: &[(&str, Body)],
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

fn program(
    name: &'static str,
    funcs: &[FuncSpec],
    exports: &[(&str, &str)],
    bodies: &[(&str, Body)],
    entry: &'static str,
    arg: ArgKind,
) -> Program {
    Program {
        name,
        container: build_container(funcs, exports, bodies),
        entry,
        arg,
    }
}

/// Fixed corpus of 10 programs covering const, let/binop, cond_br, nested
/// calls and nested blocks.
pub fn corpus() -> Vec<Program> {
    let const_only = program(
        "const_only",
        &[func("f0", &[], ValueType::I64)],
        &[("sym.f0", "f0")],
        &[("f0", body(vec![c("v0", Value::I64(42))], ret("v0")))],
        "f0",
        ArgKind::None,
    );

    let let_binop = program(
        "let_binop",
        &[func("f0", &[], ValueType::I64)],
        &[("sym.f0", "f0")],
        &[(
            "f0",
            body(
                vec![
                    c("v0", Value::I64(7)),
                    leti("v1", "v0"),
                    c("v2", Value::I64(3)),
                    binop("v3", BinOp::Add, "v1", "v2"),
                    binop("v4", BinOp::Mul, "v3", "v2"),
                ],
                ret("v4"),
            ),
        )],
        "f0",
        ArgKind::None,
    );

    let binop_mix = program(
        "binop_mix",
        &[func("f0", &[], ValueType::Bool)],
        &[("sym.f0", "f0")],
        &[(
            "f0",
            body(
                vec![
                    c("v0", Value::I64(9)),
                    leti("v1", "v0"),
                    c("v2", Value::I64(4)),
                    binop("v3", BinOp::Sub, "v1", "v2"),
                    binop("v4", BinOp::Mul, "v3", "v2"),
                    binop("v5", BinOp::Add, "v4", "v3"),
                    binop("v6", BinOp::Eq, "v5", "v0"),
                ],
                ret("v6"),
            ),
        )],
        "f0",
        ArgKind::None,
    );

    let cond_br_branch = program(
        "cond_br_branch",
        &[func("choose", &[("c", ValueType::Bool)], ValueType::I64)],
        &[("sym.choose", "choose")],
        &[(
            "choose",
            body(
                vec![
                    c("v3", Value::I64(0)),
                    ifi(
                        "if0",
                        "c",
                        body(vec![c("v1", Value::I64(1))], ret("v1")),
                        body(vec![c("v2", Value::I64(2))], ret("v2")),
                    ),
                ],
                ret("v3"),
            ),
        )],
        "choose",
        ArgKind::Bool,
    );

    let cond_br_block = program(
        "cond_br_block",
        &[func("branch", &[("c", ValueType::Bool)], ValueType::I64)],
        &[("sym.branch", "branch")],
        &[(
            "branch",
            body(
                vec![
                    c("vret", Value::I64(10)),
                    block(
                        "blk",
                        body(
                            vec![c("v1", Value::I64(1)), leti("v2", "v1")],
                            cond_br("c", "blk", "blk"),
                        ),
                    ),
                ],
                ret("vret"),
            ),
        )],
        "branch",
        ArgKind::Bool,
    );

    let nested_call2 = program(
        "nested_call2",
        &[
            func("fn.caller", &[("v0", ValueType::I64)], ValueType::I64),
            func("fn.add_one", &[("v0", ValueType::I64)], ValueType::I64),
        ],
        &[("sym.add_one", "fn.add_one"), ("sym.caller", "fn.caller")],
        &[
            (
                "fn.caller",
                body(vec![call("v1", "sym.add_one", &["v0"])], ret("v1")),
            ),
            (
                "fn.add_one",
                body(
                    vec![c("v1", Value::I64(1)), binop("v2", BinOp::Add, "v0", "v1")],
                    ret("v2"),
                ),
            ),
        ],
        "fn.caller",
        ArgKind::I64,
    );

    let nested_call3 = program(
        "nested_call3",
        &[
            func("fn.main", &[("v0", ValueType::I64)], ValueType::I64),
            func("fn.mid", &[("v0", ValueType::I64)], ValueType::I64),
            func("fn.base", &[("v0", ValueType::I64)], ValueType::I64),
        ],
        &[
            ("sym.main", "fn.main"),
            ("sym.mid", "fn.mid"),
            ("sym.base", "fn.base"),
        ],
        &[
            (
                "fn.main",
                body(vec![call("v1", "sym.mid", &["v0"])], ret("v1")),
            ),
            (
                "fn.mid",
                body(vec![call("v1", "sym.base", &["v0"])], ret("v1")),
            ),
            (
                "fn.base",
                body(
                    vec![c("v1", Value::I64(5)), binop("v2", BinOp::Mul, "v0", "v1")],
                    ret("v2"),
                ),
            ),
        ],
        "fn.main",
        ArgKind::I64,
    );

    let nested_block = program(
        "nested_block",
        &[func("fn.nested", &[], ValueType::I64)],
        &[("sym.nested", "fn.nested")],
        &[(
            "fn.nested",
            body(
                vec![
                    c("v0", Value::I64(2)),
                    block(
                        "outer",
                        body(
                            vec![
                                c("v9", Value::I64(99)),
                                block("inner", body(vec![c("v10", Value::I64(100))], None)),
                            ],
                            None,
                        ),
                    ),
                ],
                ret("v0"),
            ),
        )],
        "fn.nested",
        ArgKind::None,
    );

    let nested_block_ret = program(
        "nested_block_ret",
        &[func("fn.nested_ret", &[], ValueType::I64)],
        &[("sym.nested_ret", "fn.nested_ret")],
        &[(
            "fn.nested_ret",
            body(
                vec![
                    c("v9", Value::I64(0)),
                    block(
                        "outer",
                        body(
                            vec![
                                c("v0", Value::I64(2)),
                                block(
                                    "inner",
                                    body(
                                        vec![
                                            c("v1", Value::I64(3)),
                                            binop("v2", BinOp::Add, "v0", "v1"),
                                        ],
                                        ret("v2"),
                                    ),
                                ),
                            ],
                            None,
                        ),
                    ),
                ],
                ret("v9"),
            ),
        )],
        "fn.nested_ret",
        ArgKind::None,
    );

    let call_with_branch = program(
        "call_with_branch",
        &[
            func("fn.main", &[("c", ValueType::Bool)], ValueType::Bool),
            func("fn.choose", &[("c", ValueType::Bool)], ValueType::I64),
            func("fn.add_one", &[("v0", ValueType::I64)], ValueType::I64),
        ],
        &[
            ("sym.main", "fn.main"),
            ("sym.choose", "fn.choose"),
            ("sym.add_one", "fn.add_one"),
        ],
        &[
            (
                "fn.main",
                body(
                    vec![
                        call("v0", "sym.choose", &["c"]),
                        call("v1", "sym.add_one", &["v0"]),
                        c("v2", Value::I64(10)),
                        binop("v3", BinOp::Lt, "v1", "v2"),
                    ],
                    ret("v3"),
                ),
            ),
            (
                "fn.choose",
                body(
                    vec![
                        c("v3", Value::I64(0)),
                        ifi(
                            "if0",
                            "c",
                            body(vec![c("v1", Value::I64(1))], ret("v1")),
                            body(vec![c("v2", Value::I64(2))], ret("v2")),
                        ),
                    ],
                    ret("v3"),
                ),
            ),
            (
                "fn.add_one",
                body(
                    vec![c("v1", Value::I64(1)), binop("v2", BinOp::Add, "v0", "v1")],
                    ret("v2"),
                ),
            ),
        ],
        "fn.main",
        ArgKind::Bool,
    );

    vec![
        const_only,
        let_binop,
        binop_mix,
        cond_br_branch,
        cond_br_block,
        nested_call2,
        nested_call3,
        nested_block,
        nested_block_ret,
        call_with_branch,
    ]
}

/// Static metrics derived from the encoded container bytes.
pub fn static_metrics(program: &Program) -> StaticMetrics {
    let bytes = encode(&program.container);
    let code = program
        .container
        .section(CODE_TAG)
        .expect("corpus containers always carry the code section");
    // shortcut: lexical count of "op" records over the encoded code payload;
    // upgrade to a structural walk if payload strings can ever contain `"op":`.
    let instruction_count = code.payload.windows(5).filter(|w| *w == b"\"op\":").count();
    StaticMetrics {
        name: program.name,
        instruction_count,
        byte_size: bytes.len(),
    }
}

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

fn args_for(kind: ArgKind, state: &mut u64) -> Vec<Value> {
    match kind {
        ArgKind::None => Vec::new(),
        ArgKind::Bool => vec![Value::Bool(lcg(state) & 1 == 1)],
        ArgKind::I64 => vec![Value::I64((lcg(state) % 1000) as i64)],
    }
}

fn value_bits(value: &Value) -> u64 {
    match value {
        Value::I64(number) => *number as u64,
        Value::Bool(flag) => *flag as u64,
        Value::Unit => 0,
        Value::Text(bytes) | Value::Bytes(bytes) => {
            bytes.iter().fold(0u64, |acc, b| acc ^ (*b as u64))
        }
        Value::Fn(id) => id.bytes().fold(0u64, |acc, b| acc ^ (b as u64)),
    }
}

/// Time one corpus program for `ITERATIONS` calls, `REPEATS` times, and return
/// the median duration in nanoseconds.
fn measure_program(program: &Program, index: usize) -> u64 {
    let mut durations = Vec::with_capacity(REPEATS);
    for _ in 0..REPEATS {
        let mut state = SEED ^ ((index as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15));
        let mut checksum: u64 = 0;
        let start = Instant::now();
        for _ in 0..ITERATIONS {
            let args = args_for(program.arg, &mut state);
            let result = execute_container(&program.container, program.entry, &args)
                .expect("corpus program must execute and return");
            checksum = checksum.wrapping_add(value_bits(&result));
        }
        let elapsed = start.elapsed().as_nanos() as u64;
        std::hint::black_box(checksum);
        durations.push(elapsed);
    }
    median(&durations)
}

pub fn median(values: &[u64]) -> u64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

/// Full measurement: static metrics plus median dispatch time per program and
/// for the whole corpus (sum of the per-program medians for one pass).
pub fn measure() -> Measurement {
    let programs = corpus();
    let mut rows = Vec::with_capacity(programs.len());
    for (index, program) in programs.iter().enumerate() {
        let metrics = static_metrics(program);
        let median_ns = measure_program(program, index);
        rows.push(ProgramMeasurement {
            name: metrics.name,
            instruction_count: metrics.instruction_count,
            byte_size: metrics.byte_size,
            median_ns,
        });
    }
    Measurement {
        total_instruction_count: rows.iter().map(|row| row.instruction_count).sum(),
        total_byte_size: rows.iter().map(|row| row.byte_size).sum(),
        median_corpus_ns: rows.iter().map(|row| row.median_ns).sum(),
        programs: rows,
    }
}

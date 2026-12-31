use themis_tir::Value;

pub const GENERATOR_ID: &str = "themis-tir-opt.subset-generator";
pub const GENERATOR_VERSION: &str = "0.1.0";

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}

fn n(value: i64) -> Value {
    Value::Int(value)
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = std::collections::BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    I64,
    Bool,
    Unit,
}

impl Ty {
    fn kind(self) -> &'static str {
        match self {
            Ty::I64 => "i64",
            Ty::Bool => "bool",
            Ty::Unit => "unit",
        }
    }

    fn type_value(self) -> Value {
        obj(vec![("kind", s(self.kind()))])
    }
}

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Rng {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn random_i64(rng: &mut Rng) -> i64 {
    if rng.chance(25) {
        match rng.below(3) {
            0 => i64::MAX,
            1 => i64::MIN,
            _ => -1,
        }
    } else {
        rng.below(41) as i64 - 20
    }
}

fn const_instruction(id: &str, ty: Ty, literal: Value) -> Value {
    obj(vec![
        ("kind", s("const")),
        ("id", s(id)),
        ("type", ty.type_value()),
        ("value", literal),
    ])
}

fn random_const_literal(ty: Ty, rng: &mut Rng) -> Value {
    match ty {
        Ty::I64 => n(random_i64(rng)),
        Ty::Bool => Value::Bool(rng.chance(50)),
        Ty::Unit => Value::Null,
    }
}

struct Builder {
    next_id: usize,
    let_counter: usize,
    values: Vec<(String, Ty)>,
    instructions: Vec<Value>,
}

impl Builder {
    fn fresh_id(&mut self) -> String {
        let id = format!("v{}", self.next_id);
        self.next_id += 1;
        id
    }

    fn push_value(&mut self, id: &str, ty: Ty) {
        self.values.push((id.to_string(), ty));
    }

    fn emit_const(&mut self, ty: Ty, rng: &mut Rng) -> String {
        let literal = random_const_literal(ty, rng);
        let id = self.fresh_id();
        let instruction = const_instruction(&id, ty, literal);
        self.instructions.push(instruction);
        self.push_value(&id, ty);
        id
    }

    fn emit_const_with_literal(&mut self, ty: Ty, literal: Value) -> String {
        let id = self.fresh_id();
        let instruction = const_instruction(&id, ty, literal);
        self.instructions.push(instruction);
        self.push_value(&id, ty);
        id
    }

    fn values_of(&self, ty: Ty) -> Vec<String> {
        self.values
            .iter()
            .filter(|(_, value_ty)| *value_ty == ty)
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn random_value_of(&self, ty: Ty, rng: &mut Rng) -> Option<String> {
        let ids = self.values_of(ty);
        if ids.is_empty() {
            None
        } else {
            Some(ids[rng.below(ids.len())].clone())
        }
    }

    fn emit_let(&mut self, rng: &mut Rng) {
        let index = rng.below(self.values.len());
        let (value_id, ty) = self.values[index].clone();
        let id = self.fresh_id();
        let name = format!("x{}", self.let_counter);
        self.let_counter += 1;
        let instruction = obj(vec![
            ("kind", s("let")),
            ("id", s(&id)),
            ("name", s(&name)),
            ("type", ty.type_value()),
            ("value", s(&value_id)),
        ]);
        self.instructions.push(instruction);
        self.push_value(&id, ty);
    }

    fn emit_binop(&mut self, op: &str, left: String, right: String) {
        let result_ty = match op {
            "add" | "sub" | "mul" => Ty::I64,
            _ => Ty::Bool,
        };
        let id = self.fresh_id();
        let instruction = obj(vec![
            ("kind", s("binop")),
            ("id", s(&id)),
            ("op", s(op)),
            ("operands", Value::Array(vec![s(&left), s(&right)])),
            ("type", result_ty.type_value()),
        ]);
        self.instructions.push(instruction);
        self.push_value(&id, result_ty);
    }

    fn emit_random_binop(&mut self, rng: &mut Rng) {
        let left = self
            .random_value_of(Ty::I64, rng)
            .expect("two initial i64 constants exist");
        let right = self
            .random_value_of(Ty::I64, rng)
            .expect("two initial i64 constants exist");
        let op = ["add", "sub", "mul", "eq", "lt"][rng.below(5)];
        self.emit_binop(op, left, right);
    }

    fn emit_fold_pattern(&mut self, rng: &mut Rng) {
        let left_value = random_i64(rng);
        let right_value = random_i64(rng);
        let left = self.emit_const_with_literal(Ty::I64, n(left_value));
        let right = self.emit_const_with_literal(Ty::I64, n(right_value));
        let op = ["add", "sub", "mul", "eq", "lt"][rng.below(5)];
        self.emit_binop(op, left, right);
    }

    fn emit_call(&mut self, rng: &mut Rng) {
        let argument = self
            .random_value_of(Ty::I64, rng)
            .expect("i64 values exist");
        let id = self.fresh_id();
        let instruction = obj(vec![
            ("kind", s("call")),
            ("id", s(&id)),
            ("callee", s("f1")),
            ("arguments", Value::Array(vec![s(&argument)])),
            ("type", Ty::I64.type_value()),
        ]);
        self.instructions.push(instruction);
        self.push_value(&id, Ty::I64);
    }

    fn random_instruction(&mut self, rng: &mut Rng, result_ty: Ty, has_helper: bool) {
        let option_count = if has_helper { 4 } else { 3 };
        match rng.below(option_count) {
            0 => {
                let ty = if result_ty == Ty::Unit && rng.chance(25) {
                    Ty::Unit
                } else if rng.chance(50) {
                    Ty::I64
                } else {
                    Ty::Bool
                };
                self.emit_const(ty, rng);
            }
            1 => self.emit_let(rng),
            2 => self.emit_random_binop(rng),
            _ => self.emit_call(rng),
        }
    }
}

fn argument_value(id: &str, name: &str, ty: Ty) -> Value {
    obj(vec![
        ("id", s(id)),
        ("name", s(name)),
        ("type", ty.type_value()),
    ])
}

fn block_value(id: &str, instructions: Vec<Value>, terminator: Value) -> Value {
    obj(vec![
        ("id", s(id)),
        ("instructions", Value::Array(instructions)),
        ("terminator", terminator),
    ])
}

fn make_function(
    function_id: &str,
    display_name: &str,
    symbol_id: &str,
    param_tys: &[Ty],
    result_ty: Ty,
    blocks: Vec<Value>,
) -> Value {
    let arguments: Vec<Value> = param_tys
        .iter()
        .enumerate()
        .map(|(index, ty)| argument_value(&format!("v{}", index), &format!("p{}", index), *ty))
        .collect();
    let signature_params: Vec<Value> = param_tys.iter().map(|ty| ty.type_value()).collect();
    let signature = obj(vec![
        ("params", Value::Array(signature_params)),
        ("result", result_ty.type_value()),
    ]);
    let region = obj(vec![
        ("blocks", Value::Array(blocks)),
        (
            "coverage",
            obj(vec![
                ("capabilities", s("absent")),
                ("effects", s("absent")),
            ]),
        ),
        ("id", s("r0")),
        ("kind", s("function_body")),
    ]);
    obj(vec![
        ("arguments", Value::Array(arguments)),
        (
            "coverage",
            obj(vec![
                ("capabilities", s("absent")),
                ("effects", s("absent")),
                ("regions", s("absent")),
            ]),
        ),
        ("display_name", s(display_name)),
        ("effects", Value::Array(vec![])),
        ("entry_block", s("b0")),
        ("generic_params", Value::Array(vec![])),
        ("id", s(function_id)),
        ("regions", Value::Array(vec![region])),
        ("signature", signature),
        ("symbol_id", s(symbol_id)),
        ("visibility", s("public")),
    ])
}

fn helper_function(case: usize) -> Value {
    let const_id = "v1";
    let binop_id = "v2";
    let instructions = vec![
        const_instruction(const_id, Ty::I64, n(3)),
        obj(vec![
            ("kind", s("binop")),
            ("id", s(binop_id)),
            ("op", s("add")),
            ("operands", Value::Array(vec![s("v0"), s(const_id)])),
            ("type", Ty::I64.type_value()),
        ]),
    ];
    let terminator = obj(vec![("kind", s("return")), ("value", s(binop_id))]);
    make_function(
        "f1",
        "helper",
        &format!("sym.fuzz.{}.f1", case),
        &[Ty::I64],
        Ty::I64,
        vec![block_value("b0", instructions, terminator)],
    )
}

fn metadata_value() -> Value {
    let entry = |limit: i64| obj(vec![("limit", n(limit)), ("source", s("default"))]);
    obj(vec![
        (
            "compile_time_budgets",
            obj(vec![
                ("const_eval_fuel", entry(1000000)),
                ("recursion_depth", entry(128)),
                ("type_length", entry(1048576)),
            ]),
        ),
        (
            "monomorphization_caps",
            obj(vec![
                ("build_time_seconds", entry(300)),
                ("code_size_bytes", entry(67108864)),
                ("instantiation_depth", entry(128)),
                ("specializations_per_item", entry(1024)),
            ]),
        ),
        ("specializations", Value::Array(vec![])),
    ])
}

fn generate_case(rng: &mut Rng, seed: u64, case: usize) -> Value {
    let param_count = rng.below(3);
    let param_choices = [Ty::I64, Ty::I64, Ty::Bool];
    let mut param_tys = Vec::with_capacity(param_count);
    for _ in 0..param_count {
        param_tys.push(param_choices[rng.below(param_choices.len())]);
    }
    let result_choices = [Ty::I64, Ty::I64, Ty::Bool, Ty::Bool, Ty::Unit];
    let result_ty = result_choices[rng.below(result_choices.len())];
    let has_helper = rng.chance(35);

    let mut builder = Builder {
        next_id: param_count,
        let_counter: 0,
        values: Vec::new(),
        instructions: Vec::new(),
    };
    for (index, ty) in param_tys.iter().enumerate() {
        builder.push_value(&format!("v{}", index), *ty);
    }
    builder.emit_const_with_literal(Ty::I64, n(random_i64(rng)));
    builder.emit_const_with_literal(Ty::I64, n(random_i64(rng)));
    if rng.chance(50) {
        builder.emit_const(Ty::Bool, rng);
    }
    let random_count = 4 + rng.below(9);
    for _ in 0..random_count {
        if rng.chance(30) {
            builder.emit_fold_pattern(rng);
        } else {
            builder.random_instruction(rng, result_ty, has_helper);
        }
    }

    let mut blocks = Vec::new();
    let use_cond_br = rng.chance(35) && !builder.values_of(result_ty).is_empty();
    let terminator = if use_cond_br {
        let cond = match builder.random_value_of(Ty::Bool, rng) {
            Some(id) => id,
            None => builder.emit_const(Ty::Bool, rng),
        };
        while builder.values_of(result_ty).len() < 2 {
            builder.emit_const(result_ty, rng);
        }
        let result_values = builder.values_of(result_ty);
        let then_value = result_values[0].clone();
        let else_value = result_values[1].clone();
        let then_edge = obj(vec![("target", s("b1")), ("args", Value::Array(vec![]))]);
        let else_edge = obj(vec![("target", s("b2")), ("args", Value::Array(vec![]))]);
        blocks.push(block_value(
            "b1",
            vec![],
            obj(vec![("kind", s("return")), ("value", s(&then_value))]),
        ));
        blocks.push(block_value(
            "b2",
            vec![],
            obj(vec![("kind", s("return")), ("value", s(&else_value))]),
        ));
        obj(vec![
            ("kind", s("cond_br")),
            ("cond", s(&cond)),
            ("then", then_edge),
            ("else", else_edge),
        ])
    } else {
        let value_id = match builder.random_value_of(result_ty, rng) {
            Some(id) => id,
            None => builder.emit_const(result_ty, rng),
        };
        obj(vec![("kind", s("return")), ("value", s(&value_id))])
    };
    let entry_block = block_value("b0", builder.instructions, terminator);
    blocks.insert(0, entry_block);

    let f0_symbol = format!("sym.fuzz.{}.f0", case);
    let f0 = make_function("f0", "main", &f0_symbol, &param_tys, result_ty, blocks);
    let mut declarations = vec![obj(vec![
        ("kind", s("fn")),
        ("name", s("main")),
        ("symbol_id", s(&f0_symbol)),
        ("function_id", s("f0")),
    ])];
    let mut functions = vec![f0];
    if has_helper {
        let f1_symbol = format!("sym.fuzz.{}.f1", case);
        declarations.push(obj(vec![
            ("kind", s("fn")),
            ("name", s("helper")),
            ("symbol_id", s(&f1_symbol)),
            ("function_id", s("f1")),
        ]));
        functions.push(helper_function(case));
    }
    let module = obj(vec![
        ("aliasing", s("tree_borrows")),
        ("declarations", Value::Array(declarations)),
        (
            "export_table",
            obj(vec![
                ("exports", Value::Array(vec![])),
                ("schema_version", s("0.0.7")),
            ]),
        ),
        ("functions", Value::Array(functions)),
        ("generation_id", s("gen-fuzz")),
        ("metadata", metadata_value()),
        ("module_id", s(&format!("m.themis.fuzz.{}", case))),
        ("module_name", s("fuzz")),
    ]);
    obj(vec![
        ("canonical_form_version", s("0.0.7")),
        ("module", module),
        ("source_revision", s(&format!("fuzz:{}:{}", seed, case))),
        ("tir_schema_version", s("0.0.7")),
    ])
}

pub fn generate(seed: u64, cases: usize) -> Vec<Value> {
    let mut rng = Rng::new(seed);
    (0..cases)
        .map(|case| generate_case(&mut rng, seed, case))
        .collect()
}

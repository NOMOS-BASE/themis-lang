use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use themis_tir::Value;

use crate::abi::{self, AbiClass};
use crate::{lower_document, lower_document_with, lower_tir_bytes, Lowered, Options};

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}

fn i(n: i64) -> Value {
    Value::Int(n)
}

fn b(flag: bool) -> Value {
    Value::Bool(flag)
}

fn arr(items: Vec<Value>) -> Value {
    Value::Array(items)
}

fn obj(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn t_i64() -> Value {
    obj(vec![("kind", s("i64"))])
}

fn t_bool() -> Value {
    obj(vec![("kind", s("bool"))])
}

fn t_unit() -> Value {
    obj(vec![("kind", s("unit"))])
}

fn t_f64() -> Value {
    obj(vec![("kind", s("f64"))])
}

fn t_text() -> Value {
    obj(vec![("kind", s("text"))])
}

fn t_bytes() -> Value {
    obj(vec![("kind", s("bytes"))])
}

fn t_allocator() -> Value {
    obj(vec![("kind", s("allocator"))])
}

fn t_region() -> Value {
    obj(vec![("kind", s("region"))])
}

fn t_arena() -> Value {
    obj(vec![("kind", s("arena"))])
}

fn t_capability(name: &str) -> Value {
    obj(vec![("kind", s("capability")), ("name", s(name))])
}

fn t_borrow(region: &str, mutable: bool, target: Value) -> Value {
    obj(vec![
        ("kind", s("borrow")),
        ("region", s(region)),
        ("mutable", b(mutable)),
        ("target", target),
    ])
}

fn t_fn(params: Vec<Value>, result: Value) -> Value {
    obj(vec![
        ("kind", s("fn")),
        ("params", arr(params)),
        ("result", result),
    ])
}

fn t_slice(element: Value) -> Value {
    obj(vec![("kind", s("slice")), ("element", element)])
}

fn t_linear(element: Value) -> Value {
    obj(vec![("kind", s("linear")), ("element", element)])
}

fn t_atomic(element: Value) -> Value {
    obj(vec![("kind", s("atomic")), ("element", element)])
}

fn t_record(fields: Vec<(&str, Value)>) -> Value {
    let fields = fields
        .into_iter()
        .map(|(name, ty)| obj(vec![("name", s(name)), ("type", ty)]))
        .collect();
    obj(vec![("kind", s("record")), ("fields", arr(fields))])
}

fn t_tuple(elements: Vec<Value>) -> Value {
    obj(vec![("kind", s("tuple")), ("elements", arr(elements))])
}

fn t_array(element: Value, size: i64) -> Value {
    obj(vec![
        ("kind", s("array")),
        ("element", element),
        ("size", i(size)),
    ])
}

fn t_enum(name: &str) -> Value {
    obj(vec![
        ("kind", s("enum")),
        ("name", s(name)),
        ("args", arr(vec![])),
    ])
}

fn t_result(ok: Value, error: Value) -> Value {
    obj(vec![("kind", s("result")), ("ok", ok), ("error", error)])
}

fn t_option(element: Value) -> Value {
    obj(vec![("kind", s("option")), ("element", element)])
}

fn t_param(name: &str) -> Value {
    obj(vec![("kind", s("param")), ("name", s(name))])
}

fn enum_decl(name: &str, variants: Vec<(&str, Vec<Value>)>) -> Value {
    let variants = variants
        .into_iter()
        .map(|(vname, payload)| obj(vec![("name", s(vname)), ("payload", arr(payload))]))
        .collect();
    obj(vec![
        ("kind", s("enum")),
        ("symbol_id", s(&format!("mod/enum#{}", name))),
        ("name", s(name)),
        ("generic_params", arr(vec![])),
        ("variants", arr(variants)),
    ])
}

fn const_decl(symbol_id: &str, name: &str, ty: Value, value: Value) -> Value {
    obj(vec![
        ("kind", s("const")),
        ("symbol_id", s(symbol_id)),
        ("name", s(name)),
        ("type", ty),
        ("value", value),
        ("budget", i(10)),
    ])
}

fn inst(kind: &str, id: &str, ty: Value, extra: Vec<(&str, Value)>) -> Value {
    let mut entries = vec![("kind", s(kind)), ("id", s(id)), ("type", ty)];
    entries.extend(extra);
    obj(entries)
}

fn const_i64(id: &str, n: i64) -> Value {
    inst("const", id, t_i64(), vec![("value", i(n))])
}

fn const_f64(id: &str, text: &str) -> Value {
    inst("const", id, t_f64(), vec![("value", s(text))])
}

fn const_unit(id: &str) -> Value {
    inst("const", id, t_unit(), vec![("value", Value::Null)])
}

fn block(
    id: &str,
    params: Vec<(&str, Value)>,
    instructions: Vec<Value>,
    terminator: Value,
) -> Value {
    let params = params
        .into_iter()
        .map(|(pid, ty)| obj(vec![("id", s(pid)), ("type", ty)]))
        .collect();
    obj(vec![
        ("id", s(id)),
        ("params", arr(params)),
        ("instructions", arr(instructions)),
        ("terminator", terminator),
    ])
}

fn edge(target: &str, args: Vec<&str>) -> Value {
    obj(vec![
        ("target", s(target)),
        ("args", arr(args.into_iter().map(s).collect())),
    ])
}

fn ret(value: &str) -> Value {
    obj(vec![("kind", s("return")), ("value", s(value))])
}

fn br(target: &str, args: Vec<&str>) -> Value {
    let mut entries = vec![("kind", s("br")), ("target", s(target))];
    entries.push(("args", arr(args.into_iter().map(s).collect())));
    obj(entries)
}

fn unreachable() -> Value {
    obj(vec![("kind", s("unreachable"))])
}

fn standard_region(blocks: Vec<Value>) -> Value {
    obj(vec![
        ("id", s("r0")),
        ("kind", s("function_body")),
        ("blocks", arr(blocks)),
        (
            "coverage",
            obj(vec![
                ("effects", s("incomplete")),
                ("capabilities", s("incomplete")),
            ]),
        ),
    ])
}

fn make_function(
    id: &str,
    symbol_id: &str,
    display_name: &str,
    visibility: &str,
    params: Vec<Value>,
    result: Value,
    blocks: Vec<Value>,
    regions: Option<Vec<Value>>,
    extra: Vec<(&str, Value)>,
) -> Value {
    let arguments = params
        .iter()
        .enumerate()
        .map(|(index, ty)| {
            obj(vec![
                ("id", s(&format!("v{}", index))),
                ("name", s(&format!("a{}", index))),
                ("type", ty.clone()),
            ])
        })
        .collect();
    let entry_block = blocks[0]
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("b0")
        .to_string();
    let mut entries = vec![
        ("id", s(id)),
        ("symbol_id", s(symbol_id)),
        ("display_name", s(display_name)),
        ("visibility", s(visibility)),
        (
            "signature",
            obj(vec![("params", arr(params)), ("result", result)]),
        ),
        ("arguments", arr(arguments)),
        ("entry_block", s(&entry_block)),
        (
            "regions",
            arr(regions.unwrap_or_else(|| vec![standard_region(blocks)])),
        ),
        (
            "coverage",
            obj(vec![
                ("effects", s("absent")),
                ("capabilities", s("absent")),
                ("regions", s("absent")),
                ("obligations", s("absent")),
            ]),
        ),
        ("effects", arr(vec![])),
        ("generic_params", arr(vec![])),
        ("lifetime_params", arr(vec![])),
    ];
    entries.extend(extra);
    obj(entries)
}

struct DocBuilder {
    module_id: String,
    functions: Vec<Value>,
    fn_decls: Vec<Value>,
    extra_decls: Vec<Value>,
    exports: Vec<Value>,
    runtime_checks: Vec<Value>,
    termination: Option<String>,
    specializations: Vec<Value>,
}

impl DocBuilder {
    fn new(module_id: &str) -> Self {
        DocBuilder {
            module_id: module_id.to_string(),
            functions: Vec::new(),
            fn_decls: Vec::new(),
            extra_decls: Vec::new(),
            exports: Vec::new(),
            runtime_checks: Vec::new(),
            termination: None,
            specializations: Vec::new(),
        }
    }

    fn decl(mut self, decl: Value) -> Self {
        self.extra_decls.push(decl);
        self
    }

    fn export(mut self, export: Value) -> Self {
        self.exports.push(export);
        self
    }

    fn check(mut self, check: Value) -> Self {
        self.runtime_checks.push(check);
        self
    }

    fn termination(mut self, value: &str) -> Self {
        self.termination = Some(value.to_string());
        self
    }

    fn add_fn(
        mut self,
        id: &str,
        symbol_id: &str,
        display_name: &str,
        visibility: &str,
        params: Vec<Value>,
        result: Value,
        blocks: Vec<Value>,
        extra: Vec<(&str, Value)>,
    ) -> Self {
        let function = make_function(
            id,
            symbol_id,
            display_name,
            visibility,
            params,
            result,
            blocks,
            None,
            extra,
        );
        self.functions.push(function);
        self.fn_decls.push(obj(vec![
            ("kind", s("fn")),
            ("symbol_id", s(symbol_id)),
            ("name", s(display_name)),
            ("function_id", s(id)),
        ]));
        self
    }

    fn add_fn_with_regions(
        mut self,
        id: &str,
        symbol_id: &str,
        display_name: &str,
        visibility: &str,
        params: Vec<Value>,
        result: Value,
        blocks: Vec<Value>,
        regions: Vec<Value>,
        extra: Vec<(&str, Value)>,
    ) -> Self {
        let function = make_function(
            id,
            symbol_id,
            display_name,
            visibility,
            params,
            result,
            blocks,
            Some(regions),
            extra,
        );
        self.functions.push(function);
        self.fn_decls.push(obj(vec![
            ("kind", s("fn")),
            ("symbol_id", s(symbol_id)),
            ("name", s(display_name)),
            ("function_id", s(id)),
        ]));
        self
    }

    fn build(self) -> Value {
        let mut declarations = self.extra_decls;
        declarations.extend(self.fn_decls);
        let metadata = obj(vec![
            (
                "compile_time_budgets",
                obj(vec![
                    (
                        "recursion_depth",
                        obj(vec![("limit", i(128)), ("source", s("default"))]),
                    ),
                    (
                        "type_length",
                        obj(vec![("limit", i(1048576)), ("source", s("default"))]),
                    ),
                    (
                        "const_eval_fuel",
                        obj(vec![("limit", i(1000000)), ("source", s("default"))]),
                    ),
                ]),
            ),
            (
                "monomorphization_caps",
                obj(vec![
                    (
                        "instantiation_depth",
                        obj(vec![("limit", i(128)), ("source", s("default"))]),
                    ),
                    (
                        "specializations_per_item",
                        obj(vec![("limit", i(1024)), ("source", s("default"))]),
                    ),
                    (
                        "code_size_bytes",
                        obj(vec![("limit", i(67108864)), ("source", s("default"))]),
                    ),
                    (
                        "build_time_seconds",
                        obj(vec![("limit", i(300)), ("source", s("default"))]),
                    ),
                ]),
            ),
            ("specializations", arr(self.specializations)),
        ]);
        let mut module_entries = vec![
            ("module_id", s(&self.module_id)),
            ("generation_id", s("1")),
            ("module_name", s("m")),
            ("aliasing", s("tree_borrows")),
            (
                "export_table",
                obj(vec![
                    ("schema_version", s("0.0.9")),
                    ("exports", arr(self.exports)),
                ]),
            ),
            ("declarations", arr(declarations)),
            ("metadata", metadata),
            ("functions", arr(self.functions)),
        ];
        if let Some(termination) = self.termination {
            module_entries.push(("termination", s(&termination)));
        }
        if !self.runtime_checks.is_empty() {
            module_entries.push(("runtime_checks", arr(self.runtime_checks)));
        }
        let document = obj(vec![
            ("tir_schema_version", s("0.0.9")),
            ("canonical_form_version", s("0.0.9")),
            ("source_revision", s("sha256:test-revision")),
            ("module", obj(module_entries)),
        ]);
        let errors = themis_tir::validate_document(&document);
        assert!(
            errors.is_empty(),
            "test fixture must be valid TIR: {:?}",
            errors
                .iter()
                .map(|error| (error.path.clone(), error.message.clone()))
                .collect::<Vec<_>>()
        );
        document
    }
}

fn parse_json(text: &str) -> Value {
    themis_tir::parse_json_strict(text.as_bytes()).expect("valid JSON")
}

fn keys_of(value: &Value) -> BTreeSet<String> {
    value.as_object().expect("object").keys().cloned().collect()
}

fn key_set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn export_fn(export_name: &str, symbol_id: &str, params: Vec<Value>, result: Value) -> Value {
    obj(vec![
        ("version", i(1)),
        ("kind", s("fn")),
        ("symbol_id", s(symbol_id)),
        ("export_name", s(export_name)),
        (
            "signature",
            obj(vec![("params", arr(params)), ("result", result)]),
        ),
    ])
}

fn export_entry(kind: &str, export_name: &str, symbol_id: &str) -> Value {
    obj(vec![
        ("version", i(1)),
        ("kind", s(kind)),
        ("symbol_id", s(symbol_id)),
        ("export_name", s(export_name)),
    ])
}

fn simple_i64_doc() -> Value {
    DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .build()
}

fn panic_check(check_id: &str, failure_behavior: &str, instruction: &str) -> Value {
    obj(vec![
        ("check_id", s(check_id)),
        ("check_kind", s("external_condition")),
        ("condition", s("panic condition")),
        (
            "program_point",
            obj(vec![
                ("function", s("f0")),
                ("block", s("b0")),
                ("instruction", s(instruction)),
            ]),
        ),
        (
            "inputs",
            arr(vec![obj(vec![("value", s("v0")), ("role", s("operand"))])]),
        ),
        ("failure_behavior", s(failure_behavior)),
        ("mandatory", b(true)),
        ("policy_selected", b(false)),
        ("removable_under", Value::Null),
        (
            "evidence_ref",
            obj(vec![("artifact", s("test")), ("section", s("s"))]),
        ),
    ])
}

fn panic_doc(failure_behavior: &str) -> Value {
    let check = panic_check("rc.f0.b0.0", failure_behavior, "v1");
    DocBuilder::new("m")
        .check(check)
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "panic",
                    "v1",
                    t_unit(),
                    vec![
                        ("class", s("invariant_violation")),
                        ("operand", s("v0")),
                        ("path_id", s("p.panic.1")),
                        ("runtime_check_id", s("rc.f0.b0.0")),
                        ("termination", s("abort")),
                    ],
                )],
                unreachable(),
            )],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .build()
}

#[test]
fn test_return_i64_golden() {
    let doc = simple_i64_doc();
    let lowered = lower_document(&doc).expect("lower");
    let header = format!(
        "; Themis LLVM IR emitted by themis-llvm 0.0.1\n; ABI profile 0.0.1; TIR schema 0.0.9\ntarget datalayout = \"{}\"\ntarget triple = \"arm64-apple-macosx14.0.0\"\n",
        crate::DATA_LAYOUT
    );
    assert!(lowered.ir.starts_with(&header));
    assert!(lowered
        .ir
        .contains("define i64 @themis_m__f(i64 %v0) #0 {\nb0:\n  ret i64 %v0\n}\n"));
    assert!(lowered.ir.ends_with('\n'));
    assert!(!lowered.ir.ends_with("\n\n"));
    assert!(!lowered.ir.contains("declare void @themis_rt_panic"));
}

#[test]
fn test_arith_golden() {
    let instructions = vec![
        inst(
            "binop",
            "v2",
            t_i64(),
            vec![("op", s("add")), ("operands", arr(vec![s("v0"), s("v1")]))],
        ),
        inst(
            "binop",
            "v3",
            t_i64(),
            vec![("op", s("sub")), ("operands", arr(vec![s("v2"), s("v0")]))],
        ),
        inst(
            "binop",
            "v4",
            t_i64(),
            vec![("op", s("mul")), ("operands", arr(vec![s("v3"), s("v1")]))],
        ),
        inst(
            "binop",
            "v5",
            t_i64(),
            vec![("op", s("div")), ("operands", arr(vec![s("v4"), s("v0")]))],
        ),
        inst(
            "binop",
            "v6",
            t_i64(),
            vec![("op", s("rem")), ("operands", arr(vec![s("v5"), s("v1")]))],
        ),
    ];
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_i64()],
            t_i64(),
            vec![block("b0", vec![], instructions, ret("v6"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    // DB-0.1 5.2: i64 add/sub/mul lower to checked overflow intrinsics with a
    // trap branch to the runtime-check record; div/rem stay plain.
    for line in [
        "@llvm.sadd.with.overflow.i64(i64 %v0, i64 %v1)",
        "@llvm.ssub.with.overflow.i64(",
        "@llvm.smul.with.overflow.i64(",
        "  %v2 = extractvalue { i64, i1 }",
        "  %v3 = extractvalue { i64, i1 }",
        "  %v4 = extractvalue { i64, i1 }",
        "  br i1 ",
        "ovf.trap.",
        "  call void @themis_rt_panic(",
        "  %v5 = sdiv i64 %v4, %v0\n",
        "  %v6 = srem i64 %v5, %v1\n",
    ] {
        assert!(
            lowered.ir.contains(line),
            "missing {} in:\n{}",
            line,
            lowered.ir
        );
    }
    assert_eq!(lowered.runtime_check_records.len(), 3);
    for record in &lowered.runtime_check_records {
        assert!(record.contains("check_kind=overflow;failure_behavior=trap;"));
    }
}

#[test]
fn test_comparison_golden() {
    let instructions = vec![
        inst(
            "binop",
            "v5",
            t_bool(),
            vec![("op", s("eq")), ("operands", arr(vec![s("v0"), s("v1")]))],
        ),
        inst(
            "binop",
            "v6",
            t_bool(),
            vec![("op", s("ne")), ("operands", arr(vec![s("v0"), s("v1")]))],
        ),
        inst(
            "binop",
            "v7",
            t_bool(),
            vec![("op", s("lt")), ("operands", arr(vec![s("v0"), s("v1")]))],
        ),
        inst(
            "binop",
            "v8",
            t_bool(),
            vec![("op", s("and")), ("operands", arr(vec![s("v5"), s("v6")]))],
        ),
        inst(
            "binop",
            "v9",
            t_bool(),
            vec![("op", s("or")), ("operands", arr(vec![s("v7"), s("v8")]))],
        ),
        inst(
            "unary",
            "v10",
            t_bool(),
            vec![("op", s("not")), ("operand", s("v9"))],
        ),
        inst(
            "binop",
            "v11",
            t_bool(),
            vec![("op", s("eq")), ("operands", arr(vec![s("v3"), s("v4")]))],
        ),
        inst(
            "binop",
            "v12",
            t_bool(),
            vec![("op", s("ne")), ("operands", arr(vec![s("v3"), s("v4")]))],
        ),
    ];
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_i64(), t_bool(), t_f64(), t_f64()],
            t_bool(),
            vec![block("b0", vec![], instructions, ret("v10"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    for line in [
        "  %t0 = icmp eq i64 %v0, %v1\n",
        "  %v5 = zext i1 %t0 to i8\n",
        "  %t1 = icmp ne i64 %v0, %v1\n",
        "  %v6 = zext i1 %t1 to i8\n",
        "  %t2 = icmp slt i64 %v0, %v1\n",
        "  %v7 = zext i1 %t2 to i8\n",
        "  %v8 = and i8 %v5, %v6\n",
        "  %v9 = or i8 %v7, %v8\n",
        "  %v10 = xor i8 %v9, 1\n",
        "  %t3 = fcmp oeq double %v3, %v4\n",
        "  %v11 = zext i1 %t3 to i8\n",
        "  %t4 = fcmp une double %v3, %v4\n",
        "  %v12 = zext i1 %t4 to i8\n",
    ] {
        assert!(lowered.ir.contains(line), "missing {}", line);
    }
}

#[test]
fn test_call_between_functions_golden() {
    let callee = vec![block(
        "b0",
        vec![],
        vec![inst(
            "binop",
            "v1",
            t_i64(),
            vec![("op", s("add")), ("operands", arr(vec![s("v0"), s("v0")]))],
        )],
        ret("v1"),
    )];
    let caller = vec![block(
        "b0",
        vec![],
        vec![inst(
            "call",
            "v1",
            t_i64(),
            vec![("callee", s("f0")), ("arguments", arr(vec![s("v0")]))],
        )],
        ret("v1"),
    )];
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/callee",
            "callee",
            "public",
            vec![t_i64()],
            t_i64(),
            callee,
            vec![],
        )
        .add_fn(
            "f1",
            "mod/caller",
            "caller",
            "public",
            vec![t_i64()],
            t_i64(),
            caller,
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("define i64 @themis_m__callee(i64 %v0) #0 {"));
    assert!(lowered
        .ir
        .contains("define i64 @themis_m__caller(i64 %v0) #0 {"));
    assert!(lowered
        .ir
        .contains("  %v1 = call i64 @themis_m__callee(i64 %v0)\n"));
}

#[test]
fn test_if_cond_br_phi_golden() {
    let blocks = vec![
        block(
            "b0",
            vec![],
            vec![
                const_i64("v1", 0),
                inst(
                    "binop",
                    "v2",
                    t_bool(),
                    vec![("op", s("lt")), ("operands", arr(vec![s("v0"), s("v1")]))],
                ),
            ],
            obj(vec![
                ("kind", s("cond_br")),
                ("cond", s("v2")),
                ("then", edge("b1", vec![])),
                ("else", edge("b2", vec![])),
            ]),
        ),
        block(
            "b1",
            vec![],
            vec![
                const_i64("v3", 0),
                inst(
                    "binop",
                    "v4",
                    t_i64(),
                    vec![("op", s("sub")), ("operands", arr(vec![s("v3"), s("v0")]))],
                ),
            ],
            br("b3", vec!["v4"]),
        ),
        block("b2", vec![], vec![], br("b3", vec!["v0"])),
        block("b3", vec![("v5", t_i64())], vec![], ret("v5")),
    ];
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            blocks,
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %t1 = icmp ne i8 %v2, 0\n  br i1 %t1, label %b1, label %b2\nb1:\n"));
    assert!(lowered
        .ir
        .contains("  br label %b1.e0\nb1.e0:\n  br label %b3\n"));
    assert!(lowered
        .ir
        .contains("  br label %b2.e1\nb2.e1:\n  br label %b3\n"));
    assert!(lowered
        .ir
        .contains("b3:\n  %v5 = phi i64 [ %v4, %b1.e0 ], [ %v0, %b2.e1 ]\n  ret i64 %v5\n"));
}

fn enum_doc() -> Value {
    DocBuilder::new("m")
        .decl(enum_decl(
            "color",
            vec![
                ("red", vec![]),
                ("green", vec![t_i64()]),
                ("blue", vec![t_bool()]),
            ],
        ))
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_enum("color")],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![],
                    obj(vec![
                        ("kind", s("switch")),
                        ("scrutinee", s("v0")),
                        (
                            "arms",
                            arr(vec![
                                obj(vec![
                                    ("pattern_kind", s("variant")),
                                    ("variant", s("red")),
                                    ("payload_count", i(0)),
                                    ("target", s("b1")),
                                    ("args", arr(vec![])),
                                ]),
                                obj(vec![
                                    ("pattern_kind", s("variant")),
                                    ("variant", s("green")),
                                    ("payload_count", i(1)),
                                    ("target", s("b2")),
                                    ("args", arr(vec![])),
                                ]),
                                obj(vec![
                                    ("pattern_kind", s("variant")),
                                    ("variant", s("blue")),
                                    ("payload_count", i(1)),
                                    ("target", s("b3")),
                                    ("args", arr(vec![])),
                                ]),
                            ]),
                        ),
                    ]),
                ),
                block("b1", vec![], vec![const_i64("v1", 0)], br("b4", vec!["v1"])),
                block(
                    "b2",
                    vec![],
                    vec![inst(
                        "variant_payload",
                        "v2",
                        t_i64(),
                        vec![
                            ("scrutinee", s("v0")),
                            ("variant", s("green")),
                            ("index", i(0)),
                            ("name", s("n")),
                        ],
                    )],
                    br("b4", vec!["v2"]),
                ),
                block("b3", vec![], vec![const_i64("v3", 2)], br("b4", vec!["v3"])),
                block("b4", vec![("v4", t_i64())], vec![], ret("v4")),
            ],
            vec![],
        )
        .build()
}

#[test]
fn test_enum_match_golden() {
    let doc = enum_doc();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.ir.contains(
        "  %t0 = load i64, ptr %v0.slot, align 8\n  switch i64 %t0, label %b0.unreach [ i64 0, label %b1 i64 1, label %b2 i64 2, label %b3 ]\n"
    ));
    assert!(lowered.ir.contains("b0.unreach:\n  unreachable\n"));
    assert!(lowered
        .ir
        .contains("  %t1 = getelementptr inbounds i8, ptr %v0.slot, i64 8\n  %v2 = load i64, ptr %t1, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %v4 = phi i64 [ 0, %b1.e0 ], [ %v2, %b2.e1 ], [ 2, %b3.e2 ]\n"));
}

#[test]
fn test_bool_match_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_bool()],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![],
                    obj(vec![
                        ("kind", s("switch")),
                        ("scrutinee", s("v0")),
                        (
                            "arms",
                            arr(vec![
                                obj(vec![
                                    ("pattern_kind", s("bool")),
                                    ("value", b(true)),
                                    ("target", s("b1")),
                                    ("args", arr(vec![])),
                                ]),
                                obj(vec![
                                    ("pattern_kind", s("bool")),
                                    ("value", b(false)),
                                    ("target", s("b2")),
                                    ("args", arr(vec![])),
                                ]),
                            ]),
                        ),
                    ]),
                ),
                block("b1", vec![], vec![const_i64("v1", 1)], br("b3", vec!["v1"])),
                block("b2", vec![], vec![const_i64("v2", 0)], br("b3", vec!["v2"])),
                block("b3", vec![("v3", t_i64())], vec![], ret("v3")),
            ],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  switch i8 %v0, label %b0.unreach [ i8 1, label %b1 i8 0, label %b2 ]\n"));
}

#[test]
fn test_i64_match_default_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![],
                    obj(vec![
                        ("kind", s("switch")),
                        ("scrutinee", s("v0")),
                        (
                            "arms",
                            arr(vec![
                                obj(vec![
                                    ("pattern_kind", s("int")),
                                    ("value", i(1)),
                                    ("target", s("b1")),
                                    ("args", arr(vec![])),
                                ]),
                                obj(vec![
                                    ("pattern_kind", s("int")),
                                    ("value", i(2)),
                                    ("target", s("b2")),
                                    ("args", arr(vec![])),
                                ]),
                            ]),
                        ),
                        ("default", edge("b3", vec![])),
                    ]),
                ),
                block(
                    "b1",
                    vec![],
                    vec![const_i64("v1", 10)],
                    br("b4", vec!["v1"]),
                ),
                block(
                    "b2",
                    vec![],
                    vec![const_i64("v2", 20)],
                    br("b4", vec!["v2"]),
                ),
                block("b3", vec![], vec![const_i64("v3", 0)], br("b4", vec!["v3"])),
                block("b4", vec![("v4", t_i64())], vec![], ret("v4")),
            ],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  switch i64 %v0, label %b3 [ i64 1, label %b1 i64 2, label %b2 ]\n"));
    assert!(!lowered.ir.contains("b0.unreach"));
}

#[test]
fn test_result_match_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_result(t_i64(), t_text())],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![],
                    obj(vec![
                        ("kind", s("switch")),
                        ("scrutinee", s("v0")),
                        (
                            "arms",
                            arr(vec![
                                obj(vec![
                                    ("pattern_kind", s("ok")),
                                    ("target", s("b1")),
                                    ("args", arr(vec![])),
                                ]),
                                obj(vec![
                                    ("pattern_kind", s("wildcard")),
                                    ("target", s("b2")),
                                    ("args", arr(vec![])),
                                ]),
                            ]),
                        ),
                    ]),
                ),
                block(
                    "b1",
                    vec![],
                    vec![inst(
                        "payload",
                        "v1",
                        t_i64(),
                        vec![("scrutinee", s("v0")), ("case", s("ok"))],
                    )],
                    br("b3", vec!["v1"]),
                ),
                block("b2", vec![], vec![const_i64("v2", 0)], br("b3", vec!["v2"])),
                block("b3", vec![("v3", t_i64())], vec![], ret("v3")),
            ],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  switch i64 %t0, label %b2 [ i64 0, label %b1 ]\n"));
    assert!(lowered
        .ir
        .contains("  %t1 = getelementptr inbounds i8, ptr %v0.slot, i64 8\n  %v1 = load i64, ptr %t1, align 8\n"));
}

#[test]
fn test_option_match_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_option(t_i64())],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![],
                    obj(vec![
                        ("kind", s("switch")),
                        ("scrutinee", s("v0")),
                        (
                            "arms",
                            arr(vec![
                                obj(vec![
                                    ("pattern_kind", s("some")),
                                    ("target", s("b1")),
                                    ("args", arr(vec![])),
                                ]),
                                obj(vec![
                                    ("pattern_kind", s("wildcard")),
                                    ("target", s("b2")),
                                    ("args", arr(vec![])),
                                ]),
                            ]),
                        ),
                    ]),
                ),
                block(
                    "b1",
                    vec![],
                    vec![inst(
                        "payload",
                        "v1",
                        t_i64(),
                        vec![("scrutinee", s("v0")), ("case", s("some"))],
                    )],
                    br("b3", vec!["v1"]),
                ),
                block("b2", vec![], vec![const_i64("v2", 0)], br("b3", vec!["v2"])),
                block("b3", vec![("v3", t_i64())], vec![], ret("v3")),
            ],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  switch i64 %t0, label %b2 [ i64 1, label %b1 ]\n"));
    assert!(lowered
        .ir
        .contains("  %t1 = getelementptr inbounds i8, ptr %v0.slot, i64 8\n  %v1 = load i64, ptr %t1, align 8\n"));
}

#[test]
fn test_result_option_constructors_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_text()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    inst(
                        "ok",
                        "v2",
                        t_result(t_i64(), t_text()),
                        vec![("value", s("v0"))],
                    ),
                    inst(
                        "err",
                        "v3",
                        t_result(t_i64(), t_text()),
                        vec![("value", s("v1"))],
                    ),
                    inst("some", "v4", t_option(t_i64()), vec![("value", s("v0"))]),
                    inst("none", "v5", t_option(t_i64()), vec![]),
                ],
                ret("v0"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  store i64 0, ptr %v2.slot, align 8\n"));
    assert!(lowered
        .ir
        .contains("  store i64 1, ptr %v3.slot, align 8\n"));
    assert!(lowered
        .ir
        .contains("  store i64 1, ptr %v4.slot, align 8\n"));
    assert!(lowered
        .ir
        .contains("  store i64 0, ptr %v5.slot, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t0 = getelementptr inbounds i8, ptr %v2.slot, i64 8\n  store i64 %v0, ptr %t0, align 8\n"));
}

#[test]
fn test_payload_err_case_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_result(t_text(), t_i64())],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "payload",
                    "v1",
                    t_i64(),
                    vec![("scrutinee", s("v0")), ("case", s("err"))],
                )],
                ret("v1"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.ir.contains("ptr %v0.slot"));
    assert!(lowered
        .ir
        .contains("  %t0 = getelementptr inbounds i8, ptr %v0.slot, i64 8\n  %v1 = load i64, ptr %t0, align 8\n"));
}

#[test]
fn test_record_literal_and_field_golden() {
    let rec = t_record(vec![("a", t_i64()), ("b", t_unit()), ("c", t_i64())]);
    let instructions = vec![
        const_unit("v2"),
        inst(
            "record_literal",
            "v3",
            rec.clone(),
            vec![(
                "fields",
                arr(vec![
                    obj(vec![("name", s("a")), ("value", s("v0"))]),
                    obj(vec![("name", s("b")), ("value", s("v2"))]),
                    obj(vec![("name", s("c")), ("value", s("v1"))]),
                ]),
            )],
        ),
        inst(
            "field",
            "v4",
            t_i64(),
            vec![("base", s("v3")), ("field", s("c"))],
        ),
    ];
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_i64()],
            t_i64(),
            vec![block("b0", vec![], instructions, ret("v4"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %v3.slot = alloca { i64, {}, i64 }, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t0 = getelementptr inbounds i8, ptr %v3.slot, i64 0\n  store i64 %v0, ptr %t0, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t1 = getelementptr inbounds i8, ptr %v3.slot, i64 8\n  store i64 %v1, ptr %t1, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t2 = getelementptr inbounds i8, ptr %v3.slot, i64 8\n  %v4 = load i64, ptr %t2, align 8\n"));
    assert!(!lowered.ir.contains("ptr %v3.slot, i64 16"));
}

#[test]
fn test_tuple_literal_golden() {
    let tuple_ty = t_tuple(vec![t_i64(), t_f64()]);
    let instructions = vec![
        const_i64("v1", 1),
        const_f64("v2", "1.5"),
        inst(
            "tuple",
            "v3",
            tuple_ty.clone(),
            vec![("elements", arr(vec![s("v1"), s("v2")]))],
        ),
    ];
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![],
            tuple_ty,
            vec![block("b0", vec![], instructions, ret("v3"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %v3.slot = alloca { i64, double }, align 8\n"));
    assert!(lowered.ir.contains(
        "  %t0 = getelementptr inbounds i8, ptr %v3.slot, i64 0\n  store i64 1, ptr %t0, align 8\n"
    ));
    assert!(lowered
        .ir
        .contains("  %t1 = getelementptr inbounds i8, ptr %v3.slot, i64 8\n  store double 0x3FF8000000000000, ptr %t1, align 8\n"));
    assert!(lowered.ir.contains(
        "  %t2 = load { i64, double }, ptr %v3.slot, align 8\n  ret { i64, double } %t2\n"
    ));
}

#[test]
fn test_array_literal_golden() {
    let array_ty = t_array(t_i64(), 3);
    let instructions = vec![
        const_i64("v1", 1),
        const_i64("v2", 2),
        const_i64("v3", 3),
        inst(
            "array_literal",
            "v4",
            array_ty.clone(),
            vec![
                ("element_type", t_i64()),
                ("elements", arr(vec![s("v1"), s("v2"), s("v3")])),
                ("size", i(3)),
            ],
        ),
    ];
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![],
            array_ty,
            vec![block("b0", vec![], instructions, ret("v4"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %v4.slot = alloca [3 x i64], align 8\n"));
    for (temp, offset, value) in [(0, 0, 1), (1, 8, 2), (2, 16, 3)] {
        let line = format!(
            "  %t{} = getelementptr inbounds i8, ptr %v4.slot, i64 {}\n  store i64 {}, ptr %t{}, align 8\n",
            temp, offset, value, temp
        );
        assert!(lowered.ir.contains(&line), "missing {}", line);
    }
}

#[test]
fn test_text_const_and_eq_helper_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![],
            t_bool(),
            vec![block(
                "b0",
                vec![],
                vec![
                    inst("const", "v0", t_text(), vec![("value", s("hi"))]),
                    inst("const", "v1", t_text(), vec![("value", s("hi"))]),
                    inst(
                        "binop",
                        "v2",
                        t_bool(),
                        vec![("op", s("eq")), ("operands", arr(vec![s("v0"), s("v1")]))],
                    ),
                ],
                ret("v2"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("@themis_str_0 = private unnamed_addr constant [2 x i8] c\"hi\", align 1\n"));
    assert!(lowered
        .ir
        .contains("@themis_str_1 = private unnamed_addr constant [2 x i8] c\"hi\", align 1\n"));
    assert!(lowered
        .ir
        .contains("  %v0.slot = alloca { ptr, i64 }, align 8\n"));
    assert!(lowered
        .ir
        .contains("  store ptr @themis_str_0, ptr %t0, align 8\n"));
    assert!(lowered.ir.contains("i64 2, ptr %t1, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %v2 = call i8 @themis_text_eq(ptr %t5, i64 %t7, ptr %t9, i64 %t11)\n"));
    assert!(lowered
        .ir
        .contains("define internal i8 @themis_text_eq(ptr %a.ptr, i64 %a.len, ptr %b.ptr, i64 %b.len) #0 {\nentry:\n"));
    assert_eq!(
        lowered
            .ir
            .matches("define internal i8 @themis_text_eq")
            .count(),
        1
    );
    assert!(lowered.ir.contains("  %same = icmp eq i8 %ab, %bb\n"));
    assert!(lowered.ir.contains("  %i.next = add i64 %i, 1\n"));

    let no_text = lower_document(&simple_i64_doc()).unwrap();
    assert!(!no_text.ir.contains("themis_text_eq"));
}

#[test]
fn test_empty_text_const_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![],
            t_text(),
            vec![block(
                "b0",
                vec![],
                vec![inst("const", "v0", t_text(), vec![("value", s(""))])],
                ret("v0"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(!lowered.ir.contains("@themis_str_0"));
    assert!(lowered
        .ir
        .contains("  store ptr null, ptr %t0, align 8\n  %t1 = getelementptr inbounds i8, ptr %v0.slot, i64 8\n  store i64 0, ptr %t1, align 8\n"));
}

#[test]
fn test_f64_const_hex_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![],
            t_f64(),
            vec![block("b0", vec![], vec![const_f64("v0", "3.5")], ret("v0"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.ir.contains("  ret double 0x400C000000000000\n"));
}

#[test]
fn test_atomic_seq_relaxed_ordering_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_atomic(t_i64())],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v1", 5),
                    inst(
                        "store_atomic",
                        "v2",
                        t_unit(),
                        vec![("tier", s("seq")), ("place", s("v0")), ("value", s("v1"))],
                    ),
                    inst(
                        "load_atomic",
                        "v3",
                        t_i64(),
                        vec![("tier", s("seq")), ("place", s("v0"))],
                    ),
                    inst(
                        "store_atomic",
                        "v4",
                        t_unit(),
                        vec![
                            ("tier", s("relaxed")),
                            ("place", s("v0")),
                            ("value", s("v3")),
                        ],
                    ),
                    inst(
                        "load_atomic",
                        "v5",
                        t_i64(),
                        vec![("tier", s("relaxed")), ("place", s("v0"))],
                    ),
                ],
                ret("v5"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %v0.slot = alloca i64, align 8\n  store i64 %v0, ptr %v0.slot, align 8\n"));
    assert!(lowered
        .ir
        .contains("  store atomic i64 5, ptr %v0.slot seq_cst, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %v3 = load atomic i64, ptr %v0.slot seq_cst, align 8\n"));
    assert!(lowered
        .ir
        .contains("  store atomic i64 %v3, ptr %v0.slot monotonic, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %v5 = load atomic i64, ptr %v0.slot monotonic, align 8\n"));
    assert!(!lowered.ir.contains("unordered"));
}

#[test]
fn test_atomic_f64_bitcast_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_f64()],
            t_f64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    inst("atomic", "v1", t_atomic(t_f64()), vec![("value", s("v0"))]),
                    inst(
                        "load_atomic",
                        "v2",
                        t_f64(),
                        vec![("tier", s("seq")), ("place", s("v1"))],
                    ),
                ],
                ret("v2"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.ir.contains("  %v1.slot = alloca i64, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t0 = bitcast double %v0 to i64\n  store i64 %t0, ptr %v1.slot, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t1 = load atomic i64, ptr %v1.slot seq_cst, align 8\n"));
    assert!(lowered.ir.contains("  %v2 = bitcast i64 %t1 to double\n"));
}

#[test]
fn test_cas_seq_golden() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_atomic(t_i64())],
            t_bool(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v1", 3),
                    const_i64("v2", 4),
                    inst(
                        "cas",
                        "v3",
                        t_bool(),
                        vec![
                            ("tier", s("seq")),
                            ("place", s("v0")),
                            ("expected", s("v1")),
                            ("desired", s("v2")),
                        ],
                    ),
                ],
                ret("v3"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %t0 = cmpxchg ptr %v0.slot, i64 3, i64 4 seq_cst seq_cst, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t1 = extractvalue { i64, i1 } %t0, 0\n"));
    assert!(lowered.ir.contains("  %t2 = icmp eq i64 %t1, 3\n"));
    assert!(lowered.ir.contains("  %v3 = zext i1 %t2 to i8\n"));
}

#[test]
fn test_panic_runtime_check_golden() {
    let doc = panic_doc("panic_record");
    let lowered = lower_document(&doc).unwrap();
    let record = "themis.runtime_check.v1;check_id=rc.f0.b0.0;check_kind=external_condition;failure_behavior=panic_record;program_point=f0.b0.v1;mandatory=1";
    assert_eq!(lowered.runtime_check_records, vec![record.to_string()]);
    assert!(lowered
        .ir
        .contains("declare void @themis_rt_panic(i64, i64)\n"));
    let global_line = format!(
        "@themis_rc_m__0 = private unnamed_addr constant [{} x i8] c\"{}\", align 1\n",
        record.len(),
        record
    );
    assert!(lowered.ir.contains(&global_line));
    let call_line = format!(
        "  call void @themis_rt_panic(i64 ptrtoint (ptr @themis_rc_m__0 to i64), i64 {})\n",
        record.len()
    );
    assert!(lowered.ir.contains(&call_line));
    assert!(lowered.ir.contains("  unreachable\n"));
}

#[test]
fn test_themis_main_valid_and_bad_signature() {
    let doc = DocBuilder::new("m")
        .export(export_fn("themis_main", "mod/main", vec![], t_i64()))
        .add_fn(
            "f0",
            "mod/main",
            "main",
            "private",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v0", 0)], ret("v0"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("define i64 @themis_main() #0 {\nb0:\n  ret i64 0\n}\n"));
    assert!(!lowered.ir.contains("internal"));

    let bad = DocBuilder::new("m")
        .export(export_fn("themis_main", "mod/main", vec![t_i64()], t_i64()))
        .add_fn(
            "f0",
            "mod/main",
            "main",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .build();
    let error = lower_document(&bad).unwrap_err();
    assert_eq!(error.code, "LLVM-E-ABI");
}

#[test]
fn test_export_symbols_const_and_dispatch_golden() {
    let doc = DocBuilder::new("m.x")
        .decl(const_decl("mod/const#0", "k", t_i64(), i(7)))
        .export(export_entry("const", "k", "mod/const#0"))
        .export(export_fn("target", "mod/target", vec![t_i64()], t_i64()))
        .add_fn(
            "f0",
            "mod/target",
            "target",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .add_fn(
            "f1",
            "mod/caller",
            "caller",
            "private",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", 1),
                    inst(
                        "dispatch",
                        "v1",
                        t_i64(),
                        vec![("callee", s("target")), ("arguments", arr(vec![s("v0")]))],
                    ),
                ],
                ret("v1"),
            )],
            vec![(
                "coverage",
                obj(vec![
                    ("effects", s("incomplete")),
                    ("capabilities", s("incomplete")),
                    ("regions", s("absent")),
                    ("obligations", s("absent")),
                ]),
            )],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("define i64 @themis_m_x2ex__target(i64 %v0) #0 {"));
    assert!(lowered.ir.contains("@themis_m_x2ex__k = constant i64 7\n"));
    assert!(lowered
        .ir
        .contains("@themis_slot_m_x2ex__target = global ptr @themis_m_x2ex__target\n"));
    assert!(lowered.ir.contains(
        "  %t0 = load ptr, ptr @themis_slot_m_x2ex__target, align 8\n  %v1 = call i64 %t0(i64 1)\n"
    ));
}

#[test]
fn test_determinism() {
    let doc = panic_doc("trap");
    let first: Lowered = lower_document(&doc).unwrap();
    let second: Lowered = lower_document(&doc).unwrap();
    assert_eq!(first.ir, second.ir);
    assert_eq!(first.span_table, second.span_table);
    assert_eq!(first.span_table_sha256, second.span_table_sha256);
    assert_eq!(first.module_meta, second.module_meta);
    assert_eq!(first.transform_record, second.transform_record);
    assert_eq!(first.runtime_check_records, second.runtime_check_records);
}

#[test]
fn alloc_lowers_to_host_runtime_calls() {
    let blocks = vec![block(
        "b0",
        vec![],
        vec![inst(
            "alloc",
            "v0",
            t_i64(),
            vec![("allocator", s("alloc")), ("region", s("scratch"))],
        )],
        ret("v0"),
    )];
    let region = obj(vec![
        ("id", s("r0")),
        ("kind", s("region_alloc")),
        ("name", s("scratch")),
        ("allocator", s("alloc")),
        ("blocks", arr(blocks.clone())),
        (
            "coverage",
            obj(vec![
                ("effects", s("incomplete")),
                ("capabilities", s("incomplete")),
            ]),
        ),
    ]);
    let doc = DocBuilder::new("m")
        .add_fn_with_regions(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![],
            t_i64(),
            blocks,
            vec![region],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("call i64 @themis_rt_arena_create(i64 1, i64 0)"));
    assert!(lowered
        .ir
        .contains("call i64 @themis_rt_alloc(i64 0, i64 8, i64 8)"));
    assert!(lowered.ir.contains("call void @themis_rt_free(i64 0, i64 "));
    assert!(lowered
        .ir
        .contains("call void @themis_rt_arena_destroy(i64 "));
}

#[test]
fn test_unsupported_construct_load() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    inst(
                        "unsupported_construct",
                        "v0",
                        t_unit(),
                        vec![("construct", s("load")), ("source_text", s("load \"x\""))],
                    ),
                    const_i64("v1", 0),
                ],
                ret("v1"),
            )],
            vec![],
        )
        .build();
    let error = lower_document(&doc).unwrap_err();
    assert_eq!(error.code, "LLVM-E-UNSUPPORTED");
    assert_eq!(
        error.message,
        "unsupported instruction kind unsupported_construct at f0.b0.v0"
    );
}

#[test]
fn test_unsupported_termination_unwind_with_panic() {
    let check = panic_check("rc.f0.b0.0", "panic_record", "v1");
    let doc = DocBuilder::new("m")
        .termination("unwind")
        .check(check)
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "panic",
                    "v1",
                    t_unit(),
                    vec![
                        ("class", s("explicit_abort")),
                        ("operand", s("v0")),
                        ("path_id", s("p.panic.1")),
                        ("runtime_check_id", s("rc.f0.b0.0")),
                        ("termination", s("unwind")),
                    ],
                )],
                unreachable(),
            )],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .build();
    let error = lower_document(&doc).unwrap_err();
    assert_eq!(error.code, "LLVM-E-UNSUPPORTED");
    assert_eq!(error.message, "termination unwind unsupported");
}

#[test]
fn test_unsupported_text_switch_arm() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_text()],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![],
                    obj(vec![
                        ("kind", s("switch")),
                        ("scrutinee", s("v0")),
                        (
                            "arms",
                            arr(vec![
                                obj(vec![
                                    ("pattern_kind", s("text")),
                                    ("value", s("hi")),
                                    ("target", s("b1")),
                                    ("args", arr(vec![])),
                                ]),
                                obj(vec![
                                    ("pattern_kind", s("wildcard")),
                                    ("target", s("b2")),
                                    ("args", arr(vec![])),
                                ]),
                            ]),
                        ),
                    ]),
                ),
                block("b1", vec![], vec![const_i64("v1", 1)], ret("v1")),
                block("b2", vec![], vec![const_i64("v2", 0)], ret("v2")),
            ],
            vec![],
        )
        .build();
    let error = lower_document(&doc).unwrap_err();
    assert_eq!(error.code, "LLVM-E-UNSUPPORTED");
    assert_eq!(
        error.message,
        "text match arms: no host string compare in closed runtime set"
    );
}

#[test]
fn test_unsupported_runtime_check_without_panic() {
    let check = panic_check("rc.f0.b0.0", "trap", "v1");
    let doc = DocBuilder::new("m")
        .check(check)
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v1", 0)], ret("v1"))],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .build();
    let error = lower_document(&doc).unwrap_err();
    assert_eq!(error.code, "LLVM-E-UNSUPPORTED");
    assert_eq!(
        error.message,
        "runtime check rc.f0.b0.0: TIR 0.0.7 carries no boolean condition operand to test"
    );
}

#[test]
fn test_return_error_check_emits_no_panic_or_record() {
    let check = panic_check("rc.f0.b0.0", "return_error", "v1");
    let doc = DocBuilder::new("m")
        .check(check)
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v1", 0)], ret("v1"))],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.runtime_check_records.is_empty());
    assert!(!lowered.ir.contains("themis_rt_panic"));
    assert!(!lowered.ir.contains("themis_rc_"));
    let meta = parse_json(&lowered.module_meta);
    assert_eq!(
        meta.get("runtime_checks")
            .and_then(Value::as_array)
            .map(|items| items.len()),
        Some(0)
    );
}

#[test]
fn test_invalid_tir_returns_validation_error() {
    let doc = simple_i64_doc();
    let mut map = doc.as_object().unwrap().clone();
    map.insert("tir_schema_version".to_string(), s("0.0.6"));
    let bad = Value::Object(map);
    let error = lower_document(&bad).unwrap_err();
    assert_eq!(error.code, "LLVM-E-VALIDATION");
    assert!(error.message.contains("tir_schema_version"));
    let bytes_error = lower_tir_bytes(b"{not json").unwrap_err();
    assert_eq!(bytes_error.code, "LLVM-E-INPUT");
}

#[test]
fn test_bad_export_name_identifier_is_abi_error() {
    let doc = DocBuilder::new("m")
        .export(export_fn("bad-name", "mod/f0", vec![t_i64()], t_i64()))
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("define i64 @themis_m__bad_x2dname(i64 %v0) #0 {"));
}

#[test]
fn test_bad_module_id_is_abi_error() {
    let module = obj(vec![
        ("module_id", s("")),
        ("export_table", obj(vec![("exports", arr(vec![]))])),
    ]);
    let error = crate::metadata::validate_abi_names(&module).unwrap_err();
    assert_eq!(error.code, "LLVM-E-ABI");
}

fn two_function_span_doc() -> Value {
    DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/a",
            "a",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v1", 1)], ret("v1"))],
            vec![],
        )
        .add_fn(
            "f1",
            "mod/b",
            "b",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .build()
}

#[test]
fn test_span_table_default_rows_and_hash() {
    let doc = two_function_span_doc();
    let lowered = lower_document(&doc).unwrap();
    let table = parse_json(&lowered.span_table);
    assert_eq!(
        keys_of(&table),
        key_set(&[
            "schema_version",
            "record_kind",
            "abi_profile_version",
            "tir_schema_version",
            "source_revision",
            "module_id",
            "rows",
        ])
    );
    assert_eq!(
        table.get("record_kind").and_then(Value::as_str),
        Some("span_table")
    );
    assert_eq!(
        table.get("schema_version").and_then(Value::as_str),
        Some("1.0")
    );
    assert_eq!(
        table.get("abi_profile_version").and_then(Value::as_str),
        Some("0.0.1")
    );
    assert_eq!(
        table.get("tir_schema_version").and_then(Value::as_str),
        Some("0.0.9")
    );
    assert_eq!(table.get("module_id").and_then(Value::as_str), Some("m"));
    let rows = table.get("rows").and_then(Value::as_array).unwrap();
    let ids: Vec<&str> = rows
        .iter()
        .map(|row| row.get("tir_node_id").and_then(Value::as_str).unwrap())
        .collect();
    assert_eq!(
        ids,
        vec![
            "f0",
            "f0.b0",
            "f0.b0.v1",
            "f0.b0.term",
            "f1",
            "f1.b0",
            "f1.b0.term",
        ]
    );
    let kinds: Vec<&str> = rows
        .iter()
        .map(|row| row.get("node_kind").and_then(Value::as_str).unwrap())
        .collect();
    assert_eq!(
        kinds,
        vec![
            "function",
            "block",
            "instruction",
            "terminator",
            "function",
            "block",
            "terminator",
        ]
    );
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(
            row.get("ordinal").and_then(Value::as_i64),
            Some(index as i64)
        );
        assert_eq!(row.get("generated").and_then(Value::as_bool), Some(true));
        assert_eq!(row.get("source_file").and_then(Value::as_str), Some(""));
        for field in [
            "byte_start",
            "byte_end",
            "line_start",
            "col_start",
            "line_end",
            "col_end",
        ] {
            assert_eq!(row.get(field).and_then(Value::as_i64), Some(0));
        }
    }
    assert_eq!(
        lowered.span_table_sha256,
        themis_tir::sha256_hex(lowered.span_table.as_bytes())
    );
}

#[test]
fn test_span_table_external_valid_and_malformed() {
    let doc = two_function_span_doc();
    let base = lower_document(&doc).unwrap();
    let table = parse_json(&base.span_table);
    let mut object = table.as_object().unwrap().clone();
    let rows = object
        .get("rows")
        .and_then(Value::as_array)
        .unwrap()
        .clone();
    let mut new_rows = rows.clone();
    let mut first = new_rows[0].as_object().unwrap().clone();
    first.insert("source_file".to_string(), s("src/main.ans"));
    first.insert("byte_start".to_string(), i(0));
    first.insert("byte_end".to_string(), i(10));
    first.insert("line_start".to_string(), i(1));
    first.insert("col_start".to_string(), i(1));
    first.insert("line_end".to_string(), i(1));
    first.insert("col_end".to_string(), i(11));
    first.insert("generated".to_string(), b(false));
    new_rows[0] = Value::Object(first);
    object.insert("rows".to_string(), arr(new_rows));
    let external = Value::Object(object);
    let options = Options {
        driver_version: None,
        span_table: Some(external.clone()),
        ..Options::default()
    };
    let lowered = lower_document_with(&doc, &options).unwrap();
    let expected = String::from_utf8(themis_tir::canonical_json(&external).unwrap()).unwrap();
    assert_eq!(lowered.span_table, expected);
    assert_eq!(
        lowered.span_table_sha256,
        themis_tir::sha256_hex(lowered.span_table.as_bytes())
    );

    let mut truncated = table.as_object().unwrap().clone();
    let mut missing_rows = rows.clone();
    missing_rows.pop();
    truncated.insert("rows".to_string(), arr(missing_rows));
    let bad_options = Options {
        driver_version: None,
        span_table: Some(Value::Object(truncated)),
        ..Options::default()
    };
    let error = lower_document_with(&doc, &bad_options).unwrap_err();
    assert_eq!(error.code, "LLVM-E-INPUT");

    let mut bad_path_table = table.as_object().unwrap().clone();
    let mut bad_rows = rows.clone();
    let mut bad_first = bad_rows[0].as_object().unwrap().clone();
    bad_first.insert("generated".to_string(), b(false));
    bad_first.insert("source_file".to_string(), s("/abs/main.ans"));
    bad_first.insert("byte_start".to_string(), i(0));
    bad_first.insert("byte_end".to_string(), i(1));
    bad_first.insert("line_start".to_string(), i(1));
    bad_first.insert("col_start".to_string(), i(1));
    bad_first.insert("line_end".to_string(), i(1));
    bad_first.insert("col_end".to_string(), i(2));
    bad_rows[0] = Value::Object(bad_first);
    bad_path_table.insert("rows".to_string(), arr(bad_rows));
    let path_error = lower_document_with(
        &doc,
        &Options {
            driver_version: None,
            span_table: Some(Value::Object(bad_path_table)),
            ..Options::default()
        },
    )
    .unwrap_err();
    assert_eq!(path_error.code, "LLVM-E-INPUT");
}

#[test]
fn test_module_meta_shape_and_hash() {
    let doc = DocBuilder::new("m")
        .check(panic_check("rc.f0.b0.0", "panic_record", "v1"))
        .add_fn(
            "f0",
            "mod/z",
            "z",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "panic",
                    "v1",
                    t_unit(),
                    vec![
                        ("class", s("invariant_violation")),
                        ("operand", s("v0")),
                        ("path_id", s("p.panic.1")),
                        ("runtime_check_id", s("rc.f0.b0.0")),
                        ("termination", s("abort")),
                    ],
                )],
                unreachable(),
            )],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .add_fn(
            "f1",
            "mod/a",
            "a",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    let meta = parse_json(&lowered.module_meta);
    assert_eq!(
        keys_of(&meta),
        key_set(&[
            "schema_version",
            "record_kind",
            "abi_profile_version",
            "module_id",
            "generation_id",
            "module_name",
            "tir_schema_version",
            "tir_hash",
            "export_table",
            "symbol_bindings",
            "dispatch_slots",
            "entry_grants",
            "runtime_checks",
            "span_table_sha256",
            "provenance_symbol",
            "provenance_len",
            "meta_sha256",
        ])
    );
    assert_eq!(
        meta.get("record_kind").and_then(Value::as_str),
        Some("module_meta")
    );
    assert_eq!(meta.get("module_id").and_then(Value::as_str), Some("m"));
    assert_eq!(
        meta.get("tir_schema_version").and_then(Value::as_str),
        Some("0.0.9")
    );
    assert_eq!(
        meta.get("span_table_sha256").and_then(Value::as_str),
        Some(lowered.span_table_sha256.as_str())
    );
    assert_eq!(
        meta.get("provenance_symbol").and_then(Value::as_str),
        Some("themis_pv_m")
    );
    assert_eq!(meta.get("provenance_len").and_then(Value::as_i64), Some(0));
    assert_eq!(
        meta.get("entry_grants")
            .and_then(Value::as_array)
            .map(|a| a.len()),
        Some(0)
    );
    let mut without_meta = meta.as_object().unwrap().clone();
    let recorded_sha = without_meta
        .remove("meta_sha256")
        .and_then(|value| value.as_str().map(|s| s.to_string()))
        .unwrap();
    let recomputed =
        themis_tir::sha256_hex(&themis_tir::canonical_json(&Value::Object(without_meta)).unwrap());
    assert_eq!(recorded_sha, recomputed);
    assert_eq!(
        meta.get("tir_hash"),
        Some(&themis_tir::tir_hash_record(&doc).unwrap().to_value())
    );

    let runtime_checks = meta
        .get("runtime_checks")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(runtime_checks.len(), 1);
    let entry = &runtime_checks[0];
    let record = lowered.runtime_check_records[0].clone();
    assert_eq!(
        entry.get("check_id").and_then(Value::as_str),
        Some("rc.f0.b0.0")
    );
    assert_eq!(
        entry.get("record_symbol").and_then(Value::as_str),
        Some("themis_rc_m__0")
    );
    assert_eq!(
        entry.get("record_len").and_then(Value::as_i64),
        Some(record.len() as i64)
    );
    assert_eq!(
        entry.get("record_sha256").and_then(Value::as_str),
        Some(themis_tir::sha256_hex(record.as_bytes()).as_str())
    );

    let bindings = meta
        .get("symbol_bindings")
        .and_then(Value::as_array)
        .unwrap();
    let ids: Vec<&str> = bindings
        .iter()
        .map(|entry| entry.get("symbol_id").and_then(Value::as_str).unwrap())
        .collect();
    assert_eq!(ids, vec!["mod/a", "mod/z"]);
    assert_eq!(
        bindings[0].get("binding").and_then(Value::as_str),
        Some("global")
    );
    assert_eq!(
        bindings[0].get("native_symbol").and_then(Value::as_str),
        Some("themis_m__a")
    );
    assert_eq!(
        bindings[1].get("binding").and_then(Value::as_str),
        Some("local")
    );
    assert_eq!(
        bindings[1].get("native_symbol").and_then(Value::as_str),
        Some("themis_fn_m__mod_x2fz")
    );
}

#[test]
fn test_module_meta_export_signature_drops_grant_params() {
    let source = r#"module m id "themis.test.grant" generation 1 aliasing tree_borrows do
  capability net network
  grant net at boundary main audit
  export version 1 fn op (grant c: capability net, n: Int) -> Int effects network do
    ret n
  end
  export version 1 fn fixture_check (grant c: capability net) -> Int effects network do
    ret op(7)
  end
end"#;
    let outcome = themis_tir_lower::lower_source("grant_meta.themis", source, None);
    assert!(
        outcome.ok,
        "source must lower: {:?}",
        outcome
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let doc = outcome.tir.expect("tir document");
    let lowered = lower_document(&doc).expect("lower");
    let meta = parse_json(&lowered.module_meta);
    let exports = meta
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
        .expect("exports");
    let mut by_name: BTreeMap<String, &Value> = BTreeMap::new();
    for export in exports {
        let name = export
            .get("export_name")
            .and_then(Value::as_str)
            .expect("export name");
        by_name.insert(name.to_string(), export);
    }

    // Caller-visible metadata signature: the host-provisioned grant parameter
    // is dropped (ABI 0.3.0 section 3.5 / 7.1).
    let fixture = by_name.get("fixture_check").expect("fixture_check export");
    let fixture_params = fixture
        .get("signature")
        .and_then(|sig| sig.get("params"))
        .and_then(Value::as_array)
        .expect("fixture_check params");
    assert_eq!(fixture_params.len(), 0);
    assert_eq!(
        fixture
            .get("signature")
            .and_then(|sig| sig.get("result"))
            .and_then(|result| result.get("kind"))
            .and_then(Value::as_str),
        Some("i64")
    );

    let op = by_name.get("op").expect("op export");
    let op_params = op
        .get("signature")
        .and_then(|sig| sig.get("params"))
        .and_then(Value::as_array)
        .expect("op params");
    assert_eq!(op_params.len(), 1);
    assert_eq!(
        op_params[0].get("kind").and_then(Value::as_str),
        Some("i64")
    );

    // TIR signature_value keeps the grant parameter: the TIR schema requires
    // export signature == function signature and arguments == signature.params.
    let tir_exports = doc
        .get("module")
        .and_then(|module| module.get("export_table"))
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
        .expect("tir exports");
    let tir_fixture = tir_exports
        .iter()
        .find(|export| export.get("export_name").and_then(Value::as_str) == Some("fixture_check"))
        .expect("tir fixture_check export");
    let tir_params = tir_fixture
        .get("signature")
        .and_then(|sig| sig.get("params"))
        .and_then(Value::as_array)
        .expect("tir params");
    assert_eq!(tir_params.len(), 1);
    assert_eq!(
        tir_params[0].get("kind").and_then(Value::as_str),
        Some("capability")
    );
}

#[test]
fn test_transform_record_and_ir_metadata() {
    let doc = simple_i64_doc();
    let lowered = lower_document(&doc).unwrap();
    let transform = parse_json(&lowered.transform_record);
    assert_eq!(
        transform.get("schema_version").and_then(Value::as_str),
        Some("1.0")
    );
    assert_eq!(
        transform.get("record_kind").and_then(Value::as_str),
        Some("transform_record")
    );
    assert_eq!(
        transform.get("pass_id").and_then(Value::as_str),
        Some("themis-llvm")
    );
    assert_eq!(
        transform.get("pass_version").and_then(Value::as_str),
        Some("0.0.1")
    );
    assert_eq!(
        transform.get("contract").and_then(Value::as_str),
        Some("preserves-observable-behaviour-on-defined-tir-subset")
    );
    assert_eq!(
        transform.get("mechanism").and_then(Value::as_str),
        Some("none")
    );
    assert_eq!(
        transform.get("tcb_member").and_then(Value::as_bool),
        Some(true)
    );
    assert_eq!(
        transform.get("tcb_justification").and_then(Value::as_str),
        Some("TIR-to-LLVM lowering is a TCB member under DR-ARCH-D05")
    );
    assert_eq!(
        transform.get("input_hash"),
        Some(&themis_tir::tir_hash_record(&doc).unwrap().to_value())
    );
    let output_hash = transform.get("output_hash").unwrap();
    assert_eq!(
        output_hash
            .get("canonicalization_version")
            .and_then(Value::as_str),
        Some("ir-text")
    );
    assert_eq!(
        output_hash.get("hash_algorithm").and_then(Value::as_str),
        Some("sha-256")
    );
    assert_eq!(
        output_hash.get("digest").and_then(Value::as_str),
        Some(themis_tir::sha256_hex(lowered.ir.as_bytes()).as_str())
    );
    assert!(matches!(transform.get("evidence_ref"), Some(Value::Null)));
    assert_eq!(
        transform
            .get("runtime_checks_removed")
            .and_then(Value::as_array)
            .map(|items| items.len()),
        Some(0)
    );
    assert_eq!(
        transform.get("span_table_sha256").and_then(Value::as_str),
        Some(lowered.span_table_sha256.as_str())
    );
    assert!(lowered.ir.contains("!themis.module_meta = !{!0}\n"));
    assert!(lowered.ir.contains("!themis.span_table = !{!1}\n"));
    assert!(lowered.ir.contains("!themis.transform = !{!2}\n"));
    let node = lowered
        .ir
        .lines()
        .find(|line| line.starts_with("!2 = "))
        .expect("transform metadata node");
    assert!(!node.contains("output_hash"));
    assert!(node.contains("\\22pass_id\\22:\\22themis-llvm\\22"));
}

#[test]
fn test_abi_layout_scalars_handles_and_pointers() {
    assert_eq!(
        abi::layout(&t_i64()).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    assert_eq!(abi::classify(&t_i64()).unwrap(), AbiClass::Integer);
    assert_eq!(
        abi::layout(&t_bool()).unwrap(),
        crate::Layout { size: 1, align: 1 }
    );
    assert_eq!(abi::classify(&t_bool()).unwrap(), AbiClass::Integer);
    assert_eq!(
        abi::layout(&t_unit()).unwrap(),
        crate::Layout { size: 0, align: 1 }
    );
    assert_eq!(abi::classify(&t_unit()).unwrap(), AbiClass::ZeroSized);
    assert_eq!(
        abi::layout(&t_f64()).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    assert_eq!(abi::classify(&t_f64()).unwrap(), AbiClass::Float);
    for ty in [t_text(), t_bytes(), t_slice(t_i64())] {
        assert_eq!(
            abi::layout(&ty).unwrap(),
            crate::Layout { size: 16, align: 8 }
        );
        assert_eq!(abi::classify(&ty).unwrap(), AbiClass::CompositeRegs);
    }
    for ty in [t_allocator(), t_region(), t_arena(), t_capability("cap")] {
        assert_eq!(
            abi::layout(&ty).unwrap(),
            crate::Layout { size: 8, align: 8 }
        );
        assert_eq!(abi::classify(&ty).unwrap(), AbiClass::Handle);
    }
    let borrow = t_borrow("static", false, t_i64());
    assert_eq!(
        abi::layout(&borrow).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    assert_eq!(abi::classify(&borrow).unwrap(), AbiClass::Pointer);
    let fn_ty = t_fn(vec![t_i64()], t_i64());
    assert_eq!(
        abi::layout(&fn_ty).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    assert_eq!(abi::classify(&fn_ty).unwrap(), AbiClass::Pointer);
    assert_eq!(
        abi::layout(&t_atomic(t_i64())).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    assert_eq!(
        abi::layout(&t_atomic(t_bool())).unwrap(),
        crate::Layout { size: 1, align: 1 }
    );
    let bad_atomic = abi::layout(&t_atomic(t_text())).unwrap_err();
    assert_eq!(bad_atomic.code, "LLVM-E-ABI");
    assert_eq!(bad_atomic.message, "atomic element type unsupported");
}

#[test]
fn test_abi_layout_sums() {
    assert_eq!(
        abi::layout(&t_result(t_i64(), t_i64())).unwrap(),
        crate::Layout { size: 16, align: 8 }
    );
    assert_eq!(
        abi::layout(&t_result(t_bool(), t_unit())).unwrap(),
        crate::Layout { size: 16, align: 8 }
    );
    assert_eq!(
        abi::layout(&t_option(t_unit())).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    let doc = DocBuilder::new("m")
        .decl(enum_decl("e", vec![("empty", vec![])]))
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_enum("e")],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v1", 0)], ret("v1"))],
            vec![],
        )
        .build();
    let module = doc.get("module").unwrap();
    assert_eq!(
        abi::layout_in(&t_enum("e"), Some(module)).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    // Module-less enum layout is a deterministic ABI error, never a silent 8-byte sum.
    assert_eq!(
        abi::layout(&t_enum("e")).unwrap_err().code,
        "LLVM-E-ABI".to_string()
    );
    assert_eq!(
        abi::layout_in_module(&t_enum("e"), module).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    assert_eq!(
        abi::layout_in(&t_result(t_enum("e"), t_i64()), Some(module)).unwrap(),
        crate::Layout { size: 16, align: 8 }
    );
    assert_eq!(
        abi::classify(&t_result(t_i64(), t_i64())).unwrap(),
        AbiClass::CompositeRegs
    );
}

#[test]
fn test_abi_layout_records_arrays_hfa_and_offsets() {
    let rec_i64_f64 = t_record(vec![("a", t_i64()), ("b", t_f64())]);
    assert_eq!(
        abi::layout(&rec_i64_f64).unwrap(),
        crate::Layout { size: 16, align: 8 }
    );
    assert_eq!(
        abi::classify(&rec_i64_f64).unwrap(),
        AbiClass::CompositeRegs
    );
    let rec_f64_f64 = t_record(vec![("a", t_f64()), ("b", t_f64())]);
    assert_eq!(
        abi::layout(&rec_f64_f64).unwrap(),
        crate::Layout { size: 16, align: 8 }
    );
    assert_eq!(abi::classify(&rec_f64_f64).unwrap(), AbiClass::Hfa(2));
    let rec_five = t_record(vec![
        ("a", t_f64()),
        ("b", t_f64()),
        ("c", t_f64()),
        ("d", t_f64()),
        ("e", t_f64()),
    ]);
    assert_eq!(
        abi::layout(&rec_five).unwrap(),
        crate::Layout { size: 40, align: 8 }
    );
    assert_eq!(
        abi::classify(&rec_five).unwrap(),
        AbiClass::CompositeByAddress
    );
    let arr4 = t_array(t_f64(), 4);
    assert_eq!(
        abi::layout(&arr4).unwrap(),
        crate::Layout { size: 32, align: 8 }
    );
    assert_eq!(abi::classify(&arr4).unwrap(), AbiClass::Hfa(4));
    let arr5 = t_array(t_f64(), 5);
    assert_eq!(
        abi::layout(&arr5).unwrap(),
        crate::Layout { size: 40, align: 8 }
    );
    assert_eq!(abi::classify(&arr5).unwrap(), AbiClass::CompositeByAddress);
    let rec_unit = t_record(vec![("u", t_unit())]);
    assert_eq!(
        abi::layout(&rec_unit).unwrap(),
        crate::Layout { size: 0, align: 1 }
    );
    assert_eq!(abi::classify(&rec_unit).unwrap(), AbiClass::ZeroSized);
    let rec_offsets = t_record(vec![("a", t_i64()), ("u", t_unit()), ("c", t_i64())]);
    assert_eq!(
        abi::layout(&rec_offsets).unwrap(),
        crate::Layout { size: 16, align: 8 }
    );
    assert_eq!(
        abi::field_offsets(&rec_offsets).unwrap(),
        vec![
            ("a".to_string(), 0),
            ("u".to_string(), 8),
            ("c".to_string(), 8),
        ]
    );
    let tuple_mixed = t_tuple(vec![t_f64(), t_i64()]);
    assert_eq!(
        abi::layout(&tuple_mixed).unwrap(),
        crate::Layout { size: 16, align: 8 }
    );
    assert_eq!(
        abi::classify(&tuple_mixed).unwrap(),
        AbiClass::CompositeRegs
    );
    let linear_f64 = t_linear(t_f64());
    assert_eq!(
        abi::layout(&linear_f64).unwrap(),
        crate::Layout { size: 8, align: 8 }
    );
    assert_eq!(abi::classify(&linear_f64).unwrap(), AbiClass::Float);
    assert_eq!(
        abi::tuple_offsets(&[
            crate::Layout { size: 8, align: 8 },
            crate::Layout { size: 0, align: 1 },
            crate::Layout { size: 8, align: 8 },
        ]),
        vec![0, 8, 8]
    );
}

#[test]
fn test_private_symbol_local_binding_and_quoted_identifiers() {
    let doc = DocBuilder::new("m")
        .decl(const_decl("c/1#x", "c", t_i64(), i(5)))
        .add_fn(
            "f0",
            "mod/priv#0",
            "priv",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    inst("const_ref", "v1", t_i64(), vec![("symbol", s("c/1#x"))]),
                    inst(
                        "binop",
                        "v2",
                        t_i64(),
                        vec![("op", s("add")), ("operands", arr(vec![s("v0"), s("v1")]))],
                    ),
                ],
                ret("v2"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("define internal i64 @themis_fn_m__mod_x2fpriv_x230(i64 %v0) #0 {"));
    assert!(lowered
        .ir
        .contains("@themis_const_c_x2f1_x23x = private unnamed_addr constant i64 5\n"));
    assert!(lowered
        .ir
        .contains("  %v1 = load i64, ptr @themis_const_c_x2f1_x23x, align 8\n"));
    let meta = parse_json(&lowered.module_meta);
    let bindings = meta
        .get("symbol_bindings")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(bindings.len(), 1);
    assert_eq!(
        bindings[0].get("binding").and_then(Value::as_str),
        Some("local")
    );
    assert_eq!(
        bindings[0].get("native_symbol").and_then(Value::as_str),
        Some("themis_fn_m__mod_x2fpriv_x230")
    );
}

#[test]
fn test_param_type_is_unsupported() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_param("t")],
            t_param("t"),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![("generic_params", arr(vec![obj(vec![("name", s("t"))])]))],
        )
        .build();
    let error = lower_document(&doc).unwrap_err();
    assert_eq!(error.code, "LLVM-E-UNSUPPORTED");
}

#[test]
fn test_variant_constructor_golden() {
    let doc = DocBuilder::new("m")
        .decl(enum_decl(
            "e",
            vec![("empty", vec![]), ("pair", vec![t_i64(), t_f64()])],
        ))
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_f64()],
            t_enum("e"),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "variant",
                    "v2",
                    t_enum("e"),
                    vec![
                        ("enum", s("e")),
                        ("variant", s("pair")),
                        ("payload", arr(vec![s("v0"), s("v1")])),
                    ],
                )],
                ret("v2"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %v2.slot = alloca { i64, [16 x i8] }, align 8\n"));
    assert!(lowered
        .ir
        .contains("  store i64 1, ptr %v2.slot, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t0 = getelementptr inbounds i8, ptr %v2.slot, i64 8\n  store i64 %v0, ptr %t0, align 8\n"));
    assert!(lowered
        .ir
        .contains("  %t1 = getelementptr inbounds i8, ptr %v2.slot, i64 16\n  store double %v1, ptr %t1, align 8\n"));
}

fn const_ref_text_bytes_doc() -> Value {
    DocBuilder::new("m")
        .decl(const_decl("c/text#0", "greeting", t_text(), s("hi")))
        .decl(const_decl("c/bytes#1", "raw", t_bytes(), s("00ff")))
        .add_fn(
            "f0",
            "mod/text_user",
            "text_user",
            "public",
            vec![],
            t_text(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "const_ref",
                    "v0",
                    t_text(),
                    vec![("symbol", s("c/text#0"))],
                )],
                ret("v0"),
            )],
            vec![],
        )
        .add_fn(
            "f1",
            "mod/bytes_user",
            "bytes_user",
            "public",
            vec![],
            t_bytes(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "const_ref",
                    "v0",
                    t_bytes(),
                    vec![("symbol", s("c/bytes#1"))],
                )],
                ret("v0"),
            )],
            vec![],
        )
        .build()
}

#[test]
fn test_const_ref_text_and_bytes_golden() {
    let doc = const_ref_text_bytes_doc();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("@themis_str_0 = private unnamed_addr constant [2 x i8] c\"hi\", align 1\n"));
    assert!(lowered.ir.contains(
        "@themis_str_1 = private unnamed_addr constant [2 x i8] c\"\\00\\FF\", align 1\n"
    ));
    assert!(lowered.ir.contains(
        "@themis_const_c_x2ftext_x230 = private unnamed_addr constant { ptr, i64 } { ptr @themis_str_0, i64 2 }\n"
    ));
    assert!(lowered.ir.contains(
        "@themis_const_c_x2fbytes_x231 = private unnamed_addr constant { ptr, i64 } { ptr @themis_str_1, i64 2 }\n"
    ));
    assert!(lowered.ir.contains(
        "  %t0 = load { ptr, i64 }, ptr @themis_const_c_x2ftext_x230, align 8\n  store { ptr, i64 } %t0, ptr %v0.slot, align 8\n"
    ));
}

#[test]
fn test_scrutinee_field_nested_path_golden() {
    let inner = t_record(vec![("pad", t_i64()), ("x", t_i64())]);
    let outer = t_record(vec![("pad", t_i64()), ("inner", inner)]);
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![outer],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "scrutinee_field",
                    "v1",
                    t_i64(),
                    vec![
                        ("scrutinee", s("v0")),
                        ("path", arr(vec![s("inner"), s("x")])),
                    ],
                )],
                ret("v1"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  %t0 = getelementptr inbounds i8, ptr %v0.slot, i64 16\n  %v1 = load i64, ptr %t0, align 8\n"));
}

#[test]
fn test_aggregate_block_parameter_phi_golden() {
    let rec = t_record(vec![("a", t_i64()), ("b", t_i64())]);
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![rec.clone()],
            t_i64(),
            vec![
                block("b0", vec![], vec![], br("b1", vec!["v0"])),
                block(
                    "b1",
                    vec![("v1", rec)],
                    vec![inst(
                        "field",
                        "v2",
                        t_i64(),
                        vec![("base", s("v1")), ("field", s("a"))],
                    )],
                    ret("v2"),
                ),
            ],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("  br label %b0.e0\nb0.e0:\n  %t0 = load { i64, i64 }, ptr %v0.slot, align 8\n  br label %b1\n"));
    assert!(lowered.ir.contains(
        "  %v1 = phi { i64, i64 } [ %t0, %b0.e0 ]\n  %v1.slot = alloca { i64, i64 }, align 8\n  store { i64, i64 } %v1, ptr %v1.slot, align 8\n"
    ));
    assert!(lowered
        .ir
        .contains("  %t1 = getelementptr inbounds i8, ptr %v1.slot, i64 0\n  %v2 = load i64, ptr %t1, align 8\n"));
}

#[test]
fn test_abi_errors_from_atomic_and_main_have_stable_codes() {
    // Direct ABI checks for the documented error code strings.
    assert_eq!(
        abi::layout(&t_atomic(t_record(vec![("x", t_i64())])))
            .unwrap_err()
            .code,
        "LLVM-E-ABI"
    );
}

#[test]
fn golden_ir_clang_compiles() {
    // Optional evidence: compile representative emitted IR with clang when present.
    if Command::new("/usr/bin/clang")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let docs = vec![
        simple_i64_doc(),
        enum_doc(),
        DocBuilder::new("m")
            .add_fn(
                "f0",
                "mod/f0",
                "f",
                "public",
                vec![],
                t_array(t_i64(), 3),
                vec![block(
                    "b0",
                    vec![],
                    vec![
                        const_i64("v1", 1),
                        const_i64("v2", 2),
                        const_i64("v3", 3),
                        inst(
                            "array_literal",
                            "v4",
                            t_array(t_i64(), 3),
                            vec![
                                ("element_type", t_i64()),
                                ("elements", arr(vec![s("v1"), s("v2"), s("v3")])),
                                ("size", i(3)),
                            ],
                        ),
                    ],
                    ret("v4"),
                )],
                vec![],
            )
            .build(),
        panic_doc("abort"),
        const_ref_text_bytes_doc(),
    ];
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("themis-llc-test-{}-{}", pid, nanos));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let mut results = Vec::new();
    for (index, doc) in docs.iter().enumerate() {
        let lowered = lower_document(doc).unwrap();
        let ll = dir.join(format!("module{}.ll", index));
        let object = dir.join(format!("module{}.o", index));
        std::fs::write(&ll, lowered.ir.as_bytes()).expect("write ir");
        let output = Command::new("/usr/bin/clang")
            .args(["-x", "ir", "-c"])
            .arg(&ll)
            .arg("-o")
            .arg(&object)
            .output()
            .expect("run clang");
        results.push((index, output.status.success(), output.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
    for (index, ok, stderr) in results {
        assert!(
            ok,
            "clang rejected module {}: {}",
            index,
            String::from_utf8_lossy(&stderr)
        );
    }
}

// ---------------------------------------------------------------------------
// DB-0.1 5.2 checked i64 arithmetic (VM-07) and call depth (VM-08)
// ---------------------------------------------------------------------------

fn overflow_check(check_id: &str, instruction: &str, left: &str, right: &str) -> Value {
    obj(vec![
        ("check_id", s(check_id)),
        ("check_kind", s("overflow")),
        ("condition", s("exact i64 result in range")),
        (
            "program_point",
            obj(vec![
                ("function", s("f0")),
                ("block", s("b0")),
                ("instruction", s(instruction)),
            ]),
        ),
        (
            "inputs",
            arr(vec![
                obj(vec![("value", s(left)), ("role", s("operand"))]),
                obj(vec![("value", s(right)), ("role", s("operand"))]),
            ]),
        ),
        ("failure_behavior", s("trap")),
        ("mandatory", b(true)),
        ("policy_selected", b(false)),
        ("removable_under", Value::Null),
        (
            "evidence_ref",
            obj(vec![("artifact", s("test")), ("section", s("s"))]),
        ),
    ])
}

fn depth_check(check_id: &str, function: &str, block: &str) -> Value {
    obj(vec![
        ("check_id", s(check_id)),
        ("check_kind", s("resource_quota")),
        (
            "condition",
            s("call depth stays at or below 256 nested frames"),
        ),
        (
            "program_point",
            obj(vec![("function", s(function)), ("block", s(block))]),
        ),
        ("inputs", arr(vec![])),
        ("failure_behavior", s("trap")),
        ("mandatory", b(true)),
        ("policy_selected", b(false)),
        ("removable_under", Value::Null),
        (
            "evidence_ref",
            obj(vec![("artifact", s("test")), ("section", s("s"))]),
        ),
    ])
}

#[test]
fn test_overflow_check_lowers_to_sadd_with_overflow_and_trap_record() {
    let doc = DocBuilder::new("m")
        .check(overflow_check("rc.f0.b0.0", "v3", "v0", "v1"))
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![inst(
                    "binop",
                    "v3",
                    t_i64(),
                    vec![("op", s("add")), ("operands", arr(vec![s("v0"), s("v1")]))],
                )],
                ret("v3"),
            )],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)"));
    assert!(lowered
        .ir
        .contains("call { i64, i1 } @llvm.sadd.with.overflow.i64(i64 %v0, i64 %v1)"));
    assert!(lowered.ir.contains("extractvalue { i64, i1 }"));
    assert!(lowered.ir.contains("br i1 "));
    assert!(lowered.ir.contains("ovf.trap."));
    assert!(lowered.ir.contains("call void @themis_rt_panic("));
    let record = "themis.runtime_check.v1;check_id=rc.f0.b0.0;check_kind=overflow;failure_behavior=trap;program_point=f0.b0.v3;mandatory=1";
    assert_eq!(lowered.runtime_check_records, vec![record.to_string()]);
    let meta = parse_json(&lowered.module_meta);
    let checks = meta
        .get("runtime_checks")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0].get("check_id").and_then(Value::as_str),
        Some("rc.f0.b0.0")
    );
    assert_eq!(
        checks[0].get("record_sha256").and_then(Value::as_str),
        Some(themis_tir::sha256_hex(record.as_bytes()).as_str())
    );
}

#[test]
fn test_overflow_ssub_smul_intrinsics_synthesize_records() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    inst(
                        "binop",
                        "v2",
                        t_i64(),
                        vec![("op", s("sub")), ("operands", arr(vec![s("v0"), s("v1")]))],
                    ),
                    inst(
                        "binop",
                        "v3",
                        t_i64(),
                        vec![("op", s("mul")), ("operands", arr(vec![s("v2"), s("v1")]))],
                    ),
                ],
                ret("v3"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.ir.contains("@llvm.ssub.with.overflow.i64"));
    assert!(lowered.ir.contains("@llvm.smul.with.overflow.i64"));
    assert!(!lowered.ir.contains("@llvm.sadd.with.overflow.i64"));
    assert_eq!(lowered.runtime_check_records.len(), 2);
    for record in &lowered.runtime_check_records {
        assert!(record.contains("check_kind=overflow;failure_behavior=trap;"));
    }
    let meta = parse_json(&lowered.module_meta);
    assert_eq!(
        meta.get("runtime_checks")
            .and_then(Value::as_array)
            .map(|a| a.len()),
        Some(2)
    );
}

#[test]
fn test_depth_guard_emitted_at_call_site() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", 1),
                    inst(
                        "call",
                        "v1",
                        t_i64(),
                        vec![("callee", s("f1")), ("arguments", arr(vec![s("v0")]))],
                    ),
                ],
                ret("v1"),
            )],
            vec![],
        )
        .add_fn(
            "f1",
            "mod/f1",
            "helper",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered
        .ir
        .contains("@themis_rt_call_depth = internal global i64 0, align 8"));
    assert!(lowered
        .ir
        .contains("load i64, ptr @themis_rt_call_depth, align 8"));
    assert!(lowered.ir.contains("icmp sge i64 "));
    assert!(lowered.ir.contains(", 256\n"));
    assert!(lowered.ir.contains("depth.trap."));
    assert!(lowered.ir.contains("depth.ok."));
    assert!(lowered.ir.contains("sub i64 "));
    let meta = parse_json(&lowered.module_meta);
    let checks = meta
        .get("runtime_checks")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0].get("check_id").and_then(Value::as_str),
        Some("rc.f0.b0.0")
    );
    assert!(lowered.runtime_check_records[0].contains(
        "check_kind=resource_quota;failure_behavior=trap;program_point=f0.b0;mandatory=1"
    ));
    assert!(lowered.ir.contains("call void @themis_rt_panic("));
}

#[test]
fn test_explicit_depth_check_record_used_verbatim() {
    let doc = DocBuilder::new("m")
        .check(depth_check("rc.f0.b0.7", "f0", "b0"))
        .add_fn(
            "f0",
            "mod/f0",
            "main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", 1),
                    inst(
                        "call",
                        "v1",
                        t_i64(),
                        vec![("callee", s("f1")), ("arguments", arr(vec![s("v0")]))],
                    ),
                ],
                ret("v1"),
            )],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.7")]))],
        )
        .add_fn(
            "f1",
            "mod/f1",
            "helper",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![], ret("v0"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert_eq!(
        lowered.runtime_check_records,
        vec!["themis.runtime_check.v1;check_id=rc.f0.b0.7;check_kind=resource_quota;failure_behavior=trap;program_point=f0.b0;mandatory=1".to_string()]
    );
    let meta = parse_json(&lowered.module_meta);
    let checks = meta
        .get("runtime_checks")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0].get("check_id").and_then(Value::as_str),
        Some("rc.f0.b0.7")
    );
}

#[test]
fn test_i64_div_and_rem_stay_plain_without_overflow_records() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64(), t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    inst(
                        "binop",
                        "v2",
                        t_i64(),
                        vec![("op", s("div")), ("operands", arr(vec![s("v0"), s("v1")]))],
                    ),
                    inst(
                        "binop",
                        "v3",
                        t_i64(),
                        vec![("op", s("rem")), ("operands", arr(vec![s("v2"), s("v1")]))],
                    ),
                ],
                ret("v3"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.ir.contains("sdiv i64 %v0, %v1"));
    assert!(lowered.ir.contains("srem i64 %v2, %v1"));
    assert!(!lowered.ir.contains("with.overflow"));
    assert!(!lowered.ir.contains("themis_rt_panic"));
    assert!(lowered.runtime_check_records.is_empty());
}

#[test]
fn test_overflow_check_attached_to_non_binop_is_unsupported() {
    let check = overflow_check("rc.f0.b0.0", "v1", "v0", "v0");
    let doc = DocBuilder::new("m")
        .check(check)
        .add_fn(
            "f0",
            "mod/f0",
            "f",
            "public",
            vec![t_i64()],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v1", 1)], ret("v1"))],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .build();
    let error = lower_document(&doc).unwrap_err();
    assert_eq!(error.code, "LLVM-E-UNSUPPORTED");
    assert!(error.message.contains("overflow check is not attached"));
}

#[test]
fn test_simple_doc_has_no_overflow_or_depth_lowering() {
    let doc = simple_i64_doc();
    let lowered = lower_document(&doc).unwrap();
    assert!(!lowered.ir.contains("with.overflow"));
    assert!(!lowered.ir.contains("@themis_rt_call_depth"));
    assert!(!lowered.ir.contains("themis_rt_panic"));
    assert!(lowered.runtime_check_records.is_empty());
}

#[test]
fn test_module_meta_carries_overflow_and_depth_records() {
    let doc = DocBuilder::new("m")
        .add_fn(
            "f0",
            "mod/f0",
            "main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", 9223372036854775807),
                    const_i64("v1", 1),
                    inst(
                        "binop",
                        "v2",
                        t_i64(),
                        vec![("op", s("add")), ("operands", arr(vec![s("v0"), s("v1")]))],
                    ),
                ],
                ret("v2"),
            )],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    let meta = parse_json(&lowered.module_meta);
    let checks = meta
        .get("runtime_checks")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(checks.len(), 1);
    let record = &lowered.runtime_check_records[0];
    assert!(record.contains(";check_kind=overflow;"));
    assert!(record.contains(";failure_behavior=trap;"));
    assert_eq!(
        checks[0].get("record_len").and_then(Value::as_i64),
        Some(record.len() as i64)
    );
    assert_eq!(
        checks[0].get("record_sha256").and_then(Value::as_str),
        Some(themis_tir::sha256_hex(record.as_bytes()).as_str())
    );
    assert!(lowered.ir.contains("llvm.sadd.with.overflow.i64"));
}

fn ir_at_tokens(ir: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = ir;
    while let Some(idx) = rest.find('@') {
        rest = &rest[idx + 1..];
        if let Some(quoted) = rest.strip_prefix('"') {
            let end = quoted.find('"').unwrap_or(quoted.len());
            out.push(quoted[..end].to_string());
            rest = &quoted[(end + 1).min(quoted.len())..];
            continue;
        }
        let end = rest
            .find(|c: char| {
                !(c.is_ascii_alphanumeric()
                    || c == '_'
                    || c == '.'
                    || c == '/'
                    || c == '#'
                    || c == '$'
                    || c == '-')
            })
            .unwrap_or(rest.len());
        out.push(rest[..end].to_string());
        rest = &rest[end..];
    }
    out
}

fn is_plain_symbol(name: &str) -> bool {
    let mut bytes = name.bytes();
    matches!(bytes.next(), Some(b) if b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[test]
fn escaping_rule_abi_3_3_examples() {
    for (input, expected) in [
        ("pkg.c1", "pkg_x2ec1"),
        ("run_one", "run_x5fone"),
        ("pkg.c1/fn#2", "pkg_x2ec1_x2ffn_x232"),
        ("m.themis.fixture.hello", "m_x2ethemis_x2efixture_x2ehello"),
    ] {
        assert_eq!(
            crate::metadata::escape_segment(input).unwrap(),
            expected,
            "esc({:?})",
            input
        );
    }
    let fn_value = |id: &str, symbol_id: &str, display_name: &str, visibility: &str| {
        obj(vec![
            ("id", s(id)),
            ("symbol_id", s(symbol_id)),
            ("display_name", s(display_name)),
            ("visibility", s(visibility)),
        ])
    };
    let export_fn_value = |export_name: &str, symbol_id: &str| {
        obj(vec![
            ("kind", s("fn")),
            ("export_name", s(export_name)),
            ("symbol_id", s(symbol_id)),
        ])
    };
    let module = obj(vec![
        ("module_id", s("pkg.c1")),
        (
            "export_table",
            obj(vec![(
                "exports",
                arr(vec![
                    export_fn_value("main", "s0"),
                    export_fn_value("run_one", "s1"),
                ]),
            )]),
        ),
        (
            "functions",
            arr(vec![
                fn_value("f0", "s0", "main", "public"),
                fn_value("f1", "s1", "run_one", "public"),
                fn_value("f2", "pkg.c1/fn#2", "priv", "private"),
            ]),
        ),
    ]);
    let symbols = crate::metadata::function_symbols(&module).unwrap();
    assert_eq!(
        symbols.get("f0").map(String::as_str),
        Some("themis_pkg_x2ec1__main")
    );
    assert_eq!(
        symbols.get("f1").map(String::as_str),
        Some("themis_pkg_x2ec1__run_x5fone")
    );
    assert_eq!(
        symbols.get("f2").map(String::as_str),
        Some("themis_fn_pkg_x2ec1__pkg_x2ec1_x2ffn_x232")
    );
    assert_eq!(
        crate::metadata::dispatch_slot_symbol("pkg.c1", "run").unwrap(),
        "themis_slot_pkg_x2ec1__run"
    );
    assert_eq!(
        crate::metadata::runtime_check_symbol("pkg.c1", 3).unwrap(),
        "themis_rc_pkg_x2ec1__3"
    );
    assert_eq!(
        crate::metadata::provenance_symbol("pkg.c1").unwrap(),
        "themis_pv_pkg_x2ec1"
    );
    assert_eq!(
        crate::metadata::module_meta_symbol("pkg.c1").unwrap(),
        "themis_meta_pkg_x2ec1"
    );
    let main_module = obj(vec![
        ("module_id", s("m.themis.fixture.hello")),
        (
            "export_table",
            obj(vec![(
                "exports",
                arr(vec![export_fn_value("themis_main", "s0")]),
            )]),
        ),
        (
            "functions",
            arr(vec![fn_value("f0", "s0", "themis_main", "public")]),
        ),
    ]);
    let main_symbols = crate::metadata::function_symbols(&main_module).unwrap();
    assert_eq!(
        main_symbols.get("f0").map(String::as_str),
        Some("themis_main")
    );
}

#[test]
fn empty_segment_rejected() {
    assert_eq!(
        crate::metadata::escape_segment("").unwrap_err().code,
        "LLVM-E-ABI"
    );
    let empty_module = obj(vec![
        ("module_id", s("")),
        ("export_table", obj(vec![("exports", arr(vec![]))])),
        (
            "functions",
            arr(vec![obj(vec![
                ("id", s("f0")),
                ("symbol_id", s("s0")),
                ("display_name", s("f")),
                ("visibility", s("private")),
            ])]),
        ),
    ]);
    assert_eq!(
        crate::metadata::validate_abi_names(&empty_module)
            .unwrap_err()
            .code,
        "LLVM-E-ABI"
    );
    assert_eq!(
        crate::metadata::function_symbols(&empty_module)
            .unwrap_err()
            .code,
        "LLVM-E-ABI"
    );
    let empty_symbol = obj(vec![
        ("module_id", s("m")),
        ("export_table", obj(vec![("exports", arr(vec![]))])),
        (
            "functions",
            arr(vec![obj(vec![
                ("id", s("f0")),
                ("symbol_id", s("")),
                ("display_name", s("f")),
                ("visibility", s("private")),
            ])]),
        ),
    ]);
    assert_eq!(
        crate::metadata::function_symbols(&empty_symbol)
            .unwrap_err()
            .code,
        "LLVM-E-ABI"
    );
}

#[test]
fn pkg_c1_document_emits_only_plain_symbols() {
    let doc = DocBuilder::new("pkg.c1")
        .export(export_fn("main", "pkg.c1/fn#0", vec![], t_i64()))
        .add_fn(
            "f0",
            "pkg.c1/fn#0",
            "main",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v0", 0)], ret("v0"))],
            vec![],
        )
        .add_fn(
            "f1",
            "pkg.c1/fn#2",
            "priv",
            "private",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v1", 1)], ret("v1"))],
            vec![],
        )
        .build();
    let lowered = lower_document(&doc).unwrap();
    assert!(lowered.ir.contains("@themis_pkg_x2ec1__main"));
    assert!(lowered
        .ir
        .contains("@themis_fn_pkg_x2ec1__pkg_x2ec1_x2ffn_x232"));
    for token in ir_at_tokens(&lowered.ir) {
        assert!(
            !token.contains('.') && !token.contains('/') && !token.contains('#'),
            "bad symbol token @{}",
            token
        );
    }
    let meta = parse_json(&lowered.module_meta);
    let mut checked = 0usize;
    let exports = meta
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
        .unwrap();
    for export in exports {
        let native = export.get("native_symbol").and_then(Value::as_str).unwrap();
        if !native.is_empty() {
            assert!(is_plain_symbol(native), "bad native_symbol {:?}", native);
            checked += 1;
        }
    }
    for binding in meta
        .get("symbol_bindings")
        .and_then(Value::as_array)
        .unwrap()
    {
        let native = binding
            .get("native_symbol")
            .and_then(Value::as_str)
            .unwrap();
        assert!(is_plain_symbol(native), "bad native_symbol {:?}", native);
        checked += 1;
    }
    for slot in meta
        .get("dispatch_slots")
        .and_then(Value::as_array)
        .unwrap()
    {
        for key in ["slot_symbol", "target_symbol"] {
            let symbol = slot.get(key).and_then(Value::as_str).unwrap();
            assert!(is_plain_symbol(symbol), "bad {} {:?}", key, symbol);
            checked += 1;
        }
    }
    let provenance = meta
        .get("provenance_symbol")
        .and_then(Value::as_str)
        .unwrap();
    assert!(
        is_plain_symbol(provenance),
        "bad provenance_symbol {:?}",
        provenance
    );
    checked += 1;
    assert!(checked >= 5);
}

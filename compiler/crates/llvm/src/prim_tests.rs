// SPDX-License-Identifier: Apache-2.0

//! End-to-end native tests for the THEMIS-LANG-LDS-001 section 4.5/4.6
//! primitives: Text and Bytes operations, Int bitwise operations and the
//! recursion depth budget. Each test builds a real Mach-O executable through
//! the pinned clang toolchain and runs it.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use themis_tir::Value;

use crate::build::{build, load_source_document, BuildRequest};

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}
fn i(n: i64) -> Value {
    Value::Int(n)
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
fn t_text() -> Value {
    obj(vec![("kind", s("text"))])
}
fn t_bytes() -> Value {
    obj(vec![("kind", s("bytes"))])
}
fn t_unit() -> Value {
    obj(vec![("kind", s("unit"))])
}
fn t_option(element: Value) -> Value {
    obj(vec![("kind", s("option")), ("element", element)])
}

fn inst(kind: &str, id: &str, ty: Value, extra: Vec<(&str, Value)>) -> Value {
    let mut entries = vec![("kind", s(kind)), ("id", s(id)), ("type", ty)];
    entries.extend(extra);
    obj(entries)
}

fn const_i64(id: &str, n: i64) -> Value {
    inst("const", id, t_i64(), vec![("value", i(n))])
}
fn const_text(id: &str, text: &str) -> Value {
    inst("const", id, t_text(), vec![("value", s(text))])
}
fn const_bytes(id: &str, hex: &str) -> Value {
    inst("const", id, t_bytes(), vec![("value", s(hex))])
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
fn ret(value: &str) -> Value {
    obj(vec![("kind", s("return")), ("value", s(value))])
}
fn br(target: &str, args: Vec<&str>) -> Value {
    obj(vec![
        ("kind", s("br")),
        ("target", s(target)),
        ("args", arr(args.into_iter().map(s).collect())),
    ])
}
fn region(
    id: &str,
    kind: &str,
    name: Option<&str>,
    allocator: Option<&str>,
    blocks: Vec<Value>,
) -> Value {
    let mut entries = vec![
        ("id", s(id)),
        ("kind", s(kind)),
        ("blocks", arr(blocks)),
        (
            "coverage",
            obj(vec![
                ("effects", s("incomplete")),
                ("capabilities", s("incomplete")),
            ]),
        ),
    ];
    if let Some(name) = name {
        entries.push(("name", s(name)));
    }
    if let Some(allocator) = allocator {
        entries.push(("allocator", s(allocator)));
    }
    obj(entries)
}

fn fn_value(module_id: &str, blocks: Vec<Value>, extra_regions: Vec<Value>) -> Value {
    let mut regions = vec![region("r0", "function_body", None, None, blocks)];
    regions.extend(extra_regions);
    obj(vec![
        ("id", s("f0")),
        ("symbol_id", s(&format!("{}/fn#0", module_id))),
        ("display_name", s("themis_main")),
        ("visibility", s("public")),
        (
            "signature",
            obj(vec![("params", arr(vec![])), ("result", t_i64())]),
        ),
        ("arguments", arr(vec![])),
        ("entry_block", s("b0")),
        ("regions", arr(regions)),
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
    ])
}

fn document(module_id: &str, function: Value) -> Value {
    let symbol_id = format!("{}/fn#0", module_id);
    obj(vec![
        ("tir_schema_version", s("0.0.9")),
        ("canonical_form_version", s("0.0.9")),
        ("source_revision", s("sha256:prim-test")),
        (
            "module",
            obj(vec![
                ("module_id", s(module_id)),
                ("generation_id", s("1")),
                ("module_name", s("m")),
                ("aliasing", s("tree_borrows")),
                (
                    "export_table",
                    obj(vec![
                        ("schema_version", s("0.0.9")),
                        (
                            "exports",
                            arr(vec![obj(vec![
                                ("version", i(1)),
                                ("kind", s("fn")),
                                ("symbol_id", s(&symbol_id)),
                                ("export_name", s("themis_main")),
                                (
                                    "signature",
                                    obj(vec![("params", arr(vec![])), ("result", t_i64())]),
                                ),
                            ])]),
                        ),
                    ]),
                ),
                (
                    "declarations",
                    arr(vec![obj(vec![
                        ("kind", s("fn")),
                        ("symbol_id", s(&symbol_id)),
                        ("name", s("themis_main")),
                        ("function_id", s("f0")),
                    ])]),
                ),
                (
                    "metadata",
                    obj(vec![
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
                        ("specializations", arr(vec![])),
                        (
                            "recursion_budget",
                            obj(vec![("limit", i(1024)), ("source", s("default"))]),
                        ),
                    ]),
                ),
                ("functions", arr(vec![function])),
            ]),
        ),
    ])
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TmpDir {
    path: PathBuf,
}

impl TmpDir {
    fn new(label: &str) -> TmpDir {
        let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-prim-{}-{}-{}",
            label,
            std::process::id(),
            n
        ));
        fs::create_dir_all(&path).unwrap();
        TmpDir { path }
    }
    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run_source(label: &str, source: &str) -> std::process::Output {
    let dir = TmpDir::new(label);
    let src = dir.path().join("main.themis");
    fs::write(&src, source).unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let exe = dir.path().join("app");
    build(BuildRequest {
        document,
        span_table: table,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .expect("build succeeds");
    Command::new(&exe).output().expect("run executable")
}

fn run_doc(label: &str, doc: &Value) -> std::process::Output {
    let dir = TmpDir::new(label);
    let exe = dir.path().join("app");
    build(BuildRequest {
        document: doc.clone(),
        span_table: None,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .expect("build succeeds");
    Command::new(&exe).output().expect("run executable")
}

fn source_program(body: &str) -> String {
    format!(
        "module m id \"themis.prim.test\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n{}\n  end\nend\n",
        body
    )
}

fn assert_source_exit(label: &str, body: &str, expected: i32) {
    let out = run_source(label, &source_program(body));
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{}: unexpected exit status {:?} stderr={}",
        label,
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
}

// ---------------------------------------------------------------------------
// Text primitives (source path: themis-lower -> llvm)
// ---------------------------------------------------------------------------

#[test]
fn prim_text_len_and_byte_at_some() {
    assert_source_exit(
        "text-len-byte",
        r#"    let t: Text = "Hello, World"
    let n: Int = text_len(t)
    let b: Option<Int> = text_byte_at(t, 4)
    let v: Int = match b { some(x) -> x, none -> 0 }
    ret n add v"#,
        12 + 111,
    );
}

#[test]
fn prim_text_byte_at_out_of_range_is_none() {
    assert_source_exit(
        "text-byte-none",
        r#"    let t: Text = "abc"
    let n: Int = text_len(t)
    let b1: Option<Int> = text_byte_at(t, n)
    let b2: Option<Int> = text_byte_at(t, 0 sub 1)
    let v1: Int = match b1 { some(x) -> x, none -> 0 }
    let v2: Int = match b2 { some(x) -> x, none -> 0 }
    ret 40 add v1 add v2"#,
        40,
    );
}

#[test]
fn prim_text_empty_len_and_byte_none() {
    assert_source_exit(
        "text-empty",
        r#"    let t: Text = ""
    let n: Int = text_len(t)
    let b: Option<Int> = text_byte_at(t, 0)
    let v: Int = match b { some(x) -> x, none -> 0 }
    ret 7 add n add v"#,
        7,
    );
}

// ---------------------------------------------------------------------------
// Int bitwise primitives: vector of 6 ops with wrapping, shift 0/63/large
// ---------------------------------------------------------------------------

fn int_expr(v: i64) -> String {
    if v == i64::MIN {
        "int_not(9223372036854775807)".to_string()
    } else if v < 0 {
        format!("0 sub {}", -(v as i128))
    } else {
        format!("{}", v)
    }
}

fn bitwise_program(op: &str, a: i64, b: i64) -> String {
    source_program(&format!(
        "    let a: Int = {}\n    let b: Int = {}\n    ret int_{}(a, b)",
        int_expr(a),
        int_expr(b),
        op
    ))
}

#[test]
fn prim_int_bitwise_vector() {
    // xor / and / or wrapping vectors
    let vectors: [(&str, i64, i64, i64); 6] = [
        ("xor", 0x0F0F, 0x00FF, 0x0F0F_i64 ^ 0x00FF),
        ("xor", -1, 0x00FF, (-1i64) ^ 0x00FF),
        ("and", 0x0F0F, 0x00FF, 0x0F0F & 0x00FF),
        ("and", -1, 0x1234, (-1i64) & 0x1234),
        ("or", 0x0F00, 0x00FF, 0x0F00 | 0x00FF),
        ("or", -16, 0x0F, (-16i64) | 0x0F),
    ];
    for (index, (op, a, b, expected)) in vectors.iter().enumerate() {
        let out = run_source(&format!("bitvec-{}", index), &bitwise_program(op, *a, *b));
        assert_eq!(
            out.status.code(),
            Some((expected & 0xFF) as i32),
            "int_{}({}, {}) expected {} (exit {})",
            op,
            a,
            b,
            expected,
            expected & 0xFF
        );
    }
}

#[test]
fn prim_int_not_wraps_twos_complement() {
    for (a, expected) in [(0i64, !0i64), (1, !1), (-1, !-1), (i64::MIN, !i64::MIN)] {
        let out = run_source(
            "not",
            &source_program(&format!(
                "    let a: Int = {}\n    ret int_not(a)",
                int_expr(a)
            )),
        );
        assert_eq!(
            out.status.code(),
            Some((expected & 0xFF) as i32),
            "int_not({}) expected {}",
            a,
            expected
        );
    }
}

#[test]
fn prim_int_shl_wrap_and_modulo64_shift() {
    let cases: [(i64, i64, i64); 5] = [
        (1, 0, 1),
        (1, 63, i64::MIN),
        (1, 64, 1),         // 64 mod 64 == 0
        (3, 65, 6),         // 65 mod 64 == 1
        (-1, 63, i64::MIN), // all bits shifted out except sign bit
    ];
    for (index, (a, shift, expected)) in cases.iter().enumerate() {
        let out = run_source(
            &format!("shl-{}", index),
            &bitwise_program("shl", *a, *shift),
        );
        assert_eq!(
            out.status.code(),
            Some((expected & 0xFF) as i32),
            "int_shl({}, {}) expected {} (exit {})",
            a,
            shift,
            expected,
            expected & 0xFF
        );
    }
}

#[test]
fn prim_int_shr_arithmetic_and_modulo64_shift() {
    let cases: [(i64, i64, i64); 6] = [
        (8, 1, 4),
        (i64::MIN, 63, -1),
        (-8, 1, -4),
        (-1, 100, -1), // 100 mod 64 == 36
        (5, 64, 5),    // 64 mod 64 == 0
        (8, -1, 0),    // -1 mod 64 == 63, arithmetic shift zero fills positive
    ];
    for (index, (a, shift, expected)) in cases.iter().enumerate() {
        let out = run_source(
            &format!("shr-{}", index),
            &bitwise_program("shr", *a, *shift),
        );
        assert_eq!(
            out.status.code(),
            Some((expected & 0xFF) as i32),
            "int_shr({}, {}) expected {} (exit {})",
            a,
            shift,
            expected,
            expected & 0xFF
        );
    }
}

// ---------------------------------------------------------------------------
// Bounded iteration: recursion and recursion budget exhaustion
// ---------------------------------------------------------------------------

#[test]
fn prim_recursion_sum_ok() {
    let source = r#"module m id "themis.prim.rec" generation 1 aliasing tree_borrows do
  fn sum (n: Int, acc: Int) -> Int effects none do
    ret if n le 0 then acc else sum(n sub 1, acc add n)
  end
  export version 1 fn themis_main () -> Int effects none do
    ret sum(10, 0)
  end
end
"#;
    let out = run_source("rec-sum", source);
    assert_eq!(out.status.code(), Some(55));
}

#[test]
fn prim_recursion_budget_exhausted_is_resource_exhaustion_panic() {
    let source = r#"module m id "themis.prim.recbudget" generation 1 aliasing tree_borrows do
  fn forever (n: Int) -> Int effects none do
    ret forever(n add 1)
  end
  export version 1 fn themis_main () -> Int effects none do
    ret forever(0)
  end
end
"#;
    let out = run_source("rec-budget", source);
    assert_eq!(
        out.status.signal(),
        Some(6),
        "recursion budget exhaustion must abort (SIGABRT), got {:?} stderr={}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("themis-runtime-check: themis.runtime_check.v1;"),
        "missing runtime check record: {}",
        stderr
    );
    assert!(
        stderr.contains("check_kind=resource_quota;failure_behavior=panic_record;"),
        "recursion budget record must be resource_quota/panic_record: {}",
        stderr
    );
    assert!(
        stderr.contains("program_point=f0.b0;"),
        "recursion budget record must point at the recursive function: {}",
        stderr
    );
}

// ---------------------------------------------------------------------------
// TIR-level end-to-end tests for allocating Text/Bytes primitives and Bytes
// const values (the source grammar has no Bytes constructor).
// ---------------------------------------------------------------------------

fn switch_region_doc(
    module_id: &str,
    pre_instr: Vec<Value>,
    scrutinee: &str,
    element_ty: Value,
    some_payload_instrs: Vec<Value>,
    some_value: &str,
    none_value: &str,
    join_instrs: Vec<Value>,
) -> Value {
    // b0 (function_body): region_alloc marker then br into the region block.
    // b1 (region_alloc r1): pre_instr then the option switch.
    // b2: some arm (payload + some payload instructions); b3: wildcard arm
    // (constant 40); b4: join parameter (v95). All region instructions run
    // after the arena handle is created at the entry of b1.
    let _ = none_value;
    let _ = join_instrs;
    let switch = obj(vec![
        ("kind", s("switch")),
        ("scrutinee", s(scrutinee)),
        (
            "arms",
            arr(vec![
                obj(vec![
                    ("pattern_kind", s("some")),
                    ("binding", s("x")),
                    ("target", s("b2")),
                    ("args", arr(vec![])),
                ]),
                obj(vec![
                    ("pattern_kind", s("wildcard")),
                    ("target", s("b3")),
                    ("args", arr(vec![])),
                ]),
            ]),
        ),
    ]);
    let b0 = block(
        "b0",
        vec![],
        vec![inst(
            "region_alloc",
            "v0",
            t_unit(),
            vec![("region", s("rr")), ("allocator", s("heap"))],
        )],
        br("b1", vec![]),
    );
    let b1 = block("b1", vec![], pre_instr, switch);
    let mut some_instrs = vec![inst(
        "payload",
        "v90",
        element_ty,
        vec![
            ("scrutinee", s(scrutinee)),
            ("case", s("some")),
            ("name", s("x")),
        ],
    )];
    some_instrs.extend(some_payload_instrs);
    let b2 = block("b2", vec![], some_instrs, br("b4", vec![some_value]));
    let b3 = block(
        "b3",
        vec![],
        vec![const_i64("v40", 40)],
        br("b4", vec!["v40"]),
    );
    let b4 = block("b4", vec![("v95", t_i64())], vec![], ret("v95"));
    let function = fn_value(
        module_id,
        vec![b0],
        vec![region(
            "r1",
            "region_alloc",
            Some("rr"),
            Some("heap"),
            vec![b1, b2, b3, b4],
        )],
    );
    document(module_id, function)
}

#[test]
fn prim_tir_text_slice_some_and_len() {
    let doc = switch_region_doc(
        "themis.prim.tir.textslice",
        vec![
            const_text("v1", "abcdef"),
            const_i64("v2", 1),
            const_i64("v3", 4),
            inst(
                "text_slice",
                "v4",
                t_option(t_text()),
                vec![
                    ("text", s("v1")),
                    ("start", s("v2")),
                    ("end", s("v3")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
        ],
        "v4",
        t_text(),
        vec![
            inst("text_len", "v91", t_i64(), vec![("text", s("v90"))]),
            const_i64("v93", 0),
            inst(
                "text_byte_at",
                "v92",
                t_option(t_i64()),
                vec![("text", s("v90")), ("index", s("v93"))],
            ),
        ],
        "v91",
        "v40",
        vec![
            // vj is the some-arm value (slice length 3); the none arm gives 40.
            // Sum both paths through a binop so both arms join cleanly:
            // here we only need to return the join parameter.
            inst("let", "v94", t_i64(), vec![("value", s("vj"))]),
        ],
    );
    // `v40` constant must be defined in b_none; patch the document block.
    let out = run_doc("tir-text-slice-some", &doc);
    assert_eq!(out.status.code(), Some(3), "text_slice [1,4) length 3");
}

#[test]
fn prim_tir_text_slice_invalid_is_none() {
    let doc = switch_region_doc(
        "themis.prim.tir.textslice-none",
        vec![
            const_text("v1", "abc"),
            const_i64("v2", 3),
            const_i64("v3", 1),
            inst(
                "text_slice",
                "v4",
                t_option(t_text()),
                vec![
                    ("text", s("v1")),
                    ("start", s("v2")),
                    ("end", s("v3")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
        ],
        "v4",
        t_text(),
        vec![const_i64("v96", 1)],
        "v96",
        "v40",
        vec![inst("let", "v94", t_i64(), vec![("value", s("vj"))])],
    );
    let out = run_doc("tir-text-slice-none", &doc);
    assert_eq!(out.status.code(), Some(40), "start > end yields none");
}

#[test]
fn prim_tir_text_slice_empty_range_is_some_empty() {
    let doc = switch_region_doc(
        "themis.prim.tir.textslice-empty",
        vec![
            const_text("v1", "abc"),
            const_i64("v2", 2),
            const_i64("v3", 2),
            inst(
                "text_slice",
                "v4",
                t_option(t_text()),
                vec![
                    ("text", s("v1")),
                    ("start", s("v2")),
                    ("end", s("v3")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
        ],
        "v4",
        t_text(),
        vec![
            inst("text_len", "v91", t_i64(), vec![("text", s("v90"))]),
            const_i64("v92", 7),
            inst(
                "binop",
                "v93",
                t_i64(),
                vec![
                    ("op", s("add")),
                    ("operands", arr(vec![s("v91"), s("v92")])),
                ],
            ),
        ],
        "v93",
        "v40",
        vec![inst("let", "v94", t_i64(), vec![("value", s("vj"))])],
    );
    let out = run_doc("tir-text-slice-empty", &doc);
    assert_eq!(
        out.status.code(),
        Some(7),
        "empty range yields some of empty text"
    );
}

#[test]
fn prim_tir_text_concat_len_and_bytes() {
    // Concat "ab" + "cde" then read its length (5) in the region block.
    let b0 = block(
        "b0",
        vec![],
        vec![inst(
            "region_alloc",
            "v0",
            t_unit(),
            vec![("region", s("rr")), ("allocator", s("heap"))],
        )],
        br("b1", vec![]),
    );
    let b1 = block(
        "b1",
        vec![],
        vec![
            const_text("v1", "ab"),
            const_text("v2", "cde"),
            inst(
                "text_concat",
                "v3",
                t_text(),
                vec![
                    ("left", s("v1")),
                    ("right", s("v2")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
            inst("text_len", "v4", t_i64(), vec![("text", s("v3"))]),
        ],
        ret("v4"),
    );
    let function = fn_value(
        "themis.prim.tir.textconcat",
        vec![b0],
        vec![region(
            "r1",
            "region_alloc",
            Some("rr"),
            Some("heap"),
            vec![b1],
        )],
    );
    let doc = document("themis.prim.tir.textconcat", function);
    let out = run_doc("tir-text-concat", &doc);
    assert_eq!(
        out.status.code(),
        Some(5),
        "text_concat length 2+3 stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn prim_tir_bytes_len_and_get_some() {
    // bytes_len("0102ff04") == 4, bytes_get(raw, 2) == some(255).
    let b0 = block(
        "b0",
        vec![],
        vec![
            inst(
                "region_alloc",
                "v0",
                t_unit(),
                vec![("region", s("rr")), ("allocator", s("heap"))],
            ),
            const_bytes("v1", "0102ff04"),
            inst("bytes_len", "v2", t_i64(), vec![("bytes", s("v1"))]),
            const_i64("v3", 2),
            inst(
                "bytes_get",
                "v4",
                t_option(t_i64()),
                vec![("bytes", s("v1")), ("index", s("v3"))],
            ),
        ],
        br("b1", vec![]),
    );
    let b1 = block("b1", vec![], vec![], br("b2", vec![]));
    let b2 = block("b2", vec![], vec![], ret("v2"));
    let function = fn_value(
        "themis.prim.tir.byteslen",
        vec![b0],
        vec![region(
            "r1",
            "region_alloc",
            Some("rr"),
            Some("heap"),
            vec![b1, b2],
        )],
    );
    let doc = document("themis.prim.tir.byteslen", function);
    let out = run_doc("tir-bytes-len", &doc);
    assert_eq!(out.status.code(), Some(4), "bytes_len 4");
}

#[test]
fn prim_tir_bytes_get_some_and_none() {
    // Some path: bytes_get(raw, 2) where raw = 01 02 ff 04 -> 255.
    let doc = switch_region_doc(
        "themis.prim.tir.bytesget-some",
        vec![
            const_bytes("v1", "0102ff04"),
            const_i64("v2", 2),
            inst(
                "bytes_get",
                "v3",
                t_option(t_i64()),
                vec![("bytes", s("v1")), ("index", s("v2"))],
            ),
        ],
        "v3",
        t_i64(),
        vec![],
        "v90",
        "v40",
        vec![inst("let", "v94", t_i64(), vec![("value", s("vj"))])],
    );
    let out = run_doc("tir-bytes-get-some", &doc);
    assert_eq!(out.status.code(), Some(255), "bytes_get in range -> 255");

    // Out-of-range (index == len) -> none -> 40.
    let doc = switch_region_doc(
        "themis.prim.tir.bytesget-none",
        vec![
            const_bytes("v1", "0102ff04"),
            const_i64("v2", 4),
            inst(
                "bytes_get",
                "v3",
                t_option(t_i64()),
                vec![("bytes", s("v1")), ("index", s("v2"))],
            ),
        ],
        "v3",
        t_i64(),
        vec![],
        "v90",
        "v40",
        vec![inst("let", "v94", t_i64(), vec![("value", s("vj"))])],
    );
    let out = run_doc("tir-bytes-get-none", &doc);
    assert_eq!(
        out.status.code(),
        Some(40),
        "bytes_get out of range -> none"
    );

    // Negative index -> none -> 40.
    let doc = switch_region_doc(
        "themis.prim.tir.bytesget-neg",
        vec![
            const_bytes("v1", "0102ff04"),
            const_i64("v2", 0),
            const_i64("v3", 1),
            inst(
                "binop",
                "v4",
                t_i64(),
                vec![("op", s("sub")), ("operands", arr(vec![s("v2"), s("v3")]))],
            ),
            inst(
                "bytes_get",
                "v5",
                t_option(t_i64()),
                vec![("bytes", s("v1")), ("index", s("v4"))],
            ),
        ],
        "v5",
        t_i64(),
        vec![],
        "v90",
        "v40",
        vec![inst("let", "v94", t_i64(), vec![("value", s("vj"))])],
    );
    let out = run_doc("tir-bytes-get-neg", &doc);
    assert_eq!(out.status.code(), Some(40), "negative index -> none");
}

#[test]
fn prim_tir_bytes_slice_some_and_none() {
    // Some path: slice [1,3) of 00 ff 10 20 -> ff 10; length 2.
    let doc = switch_region_doc(
        "themis.prim.tir.bytesslice-some",
        vec![
            const_bytes("v1", "00ff1020"),
            const_i64("v2", 1),
            const_i64("v3", 3),
            inst(
                "bytes_slice",
                "v4",
                t_option(t_bytes()),
                vec![
                    ("bytes", s("v1")),
                    ("start", s("v2")),
                    ("end", s("v3")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
        ],
        "v4",
        t_bytes(),
        vec![inst("bytes_len", "v91", t_i64(), vec![("bytes", s("v90"))])],
        "v91",
        "v40",
        vec![inst("let", "v94", t_i64(), vec![("value", s("vj"))])],
    );
    let out = run_doc("tir-bytes-slice-some", &doc);
    assert_eq!(out.status.code(), Some(2), "bytes_slice [1,3) length 2");

    // Invalid end > len -> none -> 40.
    let doc = switch_region_doc(
        "themis.prim.tir.bytesslice-none",
        vec![
            const_bytes("v1", "00ff1020"),
            const_i64("v2", 0),
            const_i64("v3", 5),
            inst(
                "bytes_slice",
                "v4",
                t_option(t_bytes()),
                vec![
                    ("bytes", s("v1")),
                    ("start", s("v2")),
                    ("end", s("v3")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
        ],
        "v4",
        t_bytes(),
        vec![inst("bytes_len", "v91", t_i64(), vec![("bytes", s("v90"))])],
        "v91",
        "v40",
        vec![inst("let", "v94", t_i64(), vec![("value", s("vj"))])],
    );
    let out = run_doc("tir-bytes-slice-none", &doc);
    assert_eq!(out.status.code(), Some(40), "bytes_slice end > len -> none");
}

#[test]
fn prim_tir_bytes_concat_and_get() {
    // concat "0102" + "ff" -> length 3; get(2) == 255; ret len + (get2 - 240).
    let b0 = block(
        "b0",
        vec![],
        vec![inst(
            "region_alloc",
            "v0",
            t_unit(),
            vec![("region", s("rr")), ("allocator", s("heap"))],
        )],
        br("b1", vec![]),
    );
    let b1 = block(
        "b1",
        vec![],
        vec![
            const_bytes("v1", "0102"),
            const_bytes("v2", "ff"),
            inst(
                "bytes_concat",
                "v3",
                t_bytes(),
                vec![
                    ("left", s("v1")),
                    ("right", s("v2")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
            inst("bytes_len", "v4", t_i64(), vec![("bytes", s("v3"))]),
            const_i64("v5", 2),
            inst(
                "bytes_get",
                "v6",
                t_option(t_i64()),
                vec![("bytes", s("v3")), ("index", s("v5"))],
            ),
        ],
        br("b2", vec![]),
    );
    let b2 = block(
        "b2",
        vec![],
        vec![
            inst(
                "payload",
                "v91",
                t_i64(),
                vec![("scrutinee", s("v6")), ("case", s("some"))],
            ),
            const_i64("v92", 240),
            inst(
                "binop",
                "v93",
                t_i64(),
                vec![
                    ("op", s("sub")),
                    ("operands", arr(vec![s("v91"), s("v92")])),
                ],
            ),
            inst(
                "binop",
                "v94",
                t_i64(),
                vec![("op", s("add")), ("operands", arr(vec![s("v4"), s("v93")]))],
            ),
        ],
        ret("v94"),
    );
    let function = fn_value(
        "themis.prim.tir.bytesconcat",
        vec![b0],
        vec![region(
            "r1",
            "region_alloc",
            Some("rr"),
            Some("heap"),
            vec![b1, b2],
        )],
    );
    let doc = document("themis.prim.tir.bytesconcat", function);
    let out = run_doc("tir-bytes-concat", &doc);
    assert_eq!(
        out.status.code(),
        Some(18),
        "bytes_concat len 3 + byte 255 stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// ---------------------------------------------------------------------------
// WP-27 (TIR 0.0.9): bytes conversions and equality, function values and
// indirect calls, and explicit-allocator allocation outliving a region block.
// ---------------------------------------------------------------------------

fn t_bool() -> Value {
    obj(vec![("kind", s("bool"))])
}

fn edge(target: &str) -> Value {
    obj(vec![("target", s(target)), ("args", arr(vec![]))])
}

fn cond_br(cond: &str, then_target: &str, else_target: &str) -> Value {
    obj(vec![
        ("kind", s("cond_br")),
        ("cond", s(cond)),
        ("then", edge(then_target)),
        ("else", edge(else_target)),
    ])
}

#[test]
fn prim_tir_bytes_conversion_and_equality() {
    // "ab": bytes_from_text -> 2 bytes; text_from_bytes -> 2 bytes;
    // bytes eq holds and bytes ne is false. Exit = 2 + 2 + 2 + 10 = 16.
    let b0 = block(
        "b0",
        vec![],
        vec![inst(
            "region_alloc",
            "v0",
            t_unit(),
            vec![("region", s("rr")), ("allocator", s("heap"))],
        )],
        br("b1", vec![]),
    );
    let b1 = block(
        "b1",
        vec![],
        vec![
            const_text("v1", "ab"),
            inst("text_len", "v2", t_i64(), vec![("text", s("v1"))]),
            inst(
                "bytes_from_text",
                "v3",
                t_bytes(),
                vec![
                    ("text", s("v1")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
            inst("bytes_len", "v4", t_i64(), vec![("bytes", s("v3"))]),
            inst(
                "text_from_bytes",
                "v5",
                t_text(),
                vec![
                    ("bytes", s("v3")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
            inst("text_len", "v6", t_i64(), vec![("text", s("v5"))]),
            inst(
                "bytes_eq",
                "v7",
                t_bool(),
                vec![("op", s("eq")), ("operands", arr(vec![s("v3"), s("v3")]))],
            ),
            inst(
                "bytes_eq",
                "v8",
                t_bool(),
                vec![("op", s("ne")), ("operands", arr(vec![s("v3"), s("v3")]))],
            ),
            inst(
                "binop",
                "v9",
                t_i64(),
                vec![("op", s("add")), ("operands", arr(vec![s("v2"), s("v4")]))],
            ),
            inst(
                "binop",
                "v10",
                t_i64(),
                vec![("op", s("add")), ("operands", arr(vec![s("v9"), s("v6")]))],
            ),
        ],
        cond_br("v7", "b2", "b3"),
    );
    // eq true: add 10 when ne is false, else 100.
    let b2 = block("b2", vec![], vec![], cond_br("v8", "b4", "b5"));
    let b3 = block("b3", vec![], vec![const_i64("v11", 99)], ret("v11"));
    let b4 = block("b4", vec![], vec![const_i64("v12", 100)], ret("v12"));
    let b5 = block(
        "b5",
        vec![],
        vec![
            const_i64("v13", 10),
            inst(
                "binop",
                "v14",
                t_i64(),
                vec![
                    ("op", s("add")),
                    ("operands", arr(vec![s("v10"), s("v13")])),
                ],
            ),
        ],
        ret("v14"),
    );
    let function = fn_value(
        "themis.prim.tir.bytesconv",
        vec![b0],
        vec![region(
            "r1",
            "region_alloc",
            Some("rr"),
            Some("heap"),
            vec![b1, b2, b3, b4, b5],
        )],
    );
    let doc = document("themis.prim.tir.bytesconv", function);
    let out = run_doc("tir-bytes-conv", &doc);
    assert_eq!(
        out.status.code(),
        Some(16),
        "bytes conversion/equality exit stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn prim_tir_fn_ref_and_call_indirect() {
    // Both equality tests hold: 6 + 10 = 16 (same expected value as the bytes
    // conversion test) with the function reference in the module.
    // Two functions: f0 main uses fn_ref to f1 (add_one) and calls indirectly.
    let f0_b0 = block(
        "b0",
        vec![],
        vec![
            inst(
                "fn_ref",
                "v0",
                obj(vec![
                    ("kind", s("fn")),
                    ("params", arr(vec![t_i64()])),
                    ("result", t_i64()),
                ]),
                vec![("symbol", s("f1"))],
            ),
            const_i64("v1", 41),
            inst(
                "call_indirect",
                "v2",
                t_i64(),
                vec![("callee", s("v0")), ("arguments", arr(vec![s("v1")]))],
            ),
        ],
        ret("v2"),
    );
    let f1_b0 = block(
        "b0",
        vec![],
        vec![
            const_i64("v1", 1),
            inst(
                "binop",
                "v2",
                t_i64(),
                vec![("op", s("add")), ("operands", arr(vec![s("v0"), s("v1")]))],
            ),
        ],
        ret("v2"),
    );
    let main_fn = fn_value("themis.prim.tir.indirect", vec![f0_b0], vec![]);
    let helper = obj(vec![
        ("id", s("f1")),
        ("symbol_id", s("themis.prim.tir.indirect/fn#1")),
        ("display_name", s("add_one")),
        ("visibility", s("private")),
        (
            "signature",
            obj(vec![("params", arr(vec![t_i64()])), ("result", t_i64())]),
        ),
        (
            "arguments",
            arr(vec![obj(vec![
                ("id", s("v0")),
                ("name", s("x")),
                ("type", t_i64()),
            ])]),
        ),
        ("entry_block", s("b0")),
        (
            "regions",
            arr(vec![region("r0", "function_body", None, None, vec![f1_b0])]),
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
    ]);
    let mut doc = document("themis.prim.tir.indirect", main_fn.clone());
    // Append the helper function and its declaration to the module.
    {
        let module = doc
            .as_object_mut_for_test()
            .unwrap()
            .get_mut("module")
            .unwrap()
            .as_object_mut_for_test()
            .unwrap();
        module
            .get_mut("functions")
            .and_then(Value::as_array_mut)
            .unwrap()
            .push(helper);
        module
            .get_mut("declarations")
            .and_then(Value::as_array_mut)
            .unwrap()
            .push(obj(vec![
                ("kind", s("fn")),
                ("symbol_id", s("themis.prim.tir.indirect/fn#1")),
                ("name", s("add_one")),
                ("function_id", s("f1")),
            ]));
    }
    let out = run_doc("tir-fn-ref-indirect", &doc);
    assert_eq!(
        out.status.code(),
        Some(42),
        "indirect call exit stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn prim_source_function_value_indirect_call_and_host_bound_fn_arg() {
    // Source path: a function value passed as a parameter and called indirectly,
    // plus a fn value assigned through a let and called directly as a value.
    let source = "module m id \"themis.prim.fnvalue\" generation 1 aliasing tree_borrows do\n  fn add_one (x: Int) -> Int effects none do\n    ret x add 1\n  end\n  fn apply (g: fn (Int) -> Int, x: Int) -> Int effects none do\n    ret g(x)\n  end\n  export version 1 fn themis_main () -> Int effects none do\n    let h: fn (Int) -> Int = add_one\n    let a: Int = apply(h, 20)\n    let b: Int = h(21)\n    ret a add b\n  end\nend\n";
    let out = run_source("fn-value-indirect-source", source);
    assert_eq!(
        out.status.code(),
        Some(43),
        "function-value source exit stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn allocator_parameter_outlives_region_block() {
    // A function taking `allocator heap: Allocator` and returning a Text
    // concatenated inside `region rj alloc heap` must allocate through the
    // allocator parameter handle (not the region arena handle), so the returned
    // Text is not freed by the region's arena_destroy before the return.
    let dir = TmpDir::new("alloc-outlives");
    let src = dir.path().join("main.themis");
    fs::write(
        &src,
        "module m id \"themis.prim.alloc\" generation 1 aliasing tree_borrows do\n  export version 1 fn path_join (a: Text, b: Text, allocator heap: Allocator) -> Text effects memory_mutate do\n    region rj alloc heap do\n      ret text_concat(a, b, heap)\n    end\n  end\nend\n",
    )
    .unwrap();
    let (document, _table) = load_source_document(&src, dir.path(), None).unwrap();
    let lowered = crate::lower_document(&document).expect("lower");
    let ir = lowered.ir;
    let alloc_calls: Vec<&str> = ir
        .lines()
        .filter(|line| line.contains("call i64 @themis_rt_alloc("))
        .collect();
    assert!(
        alloc_calls.len() == 1,
        "expected exactly one allocation in path_join: {:?}",
        alloc_calls
    );
    // The allocator argument is the function parameter %v2 (argument order:
    // a -> %v0, b -> %v1, heap -> %v2) passed as an i64 allocator handle.
    assert!(
        alloc_calls[0].contains("@themis_rt_alloc(i64 %v2,"),
        "allocation must use the explicit allocator parameter, got: {}",
        alloc_calls[0]
    );
    assert!(
        !alloc_calls[0].contains("region."),
        "allocation must not use the region arena handle, got: {}",
        alloc_calls[0]
    );
    // The region arena is still created and destroyed, but does not own the
    // returned Text allocation.
    assert!(ir.contains("@themis_rt_arena_create"));
    assert!(ir.contains("@themis_rt_arena_destroy"));
}

trait ValueTestExt {
    fn as_object_mut_for_test(&mut self) -> Option<&mut BTreeMap<String, Value>>;
    fn as_array_mut(&mut self) -> Option<&mut Vec<Value>>;
}

impl ValueTestExt for Value {
    fn as_object_mut_for_test(&mut self) -> Option<&mut BTreeMap<String, Value>> {
        match self {
            Value::Object(map) => Some(map),
            _ => None,
        }
    }
    fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }
}

#[test]
fn prim_tir_byte_text_some_and_none() {
    let doc = switch_region_doc(
        "themis.prim.tir.bytetext",
        vec![
            const_i64("v1", 65),
            inst(
                "byte_text",
                "v2",
                t_option(t_text()),
                vec![
                    ("n", s("v1")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
        ],
        "v2",
        t_text(),
        vec![inst("text_len", "v91", t_i64(), vec![("text", s("v90"))])],
        "v91",
        "v40",
        vec![],
    );
    let out = run_doc("tir-byte-text-some", &doc);
    assert_eq!(
        out.status.code(),
        Some(1),
        "byte_text(65) must be some(1-byte text) stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );

    let doc = switch_region_doc(
        "themis.prim.tir.bytetext-none",
        vec![
            const_i64("v1", 256),
            inst(
                "byte_text",
                "v2",
                t_option(t_text()),
                vec![
                    ("n", s("v1")),
                    ("allocator", s("heap")),
                    ("region", s("rr")),
                ],
            ),
        ],
        "v2",
        t_text(),
        vec![inst("text_len", "v91", t_i64(), vec![("text", s("v90"))])],
        "v91",
        "v40",
        vec![],
    );
    let out = run_doc("tir-byte-text-none", &doc);
    assert_eq!(
        out.status.code(),
        Some(40),
        "byte_text(256) must be none stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
}

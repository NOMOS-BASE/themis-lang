use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use themis_tir::{canonical_json, parse_json_strict, Value};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let counter = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "stdlib-harness-test-{}-{}-{}",
            label,
            std::process::id(),
            counter
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in fields {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn array(items: Vec<Value>) -> Value {
    Value::Array(items)
}

fn map_mut(value: &mut Value) -> &mut BTreeMap<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => panic!("expected JSON object"),
    }
}

fn set_field(value: &mut Value, field: &str, new_value: Value) {
    map_mut(value).insert(field.to_string(), new_value);
}

fn get_mut<'a>(value: &'a mut Value, field: &str) -> &'a mut Value {
    map_mut(value)
        .get_mut(field)
        .unwrap_or_else(|| panic!("missing field {}", field))
}

fn parse_json(bytes: &[u8]) -> Value {
    parse_json_strict(bytes).unwrap_or_else(|error| {
        panic!(
            "invalid JSON: {}: {}",
            error,
            String::from_utf8_lossy(bytes)
        )
    })
}

fn json_text(value: &Value) -> String {
    String::from_utf8(canonical_json(value).expect("canonical json")).expect("utf8")
}

fn write_json(path: &Path, value: &Value) {
    fs::write(path, json_text(value)).expect("write json");
}

fn run_harness(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_stdlib-qa-harness"))
        .args(args)
        .output()
        .expect("run harness")
}

fn harness_json(output: &Output) -> Value {
    parse_json(&output.stdout)
}

fn real_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .canonicalize()
        .expect("resolve repo root")
}

fn source_module_driver(module_source: &str, driver: &str) -> Value {
    object(vec![
        ("module_source", s(module_source)),
        ("driver", s(driver)),
    ])
}

fn source_standalone(path: &str) -> Value {
    object(vec![("standalone_source", s(path))])
}

fn entry(
    export_name: &str,
    native_symbol: Option<&str>,
    exercises: Vec<&str>,
    expected_result: i64,
    expected_exit_status: i64,
) -> Value {
    let mut pairs = vec![
        ("export_name", s(export_name)),
        ("exercises", array(exercises.into_iter().map(s).collect())),
        ("arguments", array(vec![])),
        ("expected_result", Value::Int(expected_result)),
        ("expected_exit_status", Value::Int(expected_exit_status)),
    ];
    if let Some(symbol) = native_symbol {
        pairs.push(("native_symbol", s(symbol)));
    }
    object(pairs)
}

fn descriptor(
    fixture_id: &str,
    module_id: &str,
    kind: &str,
    conformance_id: &str,
    phase: &str,
    source: Option<Value>,
    case: Option<&str>,
    expected: Value,
) -> Value {
    let mut fields = vec![
        ("schema_version", s("1.0")),
        ("fixture_id", s(fixture_id)),
        ("module_id", s(module_id)),
        ("kind", s(kind)),
        ("conformance_id", s(conformance_id)),
        ("phase", s(phase)),
        ("expected", expected),
    ];
    if let Some(source) = source {
        fields.push(("source", source));
    }
    if let Some(case) = case {
        fields.push(("case", s(case)));
    }
    object(fields)
}

fn positive_expected(entries: Vec<Value>) -> Value {
    object(vec![
        ("entries", array(entries)),
        ("error_code", Value::Null),
    ])
}

fn negative_expected(entries: Vec<Value>, error_code: &str) -> Value {
    object(vec![
        ("entries", array(entries)),
        ("error_code", s(error_code)),
    ])
}

fn check_expected(tool: &str, diagnostic_code: &str) -> Value {
    object(vec![
        ("tool", s(tool)),
        ("diagnostic_code", s(diagnostic_code)),
        ("exit_status_nonzero", Value::Bool(true)),
    ])
}

fn load01_expected() -> Value {
    object(vec![(
        "module_meta",
        object(vec![
            ("module_id", s("std.core.types")),
            ("generation_id", s("1")),
            (
                "exports",
                array(vec![object(vec![
                    ("export_name", s("probe_call")),
                    (
                        "native_symbol",
                        s("themis_std_x2ecore_x2etypes__probe_x5fcall"),
                    ),
                    ("visibility", s("global")),
                ])]),
            ),
        ]),
    )])
}

fn load02_expected() -> Value {
    object(vec![
        (
            "generations",
            object(vec![("g1", Value::Int(1)), ("g2", Value::Int(2))]),
        ),
        ("export_name", s("probe_call")),
        ("live_frame_result", Value::Int(1)),
        ("dispatch_result", Value::Int(2)),
    ])
}

fn load03_expected() -> Value {
    object(vec![
        ("error_code", s("RT-03")),
        (
            "state",
            object(vec![
                ("current_generation", Value::Int(2)),
                ("old_generation", Value::Int(1)),
                ("live_frame_result", Value::Int(1)),
                ("call_result", Value::Int(2)),
            ]),
        ),
        (
            "reachable_handle_kinds",
            array(vec![s("Frame"), s("Thread")]),
        ),
    ])
}

fn load04_expected() -> Value {
    object(vec![
        ("error_code_while_reachable", s("RT-04")),
        (
            "handle_kinds",
            array(vec![
                s("Frame"),
                s("Callback"),
                s("FunctionRef"),
                s("ExternalHandle"),
                s("Thread"),
                s("Task"),
            ]),
        ),
        ("unload_after_release", Value::Bool(true)),
        ("old_generation_after_unload", Value::Null),
    ])
}

fn load05_expected() -> Value {
    object(vec![
        ("tool", s("tir-verify")),
        (
            "documents",
            array(vec![s("gen1.tir.json"), s("gen2.tir.json")]),
        ),
        ("change_class", s("export")),
        ("diagnostic_code", s("TIR-CHANGE-CLASS-01")),
        (
            "control",
            object(vec![
                (
                    "documents",
                    array(vec![s("ctrl1.tir.json"), s("ctrl2.tir.json")]),
                ),
                ("verdict", s("allowed")),
            ]),
        ),
    ])
}

fn sample_descriptors() -> Vec<(&'static str, Value)> {
    let driver = "tests/stdlib/modules/std.core.types/positive/case/driver.themis";
    let source_pair = || source_module_driver("std/core/types.themis", driver);
    vec![
        (
            "positive",
            descriptor(
                "std.core.types/positive/case",
                "std.core.types",
                "positive",
                "STD-COR-01",
                "build",
                Some(source_pair()),
                None,
                positive_expected(vec![entry(
                    "fixture_check",
                    Some("themis_std_x2ecore_x2etypes__fixture_x5fcheck"),
                    vec!["probe_call"],
                    0,
                    0,
                )]),
            ),
        ),
        (
            "negative",
            descriptor(
                "std.core.types/negative/case",
                "std.core.types",
                "negative",
                "STD-COR-03",
                "build",
                Some(source_pair()),
                None,
                negative_expected(
                    vec![entry("fixture_check", None, vec!["probe_call"], 101, 0)],
                    "STD-E-COR-01",
                ),
            ),
        ),
        (
            "capability",
            descriptor(
                "std.core.types/capability/case",
                "std.core.types",
                "capability",
                "STD-COR-01",
                "check",
                Some(source_standalone(
                    "tests/stdlib/modules/std.core.types/capability/case/bad.themis",
                )),
                None,
                check_expected("themis-check", "TYP-RETURN-MISMATCH"),
            ),
        ),
        (
            "refusal",
            descriptor(
                "std.core.types/refusal/case",
                "std.core.types",
                "refusal",
                "STD-COR-01",
                "verify",
                Some(source_standalone(
                    "tests/stdlib/modules/std.core.types/refusal/case/bad.themis",
                )),
                None,
                check_expected("tir-verify", "TYP-RETURN-MISMATCH"),
            ),
        ),
        (
            "load_01",
            descriptor(
                "std.core.types/reloadable/load_01",
                "std.core.types",
                "reloadable",
                "STD-COR-04",
                "run",
                Some(source_standalone("std/core/types.themis")),
                Some("load_01"),
                load01_expected(),
            ),
        ),
        (
            "load_02",
            descriptor(
                "std.core.types/reloadable/load_02",
                "std.core.types",
                "reloadable",
                "STD-COR-04",
                "run",
                Some(source_standalone("std/core/types.themis")),
                Some("load_02"),
                load02_expected(),
            ),
        ),
        (
            "load_03",
            descriptor(
                "std.core.types/reloadable/load_03",
                "std.core.types",
                "reloadable",
                "STD-COR-04",
                "run",
                Some(source_standalone("std/core/types.themis")),
                Some("load_03"),
                load03_expected(),
            ),
        ),
        (
            "load_04",
            descriptor(
                "std.core.types/reloadable/load_04",
                "std.core.types",
                "reloadable",
                "STD-COR-04",
                "run",
                Some(source_standalone("std/core/types.themis")),
                Some("load_04"),
                load04_expected(),
            ),
        ),
        (
            "load_05",
            descriptor(
                "std.core.types/reloadable/load_05",
                "std.core.types",
                "reloadable",
                "STD-COR-04",
                "verify",
                None,
                Some("load_05"),
                load05_expected(),
            ),
        ),
    ]
}

#[test]
fn self_check_contract() {
    let output = run_harness(&["--self-check"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "stdlib-qa-harness self-check ok\n"
    );
    let output = run_harness(&["self-check"]);
    assert_eq!(output.status.code(), Some(0));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    assert_eq!(json.get("version").and_then(Value::as_str), Some("0.0.1"));
    assert_eq!(
        json.get("crate").and_then(Value::as_str),
        Some("stdlib-qa-harness")
    );
}

#[test]
fn schema_validates_one_sample_per_kind() {
    let schema_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("expected.schema.json");
    let text = fs::read_to_string(&schema_path).expect("read schema");
    let schema = stdlib_qa_harness::schema::load(&text).expect("load schema");
    assert_eq!(
        schema.root().get("$schema").and_then(Value::as_str),
        Some("https://json-schema.org/draft/2020-12/schema")
    );
    let samples = sample_descriptors();
    assert_eq!(samples.len(), 9);
    for (name, sample) in &samples {
        schema
            .validate(sample)
            .unwrap_or_else(|error| panic!("sample {} failed: {}", name, error));
    }

    for (name, sample) in &samples {
        let mut mutated = sample.clone();
        match *name {
            "positive" => {
                map_mut(&mut mutated).insert("bogus".to_string(), Value::Int(1));
            }
            "negative" => {
                set_field(get_mut(&mut mutated, "expected"), "error_code", Value::Null);
            }
            "capability" => {
                set_field(&mut mutated, "phase", s("run"));
            }
            "refusal" => {
                set_field(&mut mutated, "phase", s("run"));
            }
            "load_01" => {
                set_field(&mut mutated, "case", s("load_02"));
            }
            "load_02" => {
                set_field(get_mut(&mut mutated, "expected"), "export_name", s(""));
            }
            "load_03" => {
                set_field(
                    get_mut(&mut mutated, "expected"),
                    "reachable_handle_kinds",
                    array(vec![]),
                );
            }
            "load_04" => {
                set_field(
                    get_mut(&mut mutated, "expected"),
                    "handle_kinds",
                    array(vec![
                        s("Frame"),
                        s("Callback"),
                        s("FunctionRef"),
                        s("ExternalHandle"),
                        s("Thread"),
                    ]),
                );
            }
            "load_05" => {
                let control = get_mut(get_mut(&mut mutated, "expected"), "control");
                set_field(control, "documents", array(vec![s("only.tir.json")]));
            }
            _ => unreachable!(),
        }
        assert!(
            schema.validate(&mutated).is_err(),
            "mutation of {} should fail schema validation",
            name
        );
    }

    let mut positive_without_source = samples[0].1.clone();
    map_mut(&mut positive_without_source).remove("source");
    assert!(schema.validate(&positive_without_source).is_err());

    // Reloadable cases read the object metadata only, so `source` is optional
    // for load_01..load_05 (load_05 carries the TIR document pair instead).
    for index in 4..9 {
        let mut without_source = samples[index].1.clone();
        map_mut(&mut without_source).remove("source");
        schema.validate(&without_source).unwrap_or_else(|error| {
            panic!("{} without source failed: {}", samples[index].0, error)
        });
    }

    let mut load01_case_mismatch = samples[4].1.clone();
    set_field(&mut load01_case_mismatch, "case", s("load_02"));
    assert!(schema.validate(&load01_case_mismatch).is_err());

    let mut load01_capability = samples[4].1.clone();
    let exports = get_mut(
        get_mut(get_mut(&mut load01_capability, "expected"), "module_meta"),
        "exports",
    );
    let mut rerooted = exports.clone();
    if let Value::Array(items) = &mut rerooted {
        items.insert(
            0,
            object(vec![
                ("export_name", s("filesystem_cap")),
                ("native_symbol", s("")),
                ("visibility", s("none")),
            ]),
        );
    }
    *exports = rerooted;
    schema.validate(&load01_capability).unwrap_or_else(|error| {
        panic!(
            "capability export with empty native_symbol failed: {}",
            error
        )
    });

    let mut mutated = load01_capability.clone();
    if let Value::Array(items) = get_mut(
        get_mut(get_mut(&mut mutated, "expected"), "module_meta"),
        "exports",
    ) {
        set_field(&mut items[0], "native_symbol", s("themis_bad"));
    }
    assert!(schema.validate(&mutated).is_err());

    let mut global_without_symbol = load01_capability.clone();
    if let Value::Array(items) = get_mut(
        get_mut(
            get_mut(&mut global_without_symbol, "expected"),
            "module_meta",
        ),
        "exports",
    ) {
        set_field(&mut items[1], "native_symbol", s(""));
    }
    assert!(schema.validate(&global_without_symbol).is_err());
}

fn make_spec_index(dir: &Path) -> (PathBuf, stdlib_qa_harness::specindex::SpecIndex) {
    let repo_root = real_repo_root();
    let out_path = dir.join("spec_index.json");
    let script = r#"
import json, sys
from pathlib import Path
root = Path(sys.argv[1])
sys.path.insert(0, str(root / "tests" / "stdlib"))
import run_stdlib_suite as runner
spec = runner.parse_spec(root)
abi = runner.parse_abi(root)
areas = []
for code in spec["codes"]:
    area = code.split("-")[2]
    if area not in areas:
        areas.append(area)
mapping = {}
for code in spec["codes"]:
    parts = code.split("-")
    area = parts[2]
    nn = int(parts[3])
    mapping[code] = (1 + areas.index(area)) * 100 + nn
doc = {
    "schema_version": "1.0",
    "spec_version": spec["version"],
    "modules": spec["modules"],
    "error_codes": spec["codes"],
    "error_code_number": mapping,
    "conformance_ids": spec["conformance_ids"],
    "abi_symbols": abi["symbols"],
}
Path(sys.argv[2]).write_text(json.dumps(doc), encoding="utf-8")
"#;
    let output = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(repo_root.to_string_lossy().to_string())
        .arg(out_path.to_string_lossy().to_string())
        .output()
        .expect("run python3");
    assert!(
        output.status.success(),
        "python spec index helper failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let spec = stdlib_qa_harness::specindex::load_file(&out_path).expect("load spec index");
    assert_eq!(spec.modules.len(), 27);
    assert_eq!(spec.error_codes.len(), 80);
    // ABI 0.6.0 closed host runtime symbol set has 69 published symbols: the
    // 0.5.0 closure rows, the four direct-into read symbols, the
    // runtime-resource task's `_themis_rt_alloc_checked`, and the three
    // output-sink symbols published in 0.6.0 (all 69 published; no private
    // bootstrap symbols).
    assert_eq!(spec.abi_symbols.len(), 69);
    (out_path, spec)
}

#[test]
fn descriptor_semantic_validation_rejects_unknown_code() {
    let dir = TempDir::new("descriptor-semantic");
    let (_spec_path, spec) = make_spec_index(dir.path());
    let value = descriptor(
        "std.core.types/negative/semantic",
        "std.core.types",
        "negative",
        "STD-COR-03",
        "build",
        Some(source_standalone("std/core/types.themis")),
        None,
        negative_expected(
            vec![entry("fixture_check", None, vec!["probe_call"], 101, 0)],
            "STD-E-COR-01",
        ),
    );
    let good_path = dir.path().join("good.json");
    write_json(&good_path, &value);
    stdlib_qa_harness::descriptor::load_descriptor(&good_path, &spec)
        .expect("valid negative descriptor");

    let mut wrong_result = value.clone();
    let entries = get_mut(get_mut(&mut wrong_result, "expected"), "entries");
    match entries {
        Value::Array(items) => {
            set_field(&mut items[0], "expected_result", Value::Int(102));
        }
        _ => panic!("expected entries array"),
    }
    let wrong_result_path = dir.path().join("wrong_result.json");
    write_json(&wrong_result_path, &wrong_result);
    assert!(
        stdlib_qa_harness::descriptor::load_descriptor(&wrong_result_path, &spec).is_err(),
        "expected_result 102 should not decode to STD-E-COR-01"
    );

    let mut unknown_conf = value.clone();
    set_field(&mut unknown_conf, "conformance_id", s("STD-NOPE-99"));
    let unknown_conf_path = dir.path().join("unknown_conf.json");
    write_json(&unknown_conf_path, &unknown_conf);
    assert!(
        stdlib_qa_harness::descriptor::load_descriptor(&unknown_conf_path, &spec).is_err(),
        "unknown conformance_id must be rejected"
    );
}

fn find_sub(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len())
        .find(|&index| &haystack[index..index + needle.len()] == needle)
}

const PROBE_MODULE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  fn probe_helper () -> Int effects none do\n    let p: record { left: Int, right: Int } = { left: 1, right: 2 }\n    ret p.left add p.right\n  end\n  export version 1 fn probe_call () -> Int effects none do\n    ret probe_helper()\n  end\nend\n";
const GRANT_MODULE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  export version 1 capability filesystem_cap filesystem\n  grant filesystem_cap at boundary main\n  fn probe_helper () -> Int effects none do\n    let p: record { left: Int, right: Int } = { left: 1, right: 2 }\n    ret p.left add p.right\n  end\n  export version 1 fn probe_call () -> Int effects none do\n    ret probe_helper()\n  end\nend\n";

struct ProbeRepo {
    dir: TempDir,
}

impl ProbeRepo {
    fn new(label: &str) -> ProbeRepo {
        let dir = TempDir::new(label);
        let repo = ProbeRepo { dir };
        repo.write_file("std/core/types.themis", PROBE_MODULE);
        let host_src_dir = real_repo_root().join("compiler/crates/host-runtime/src");
        let host_dst_dir = repo.root().join("compiler/crates/host-runtime/src");
        fs::create_dir_all(&host_dst_dir).unwrap();
        for entry in fs::read_dir(&host_src_dir).expect("read host runtime source dir") {
            let entry = entry.expect("host runtime source entry");
            if entry.path().is_file() {
                fs::copy(entry.path(), host_dst_dir.join(entry.file_name()))
                    .expect("copy host runtime source");
            }
        }
        repo
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn root_string(&self) -> String {
        self.root().to_string_lossy().to_string()
    }

    fn write_file(&self, relative: &str, text: &str) {
        let path = self.root().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(path, text).expect("write fixture file");
    }

    fn write_driver(&self, fixture_id: &str, text: &str) -> String {
        let relative = format!("tests/stdlib/modules/{}/driver.themis", fixture_id);
        self.write_file(&relative, text);
        relative
    }
}

fn real_themis_build() -> PathBuf {
    real_repo_root().join("compiler/target/release/themis-build")
}

fn build_probe_object(probe: &ProbeRepo, out_dir: &Path) -> PathBuf {
    let out = out_dir.join("probe.o");
    let source = probe.root().join("std/core/types.themis");
    let output = Command::new(real_themis_build())
        .arg("--lib")
        .arg(&source)
        .arg("-o")
        .arg(&out)
        .arg("--source-root")
        .arg(probe.root())
        .output()
        .expect("run themis-build");
    assert!(
        output.status.success(),
        "themis-build failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    out
}

fn write_descriptor_file(dir: &Path, name: &str, value: &Value) -> String {
    let path = dir.join(name);
    write_json(&path, value);
    path.to_string_lossy().to_string()
}

fn array_mut(value: &mut Value) -> &mut Vec<Value> {
    match value {
        Value::Array(items) => items,
        _ => panic!("expected JSON array"),
    }
}

fn load05_descriptor() -> Value {
    descriptor(
        "std.core.types/reloadable/load_05",
        "std.core.types",
        "reloadable",
        "STD-COR-04",
        "verify",
        None,
        Some("load_05"),
        load05_expected(),
    )
}

fn setup_load05_probe(label: &str) -> (ProbeRepo, PathBuf) {
    let probe = ProbeRepo::new(label);
    let fixture_bytes =
        fs::read(real_repo_root().join("spec/tir/fixtures/TIR-05.json")).expect("read TIR-05");
    let base = parse_json(&fixture_bytes);

    let mut gen2 = base.clone();
    let exports = get_mut(
        get_mut(get_mut(&mut gen2, "module"), "export_table"),
        "exports",
    );
    match exports {
        Value::Array(items) => set_field(&mut items[0], "export_name", s("answer_v2")),
        _ => panic!("expected exports array"),
    }

    let mut ctrl2 = base.clone();
    let module = get_mut(&mut ctrl2, "module");
    set_field(module, "generation_id", s("gen-0002"));
    let first_fn = &mut array_mut(get_mut(module, "functions"))[0];
    let region = &mut array_mut(get_mut(first_fn, "regions"))[0];
    let block = &mut array_mut(get_mut(region, "blocks"))[0];
    let instruction = &mut array_mut(get_mut(block, "instructions"))[0];
    set_field(instruction, "value", Value::Int(43));

    let case_dir = probe
        .root()
        .join("tests/stdlib/modules/std.core.types/reloadable/load_05");
    fs::create_dir_all(&case_dir).expect("create load_05 case dir");
    write_json(&case_dir.join("gen1.tir.json"), &base);
    write_json(&case_dir.join("gen2.tir.json"), &gen2);
    write_json(&case_dir.join("ctrl1.tir.json"), &base);
    write_json(&case_dir.join("ctrl2.tir.json"), &ctrl2);
    let expected_path = case_dir.join("expected.json");
    write_json(&expected_path, &load05_descriptor());
    (probe, expected_path)
}

fn run_load05_harness(probe: &ProbeRepo, expected_path: &Path) -> Output {
    let verify_bin = real_repo_root().join("compiler/target/release/tir-verify");
    run_harness(&[
        "load05",
        "--expected",
        &expected_path.to_string_lossy(),
        "--repo-root",
        &probe.root_string(),
        "--tir-verify",
        &verify_bin.to_string_lossy(),
    ])
}

#[test]
fn load05_passes_on_probe_pair() {
    let (probe, expected_path) = setup_load05_probe("load05-pass");
    let output = run_load05_harness(&probe, &expected_path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    assert_eq!(json.get("mode").and_then(Value::as_str), Some("load05"));
}

#[test]
fn load05_fails_on_mismatch() {
    let (probe, expected_path) = setup_load05_probe("load05-mismatch");
    let case_dir = expected_path.parent().expect("case dir").to_path_buf();

    let mut bad_class = load05_descriptor();
    set_field(
        get_mut(&mut bad_class, "expected"),
        "change_class",
        s("layout"),
    );
    let path = case_dir.join("bad_class.json");
    write_json(&path, &bad_class);
    let output = run_load05_harness(&probe, &path);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        harness_json(&output).get("ok").and_then(Value::as_bool),
        Some(false)
    );

    let mut bad_code = load05_descriptor();
    set_field(
        get_mut(&mut bad_code, "expected"),
        "diagnostic_code",
        s("TYP-RETURN-MISMATCH"),
    );
    let path = case_dir.join("bad_code.json");
    write_json(&path, &bad_code);
    let output = run_load05_harness(&probe, &path);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        harness_json(&output).get("ok").and_then(Value::as_bool),
        Some(false)
    );

    let mut rejected_control = load05_descriptor();
    let control = get_mut(get_mut(&mut rejected_control, "expected"), "control");
    set_field(
        control,
        "documents",
        array(vec![s("gen1.tir.json"), s("gen2.tir.json")]),
    );
    let path = case_dir.join("rejected_control.json");
    write_json(&path, &rejected_control);
    let output = run_load05_harness(&probe, &path);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        harness_json(&output).get("ok").and_then(Value::as_bool),
        Some(false)
    );

    let mut no_control = load05_descriptor();
    map_mut(get_mut(&mut no_control, "expected")).remove("control");
    let path = case_dir.join("no_control.json");
    write_json(&path, &no_control);
    let output = run_load05_harness(&probe, &path);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        harness_json(&output).get("ok").and_then(Value::as_bool),
        Some(false)
    );
}

#[test]
fn load05_missing_document_fails() {
    let (probe, expected_path) = setup_load05_probe("load05-missing");
    let case_dir = expected_path.parent().expect("case dir").to_path_buf();
    let mut missing = load05_descriptor();
    set_field(
        get_mut(&mut missing, "expected"),
        "documents",
        array(vec![s("gen1.tir.json"), s("missing.tir.json")]),
    );
    let path = case_dir.join("missing.json");
    write_json(&path, &missing);
    let output = run_load05_harness(&probe, &path);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        harness_json(&output).get("ok").and_then(Value::as_bool),
        Some(false)
    );
}

#[test]
fn load_mode_rejects_load_05_case() {
    let (probe, expected_path) = setup_load05_probe("load-mode-load05");
    let (spec_path, _spec) = make_spec_index(probe.root());
    let module_source = probe.root().join("std/core/types.themis");
    let output = run_harness(&[
        "load",
        "--expected",
        &expected_path.to_string_lossy(),
        "--module-object",
        &module_source.to_string_lossy(),
        "--spec-index",
        &spec_path.to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
    assert!(json_text(&json).contains("load05"));
}

fn line_calls_symbol(asm: &str, symbol: &str) -> bool {
    asm.lines().any(|line| {
        let mut tokens = line.split_whitespace();
        let first = tokens.next();
        let second = tokens.next();
        matches!(first, Some("bl") | Some("b")) && second == Some(symbol)
    })
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_positive_build_and_run() {
    let probe = ProbeRepo::new("call-positive");
    let fixture_id = "std.core.types/positive/fixture_positive";
    let driver_rel = probe.write_driver(
        fixture_id,
        "export version 1 fn fixture_check () -> Int effects none do\n  ret probe_call() sub probe_call()\nend\n",
    );
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "positive",
        "STD-COR-01",
        "build",
        Some(source_module_driver("std/core/types.themis", &driver_rel)),
        None,
        positive_expected(vec![entry("fixture_check", None, vec!["probe_call"], 0, 0)]),
    );
    let desc_path = write_descriptor_file(probe.root(), "positive.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let work = TempDir::new("call-positive-work");
    let build_bin = real_themis_build();
    let output = run_harness(&[
        "call",
        "--expected",
        &desc_path,
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    let stdout = json.get("stdout").and_then(Value::as_str).unwrap();
    assert!(stdout.contains("themis-result: 0"), "{}", stdout);
    let asm_path = work.path().join("std.core.types.s");
    assert!(asm_path.exists(), "missing asm sidecar");
    let asm = fs::read_to_string(&asm_path).unwrap();
    assert!(
        line_calls_symbol(&asm, "_themis_std_x2ecore_x2etypes__probe_x5fcall"),
        "asm missing probe_call call line:\n{}",
        asm.lines()
            .filter(|line| line.contains("bl") || line.contains("probe_x5fcall"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let launcher_c = fs::read_to_string(work.path().join("launcher.c")).unwrap();
    assert!(launcher_c.contains("int main(int argc, char **argv)"));
    assert!(launcher_c.contains("themis_rt_process_init"));
    assert!(launcher_c.contains("return 125;"));
    assert!(launcher_c.contains("themis_std_x2ecore_x2etypes__fixture_x5fcheck(void);"));
    assert!(launcher_c.contains("themis_std_x2ecore_x2etypes__fixture_x5fcheck();"));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_positive_allocator_entry_runs_text_concat() {
    let probe = ProbeRepo::new("call-allocator-entry");
    let fixture_id = "std.core.types/positive/fixture_alloc";
    let driver_rel = probe.write_driver(
        fixture_id,
        "export version 1 fn fixture_alloc (allocator heap: Allocator) -> Int effects memory_mutate do\n  region rh alloc heap do\n    let s: Text = text_concat(\"ab\", \"cd\", heap)\n    let n: Int = probe_call()\n    ret if (text_len(s) eq 4) and (n eq 3) then 0 else 1\n  end\nend\n",
    );
    let mut expected =
        positive_expected(vec![entry("fixture_alloc", None, vec!["probe_call"], 0, 0)]);
    set_field(&mut expected, "entry_allocator", Value::Bool(true));
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "positive",
        "STD-COR-01",
        "build",
        Some(source_module_driver("std/core/types.themis", &driver_rel)),
        None,
        expected,
    );
    let desc_path = write_descriptor_file(probe.root(), "allocator.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let work = TempDir::new("call-allocator-entry-work");
    let build_bin = real_themis_build();
    let output = run_harness(&[
        "call",
        "--expected",
        &desc_path,
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    let stdout = json.get("stdout").and_then(Value::as_str).unwrap();
    assert!(stdout.contains("themis-result: 0"), "{}", stdout);
    let launcher_c = fs::read_to_string(work.path().join("launcher.c")).unwrap();
    assert!(
        launcher_c.contains("extern long themis_std_x2ecore_x2etypes__fixture_x5falloc(long);"),
        "{}",
        launcher_c
    );
    assert!(
        launcher_c.contains("long r0 = themis_std_x2ecore_x2etypes__fixture_x5falloc(0);"),
        "{}",
        launcher_c
    );
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_positive_allocator_entry_with_grant_runs() {
    let probe = ProbeRepo::new("call-allocator-grant");
    probe.write_file("std/core/types.themis", GRANT_MODULE);
    let fixture_id = "std.core.types/positive/fixture_grant_alloc";
    let driver_rel = probe.write_driver(
        fixture_id,
        "export version 1 fn fixture_check (grant c: capability filesystem_cap, allocator heap: Allocator) -> Int effects memory_mutate do\n  region rh alloc heap do\n    let s: Text = text_concat(\"ab\", \"cd\", heap)\n    let n: Int = probe_call()\n    ret if (text_len(s) eq 4) and (n eq 3) then 0 else 1\n  end\nend\n",
    );
    let mut expected =
        positive_expected(vec![entry("fixture_check", None, vec!["probe_call"], 0, 0)]);
    set_field(&mut expected, "entry_allocator", Value::Bool(true));
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "positive",
        "STD-COR-01",
        "build",
        Some(source_module_driver("std/core/types.themis", &driver_rel)),
        None,
        expected,
    );
    let desc_path = write_descriptor_file(probe.root(), "grant_alloc.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let work = TempDir::new("call-allocator-grant-work");
    let build_bin = real_themis_build();
    let output = run_harness(&[
        "call",
        "--expected",
        &desc_path,
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    let stdout = json.get("stdout").and_then(Value::as_str).unwrap();
    assert!(stdout.contains("themis-result: 0"), "{}", stdout);
    let launcher_c = fs::read_to_string(work.path().join("launcher.c")).unwrap();
    assert!(
        launcher_c.contains("extern long themis_std_x2ecore_x2etypes__fixture_x5fcheck(long);"),
        "{}",
        launcher_c
    );
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_rejects_entry_allocator_flag_on_zero_arg_entry() {
    let probe = ProbeRepo::new("call-allocator-mismatch");
    let fixture_id = "std.core.types/positive/fixture_alloc_mismatch";
    let driver_rel = probe.write_driver(
        fixture_id,
        "export version 1 fn fixture_check () -> Int effects none do\n  ret 0\nend\n",
    );
    let mut expected =
        positive_expected(vec![entry("fixture_check", None, vec!["probe_call"], 0, 0)]);
    set_field(&mut expected, "entry_allocator", Value::Bool(true));
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "positive",
        "STD-COR-01",
        "build",
        Some(source_module_driver("std/core/types.themis", &driver_rel)),
        None,
        expected,
    );
    let desc_path = write_descriptor_file(probe.root(), "mismatch.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let work = TempDir::new("call-allocator-mismatch-work");
    let build_bin = real_themis_build();
    let output = run_harness(&[
        "call",
        "--expected",
        &desc_path,
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
    let raw = String::from_utf8_lossy(&output.stdout);
    assert!(raw.contains("entry_allocator"), "{}", raw);
    assert!(raw.contains("entry_signature_fixture_check"), "{}", raw);
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_negative_code_encoding() {
    let probe = ProbeRepo::new("call-negative");
    let fixture_id = "std.core.types/negative/fixture_negative";
    let driver_rel = probe.write_driver(
        fixture_id,
        "export version 1 fn fixture_check () -> Int effects none do\n  let x: Int = probe_call()\n  ret 101\nend\n",
    );
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "negative",
        "STD-COR-03",
        "build",
        Some(source_module_driver("std/core/types.themis", &driver_rel)),
        None,
        negative_expected(
            vec![entry("fixture_check", None, vec!["probe_call"], 101, 0)],
            "STD-E-COR-01",
        ),
    );
    let desc_path = write_descriptor_file(probe.root(), "negative.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let work = TempDir::new("call-negative-work");
    let build_bin = real_themis_build();
    let args = [
        "call",
        "--expected",
        desc_path.as_str(),
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ];
    let output = run_harness(&args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));

    let mut wrong = desc.clone();
    let entries = get_mut(get_mut(&mut wrong, "expected"), "entries");
    let first_entry = match entries {
        Value::Array(items) => &mut items[0],
        _ => panic!("entries"),
    };
    set_field(first_entry, "expected_result", Value::Int(0));
    let wrong_path = write_descriptor_file(probe.root(), "wrong.json", &wrong);
    let wrong_args = [
        "call",
        "--expected",
        wrong_path.as_str(),
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ];
    let output = run_harness(&wrong_args);
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_rejects_driver_without_exercised_call() {
    let probe = ProbeRepo::new("call-no-exercise");
    let fixture_id = "std.core.types/positive/no_exercise";
    let driver_rel = probe.write_driver(
        fixture_id,
        "export version 1 fn fixture_check () -> Int effects none do\n  ret 0\nend\n",
    );
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "positive",
        "STD-COR-01",
        "build",
        Some(source_module_driver("std/core/types.themis", &driver_rel)),
        None,
        positive_expected(vec![entry("fixture_check", None, vec!["probe_call"], 0, 0)]),
    );
    let desc_path = write_descriptor_file(probe.root(), "no_exercise.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let work = TempDir::new("call-no-exercise-work");
    let build_bin = real_themis_build();
    let output = run_harness(&[
        "call",
        "--expected",
        &desc_path,
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
    let checks = json.get("checks").and_then(Value::as_array).unwrap();
    let asm_failed = checks.iter().any(|check| {
        check
            .get("name")
            .and_then(Value::as_str)
            .map(|name| name.starts_with("asm_call"))
            .unwrap_or(false)
            && check.get("ok").and_then(Value::as_bool) == Some(false)
    });
    assert!(asm_failed, "expected failed asm call-trace check");
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_trap_panic_record() {
    let probe = ProbeRepo::new("call-trap");
    let fixture_id = "std.core.types/positive/trap";
    let driver_rel = probe.write_driver(
        fixture_id,
        "fn fixture_trap_helper () -> Unit effects none do\n  let u: Unit = panic invariant_violation 1\n  ret u\nend\nexport version 1 fn fixture_trap () -> Int effects none do\n  let u: Unit = fixture_trap_helper()\n  ret 0\nend\n",
    );
    let expected = object(vec![
        (
            "entries",
            array(vec![entry("fixture_trap", None, vec![], 0, 134)]),
        ),
        ("error_code", Value::Null),
        (
            "trap",
            object(vec![("signal", s("SIGABRT")), ("record", s("placeholder"))]),
        ),
    ]);
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "positive",
        "STD-COR-01",
        "build",
        Some(source_module_driver("std/core/types.themis", &driver_rel)),
        None,
        expected,
    );
    let desc_path = write_descriptor_file(probe.root(), "trap.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let work = TempDir::new("call-trap-work");
    let build_bin = real_themis_build();
    let args = [
        "call",
        "--expected",
        desc_path.as_str(),
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ];
    let output = run_harness(&args);
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
    let stderr = json.get("stderr").and_then(Value::as_str).unwrap();
    assert!(
        stderr.contains("themis-runtime-check:"),
        "observed stderr: {}",
        stderr
    );
    assert!(
        json_text(&json).contains("themis-runtime-check:"),
        "JSON detail/fields should contain observed stderr"
    );
    let prefix = "themis-runtime-check: ";
    let line = stderr
        .lines()
        .find(|line| line.starts_with(prefix))
        .expect("runtime-check line");
    let record = line.strip_prefix(prefix).unwrap().to_string();
    assert!(!record.is_empty());

    let mut fixed = desc.clone();
    let trap = get_mut(get_mut(&mut fixed, "expected"), "trap");
    set_field(trap, "record", s(&record));
    let fixed_path = write_descriptor_file(probe.root(), "trap_fixed.json", &fixed);
    let fixed_args = [
        "call",
        "--expected",
        fixed_path.as_str(),
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-build",
        &build_bin.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ];
    let output = run_harness(&fixed_args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    let stderr = json.get("stderr").and_then(Value::as_str).unwrap();
    assert!(stderr.contains(&format!("{}{}", prefix, record)));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn meta_mode_reads_probe_object() {
    let probe = ProbeRepo::new("meta-mode");
    let out_dir = TempDir::new("meta-object");
    let object_path = build_probe_object(&probe, out_dir.path());
    let output = run_harness(&["meta", "--object", &object_path.to_string_lossy(), "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(
        json.get("module_id").and_then(Value::as_str),
        Some("std.core.types")
    );
    assert_eq!(json.get("generation_id").and_then(Value::as_str), Some("1"));
    let exports = json.get("exports").and_then(Value::as_array).unwrap();
    assert!(exports
        .iter()
        .any(|export| { export.get("export_name").and_then(Value::as_str) == Some("probe_call") }));
    let meta_sha = json.get("meta_sha256").and_then(Value::as_str).unwrap();
    assert!(is_hex64(meta_sha), "meta_sha256={}", meta_sha);

    let bytes = fs::read(&object_path).unwrap();
    let needle = b"\"record_kind\":\"module_meta\"";
    let pos = find_sub(&bytes, needle).expect("find record_kind in object");
    let mut corrupt = bytes.clone();
    corrupt[pos + needle.len() - 2] = b'X';
    let corrupt_path = out_dir.path().join("corrupt.o");
    fs::write(&corrupt_path, corrupt).unwrap();
    let output = run_harness(&["meta", "--object", &corrupt_path.to_string_lossy()]);
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn load01_compares_descriptor_and_runtime_round_trip() {
    let probe = ProbeRepo::new("load01");
    let out_dir = TempDir::new("load01-object");
    let object_path = build_probe_object(&probe, out_dir.path());
    let (spec_path, _spec) = make_spec_index(probe.root());
    let fixture_id = "std.core.types/reloadable/load_01";
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "reloadable",
        "STD-COR-04",
        "run",
        Some(source_standalone("std/core/types.themis")),
        Some("load_01"),
        load01_expected(),
    );
    let desc_path = write_descriptor_file(probe.root(), "load01.json", &desc);
    let output = run_harness(&[
        "load01",
        "--expected",
        &desc_path,
        "--module-object",
        &object_path.to_string_lossy(),
        "--spec-index",
        &spec_path.to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));

    let mut wrong = desc.clone();
    let module_meta = get_mut(get_mut(&mut wrong, "expected"), "module_meta");
    set_field(module_meta, "generation_id", s("2"));
    let wrong_path = write_descriptor_file(probe.root(), "load01_wrong.json", &wrong);
    let output = run_harness(&[
        "load01",
        "--expected",
        &wrong_path,
        "--module-object",
        &object_path.to_string_lossy(),
        "--spec-index",
        &spec_path.to_string_lossy(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn load02_projection_dispatch_and_live_frame() {
    let probe = ProbeRepo::new("load02");
    let out_dir = TempDir::new("load02-object");
    let object_path = build_probe_object(&probe, out_dir.path());
    let (spec_path, _spec) = make_spec_index(probe.root());
    let fixture_id = "std.core.types/reloadable/load_02";
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "reloadable",
        "STD-COR-04",
        "run",
        Some(source_standalone("std/core/types.themis")),
        Some("load_02"),
        load02_expected(),
    );
    let desc_path = write_descriptor_file(probe.root(), "load02.json", &desc);
    let output = run_harness(&[
        "load",
        "--expected",
        &desc_path,
        "--module-object",
        &object_path.to_string_lossy(),
        "--spec-index",
        &spec_path.to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));

    let mut wrong = desc.clone();
    set_field(
        get_mut(&mut wrong, "expected"),
        "dispatch_result",
        Value::Int(1),
    );
    let wrong_path = write_descriptor_file(probe.root(), "load02_wrong.json", &wrong);
    let output = run_harness(&[
        "load",
        "--expected",
        &wrong_path,
        "--module-object",
        &object_path.to_string_lossy(),
        "--spec-index",
        &spec_path.to_string_lossy(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn load03_rejects_third_load() {
    let probe = ProbeRepo::new("load03");
    let out_dir = TempDir::new("load03-object");
    let object_path = build_probe_object(&probe, out_dir.path());
    let (spec_path, _spec) = make_spec_index(probe.root());
    let fixture_id = "std.core.types/reloadable/load_03";
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "reloadable",
        "STD-COR-04",
        "run",
        Some(source_standalone("std/core/types.themis")),
        Some("load_03"),
        load03_expected(),
    );
    let desc_path = write_descriptor_file(probe.root(), "load03.json", &desc);
    let output = run_harness(&[
        "load",
        "--expected",
        &desc_path,
        "--module-object",
        &object_path.to_string_lossy(),
        "--spec-index",
        &spec_path.to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn load04_reclaims_after_release() {
    let probe = ProbeRepo::new("load04");
    let out_dir = TempDir::new("load04-object");
    let object_path = build_probe_object(&probe, out_dir.path());
    let (spec_path, _spec) = make_spec_index(probe.root());
    let fixture_id = "std.core.types/reloadable/load_04";
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "reloadable",
        "STD-COR-04",
        "run",
        Some(source_standalone("std/core/types.themis")),
        Some("load_04"),
        load04_expected(),
    );
    let desc_path = write_descriptor_file(probe.root(), "load04.json", &desc);
    let output = run_harness(&[
        "load",
        "--expected",
        &desc_path,
        "--module-object",
        &object_path.to_string_lossy(),
        "--spec-index",
        &spec_path.to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn check_capability_refusal() {
    let probe = ProbeRepo::new("check-refusal");
    let source_rel = "tests/stdlib/modules/std.core.types/refusal/bad_src.themis";
    probe.write_file(
        source_rel,
        "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  export version 1 fn probe_bad () -> Int effects none do\n    ret true\n  end\nend\n",
    );
    let fixture_id = "std.core.types/refusal/bad_src";
    let desc = descriptor(
        fixture_id,
        "std.core.types",
        "refusal",
        "STD-COR-01",
        "check",
        Some(source_standalone(source_rel)),
        None,
        check_expected("themis-check", "TYP-RETURN-MISMATCH"),
    );
    let desc_path = write_descriptor_file(probe.root(), "refusal.json", &desc);
    let (spec_path, _spec) = make_spec_index(probe.root());
    let themis_check = real_repo_root().join("compiler/target/release/themis-check");
    let work = TempDir::new("check-refusal-work");
    let output = run_harness(&[
        "check",
        "--expected",
        &desc_path,
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-check",
        &themis_check.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));

    let mut wrong = desc.clone();
    set_field(
        get_mut(&mut wrong, "expected"),
        "diagnostic_code",
        s("TYP-MISMATCH"),
    );
    let wrong_path = write_descriptor_file(probe.root(), "refusal_wrong.json", &wrong);
    let output = run_harness(&[
        "check",
        "--expected",
        &wrong_path,
        "--repo-root",
        &probe.root_string(),
        "--spec-index",
        &spec_path.to_string_lossy(),
        "--themis-check",
        &themis_check.to_string_lossy(),
        "--work-dir",
        &work.path().to_string_lossy(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
const CLOCK_MODULE: &str = "module m id \"std.time.clock\" generation 1 aliasing tree_borrows do\n  fn raw_now () -> Int effects none do\n    ret 7\n  end\n  export version 1 fn probe_now () -> Int effects none do\n    let t: Int = raw_now()\n    ret 0\n  end\nend\n";

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn clock_probe(label: &str) -> (ProbeRepo, String) {
    let probe = ProbeRepo::new(label);
    probe.write_file("std/time/clock.themis", CLOCK_MODULE);
    let fixture_id = "std.time.clock/positive/fixture_positive";
    let driver_rel = probe.write_driver(
        fixture_id,
        "export version 1 fn fixture_check () -> Int effects none do\n  ret probe_now()\nend\n",
    );
    let desc = descriptor(
        fixture_id,
        "std.time.clock",
        "positive",
        "STD-TIM-01",
        "build",
        Some(source_module_driver("std/time/clock.themis", &driver_rel)),
        None,
        positive_expected(vec![entry("fixture_check", None, vec!["probe_now"], 0, 0)]),
    );
    let desc_path = write_descriptor_file(probe.root(), "positive.json", &desc);
    (probe, desc_path)
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn host_bindings_manifest(function: &str, host_symbol: &str) -> String {
    format!(
        "{{\n  \"schema\": \"themis.host_bindings\",\n  \"schema_version\": \"0.0.2\",\n  \"abi_artifact_version\": \"0.6.0\",\n  \"bindings\": [\n    {{\"module_id\": \"std.time.clock\", \"function\": \"{}\", \"host_symbol\": \"{}\", \"signature\": {{\"params\": [], \"result\": \"i64\"}}}}\n  ]\n}}\n",
        function, host_symbol
    )
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
fn run_call_probe(
    probe: &ProbeRepo,
    desc_path: &str,
    work: &TempDir,
    bindings: Option<&Path>,
) -> Output {
    let (spec_path, _spec) = make_spec_index(probe.root());
    let build_bin = real_themis_build();
    let mut args: Vec<String> = vec![
        "call".to_string(),
        "--expected".to_string(),
        desc_path.to_string(),
        "--repo-root".to_string(),
        probe.root_string(),
        "--spec-index".to_string(),
        spec_path.to_string_lossy().to_string(),
        "--themis-build".to_string(),
        build_bin.to_string_lossy().to_string(),
        "--work-dir".to_string(),
        work.path().to_string_lossy().to_string(),
    ];
    if let Some(path) = bindings {
        args.push("--host-bindings".to_string());
        args.push(path.to_string_lossy().to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_harness(&refs)
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_host_bindings_default_manifest_emits_host_call() {
    let (probe, desc_path) = clock_probe("call-host-default");
    probe.write_file(
        "std/host-bindings.json",
        &host_bindings_manifest("raw_now", "themis_rt_clock_wall"),
    );
    let work = TempDir::new("call-host-default-work");
    let output = run_call_probe(&probe, &desc_path, &work, None);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    let asm = fs::read_to_string(work.path().join("std.time.clock.s")).unwrap();
    assert!(
        line_calls_symbol(&asm, "_themis_rt_clock_wall"),
        "asm missing host call:\n{}",
        asm
    );
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_host_bindings_explicit_flag_emits_host_call() {
    let (probe, desc_path) = clock_probe("call-host-explicit");
    let manifest_path = probe.root().join("explicit-bindings.json");
    fs::write(
        &manifest_path,
        host_bindings_manifest("raw_now", "themis_rt_clock_wall"),
    )
    .unwrap();
    let work = TempDir::new("call-host-explicit-work");
    let output = run_call_probe(&probe, &desc_path, &work, Some(&manifest_path));
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    let asm = fs::read_to_string(work.path().join("std.time.clock.s")).unwrap();
    assert!(
        line_calls_symbol(&asm, "_themis_rt_clock_wall"),
        "asm missing host call:\n{}",
        asm
    );
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_without_host_bindings_stays_local() {
    let (probe, desc_path) = clock_probe("call-host-none");
    let work = TempDir::new("call-host-none-work");
    let output = run_call_probe(&probe, &desc_path, &work, None);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(true));
    let asm = fs::read_to_string(work.path().join("std.time.clock.s")).unwrap();
    assert!(!asm.contains("_themis_rt_clock_wall"));
    assert!(
        asm.contains("themis_fn_std_x2etime_x2eclock__std_x2etime_x2eclock_x2ffn_x230"),
        "asm missing local raw_now function:\n{}",
        asm
    );
    assert!(
        line_calls_symbol(&asm, "_themis_std_x2etime_x2eclock__probe_x5fnow"),
        "asm missing local probe_now call:\n{}",
        asm
    );
}

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
#[test]
fn call_bad_host_bindings_manifest_fails_build() {
    let (probe, desc_path) = clock_probe("call-host-bad");
    let manifest_path = probe.root().join("bad-bindings.json");
    fs::write(
        &manifest_path,
        host_bindings_manifest("raw_now", "themis_rt_no_such_symbol"),
    )
    .unwrap();
    let work = TempDir::new("call-host-bad-work");
    let output = run_call_probe(&probe, &desc_path, &work, Some(&manifest_path));
    assert_eq!(output.status.code(), Some(1));
    let json = harness_json(&output);
    assert_eq!(json.get("ok").and_then(Value::as_bool), Some(false));
    assert!(
        json_text(&json).contains("LLVM-E-BINDINGS-SYMBOL"),
        "missing build code:\n{}",
        json_text(&json)
    );
}

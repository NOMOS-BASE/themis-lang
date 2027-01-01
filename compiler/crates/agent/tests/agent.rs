// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::io::Write;
use std::process::{Command, Stdio};

use themis_agent::AgentHost;
use themis_tir::{parse_json_strict, sha256_hex, Value, CANONICAL_FORM_VERSION};

const SOURCE: &str = "module m id \"themis.demo.core\" generation 1 aliasing tree_borrows do\n  fn helper (x: Int) -> Int effects none do\n    ret x\n  end\n  fn main () -> Int effects none do\n    ret helper(1)\n  end\nend\n";

const MAIN_ID: &str = "themis.demo.core/fn#1";
const HELPER_ID: &str = "themis.demo.core/fn#0";

const ERROR_CODES: [&str; 9] = [
    "AGENT-ERR-SCHEMA",
    "AGENT-ERR-UNKNOWN-OP",
    "AGENT-ERR-UNAUTHORIZED",
    "AGENT-ERR-INVALID-PATCH",
    "AGENT-ERR-NON-CANONICAL-TIR",
    "AGENT-ERR-NOT-FOUND",
    "AGENT-ERR-UNSUPPORTED",
    "AGENT-ERR-INTERNAL",
    "AGENT-ERR-TIMEOUT",
];

const DIAG_KEYS: [&str; 12] = [
    "schema_version",
    "code",
    "severity",
    "category",
    "span",
    "subject",
    "expected",
    "actual",
    "constraints",
    "related",
    "remediation",
    "rendered",
];

const SPAN_KEYS: [&str; 7] = [
    "file",
    "start_byte",
    "end_byte",
    "start_line",
    "start_col",
    "end_line",
    "end_col",
];

fn jstr(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn req(request_id: &str, op: &str, parameters: &str) -> String {
    format!(
        "{{\"record_kind\":\"themis.agent_request.v1\",\"schema_version\":\"1.0\",\"canonicalization_version\":\"jcs-rfc8785-1\",\"request_id\":{},\"op\":{},\"parameters\":{}}}",
        jstr(request_id),
        jstr(op),
        parameters
    )
}

fn object_keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value.as_object().expect("object").keys().cloned().collect();
    keys.sort();
    keys
}

fn asser_array_of_strings(value: &Value) {
    for item in value.as_array().expect("array") {
        assert!(item.as_str().is_some());
    }
}

fn assert_span_shape(span: &Value) {
    let keys = object_keys(span);
    let mut expected: Vec<String> = SPAN_KEYS.iter().map(|key| key.to_string()).collect();
    expected.sort();
    assert_eq!(keys, expected);
    assert!(!span.get("file").and_then(Value::as_str).unwrap().is_empty());
    for key in [
        "start_byte",
        "end_byte",
        "start_line",
        "start_col",
        "end_line",
        "end_col",
    ] {
        assert!(span.get(key).and_then(Value::as_i64).is_some());
    }
}

fn assert_diagnostic_shape(diag: &Value) {
    let keys = object_keys(diag);
    let mut expected: Vec<String> = DIAG_KEYS.iter().map(|key| key.to_string()).collect();
    expected.sort();
    assert_eq!(keys, expected);
    assert_eq!(
        diag.get("schema_version").and_then(Value::as_str),
        Some("1.2")
    );
    assert!(diag.get("code").and_then(Value::as_str).is_some());
    assert!(diag.get("rendered").and_then(Value::as_str).is_some());
    assert_span_shape(diag.get("span").unwrap());
    assert!(matches!(
        diag.get("subject").unwrap(),
        Value::Null | Value::String(_)
    ));
    asser_array_of_strings(diag.get("expected").unwrap());
    asser_array_of_strings(diag.get("constraints").unwrap());
    for related in diag.get("related").and_then(Value::as_array).unwrap() {
        assert_span_shape(related);
    }
    match diag.get("remediation").unwrap() {
        Value::Null => {}
        Value::Object(remediation) => {
            let keys = object_keys(&Value::Object(remediation.clone()));
            assert_eq!(keys, vec!["applicability", "replacement", "span"]);
            assert_eq!(
                remediation.get("span").unwrap().get("file"),
                Some(&Value::Null)
            );
            let applicability = remediation
                .get("applicability")
                .and_then(Value::as_str)
                .unwrap();
            assert!(themis_diag_adapt::diagnostic::APPLICABILITY_GRADES.contains(&applicability));
        }
        _ => panic!("bad remediation"),
    }
}

fn post(host: &mut AgentHost, request: &str) -> (Vec<u8>, Value) {
    let bytes = host.handle_bytes(request.as_bytes());
    assert!(!bytes.ends_with(b"\n"));
    let value = parse_json_strict(&bytes).expect("canonical response bytes");
    assert_eq!(
        value.get("record_kind").and_then(Value::as_str),
        Some("themis.agent_response.v1")
    );
    assert_eq!(
        value.get("schema_version").and_then(Value::as_str),
        Some("1.0")
    );
    assert_eq!(
        value
            .get("canonicalization_version")
            .and_then(Value::as_str),
        Some("jcs-rfc8785-1")
    );
    assert!(value.get("request_id").and_then(Value::as_str).is_some());
    assert!(matches!(
        value.get("op").unwrap(),
        Value::Null | Value::String(_)
    ));
    let ok = value
        .get("ok")
        .and_then(Value::as_bool)
        .expect("ok boolean");
    if ok {
        assert!(value.get("result").and_then(Value::as_object).is_some());
        assert!(value.get("error").is_none());
    } else {
        assert!(value.get("result").is_none());
        let error = value.get("error").expect("error object");
        let keys = object_keys(error);
        assert_eq!(keys, vec!["code", "details", "message"]);
        let code = error.get("code").and_then(Value::as_str).unwrap();
        assert!(ERROR_CODES.contains(&code));
        assert!(!error
            .get("message")
            .and_then(Value::as_str)
            .unwrap()
            .is_empty());
        assert!(matches!(
            error.get("details").unwrap(),
            Value::Null | Value::Object(_)
        ));
    }
    (bytes, value)
}

fn call(host: &mut AgentHost, request_id: &str, op: &str, parameters: &str) -> Value {
    let request = req(request_id, op, parameters);
    let (_, value) = post(host, &request);
    assert_eq!(
        value.get("request_id").and_then(Value::as_str),
        Some(request_id)
    );
    assert_eq!(value.get("op").and_then(Value::as_str), Some(op));
    value
}

fn result_of(host: &mut AgentHost, request_id: &str, op: &str, parameters: &str) -> Value {
    let value = call(host, request_id, op, parameters);
    assert_eq!(value.get("ok").and_then(Value::as_bool), Some(true));
    value.get("result").expect("result").clone()
}

fn error_of(host: &mut AgentHost, request_id: &str, op: &str, parameters: &str) -> Value {
    let value = call(host, request_id, op, parameters);
    assert_eq!(value.get("ok").and_then(Value::as_bool), Some(false));
    value.get("error").expect("error").clone()
}

fn host_with_source(source: &str) -> (AgentHost, String) {
    let mut host = AgentHost::new();
    let revision = host.register_source(source);
    (host, revision)
}

fn result_array<'a>(result: &'a Value, key: &str) -> &'a Vec<Value> {
    result.get(key).and_then(Value::as_array).expect(key)
}

fn run_cli(args: &[&str], stdin: &[u8]) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_themis-agent"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn CLI");
    if let Some(mut pipe) = child.stdin.take() {
        let _ = pipe.write_all(stdin);
    }
    let output = child.wait_with_output().expect("CLI output");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).expect("stdout utf8"),
        String::from_utf8(output.stderr).expect("stderr utf8"),
    )
}

#[test]
fn parse_validate_valid_source_roundtrip() {
    let mut host = AgentHost::new();
    let result = result_of(
        &mut host,
        "req-parse-001",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    );
    assert_eq!(result.get("valid"), Some(&Value::Bool(true)));
    let revision = result
        .get("source_revision")
        .and_then(Value::as_str)
        .unwrap();
    assert_eq!(
        revision,
        format!("sha256:{}", sha256_hex(SOURCE.as_bytes()))
    );
    assert_eq!(revision.len(), 71);
    assert!(result_array(&result, "diagnostics").is_empty());
    let canonical = result
        .get("canonical_source")
        .and_then(Value::as_str)
        .unwrap();
    assert!(canonical.starts_with("module m id \"themis.demo.core\""));
    let symbols = result_of(
        &mut host,
        "req-sym-001",
        "query_symbols",
        &format!("{{\"source_revision\":{},\"module\":null}}", jstr(revision)),
    );
    assert!(!result_array(&symbols, "symbols").is_empty());
}

#[test]
fn parse_validate_invalid_source_returns_diagnostics() {
    let mut host = AgentHost::new();
    let invalid = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none\n    ret 1\n  end\nend\n";
    let result = result_of(
        &mut host,
        "req-parse-bad",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(invalid)),
    );
    assert_eq!(result.get("valid"), Some(&Value::Bool(false)));
    assert_eq!(result.get("canonical_source"), Some(&Value::Null));
    let diagnostics = result_array(&result, "diagnostics");
    assert!(!diagnostics.is_empty());
    for diagnostic in diagnostics {
        assert_diagnostic_shape(diagnostic);
    }
    let revision = result
        .get("source_revision")
        .and_then(Value::as_str)
        .unwrap();
    let symbols = result_of(
        &mut host,
        "req-sym-empty",
        "query_symbols",
        &format!("{{\"source_revision\":{},\"module\":null}}", jstr(revision)),
    );
    assert!(result_array(&symbols, "symbols").is_empty());
}

#[test]
fn parse_validate_remediation_projection_has_null_file() {
    let mut host = AgentHost::new();
    let invalid = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none\n    ret 1\n  end\nend\n";
    let result = result_of(
        &mut host,
        "req-parse-rem",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(invalid)),
    );
    let diagnostics = result_array(&result, "diagnostics");
    let with_remediation = diagnostics
        .iter()
        .find(|diagnostic| matches!(diagnostic.get("remediation").unwrap(), Value::Object(_)))
        .expect("parser diagnostic with remediation");
    assert_diagnostic_shape(with_remediation);
    let remediation = with_remediation.get("remediation").unwrap();
    assert_eq!(
        remediation.get("span").unwrap().get("file"),
        Some(&Value::Null)
    );
}

#[test]
fn parse_validate_deterministic_bytes_and_envelope() {
    let mut host = AgentHost::new();
    let request = req(
        "req-det-001",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    );
    let (first, _) = post(&mut host, &request);
    let (second, _) = post(&mut host, &request);
    assert_eq!(first, second);
    let value = parse_json_strict(&first).unwrap();
    assert_eq!(
        object_keys(&value),
        vec![
            "canonicalization_version",
            "ok",
            "op",
            "record_kind",
            "request_id",
            "result",
            "schema_version"
        ]
    );
}

#[test]
fn query_symbols_kinds_filter_and_order() {
    let (mut host, revision) = host_with_source(SOURCE);
    let result = result_of(
        &mut host,
        "req-sym-002",
        "query_symbols",
        &format!(
            "{{\"source_revision\":{},\"module\":null}}",
            jstr(&revision)
        ),
    );
    let symbols = result_array(&result, "symbols");
    let ids: Vec<&str> = symbols
        .iter()
        .map(|symbol| symbol.get("symbol_id").and_then(Value::as_str).unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted);
    let helper = symbols
        .iter()
        .find(|symbol| symbol.get("name").and_then(Value::as_str) == Some("helper"))
        .unwrap();
    assert_eq!(
        helper.get("symbol_id").and_then(Value::as_str),
        Some(HELPER_ID)
    );
    assert_eq!(helper.get("kind").and_then(Value::as_str), Some("function"));
    assert_eq!(helper.get("signature"), Some(&Value::Null));
    let filtered = result_of(
        &mut host,
        "req-sym-filter",
        "query_symbols",
        &format!(
            "{{\"source_revision\":{},\"module\":\"themis.demo.core/fn\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(result_array(&filtered, "symbols").len(), 2);
}

#[test]
fn query_symbols_missing_revision_is_not_found() {
    let mut host = AgentHost::new();
    let missing = format!("sha256:{}", "0".repeat(64));
    let error = error_of(
        &mut host,
        "req-sym-missing",
        "query_symbols",
        &format!("{{\"source_revision\":{},\"module\":null}}", jstr(&missing)),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
    let details = error.get("details").unwrap();
    assert_eq!(
        details.get("kind").and_then(Value::as_str),
        Some("source_revision")
    );
    assert_eq!(
        details.get("subject_id").and_then(Value::as_str),
        Some(missing.as_str())
    );
}

#[test]
fn query_references_incoming_outgoing_and_declaration() {
    let (mut host, revision) = host_with_source(SOURCE);
    let outgoing = result_of(
        &mut host,
        "req-ref-out",
        "query_references",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":{},\"direction\":\"outgoing\"}}",
            jstr(&revision),
            jstr(MAIN_ID)
        ),
    );
    let refs = result_array(&outgoing, "references");
    assert!(refs.iter().any(|reference| {
        reference.get("kind").and_then(Value::as_str) == Some("call")
            && reference.get("to_symbol_id").and_then(Value::as_str) == Some(HELPER_ID)
    }));
    assert!(refs.iter().any(|reference| {
        reference.get("kind").and_then(Value::as_str) == Some("declaration")
            && reference.get("from_symbol_id").and_then(Value::as_str) == Some(MAIN_ID)
    }));
    let incoming = result_of(
        &mut host,
        "req-ref-in",
        "query_references",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":{},\"direction\":\"incoming\"}}",
            jstr(&revision),
            jstr(HELPER_ID)
        ),
    );
    let refs = result_array(&incoming, "references");
    assert!(refs.iter().any(|reference| {
        reference.get("kind").and_then(Value::as_str) == Some("call")
            && reference.get("from_symbol_id").and_then(Value::as_str) == Some(MAIN_ID)
    }));
    for reference in refs {
        assert_span_shape(reference.get("span").unwrap());
    }
}

#[test]
fn query_references_missing_symbol_is_not_found() {
    let (mut host, revision) = host_with_source(SOURCE);
    let error = error_of(
        &mut host,
        "req-ref-missing",
        "query_references",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":\"no/such#0\",\"direction\":\"incoming\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("kind")
            .and_then(Value::as_str),
        Some("symbol_id")
    );
}

#[test]
fn query_call_graph_directions_and_missing_root() {
    let (mut host, revision) = host_with_source(SOURCE);
    let all = result_of(
        &mut host,
        "req-graph-all",
        "query_call_graph",
        &format!(
            "{{\"source_revision\":{},\"root_symbol_id\":null,\"direction\":\"both\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(all.get("root_symbol_id"), Some(&Value::Null));
    let edges = result_array(&all, "edges");
    assert_eq!(edges.len(), 1);
    assert_eq!(
        edges[0].get("caller_symbol_id").and_then(Value::as_str),
        Some(MAIN_ID)
    );
    assert_eq!(
        edges[0].get("callee_symbol_id").and_then(Value::as_str),
        Some(HELPER_ID)
    );
    assert_span_shape(edges[0].get("site_span").unwrap());
    let nodes = result_array(&all, "nodes");
    assert_eq!(nodes.len(), 2);
    let incoming = result_of(
        &mut host,
        "req-graph-in",
        "query_call_graph",
        &format!(
            "{{\"source_revision\":{},\"root_symbol_id\":{},\"direction\":\"incoming\"}}",
            jstr(&revision),
            jstr(HELPER_ID)
        ),
    );
    assert_eq!(result_array(&incoming, "edges").len(), 1);
    assert_eq!(result_array(&incoming, "nodes").len(), 2);
    let outgoing = result_of(
        &mut host,
        "req-graph-out",
        "query_call_graph",
        &format!(
            "{{\"source_revision\":{},\"root_symbol_id\":{},\"direction\":\"outgoing\"}}",
            jstr(&revision),
            jstr(MAIN_ID)
        ),
    );
    assert_eq!(result_array(&outgoing, "edges").len(), 1);
    let both = result_of(
        &mut host,
        "req-graph-both",
        "query_call_graph",
        &format!(
            "{{\"source_revision\":{},\"root_symbol_id\":{},\"direction\":\"both\"}}",
            jstr(&revision),
            jstr(MAIN_ID)
        ),
    );
    assert_eq!(result_array(&both, "edges").len(), 1);
    let error = error_of(
        &mut host,
        "req-graph-missing",
        "query_call_graph",
        &format!(
            "{{\"source_revision\":{},\"root_symbol_id\":\"missing\",\"direction\":\"both\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
}

#[test]
fn query_dependencies_call_type_capability_effect() {
    let (mut host, revision) = host_with_source(SOURCE);
    let result = result_of(
        &mut host,
        "req-deps-main",
        "query_dependencies",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":{}}}",
            jstr(&revision),
            jstr(MAIN_ID)
        ),
    );
    let deps = result_array(&result, "dependencies");
    assert!(deps.iter().any(|dep| {
        dep.get("dependent_symbol_id").and_then(Value::as_str) == Some(MAIN_ID)
            && dep.get("dependency_symbol_id").and_then(Value::as_str) == Some(HELPER_ID)
            && dep.get("kind").and_then(Value::as_str) == Some("call")
    }));
    let cap_source = "module m id \"themis.cap.core\" generation 1 aliasing tree_borrows do\n  capability fs filesystem\n  grant fs at boundary main\n  fn keep (c: capability fs) -> capability fs effects filesystem do\n    ret c\n  end\nend\n";
    let cap_rev = host.register_source(cap_source);
    let cap_result = result_of(
        &mut host,
        "req-deps-cap",
        "query_dependencies",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":null}}",
            jstr(&cap_rev)
        ),
    );
    let deps = result_array(&cap_result, "dependencies");
    assert!(deps
        .iter()
        .any(|dep| dep.get("kind").and_then(Value::as_str) == Some("capability")));
    assert!(deps
        .iter()
        .any(|dep| dep.get("kind").and_then(Value::as_str) == Some("effect")));
    let type_source = "module m id \"themis.type.core\" generation 1 aliasing tree_borrows do\n  record pt { x: Int }\n  fn f (p: pt) -> Int effects none do\n    ret 1\n  end\nend\n";
    let type_rev = host.register_source(type_source);
    let type_result = result_of(
        &mut host,
        "req-deps-type",
        "query_dependencies",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":null}}",
            jstr(&type_rev)
        ),
    );
    let deps = result_array(&type_result, "dependencies");
    assert!(deps
        .iter()
        .any(|dep| dep.get("kind").and_then(Value::as_str) == Some("type")));
}

#[test]
fn query_dependencies_missing_symbol_is_not_found() {
    let (mut host, revision) = host_with_source(SOURCE);
    let error = error_of(
        &mut host,
        "req-deps-missing",
        "query_dependencies",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":\"missing\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
}

#[test]
fn inspect_types_functions_records_enums_consts() {
    let (mut host, revision) = host_with_source(SOURCE);
    let result = result_of(
        &mut host,
        "req-types-fn",
        "inspect_types",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":{}}}",
            jstr(&revision),
            jstr(HELPER_ID)
        ),
    );
    let entries = result_array(&result, "entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].get("subject_kind").and_then(Value::as_str),
        Some("function")
    );
    assert_eq!(
        entries[0].get("type_text").and_then(Value::as_str),
        Some("fn(Int) -> Int")
    );
    assert_eq!(
        entries[0].get("type_kind").and_then(Value::as_str),
        Some("fn")
    );
    let decl_source = "module m id \"themis.types.core\" generation 1 aliasing tree_borrows do\n  record pt { x: Int, y: Int }\n  enum Color { Red, Blue }\n  const k: Int = 1 budget 10\nend\n";
    let decl_rev = host.register_source(decl_source);
    let decl_result = result_of(
        &mut host,
        "req-types-decl",
        "inspect_types",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":null}}",
            jstr(&decl_rev)
        ),
    );
    let entries = result_array(&decl_result, "entries");
    assert!(entries.iter().any(|entry| {
        entry.get("type_kind").and_then(Value::as_str) == Some("record")
            && entry
                .get("type_text")
                .and_then(Value::as_str)
                .unwrap()
                .starts_with("record {")
    }));
    assert!(entries
        .iter()
        .any(|entry| entry.get("type_kind").and_then(Value::as_str) == Some("enum")));
    assert!(entries
        .iter()
        .any(|entry| entry.get("type_kind").and_then(Value::as_str) == Some("const")));
    let error = error_of(
        &mut host,
        "req-types-missing",
        "inspect_types",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":\"missing\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
}

#[test]
fn inspect_effects_capabilities_and_regions() {
    let cap_source = "module m id \"themis.cap.core\" generation 1 aliasing tree_borrows do\n  capability fs filesystem\n  grant fs at boundary main\n  fn keep (c: capability fs) -> capability fs effects filesystem do\n    ret c\n  end\nend\n";
    let (mut host, revision) = host_with_source(cap_source);
    let result = result_of(
        &mut host,
        "req-effects",
        "inspect_effects_capabilities",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":null}}",
            jstr(&revision)
        ),
    );
    let entries = result_array(&result, "entries");
    assert_eq!(entries.len(), 1);
    let effects = entries[0].get("effects").and_then(Value::as_array).unwrap();
    assert_eq!(effects[0].as_str(), Some("filesystem"));
    let capabilities = entries[0]
        .get("capabilities")
        .and_then(Value::as_array)
        .unwrap();
    assert!(capabilities
        .iter()
        .any(|value| value.as_str() == Some("fs")));
    let region_source = "module m id \"themis.reg.core\" generation 1 aliasing tree_borrows do\n  fn one [region a] (x: borrow a Int) -> borrow a Int effects none do\n    ret x\n  end\nend\n";
    let region_rev = host.register_source(region_source);
    let region_result = result_of(
        &mut host,
        "req-regions",
        "inspect_effects_capabilities",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":null}}",
            jstr(&region_rev)
        ),
    );
    let entries = result_array(&region_result, "entries");
    let regions = entries[0].get("regions").and_then(Value::as_array).unwrap();
    assert!(regions.iter().any(|value| value.as_str() == Some("a")));
}

#[test]
fn inspect_ownership_lifetimes_borrows_and_modifiers() {
    let region_source = "module m id \"themis.own.core\" generation 1 aliasing tree_borrows do\n  fn one [region a] (x: borrow a Int) -> borrow a Int effects none do\n    ret x\n  end\nend\n";
    let (mut host, revision) = host_with_source(region_source);
    let result = result_of(
        &mut host,
        "req-own-region",
        "inspect_ownership_lifetimes",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":null}}",
            jstr(&revision)
        ),
    );
    let entries = result_array(&result, "entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].get("ownership_state").and_then(Value::as_str),
        Some("owned")
    );
    assert_eq!(entries[0].get("scope").and_then(Value::as_str), Some("one"));
    assert_eq!(entries[0].get("region").and_then(Value::as_str), Some("a"));
    let borrows = entries[0].get("borrows").and_then(Value::as_array).unwrap();
    assert!(!borrows.is_empty());
    assert_eq!(
        borrows[0].get("mode").and_then(Value::as_str),
        Some("shared")
    );
    assert_span_shape(borrows[0].get("span").unwrap());
    let move_source = "module m id \"themis.move.core\" generation 1 aliasing tree_borrows do\n  fn sink (move t: linear Int) -> linear Int effects none do\n    ret t\n  end\nend\n";
    let move_rev = host.register_source(move_source);
    let move_result = result_of(
        &mut host,
        "req-own-move",
        "inspect_ownership_lifetimes",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":null}}",
            jstr(&move_rev)
        ),
    );
    let entries = result_array(&move_result, "entries");
    assert_eq!(
        entries[0].get("ownership_state").and_then(Value::as_str),
        Some("moved")
    );
}

#[test]
fn inspect_ownership_missing_symbol_is_not_found() {
    let (mut host, revision) = host_with_source(SOURCE);
    let error = error_of(
        &mut host,
        "req-own-missing",
        "inspect_ownership_lifetimes",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":\"missing\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
}

#[test]
fn apply_typed_patch_symbol_replace_roundtrip_and_diff() {
    let (mut host, revision) = host_with_source(SOURCE);
    let params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"symbol_id\":{}}},\"text\":\"entry\",\"expected_old_hash\":{}}}]}}",
        jstr(&revision),
        jstr(MAIN_ID),
        jstr(&sha256_hex(b"main"))
    );
    let result = result_of(&mut host, "req-patch-001", "apply_typed_patch", &params);
    let new_revision = result
        .get("source_revision")
        .and_then(Value::as_str)
        .unwrap();
    assert_ne!(new_revision, revision);
    let applied = result_array(&result, "applied_patches");
    assert_eq!(applied.len(), 1);
    assert_eq!(
        applied[0].get("old_hash").and_then(Value::as_str),
        Some(sha256_hex(b"main").as_str())
    );
    assert_eq!(
        applied[0].get("new_hash").and_then(Value::as_str),
        Some(sha256_hex(b"entry").as_str())
    );
    assert!(result_array(&result, "diagnostics").is_empty());
    let symbols = result_of(
        &mut host,
        "req-patch-symbols",
        "query_symbols",
        &format!(
            "{{\"source_revision\":{},\"module\":null}}",
            jstr(new_revision)
        ),
    );
    assert!(result_array(&symbols, "symbols").iter().any(|symbol| {
        symbol.get("symbol_id").and_then(Value::as_str) == Some(MAIN_ID)
            && symbol.get("name").and_then(Value::as_str) == Some("entry")
    }));
    let diff = result_of(
        &mut host,
        "req-patch-diff",
        "semantic_diff",
        &format!(
            "{{\"base_source_revision\":{},\"target_source_revision\":{}}}",
            jstr(&revision),
            jstr(new_revision)
        ),
    );
    let semantic = diff.get("semantic").unwrap();
    assert_eq!(
        semantic.get("semantic_equivalent"),
        Some(&Value::Bool(false))
    );
    let kinds = semantic
        .get("change_kinds")
        .and_then(Value::as_array)
        .unwrap();
    assert!(kinds
        .iter()
        .any(|kind| kind.as_str() == Some("observable_semantic_change")));
    assert!(!kinds
        .iter()
        .any(|kind| kind.as_str() == Some("contract_change")));
}

#[test]
fn apply_typed_patch_span_replace_with_expected_hash() {
    let (mut host, revision) = host_with_source(SOURCE);
    let start = SOURCE.find("ret x").unwrap();
    let end = start + "ret x".len();
    let old_hash = sha256_hex(b"ret x");
    let params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"span\":{{\"file\":\"main.ans\",\"start_byte\":{},\"end_byte\":{},\"start_line\":3,\"start_col\":5,\"end_line\":3,\"end_col\":10}}}},\"text\":\"ret 9\",\"expected_old_hash\":{}}}]}}",
        jstr(&revision),
        start,
        end,
        jstr(&old_hash)
    );
    let result = result_of(&mut host, "req-patch-span", "apply_typed_patch", &params);
    let new_revision = result
        .get("source_revision")
        .and_then(Value::as_str)
        .unwrap();
    let new_source = format!("{}ret 9{}", &SOURCE[..start], &SOURCE[end..]);
    assert_eq!(
        new_revision,
        format!("sha256:{}", sha256_hex(new_source.as_bytes()))
    );
    let applied = result_array(&result, "applied_patches");
    assert_eq!(
        applied[0].get("new_hash").and_then(Value::as_str),
        Some(sha256_hex(b"ret 9").as_str())
    );
}

#[test]
fn apply_typed_patch_expected_old_hash_mismatch_rejected() {
    let (mut host, revision) = host_with_source(SOURCE);
    let params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"symbol_id\":{}}},\"text\":\"identity\",\"expected_old_hash\":{}}}]}}",
        jstr(&revision),
        jstr(HELPER_ID),
        jstr(&"0".repeat(64))
    );
    let error = error_of(&mut host, "req-patch-hash", "apply_typed_patch", &params);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-INVALID-PATCH")
    );
    let details = error.get("details").unwrap();
    assert_eq!(details.get("patch_index").and_then(Value::as_i64), Some(0));
    assert!(details
        .get("diagnostics")
        .and_then(Value::as_array)
        .unwrap()
        .is_empty());
}

#[test]
fn apply_typed_patch_typecheck_failure_is_atomic() {
    let (mut host, revision) = host_with_source(SOURCE);
    let start = SOURCE.find("ret x").unwrap();
    let end = start + "ret x".len();
    let params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"span\":{{\"file\":\"main.ans\",\"start_byte\":{},\"end_byte\":{},\"start_line\":3,\"start_col\":5,\"end_line\":3,\"end_col\":10}}}},\"text\":\"ret true\",\"expected_old_hash\":null}}]}}",
        jstr(&revision),
        start,
        end
    );
    let error = error_of(&mut host, "req-patch-atomic", "apply_typed_patch", &params);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-INVALID-PATCH")
    );
    let details = error.get("details").unwrap();
    assert_eq!(details.get("patch_index").and_then(Value::as_i64), Some(0));
    let diagnostics = details
        .get("diagnostics")
        .and_then(Value::as_array)
        .unwrap();
    assert!(!diagnostics.is_empty());
    for diagnostic in diagnostics {
        assert_diagnostic_shape(diagnostic);
        assert_eq!(
            diagnostic.get("severity").and_then(Value::as_str),
            Some("error")
        );
    }
    let symbols = result_of(
        &mut host,
        "req-patch-original",
        "query_symbols",
        &format!(
            "{{\"source_revision\":{},\"module\":null}}",
            jstr(&revision)
        ),
    );
    assert!(!result_array(&symbols, "symbols").is_empty());
}

#[test]
fn apply_typed_patch_schema_errors() {
    let (mut host, revision) = host_with_source(SOURCE);
    let bad_op = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"rename\",\"target\":{{\"symbol_id\":{}}},\"text\":\"x\",\"expected_old_hash\":null}}]}}",
        jstr(&revision),
        jstr(HELPER_ID)
    );
    let error = error_of(&mut host, "req-patch-schema1", "apply_typed_patch", &bad_op);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(4)
    );
    let two_keys = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"symbol_id\":{},\"path\":\"x.ans\"}},\"text\":\"x\",\"expected_old_hash\":null}}]}}",
        jstr(&revision),
        jstr(HELPER_ID)
    );
    let error = error_of(
        &mut host,
        "req-patch-schema2",
        "apply_typed_patch",
        &two_keys,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    let delete_text = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"delete\",\"target\":{{\"symbol_id\":{}}},\"text\":\"x\",\"expected_old_hash\":null}}]}}",
        jstr(&revision),
        jstr(HELPER_ID)
    );
    let error = error_of(
        &mut host,
        "req-patch-schema3",
        "apply_typed_patch",
        &delete_text,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    let empty_patches = format!("{{\"source_revision\":{},\"patches\":[]}}", jstr(&revision));
    let error = error_of(
        &mut host,
        "req-patch-schema4",
        "apply_typed_patch",
        &empty_patches,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
}

#[test]
fn apply_typed_patch_negative_list_authority() {
    let (mut host, revision) = host_with_source(SOURCE);
    let cases = [
        (
            "policy/THEMIS-GOVERNANCE-POLICY.md",
            "N-02",
            "promotion policy",
        ),
        ("/etc/passwd", "N-01", "ANS source"),
        ("a/../b.ans", "N-01", "ANS source"),
        ("~/.ssh/config", "N-01", "ANS source"),
        ("main.ans", "N-01", "ANS source"),
        ("evidence/e.json", "N-03", "assurance evidence"),
        ("assurance/evidence/e.json", "N-03", "assurance evidence"),
        ("tir/module.tir", "N-04", "canonical TIR"),
        ("tir/module.json", "N-04", "canonical TIR"),
        ("report/r.md", "N-05", "translator report"),
        ("report/r.json", "N-05", "translator report"),
        ("runtime/generation.rs", "N-06", "runtime generation"),
        ("runtime/state.json", "N-06", "runtime generation"),
        ("governance/review.md", "N-07", "governance review record"),
        ("review/v.md", "N-07", "governance review record"),
    ];
    for (index, (path, entry, resource)) in cases.iter().enumerate() {
        let params = format!(
            "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"path\":{}}},\"text\":\"updated\",\"expected_old_hash\":null}}]}}",
            jstr(&revision),
            jstr(path)
        );
        let error = error_of(
            &mut host,
            &format!("req-auth-{}", index),
            "apply_typed_patch",
            &params,
        );
        assert_eq!(
            error.get("code").and_then(Value::as_str),
            Some("AGENT-ERR-UNAUTHORIZED")
        );
        let details = error.get("details").unwrap();
        assert_eq!(
            details.get("negative_list_entry").and_then(Value::as_str),
            Some(*entry)
        );
        assert_eq!(
            details.get("resource").and_then(Value::as_str),
            Some(*resource)
        );
    }
}

#[test]
fn apply_typed_patch_unknown_path_and_span_range_invalid() {
    let (mut host, revision) = host_with_source(SOURCE);
    let path_params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"path\":\"other.ans\"}},\"text\":\"x\",\"expected_old_hash\":null}}]}}",
        jstr(&revision)
    );
    let error = error_of(
        &mut host,
        "req-patch-path",
        "apply_typed_patch",
        &path_params,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-INVALID-PATCH")
    );
    let span_params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"span\":{{\"file\":\"main.ans\",\"start_byte\":0,\"end_byte\":999999,\"start_line\":1,\"start_col\":1,\"end_line\":1,\"end_col\":2}}}},\"text\":\"x\",\"expected_old_hash\":null}}]}}",
        jstr(&revision)
    );
    let error = error_of(
        &mut host,
        "req-patch-range",
        "apply_typed_patch",
        &span_params,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-INVALID-PATCH")
    );
}

#[test]
fn apply_typed_patch_missing_revision_is_not_found() {
    let mut host = AgentHost::new();
    let missing = format!("sha256:{}", "1".repeat(64));
    let params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"symbol_id\":{}}},\"text\":\"x\",\"expected_old_hash\":null}}]}}",
        jstr(&missing),
        jstr(HELPER_ID)
    );
    let error = error_of(&mut host, "req-patch-missing", "apply_typed_patch", &params);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("kind")
            .and_then(Value::as_str),
        Some("source_revision")
    );
}

#[test]
fn semantic_diff_wording_only_change_partition() {
    let (mut host, base_revision) = host_with_source(SOURCE);
    let target = SOURCE.replace("fn helper (x: Int)", "fn helper (x:  Int)");
    let target_revision = host.register_source(&target);
    let result = result_of(
        &mut host,
        "req-diff-word",
        "semantic_diff",
        &format!(
            "{{\"base_source_revision\":{},\"target_source_revision\":{}}}",
            jstr(&base_revision),
            jstr(&target_revision)
        ),
    );
    let semantic = result.get("semantic").unwrap();
    assert_eq!(
        semantic.get("semantic_equivalent"),
        Some(&Value::Bool(true))
    );
    assert!(semantic
        .get("change_kinds")
        .and_then(Value::as_array)
        .unwrap()
        .is_empty());
    let textual = result.get("textual").unwrap();
    let kinds = textual
        .get("change_kinds")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(kinds.len(), 1);
    assert_eq!(kinds[0].as_str(), Some("wording_only_change"));
    let entries = textual.get("entries").and_then(Value::as_array).unwrap();
    assert!(!entries.is_empty());
    for entry in entries {
        assert_eq!(
            entry.get("change_kind").and_then(Value::as_str),
            Some("wording_only_change")
        );
        assert_eq!(entry.get("semantic_equivalent"), Some(&Value::Bool(true)));
        assert!(entry.get("subject_id").and_then(Value::as_str).is_some());
    }
}

#[test]
fn semantic_diff_semantic_vs_textual_separation() {
    let (mut host, base_revision) = host_with_source(SOURCE);
    let target = SOURCE.replace("ret x", "ret 42");
    let target_revision = host.register_source(&target);
    let result = result_of(
        &mut host,
        "req-diff-change",
        "semantic_diff",
        &format!(
            "{{\"base_source_revision\":{},\"target_source_revision\":{}}}",
            jstr(&base_revision),
            jstr(&target_revision)
        ),
    );
    let semantic = result.get("semantic").unwrap();
    assert_eq!(
        semantic.get("semantic_equivalent"),
        Some(&Value::Bool(false))
    );
    let semantic_kinds = semantic
        .get("change_kinds")
        .and_then(Value::as_array)
        .unwrap();
    assert!(semantic_kinds
        .iter()
        .any(|kind| kind.as_str() == Some("observable_semantic_change")));
    for kind in semantic_kinds {
        let kind = kind.as_str().unwrap();
        assert!([
            "observable_semantic_change",
            "contract_change",
            "capability_effect_change",
            "resource_behavior_change",
            "assurance_status_change",
            "test_evidence_change"
        ]
        .contains(&kind));
    }
    let facts = semantic.get("facts").unwrap();
    for key in [
        "symbols",
        "signatures",
        "types",
        "effects",
        "capabilities",
        "ownership_lifetimes",
    ] {
        assert!(facts.get(key).and_then(Value::as_array).is_some());
    }
    let textual = result.get("textual").unwrap();
    let textual_kinds = textual
        .get("change_kinds")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(textual_kinds.len(), 1);
    assert_eq!(textual_kinds[0].as_str(), Some("textual_source_change"));
    for entry in textual.get("entries").and_then(Value::as_array).unwrap() {
        assert_eq!(
            entry.get("change_kind").and_then(Value::as_str),
            Some("textual_source_change")
        );
        assert_eq!(entry.get("semantic_equivalent"), Some(&Value::Bool(false)));
        assert!(entry
            .get("entry_id")
            .and_then(Value::as_str)
            .unwrap()
            .starts_with('e'));
    }
}

#[test]
fn semantic_diff_contract_change_fact() {
    let (mut host, base_revision) = host_with_source(SOURCE);
    let target = SOURCE.replace("fn helper (x: Int)", "fn helper (x: Bool)");
    let target_revision = host.register_source(&target);
    let result = result_of(
        &mut host,
        "req-diff-contract",
        "semantic_diff",
        &format!(
            "{{\"base_source_revision\":{},\"target_source_revision\":{}}}",
            jstr(&base_revision),
            jstr(&target_revision)
        ),
    );
    let semantic = result.get("semantic").unwrap();
    let kinds = semantic
        .get("change_kinds")
        .and_then(Value::as_array)
        .unwrap();
    assert!(kinds
        .iter()
        .any(|kind| kind.as_str() == Some("contract_change")));
    let signatures = semantic
        .get("facts")
        .unwrap()
        .get("signatures")
        .and_then(Value::as_array)
        .unwrap();
    assert!(signatures.iter().any(|fact| {
        fact.get("subject_id").and_then(Value::as_str) == Some(HELPER_ID)
            && fact.get("changed") == Some(&Value::Bool(true))
            && fact.get("before").and_then(Value::as_str) == Some("fn(Int)->Int")
            && fact.get("after").and_then(Value::as_str) == Some("fn(Bool)->Int")
    }));
}

#[test]
fn semantic_diff_missing_revision_is_not_found() {
    let (mut host, revision) = host_with_source(SOURCE);
    let missing = format!("sha256:{}", "2".repeat(64));
    let error = error_of(
        &mut host,
        "req-diff-missing",
        "semantic_diff",
        &format!(
            "{{\"base_source_revision\":{},\"target_source_revision\":{}}}",
            jstr(&revision),
            jstr(&missing)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("subject_id")
            .and_then(Value::as_str),
        Some(missing.as_str())
    );
}

#[test]
fn run_compiler_tir_and_optimization_success() {
    let (mut host, revision) = host_with_source(SOURCE);
    for optimization in ["none", "tir-opt"] {
        let result = result_of(
            &mut host,
            &format!("req-compile-{}", optimization),
            "run_compiler",
            &format!(
                "{{\"source_revision\":{},\"target\":\"tir\",\"optimization\":{}}}",
                jstr(&revision),
                jstr(optimization)
            ),
        );
        assert_eq!(result.get("success"), Some(&Value::Bool(true)));
        assert_eq!(result.get("target").and_then(Value::as_str), Some("tir"));
        assert_eq!(
            result.get("tir_schema_version").and_then(Value::as_str),
            Some("0.0.9")
        );
        assert_eq!(result.get("artifact_hash"), Some(&Value::Null));
        assert!(result_array(&result, "diagnostics").is_empty());
        let hash = result.get("tir_hash").unwrap();
        assert_eq!(
            hash.get("canonicalization_version").and_then(Value::as_str),
            Some(CANONICAL_FORM_VERSION)
        );
        assert_eq!(
            hash.get("hash_algorithm").and_then(Value::as_str),
            Some("sha-256")
        );
        let digest = hash.get("digest").and_then(Value::as_str).unwrap();
        assert_eq!(digest.len(), 64);
        assert!(digest
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()));
    }
}

#[test]
fn run_compiler_tir_hash_matches_themis_tir() {
    let (mut host, revision) = host_with_source(SOURCE);
    let result = result_of(
        &mut host,
        "req-compile-tir-hash-match",
        "run_compiler",
        &format!(
            "{{\"source_revision\":{},\"target\":\"tir\",\"optimization\":\"none\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(result.get("success"), Some(&Value::Bool(true)));
    let hash = result.get("tir_hash").unwrap();
    let outcome = themis_tir_lower::lower_source("main.ans", SOURCE, Some(&revision));
    assert!(outcome.ok);
    let tir_json = outcome.tir_json.expect("tir json");
    let document = parse_json_strict(tir_json.as_bytes()).expect("tir json document");
    let record = themis_tir::tir_hash_record(&document).expect("tir hash record");
    assert_eq!(record.canonicalization_version, CANONICAL_FORM_VERSION);
    assert_eq!(CANONICAL_FORM_VERSION, "0.0.9");
    let expected = record.to_value();
    assert_eq!(expected, hash.clone());
    assert_eq!(
        hash.get("canonicalization_version").and_then(Value::as_str),
        Some(record.canonicalization_version.as_str())
    );
    assert_eq!(
        hash.get("hash_algorithm").and_then(Value::as_str),
        Some(record.hash_algorithm.as_str())
    );
    assert_eq!(
        hash.get("digest").and_then(Value::as_str),
        Some(record.digest.as_str())
    );
}

#[test]
fn run_compiler_failure_and_unsupported_targets() {
    let (mut host, revision) = host_with_source(SOURCE);
    let bad = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn main () -> Int effects none do\n    ret true\n  end\nend\n";
    let bad_revision = host.register_source(bad);
    let result = result_of(
        &mut host,
        "req-compile-fail",
        "run_compiler",
        &format!(
            "{{\"source_revision\":{},\"target\":\"tir\",\"optimization\":\"none\"}}",
            jstr(&bad_revision)
        ),
    );
    assert_eq!(result.get("success"), Some(&Value::Bool(false)));
    assert_eq!(result.get("tir_hash"), Some(&Value::Null));
    assert_eq!(result.get("tir_schema_version"), Some(&Value::Null));
    let diagnostics = result_array(&result, "diagnostics");
    assert!(!diagnostics.is_empty());
    for diagnostic in diagnostics {
        assert_diagnostic_shape(diagnostic);
    }
    for target in ["bytecode", "native-arm64"] {
        let error = error_of(
            &mut host,
            &format!("req-compile-{}", target),
            "run_compiler",
            &format!(
                "{{\"source_revision\":{},\"target\":{},\"optimization\":\"none\"}}",
                jstr(&revision),
                jstr(target)
            ),
        );
        assert_eq!(
            error.get("code").and_then(Value::as_str),
            Some("AGENT-ERR-UNSUPPORTED")
        );
        let details = error.get("details").unwrap();
        assert_eq!(
            details.get("op").and_then(Value::as_str),
            Some("run_compiler")
        );
        assert_eq!(details.get("target").and_then(Value::as_str), Some(target));
    }
}

#[test]
fn tir_roundtrip_validate_and_verifier() {
    let (mut host, revision) = host_with_source(SOURCE);
    let outcome = themis_tir_lower::lower_source("main.ans", SOURCE, Some(&revision));
    assert!(outcome.ok);
    let tir_json = outcome.tir_json.expect("tir json");
    let params = format!(
        "{{\"tir\":{},\"source_revision\":{},\"provenance\":{{\"producer\":\"themis-tir-lower\",\"producer_version\":\"0.0.1\"}}}}",
        tir_json,
        jstr(&revision)
    );
    let result = result_of(
        &mut host,
        "req-tir-001",
        "tir_validate_canonicalize",
        &params,
    );
    assert_eq!(
        result.get("tir_schema_version").and_then(Value::as_str),
        Some("0.0.9")
    );
    assert_eq!(
        result.get("canonical_form_version").and_then(Value::as_str),
        Some("0.0.9")
    );
    assert_eq!(
        result.get("source_revision").and_then(Value::as_str),
        Some(revision.as_str())
    );
    let hash = result.get("tir_hash").unwrap();
    assert_eq!(
        hash.get("hash_algorithm").and_then(Value::as_str),
        Some("sha-256")
    );
    assert_eq!(
        hash.get("digest").and_then(Value::as_str).unwrap().len(),
        64
    );
    let provenance = result.get("provenance").unwrap();
    assert_eq!(
        provenance.get("producer").and_then(Value::as_str),
        Some("themis-tir-lower")
    );
    assert_eq!(
        provenance.get("producer_version").and_then(Value::as_str),
        Some("0.0.1")
    );
    assert_eq!(
        provenance.get("source_revision").and_then(Value::as_str),
        Some(revision.as_str())
    );
    assert!(result
        .get("canonical_tir")
        .and_then(Value::as_object)
        .is_some());

    let verifier_params = format!(
        "{{\"tir\":{},\"source_revision\":{}}}",
        tir_json,
        jstr(&revision)
    );
    let verify_result = result_of(
        &mut host,
        "req-verify-001",
        "run_verifier",
        &verifier_params,
    );
    assert_eq!(verify_result.get("success"), Some(&Value::Bool(true)));
    let verifier = verify_result.get("verifier").unwrap();
    assert_eq!(
        verifier.get("verifier_version").and_then(Value::as_str),
        Some("0.0.1")
    );
    assert_eq!(
        verifier.get("ruleset").and_then(Value::as_str),
        Some("themis-verify.obligations.v1")
    );
    assert!(verify_result
        .get("evidence_refs")
        .and_then(Value::as_array)
        .is_some());
    let claims = result_array(&verify_result, "claims");
    let mut claim_ids: Vec<&str> = claims
        .iter()
        .map(|claim| claim.get("claim_id").and_then(Value::as_str).unwrap())
        .collect();
    let sorted = {
        let mut copy = claim_ids.clone();
        copy.sort();
        copy
    };
    assert_eq!(claim_ids, sorted);
    claim_ids.clear();
    for claim in claims {
        assert!(claim.get("domain").and_then(Value::as_str).is_some());
        assert!(claim.get("status").and_then(Value::as_str).is_some());
    }
    for diagnostic in result_array(&verify_result, "diagnostics") {
        assert_diagnostic_shape(diagnostic);
    }
}

#[test]
fn tir_validate_rejects_non_canonical_and_invalid_tir() {
    let (mut host, revision) = host_with_source(SOURCE);
    let noncanonical = "{ \"tir_schema_version\": \"0.0.8\", \"functions\": [] }";
    let params = format!(
        "{{\"tir\":{},\"source_revision\":{},\"provenance\":{{\"producer\":\"p\",\"producer_version\":\"1\"}}}}",
        noncanonical,
        jstr(&revision)
    );
    let error = error_of(
        &mut host,
        "req-tir-noncanon",
        "tir_validate_canonicalize",
        &params,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NON-CANONICAL-TIR")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("canonical_form_version")
            .and_then(Value::as_str),
        Some("0.0.9")
    );
    let invalid_canonical = "{\"functions\":[],\"tir_schema_version\":\"0.0.8\"}";
    let params = format!(
        "{{\"tir\":{},\"source_revision\":{},\"provenance\":{{\"producer\":\"p\",\"producer_version\":\"1\"}}}}",
        invalid_canonical,
        jstr(&revision)
    );
    let error = error_of(
        &mut host,
        "req-tir-invalid",
        "tir_validate_canonicalize",
        &params,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NON-CANONICAL-TIR")
    );
    assert!(!error
        .get("details")
        .unwrap()
        .get("violations")
        .and_then(Value::as_array)
        .unwrap()
        .is_empty());
}

#[test]
fn tir_validate_rejects_tir_text_string_at_stage_four() {
    let (mut host, revision) = host_with_source(SOURCE);
    let params = format!(
        "{{\"tir\":\"{{}}\",\"source_revision\":{},\"provenance\":{{\"producer\":\"p\",\"producer_version\":\"1\"}}}}",
        jstr(&revision)
    );
    let error = error_of(
        &mut host,
        "req-tir-text",
        "tir_validate_canonicalize",
        &params,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(4)
    );
}

#[test]
fn run_verifier_rejects_non_canonical_and_invalid_canonical() {
    let (mut host, revision) = host_with_source(SOURCE);
    let noncanonical = "{ \"tir_schema_version\": \"0.0.8\", \"functions\": [] }";
    let params = format!(
        "{{\"tir\":{},\"source_revision\":{}}}",
        noncanonical,
        jstr(&revision)
    );
    let error = error_of(&mut host, "req-verify-noncanon", "run_verifier", &params);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NON-CANONICAL-TIR")
    );
    let invalid_canonical = "{\"functions\":[],\"tir_schema_version\":\"0.0.8\"}";
    let params = format!(
        "{{\"tir\":{},\"source_revision\":{}}}",
        invalid_canonical,
        jstr(&revision)
    );
    let result = result_of(&mut host, "req-verify-invalid", "run_verifier", &params);
    assert_eq!(result.get("success"), Some(&Value::Bool(false)));
    let diagnostics = result_array(&result, "diagnostics");
    assert!(!diagnostics.is_empty());
    for diagnostic in diagnostics {
        assert_diagnostic_shape(diagnostic);
    }
}

#[test]
fn run_tests_success_filter_and_invalid_source() {
    let (mut host, revision) = host_with_source(SOURCE);
    let result = result_of(
        &mut host,
        "req-tests-all",
        "run_tests",
        &format!(
            "{{\"source_revision\":{},\"filter\":null}}",
            jstr(&revision)
        ),
    );
    assert_eq!(result.get("success"), Some(&Value::Bool(true)));
    let totals = result.get("totals").unwrap();
    assert_eq!(totals.get("failed").and_then(Value::as_i64), Some(0));
    assert_eq!(totals.get("skipped").and_then(Value::as_i64), Some(0));
    assert_eq!(totals.get("passed").and_then(Value::as_i64), Some(5));
    let filtered = result_of(
        &mut host,
        "req-tests-filter",
        "run_tests",
        &format!(
            "{{\"source_revision\":{},\"filter\":\"verify\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        filtered
            .get("totals")
            .unwrap()
            .get("passed")
            .and_then(Value::as_i64),
        Some(1)
    );
    let none = result_of(
        &mut host,
        "req-tests-none",
        "run_tests",
        &format!(
            "{{\"source_revision\":{},\"filter\":\"nomatch\"}}",
            jstr(&revision)
        ),
    );
    let totals = none.get("totals").unwrap();
    assert_eq!(totals.get("passed").and_then(Value::as_i64), Some(0));
    assert_eq!(totals.get("failed").and_then(Value::as_i64), Some(0));
    let bad = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn main () -> Int effects none\n    ret 1\n  end\nend\n";
    let bad_revision = host.register_source(bad);
    let failed = result_of(
        &mut host,
        "req-tests-bad",
        "run_tests",
        &format!(
            "{{\"source_revision\":{},\"filter\":null}}",
            jstr(&bad_revision)
        ),
    );
    assert_eq!(failed.get("success"), Some(&Value::Bool(false)));
    let failures = result_array(&failed, "failures");
    assert!(!failures.is_empty());
    assert!(failures
        .iter()
        .any(|failure| failure.get("test_id").and_then(Value::as_str) == Some("parse")));
    for failure in failures {
        assert!(matches!(
            failure.get("diagnostic_code").unwrap(),
            Value::Null | Value::String(_)
        ));
    }
}

#[test]
fn query_diagnostics_remediation_filtering_and_grades() {
    let invalid = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none\n    ret 1\n  end\nend\n";
    let (mut host, revision) = host_with_source(invalid);
    let result = result_of(
        &mut host,
        "req-diag-all",
        "query_diagnostics_remediation",
        &format!(
            "{{\"source_revision\":{},\"codes\":[],\"severity_min\":null}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        result
            .get("diagnostics_schema_version")
            .and_then(Value::as_str),
        Some("1.2")
    );
    assert_eq!(
        result.get("registry_version").and_then(Value::as_str),
        Some("0.0.6")
    );
    let grades: Vec<&str> = result
        .get("remediation_grades")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    assert_eq!(
        grades,
        vec![
            "MachineApplicable",
            "MaybeIncorrect",
            "HasPlaceholders",
            "Unspecified"
        ]
    );
    let diagnostics = result_array(&result, "diagnostics");
    assert!(!diagnostics.is_empty());
    for diagnostic in diagnostics {
        assert_diagnostic_shape(diagnostic);
    }
    let first_code = diagnostics[0]
        .get("code")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    let filtered = result_of(
        &mut host,
        "req-diag-code",
        "query_diagnostics_remediation",
        &format!(
            "{{\"source_revision\":{},\"codes\":[{}],\"severity_min\":\"error\"}}",
            jstr(&revision),
            jstr(&first_code)
        ),
    );
    assert_eq!(result_array(&filtered, "diagnostics").len(), 1);
    let valid_revision = host.register_source(SOURCE);
    let empty = result_of(
        &mut host,
        "req-diag-valid",
        "query_diagnostics_remediation",
        &format!(
            "{{\"source_revision\":{},\"codes\":[],\"severity_min\":null}}",
            jstr(&valid_revision)
        ),
    );
    assert!(result_array(&empty, "diagnostics").is_empty());
}

#[test]
fn query_diagnostics_unregistered_code_rejected_stage_seven() {
    let (mut host, revision) = host_with_source(SOURCE);
    let params = format!(
        "{{\"source_revision\":{},\"codes\":[\"NO-SUCH-CODE\"],\"severity_min\":null}}",
        jstr(&revision)
    );
    let error = error_of(
        &mut host,
        "req-diag-unknown",
        "query_diagnostics_remediation",
        &params,
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    let details = error.get("details").unwrap();
    assert_eq!(details.get("stage").and_then(Value::as_i64), Some(7));
    let violations = details.get("violations").and_then(Value::as_array).unwrap();
    assert!(violations[0]
        .as_str()
        .unwrap()
        .contains("unregistered diagnostic code"));
}

#[test]
fn bridge_operations_supported_false_shape() {
    let (mut host, revision) = host_with_source(SOURCE);
    let translator = result_of(
        &mut host,
        "req-translator",
        "translator_report",
        &format!(
            "{{\"source_revision\":{},\"report_ref\":null}}",
            jstr(&revision)
        ),
    );
    assert_eq!(translator.get("supported"), Some(&Value::Bool(false)));
    assert!(
        translator
            .get("reason")
            .and_then(Value::as_str)
            .unwrap()
            .len()
            > 0
    );
    assert_eq!(translator.get("report"), Some(&Value::Null));
    let runtime = result_of(
        &mut host,
        "req-runtime",
        "runtime_state_trace",
        &format!(
            "{{\"source_revision\":{},\"module_id\":\"themis.demo.core\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(runtime.get("supported"), Some(&Value::Bool(false)));
    assert!(runtime.get("reason").and_then(Value::as_str).unwrap().len() > 0);
    assert_eq!(runtime.get("trace"), Some(&Value::Null));
    let missing = format!("sha256:{}", "3".repeat(64));
    let error = error_of(
        &mut host,
        "req-translator-missing",
        "translator_report",
        &format!(
            "{{\"source_revision\":{},\"report_ref\":null}}",
            jstr(&missing)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
}

#[test]
fn errors_unknown_op() {
    let mut host = AgentHost::new();
    let request = req("req-unknown-001", "delete_file", "{}");
    let (_bytes, value) = post(&mut host, &request);
    assert_eq!(value.get("ok"), Some(&Value::Bool(false)));
    assert_eq!(value.get("op").and_then(Value::as_str), Some("delete_file"));
    let error = value.get("error").unwrap();
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-UNKNOWN-OP")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("received_op")
            .and_then(Value::as_str),
        Some("delete_file")
    );
}

#[test]
fn errors_stage_two_bad_envelope() {
    let mut host = AgentHost::new();
    let bad_version = req(
        "req-bad-version",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    )
    .replace("\"schema_version\":\"1.0\"", "\"schema_version\":\"1.1\"");
    let (_bytes, value) = post(&mut host, &bad_version);
    let error = value.get("error").unwrap();
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(2)
    );
    let bad_canon = req(
        "req-bad-canon",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    )
    .replace("jcs-rfc8785-1", "jcs-2");
    let (_bytes, value) = post(&mut host, &bad_canon);
    assert_eq!(
        value
            .get("error")
            .unwrap()
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(2)
    );
    let bad_id = req(
        "bad id",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    );
    let (_bytes, value) = post(&mut host, &bad_id);
    assert_eq!(
        value.get("request_id").and_then(Value::as_str),
        Some("req-invalid")
    );
    assert_eq!(
        value
            .get("error")
            .unwrap()
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(2)
    );
    let extra = req(
        "req-extra",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    )
    .replace("\"parameters\":", "\"extra\":1,\"parameters\":");
    let (_bytes, value) = post(&mut host, &extra);
    assert_eq!(
        value
            .get("error")
            .unwrap()
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(2)
    );
}

#[test]
fn errors_stage_four_unknown_and_missing_parameters() {
    let (mut host, revision) = host_with_source(SOURCE);
    let unknown = format!(
        "{{\"source_revision\":{},\"module\":null,\"mode\":\"fast\"}}",
        jstr(&revision)
    );
    let error = error_of(&mut host, "req-param-unknown", "query_symbols", &unknown);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(4)
    );
    let error = error_of(&mut host, "req-param-missing", "parse_validate", "{}");
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(4)
    );
    let bad_filter = format!("{{\"source_revision\":{}}}", jstr(&revision));
    let error = error_of(&mut host, "req-param-run-tests", "run_tests", &bad_filter);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    let bad_enum = format!(
        "{{\"source_revision\":{},\"symbol_id\":{},\"direction\":\"sideways\"}}",
        jstr(&revision),
        jstr(MAIN_ID)
    );
    let error = error_of(&mut host, "req-param-enum", "query_references", &bad_enum);
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
}

#[test]
fn errors_stage_one_json_parse() {
    let mut host = AgentHost::new();
    for (index, body) in [
        "{\"a\":1,\"a\":2}",
        "{\"a\":1} trailing",
        "{",
        "{\"a\":1.5}",
        "not json",
    ]
    .iter()
    .enumerate()
    {
        let (_bytes, value) = post(&mut host, body);
        assert_eq!(value.get("ok"), Some(&Value::Bool(false)));
        assert_eq!(
            value.get("request_id").and_then(Value::as_str),
            Some("req-invalid")
        );
        assert_eq!(value.get("op"), Some(&Value::Null));
        let error = value.get("error").unwrap();
        assert_eq!(
            error.get("code").and_then(Value::as_str),
            Some("AGENT-ERR-SCHEMA")
        );
        let details = error.get("details").unwrap();
        assert_eq!(details.get("stage").and_then(Value::as_i64), Some(1));
        assert!(!details
            .get("violations")
            .and_then(Value::as_array)
            .unwrap()
            .is_empty());
        let _ = index;
    }
}

#[test]
fn errors_duplicate_param_key_in_nested_object_stage_one() {
    let mut host = AgentHost::new();
    let body = "{\"record_kind\":\"themis.agent_request.v1\",\"schema_version\":\"1.0\",\"canonicalization_version\":\"jcs-rfc8785-1\",\"request_id\":\"req-dup\",\"op\":\"parse_validate\",\"parameters\":{\"source\":\"a\",\"source\":\"b\"}}";
    let (_bytes, value) = post(&mut host, body);
    let error = value.get("error").unwrap();
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-SCHEMA")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("stage")
            .and_then(Value::as_i64),
        Some(1)
    );
}

#[test]
fn not_found_for_revision_and_symbol_across_ops() {
    let (mut host, revision) = host_with_source(SOURCE);
    let missing = format!("sha256:{}", "4".repeat(64));
    for (index, (op, params)) in [
        (
            "query_dependencies",
            format!(
                "{{\"source_revision\":{},\"symbol_id\":null}}",
                jstr(&missing)
            ),
        ),
        (
            "inspect_types",
            format!(
                "{{\"source_revision\":{},\"symbol_id\":null}}",
                jstr(&missing)
            ),
        ),
        (
            "inspect_effects_capabilities",
            format!(
                "{{\"source_revision\":{},\"symbol_id\":null}}",
                jstr(&missing)
            ),
        ),
        (
            "inspect_ownership_lifetimes",
            format!(
                "{{\"source_revision\":{},\"symbol_id\":null}}",
                jstr(&missing)
            ),
        ),
        (
            "query_call_graph",
            format!(
                "{{\"source_revision\":{},\"root_symbol_id\":null,\"direction\":\"both\"}}",
                jstr(&missing)
            ),
        ),
        (
            "run_tests",
            format!("{{\"source_revision\":{},\"filter\":null}}", jstr(&missing)),
        ),
        (
            "run_compiler",
            format!(
                "{{\"source_revision\":{},\"target\":\"tir\",\"optimization\":\"none\"}}",
                jstr(&missing)
            ),
        ),
        (
            "runtime_state_trace",
            format!(
                "{{\"source_revision\":{},\"module_id\":null}}",
                jstr(&missing)
            ),
        ),
    ]
    .iter()
    .enumerate()
    {
        let error = error_of(&mut host, &format!("req-nf-{}", index), op, params);
        assert_eq!(
            error.get("code").and_then(Value::as_str),
            Some("AGENT-ERR-NOT-FOUND")
        );
        assert_eq!(
            error
                .get("details")
                .unwrap()
                .get("kind")
                .and_then(Value::as_str),
            Some("source_revision")
        );
    }
    let error = error_of(
        &mut host,
        "req-nf-symbol",
        "inspect_effects_capabilities",
        &format!(
            "{{\"source_revision\":{},\"symbol_id\":\"missing\"}}",
            jstr(&revision)
        ),
    );
    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("AGENT-ERR-NOT-FOUND")
    );
    assert_eq!(
        error
            .get("details")
            .unwrap()
            .get("kind")
            .and_then(Value::as_str),
        Some("symbol_id")
    );
}

#[test]
fn cli_request_mode_ok_deterministic_and_exit_zero() {
    let request = req(
        "req-cli-001",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    );
    let (code1, stdout1, stderr1) = run_cli(&["--request", "-"], request.as_bytes());
    let (code2, stdout2, stderr2) = run_cli(&["--request", "-"], request.as_bytes());
    assert_eq!(code1, 0);
    assert_eq!(code2, 0);
    assert_eq!(stderr1, "");
    assert_eq!(stderr2, "");
    assert_eq!(stdout1, stdout2);
    assert!(stdout1.ends_with('\n'));
    let line = stdout1.trim_end_matches('\n');
    assert!(!line.contains('\n'));
    let value = parse_json_strict(line.as_bytes()).unwrap();
    assert_eq!(
        value.get("schema_version").and_then(Value::as_str),
        Some("1.0")
    );
    assert_eq!(
        value.get("request_id").and_then(Value::as_str),
        Some("req-cli-001")
    );
    assert_eq!(value.get("ok"), Some(&Value::Bool(true)));
}

#[test]
fn cli_ndjson_two_requests_and_error_exit_codes() {
    let request_a = req(
        "req-nd-a",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    );
    let request_b = req(
        "req-nd-b",
        "parse_validate",
        &format!("{{\"source\":{}}}", jstr(SOURCE)),
    );
    let input = format!("{}\n\n{}\n", request_a, request_b);
    let (code, stdout, stderr) = run_cli(&["--ndjson"], input.as_bytes());
    assert_eq!(code, 0);
    assert_eq!(stderr, "");
    let lines: Vec<&str> = stdout.trim_end_matches('\n').split('\n').collect();
    assert_eq!(lines.len(), 2);
    for (line, expected_id) in lines.iter().zip(["req-nd-a", "req-nd-b"]) {
        let value = parse_json_strict(line.as_bytes()).unwrap();
        assert_eq!(
            value.get("schema_version").and_then(Value::as_str),
            Some("1.0")
        );
        assert_eq!(
            value.get("request_id").and_then(Value::as_str),
            Some(expected_id)
        );
        assert_eq!(value.get("ok"), Some(&Value::Bool(true)));
    }
    let bad = req("req-nd-bad", "delete_file", "{}");
    let (code, stdout, _stderr) = run_cli(&["--ndjson"], bad.as_bytes());
    assert_eq!(code, 1);
    let value = parse_json_strict(stdout.trim_end_matches('\n').as_bytes()).unwrap();
    assert_eq!(value.get("ok"), Some(&Value::Bool(false)));
    assert_eq!(
        value.get("request_id").and_then(Value::as_str),
        Some("req-nd-bad")
    );
}

#[test]
fn cli_usage_errors_exit_two() {
    let (code, stdout, stderr) = run_cli(&["--unknown-flag"], b"");
    assert_eq!(code, 2);
    assert!(stdout.is_empty());
    assert!(stderr.contains("usage:"));
    let (code, _stdout, stderr) = run_cli(&["--request"], b"");
    assert_eq!(code, 2);
    assert!(stderr.contains("usage:"));
    let (code, _stdout, stderr) = run_cli(&["--request", "/no/such/request.json"], b"");
    assert_eq!(code, 2);
    assert!(stderr.contains("usage:"));
    let (code, _stdout, stderr) = run_cli(&["--request", "-", "--ndjson"], b"");
    assert_eq!(code, 2);
    assert!(stderr.contains("usage:"));
}

#[test]
fn cli_error_response_exit_one() {
    let bad = req("req-cli-bad", "delete_file", "{}");
    let (code, stdout, stderr) = run_cli(&["--request", "-"], bad.as_bytes());
    assert_eq!(code, 1);
    assert_eq!(stderr, "");
    let value = parse_json_strict(stdout.trim_end_matches('\n').as_bytes()).unwrap();
    assert_eq!(value.get("ok"), Some(&Value::Bool(false)));
    assert_eq!(
        value.get("request_id").and_then(Value::as_str),
        Some("req-cli-bad")
    );
}

#[test]
fn cli_source_root_lazy_registration_read_only() {
    let mut probe = AgentHost::new();
    let revision = probe.register_source(SOURCE);
    let dir = std::env::temp_dir().join(format!("themis-agent-root-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("module.ans");
    std::fs::write(&file, SOURCE).unwrap();
    let params = format!(
        "{{\"source_revision\":{},\"module\":null}}",
        jstr(&revision)
    );
    let request = req("req-cli-root", "query_symbols", &params);
    let dir_arg = dir.to_string_lossy().to_string();
    let (code, stdout, stderr) = run_cli(
        &["--request", "-", "--source-root", &dir_arg],
        request.as_bytes(),
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0);
    assert_eq!(stderr, "");
    assert!(!stdout.contains(&dir_arg));
    let value = parse_json_strict(stdout.trim_end_matches('\n').as_bytes()).unwrap();
    assert_eq!(value.get("ok"), Some(&Value::Bool(true)));
    let symbols = value
        .get("result")
        .unwrap()
        .get("symbols")
        .and_then(Value::as_array)
        .unwrap();
    assert!(!symbols.is_empty());
}

#[test]
fn envelope_errors_have_no_source_text_or_host_path() {
    let (mut host, revision) = host_with_source(SOURCE);
    let params = format!(
        "{{\"source_revision\":{},\"patches\":[{{\"op\":\"replace\",\"target\":{{\"symbol_id\":\"missing\"}},\"text\":\"ret 1\",\"expected_old_hash\":null}}]}}",
        jstr(&revision)
    );
    let error = error_of(&mut host, "req-no-leak", "apply_typed_patch", &params);
    let text = format!("{:?}", error);
    assert!(!text.contains("module m id"));
    assert!(!text.contains("/Users/"));
    assert!(!text.contains("ret x"));
}

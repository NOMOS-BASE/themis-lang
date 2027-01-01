// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Integration coverage for the LSP-2 symbol index and editor features:
//! compiler-symbol parity, UTF-16 positions, completion, definition,
//! references, hover, tolerant incomplete source, workspace symbols and
//! `didChange` cache invalidation.

use std::fs;

use themis_lsp::analysis::DocumentAnalysis;
use themis_lsp::{features, handle_message, LineIndex, ServerState};
use themis_tir::{parse_json_strict, Value};

const CALC_TEXT: &str = r#"module Calc id "lsp.calc" generation 1 aliasing tree_borrows do
  record point { x: Int, y: Int }
  enum color { red, green, blue }
  enum outcome { good(Int), bad }
  const limit: Int = 10 budget 30
  capability net
  grant net at boundary main
  trait showable do
    fn show (v: Int) -> Int effects none
  end
  impl showable for Int do
    fn show (v: Int) -> Int effects none do
      ret v
    end
  end
  fn combine (a: Int, b: Int) -> Int effects none do
    let total: Int = a add b
    ret total
  end
  fn use_all (p: point, c: color) -> Int effects none do
    let here: point = p
    let n: Int = here.x
    let m: Int = limit
    ret combine(n, m)
  end
  fn paint () -> color effects none do
    ret green
  end
  fn classify (c: color) -> Int effects none do
    ret match c { red -> 1, green -> 2, blue -> 3 }
  end
  fn unwrap_or (r: outcome) -> Int effects none do
    ret match r { good(v) -> v, bad -> 0 }
  end
  fn size (t: Text) -> Int effects none do
    ret text_len(t)
  end
end
"#;

const BROKEN_TEXT: &str = r#"module Broken id "lsp.broken" generation 1 aliasing tree_borrows do
  fn combine (a: Int, b: Int) -> Int effects none do
    let sum: Int = a add b
    ret sum
  end
  fn main () -> Int effects none do
    let ready: Int = 1
    ret combine(ready, 2
  end
  fn tail () -> Int effects none do
    let only_here: Int = 1
    ret onl
  end
end
"#;

const UNICODE_TEXT: &str = r#"module Uni id "lsp.uni" generation 1 aliasing tree_borrows do
  fn combine (a: Int, b: Int) -> Int effects none do
    ret a add b
  end
  fn main () -> Int effects none do
    let msg: Text = "héllo 😀"
    ret combine(text_len("😀"), combine(1, 2))
  end
  fn tail () -> Int effects none do
    let total: Int = 7
    ret "😀😀" t
  end
end
"#;

fn analyze(text: &str) -> DocumentAnalysis {
    DocumentAnalysis::build("file:///tmp/nav.themis", "nav.themis", text, true)
}

fn offset_of(text: &str, needle: &str, occurrence: usize) -> usize {
    let mut from = 0;
    for _ in 0..=occurrence {
        let found = text[from..].find(needle).expect("needle in text");
        if from + found == text.len() {
            panic!("needle {needle:?} occurrence {occurrence} not found");
        }
        from += found + 1;
    }
    from - 1
}

fn position_of(text: &str, offset: usize) -> (u64, u64) {
    let position = LineIndex::new(text).offset_to_position(text, offset);
    (position.line, position.character)
}

fn range_of(text: &str, start: usize, end: usize) -> Value {
    let lines = LineIndex::new(text);
    let start_position = lines.offset_to_position(text, start);
    let end_position = lines.offset_to_position(text, end);
    parse_json_strict(
        format!(
            r#"{{"start":{{"line":{},"character":{}}},"end":{{"line":{},"character":{}}}}}"#,
            start_position.line,
            start_position.character,
            end_position.line,
            end_position.character
        )
        .as_bytes(),
    )
    .unwrap()
}

fn json(text: &str) -> Value {
    parse_json_strict(text.as_bytes()).unwrap()
}

fn respond(state: &mut ServerState, msg: &str) -> Value {
    match handle_message(state, &json(msg)) {
        themis_lsp::Action::Respond(value) => value,
        other => panic!("expected response, got {other:?}"),
    }
}

fn initialize_state() -> ServerState {
    let mut state = ServerState::default();
    let _ = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
    );
    state
}

fn open(state: &mut ServerState, uri: &str, text: &str) {
    let mut params = std::collections::BTreeMap::new();
    let mut document = std::collections::BTreeMap::new();
    document.insert("uri".to_string(), Value::String(uri.to_string()));
    document.insert(
        "languageId".to_string(),
        Value::String("themis".to_string()),
    );
    document.insert("version".to_string(), Value::Int(1));
    document.insert("text".to_string(), Value::String(text.to_string()));
    params.insert("textDocument".to_string(), Value::Object(document));
    let mut message = std::collections::BTreeMap::new();
    message.insert("jsonrpc".to_string(), Value::String("2.0".to_string()));
    message.insert(
        "method".to_string(),
        Value::String("textDocument/didOpen".to_string()),
    );
    message.insert("params".to_string(), Value::Object(params));
    let _ = handle_message(state, &Value::Object(message));
}

fn serde_like_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[test]
fn document_symbols_match_compiler_symbols() {
    let analysis = analyze(CALC_TEXT);
    assert_eq!(analysis.origin, themis_lsp::Origin::Compiler);
    let parsed = themis_parser::parse_module(CALC_TEXT.as_bytes(), "nav.themis");
    assert!(parsed.ok);
    let compiler = parsed.symbols;
    let mut flattened: Vec<(String, String, Value, Value, i64)> = Vec::new();
    fn walk(
        analysis: &DocumentAnalysis,
        value: &Value,
        out: &mut Vec<(String, String, Value, Value, i64)>,
    ) {
        let data = value.get("data").unwrap();
        let id = data.get("symbolId").unwrap().as_str().unwrap().to_string();
        let kind_string = data
            .get("compilerKind")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        out.push((
            id,
            kind_string,
            value.get("selectionRange").unwrap().clone(),
            value.get("range").unwrap().clone(),
            value.get("kind").unwrap().as_i64().unwrap(),
        ));
        let _ = analysis;
        for child in value.get("children").unwrap().as_array().unwrap() {
            walk(analysis, child, out);
        }
    }
    let symbols = features::document_symbols(&analysis);
    for root in symbols.as_array().unwrap() {
        walk(&analysis, root, &mut flattened);
    }
    assert_eq!(flattened.len(), compiler.len());
    for (index, symbol) in compiler.iter().enumerate() {
        let (id, kind, selection, _, _) = &flattened[index];
        assert_eq!(id, &symbol.id, "symbol id order at {index}");
        assert_eq!(kind, symbol.kind.as_str());
        assert_eq!(
            selection,
            &range_of(
                CALC_TEXT,
                symbol.span.start_byte as usize,
                symbol.span.end_byte as usize
            ),
            "selectionRange for {}",
            symbol.id
        );
    }
    let fn_index = flattened
        .iter()
        .position(|(id, _, _, _, _)| id == "lsp.calc/fn#0")
        .unwrap();
    let combine_start = offset_of(CALC_TEXT, "fn combine", 0) + 3;
    assert_eq!(
        flattened[fn_index].2,
        range_of(CALC_TEXT, combine_start, combine_start + "combine".len())
    );
    assert_eq!(flattened[fn_index].4, 12);
}

#[test]
fn utf16_definition_and_hover_on_surrogate_pairs() {
    let analysis = analyze(UNICODE_TEXT);
    assert_eq!(analysis.origin, themis_lsp::Origin::Tolerant);
    let decl_start = UNICODE_TEXT.find("combine").unwrap();
    let decl_end = decl_start + "combine".len();
    let outer = offset_of(UNICODE_TEXT, "combine", 1);
    let inner = offset_of(UNICODE_TEXT, "combine", 2);
    assert!(outer < inner);
    let (line, character) = position_of(UNICODE_TEXT, inner);
    // The emoji before the second call is 4 bytes but 2 UTF-16 units.
    let byte_start = UNICODE_TEXT[..inner].len() - UNICODE_TEXT[..inner].rfind('\n').unwrap() - 1;
    assert_eq!(byte_start as u64 - character, 2);
    let definition = features::definition(&analysis, line, character);
    let expected_range = range_of(UNICODE_TEXT, decl_start, decl_end);
    assert_eq!(
        definition.get("range"),
        Some(&expected_range as &Value),
        "definition={definition:?}"
    );
    let hover = features::hover(&analysis, line, character);
    assert_eq!(
        hover.get("range"),
        Some(&range_of(UNICODE_TEXT, inner, inner + "combine".len()) as &Value)
    );
    assert!(hover
        .get("contents")
        .and_then(|c| c.get("value"))
        .and_then(Value::as_str)
        .unwrap()
        .contains("fn combine (a: Int, b: Int) -> Int effects none"));
    let references = features::references(&analysis, line, character, true);
    let locations = references.as_array().unwrap();
    assert_eq!(locations.len(), 3);
    assert_eq!(
        locations[1].get("range").unwrap(),
        &range_of(UNICODE_TEXT, outer, outer + "combine".len())
    );
    assert_eq!(
        locations[2].get("range").unwrap(),
        &range_of(UNICODE_TEXT, inner, inner + "combine".len())
    );
}

#[test]
fn completion_scope_prefix_and_members() {
    let analysis = analyze(CALC_TEXT);
    let call = offset_of(CALC_TEXT, "ret combine(n, m)", 0) + "ret ".len();
    let (line, character) = position_of(CALC_TEXT, call);
    let list = features::completion(&analysis, line, character);
    assert_eq!(
        list.get("isIncomplete").and_then(Value::as_bool),
        Some(false)
    );
    let items = list.get("items").unwrap().as_array().unwrap();
    let labels: Vec<&str> = items
        .iter()
        .map(|item| item.get("label").unwrap().as_str().unwrap())
        .collect();
    assert!(labels.contains(&"n"));
    assert!(labels.contains(&"here"));
    assert!(labels.contains(&"combine"));
    assert!(labels.contains(&"point"));
    assert!(labels.contains(&"green"));
    assert!(labels.contains(&"text_len"));
    assert!(labels.contains(&"ret"));
    assert!(!labels.contains(&"total"));
    let position = |label: &str| labels.iter().position(|item| *item == label).unwrap();
    assert!(position("n") < position("combine"));
    assert!(position("combine") < position("text_len"));
    assert!(position("text_len") < position("ret"));
    let find = |label: &str| {
        items
            .iter()
            .find(|item| item.get("label").and_then(Value::as_str) == Some(label))
            .unwrap()
    };
    assert_eq!(find("n").get("kind").and_then(Value::as_i64), Some(6));
    assert_eq!(find("combine").get("kind").and_then(Value::as_i64), Some(3));
    assert_eq!(find("point").get("kind").and_then(Value::as_i64), Some(22));
    assert_eq!(find("green").get("kind").and_then(Value::as_i64), Some(20));
    assert_eq!(
        find("text_len").get("kind").and_then(Value::as_i64),
        Some(3)
    );
    assert_eq!(find("ret").get("kind").and_then(Value::as_i64), Some(14));
    // Prefix filter at the end of `combine`.
    let end_of_combine = call + "combine".len();
    let (line, character) = position_of(CALC_TEXT, end_of_combine);
    let filtered = features::completion(&analysis, line, character);
    let filtered_labels: Vec<&str> = filtered
        .get("items")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.get("label").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(filtered_labels, vec!["combine"]);
    // Member completion right after `here.`.
    let after_dot = offset_of(CALC_TEXT, "let n: Int = here.", 0) + "let n: Int = here.".len();
    let (line, character) = position_of(CALC_TEXT, after_dot);
    let members = features::completion(&analysis, line, character);
    let members = members.get("items").unwrap().as_array().unwrap();
    let member_labels: Vec<&str> = members
        .iter()
        .map(|item| item.get("label").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(member_labels, vec!["x", "y"]);
    assert_eq!(members[0].get("kind").and_then(Value::as_i64), Some(5));
    assert_eq!(
        members[0].get("detail").and_then(Value::as_str),
        Some("x: Int")
    );
}

#[test]
fn definition_references_hover_on_compiler_document() {
    let analysis = analyze(CALC_TEXT);
    let uri = "file:///tmp/nav.themis";
    let name_range = |needle: &str, occurrence: usize, name: &str| {
        let start = offset_of(CALC_TEXT, needle, occurrence) + needle.rfind(name).unwrap();
        range_of(CALC_TEXT, start, start + name.len())
    };
    let call = offset_of(CALC_TEXT, "ret combine(n, m)", 0) + "ret ".len();
    let (line, character) = position_of(CALC_TEXT, call);
    let definition = features::definition(&analysis, line, character);
    assert_eq!(definition.get("uri").and_then(Value::as_str), Some(uri));
    assert_eq!(
        definition.get("range").unwrap(),
        &name_range("fn combine", 0, "combine")
    );
    let references = features::references(&analysis, line, character, true);
    let locations = references.as_array().unwrap();
    assert_eq!(locations.len(), 2);
    assert_eq!(
        locations[0].get("range").unwrap(),
        &name_range("fn combine", 0, "combine")
    );
    assert_eq!(
        locations[1].get("range").unwrap(),
        &range_of(CALC_TEXT, call, call + "combine".len())
    );
    let uses_only = features::references(&analysis, line, character, false);
    assert_eq!(uses_only.as_array().unwrap().len(), 1);
    // Local variable `n`.
    let n_use = offset_of(CALC_TEXT, "ret combine(n, m)", 0) + "ret combine(".len();
    let (line, character) = position_of(CALC_TEXT, n_use);
    let hover = features::hover(&analysis, line, character);
    let value = hover
        .get("contents")
        .and_then(|c| c.get("value"))
        .and_then(Value::as_str)
        .unwrap();
    assert!(
        value.contains("```themis\nlet n: Int\n```"),
        "value={value}"
    );
    assert!(
        value.contains("kind: local; symbol: lsp.calc/fn#1/local#1"),
        "value={value}"
    );
    let definition = features::definition(&analysis, line, character);
    assert_eq!(
        definition.get("range").unwrap(),
        &range_of(
            CALC_TEXT,
            offset_of(CALC_TEXT, "let n: Int", 0) + 4,
            offset_of(CALC_TEXT, "let n: Int", 0) + 5
        )
    );
    // Impl header trait name resolves to the trait declaration.
    let impl_name = offset_of(CALC_TEXT, "impl showable", 0) + "impl ".len();
    let (line, character) = position_of(CALC_TEXT, impl_name);
    let definition = features::definition(&analysis, line, character);
    assert_eq!(
        definition.get("range").unwrap(),
        &name_range("trait showable", 0, "showable")
    );
    // Bindings are scoped to their match arm and typed from the typed model.
    let arm_use = offset_of(CALC_TEXT, "good(v) -> v", 0) + "good(v) -> ".len();
    let (line, character) = position_of(CALC_TEXT, arm_use);
    let hover = features::hover(&analysis, line, character);
    let value = hover
        .get("contents")
        .and_then(|c| c.get("value"))
        .and_then(Value::as_str)
        .unwrap();
    assert!(value.contains("let v: Int"), "value={value}");
    assert!(value.contains("kind: local"), "value={value}");
    let definition = features::definition(&analysis, line, character);
    assert_eq!(
        definition.get("range").unwrap(),
        &range_of(
            CALC_TEXT,
            offset_of(CALC_TEXT, "good(v) -> v", 0) + 5,
            offset_of(CALC_TEXT, "good(v) -> v", 0) + 6
        )
    );
    // Builtin hover has no declaration.
    let builtin = offset_of(CALC_TEXT, "ret text_len(t)", 0) + "ret ".len();
    let (line, character) = position_of(CALC_TEXT, builtin);
    let hover = features::hover(&analysis, line, character);
    let value = hover
        .get("contents")
        .and_then(|c| c.get("value"))
        .and_then(Value::as_str)
        .unwrap();
    assert!(value.contains("fn text_len(Text) -> Int"), "value={value}");
    assert!(value.contains("kind: builtin"), "value={value}");
    assert_eq!(
        features::definition(&analysis, line, character),
        Value::Null
    );
}

#[test]
fn tolerant_source_keeps_navigation_alive() {
    let analysis = analyze(BROKEN_TEXT);
    assert_eq!(analysis.origin, themis_lsp::Origin::Tolerant);
    assert!(!analysis.parsed);
    let names: Vec<&str> = analysis
        .symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "Broken",
            "combine",
            "a",
            "b",
            "sum",
            "main",
            "ready",
            "tail",
            "only_here"
        ]
    );
    let symbols = features::document_symbols(&analysis);
    let module = &symbols.as_array().unwrap()[0];
    assert_eq!(module.get("name").and_then(Value::as_str), Some("Broken"));
    assert_eq!(
        module
            .get("data")
            .and_then(|d| d.get("origin"))
            .and_then(Value::as_str),
        Some("tolerant")
    );
    assert_eq!(
        module.get("data").and_then(|d| d.get("symbolId")),
        Some(&Value::Null)
    );
    // Completion at the end of `ret onl` only suggests the tail local.
    let onl_end = offset_of(BROKEN_TEXT, "ret onl", 0) + "ret onl".len();
    let (line, character) = position_of(BROKEN_TEXT, onl_end);
    let list = features::completion(&analysis, line, character);
    let labels: Vec<&str> = list
        .get("items")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.get("label").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(labels, vec!["only_here"]);
    // Definition on `combine` inside the unterminated call.
    let combine_use = offset_of(BROKEN_TEXT, "ret combine(ready, 2", 0) + "ret ".len();
    let (line, character) = position_of(BROKEN_TEXT, combine_use);
    let definition = features::definition(&analysis, line, character);
    assert_eq!(
        definition.get("range").unwrap(),
        &range_of(
            BROKEN_TEXT,
            offset_of(BROKEN_TEXT, "fn combine", 0) + 3,
            offset_of(BROKEN_TEXT, "fn combine", 0) + 10
        )
    );
    // Hover and references on `sum`.
    let sum_use = offset_of(BROKEN_TEXT, "ret sum", 0) + "ret ".len();
    let (line, character) = position_of(BROKEN_TEXT, sum_use);
    let hover = features::hover(&analysis, line, character);
    let value = hover
        .get("contents")
        .and_then(|c| c.get("value"))
        .and_then(Value::as_str)
        .unwrap();
    assert!(value.contains("let sum: Int"), "value={value}");
    assert!(value.contains("kind: local"), "value={value}");
    let references = features::references(&analysis, line, character, true);
    let locations = references.as_array().unwrap();
    assert_eq!(locations.len(), 2);
    assert_eq!(
        locations[0].get("range").unwrap(),
        &range_of(
            BROKEN_TEXT,
            offset_of(BROKEN_TEXT, "let sum: Int", 0) + 4,
            offset_of(BROKEN_TEXT, "let sum: Int", 0) + 7
        )
    );
}

#[test]
fn server_advertises_and_answers_editor_requests() {
    let mut state = initialize_state();
    let init = {
        let mut state = ServerState::default();
        respond(
            &mut state,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":null,"capabilities":{}}}"#,
        )
    };
    let capabilities = init.get("result").unwrap().get("capabilities").unwrap();
    assert_eq!(
        capabilities.get("textDocumentSync").and_then(Value::as_i64),
        Some(1)
    );
    assert_eq!(
        capabilities
            .get("definitionProvider")
            .and_then(Value::as_bool),
        Some(true)
    );
    assert_eq!(
        capabilities.get("hoverProvider").and_then(Value::as_bool),
        Some(true)
    );
    assert_eq!(
        capabilities.get("positionEncoding").and_then(Value::as_str),
        Some("utf-16")
    );
    let completion_provider = capabilities.get("completionProvider").unwrap();
    assert_eq!(
        completion_provider
            .get("triggerCharacters")
            .and_then(Value::as_array)
            .map(|items| items.len()),
        Some(2)
    );
    open(&mut state, "file:///tmp/calc.themis", CALC_TEXT);
    let response = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"file:///tmp/calc.themis"}}}"#,
    );
    let result = response.get("result").unwrap().as_array().unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].get("name").and_then(Value::as_str), Some("Calc"));
    // Invalid params.
    let invalid = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///tmp/calc.themis"}}}"#,
    );
    assert_eq!(
        invalid
            .get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_i64),
        Some(-32602)
    );
    // Unknown document returns null instead of failing.
    let missing = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///tmp/does-not-exist.themis"},"position":{"line":0,"character":0}}}"#,
    );
    assert_eq!(missing.get("result"), Some(&Value::Null));
    // didChange invalidates the cached analysis.
    let toggled = CALC_TEXT.replace("combine", "merged");
    let mut change = String::from(
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///tmp/calc.themis","version":2},"contentChanges":[{"text":"#,
    );
    change.push_str(&serde_like_string(&toggled));
    change.push_str("}]}}");
    let _ = handle_message(&mut state, &json(&change));
    let response = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":5,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"file:///tmp/calc.themis"}}}"#,
    );
    let rendered_bytes = themis_tir::canonical_json(response.get("result").unwrap()).unwrap();
    let rendered = String::from_utf8(rendered_bytes).unwrap();
    assert!(rendered.contains("merged"));
    assert!(!rendered.contains("\"combine\""));
}

#[test]
fn workspace_symbols_include_open_overlay_and_skip_target_dirs() {
    let root = std::env::temp_dir().join(format!("themis-lsp-nav-{}", std::process::id()));
    let lib = root.join("lib");
    let target = root.join("target");
    fs::create_dir_all(&lib).unwrap();
    fs::create_dir_all(&target).unwrap();
    let main_path = root.join("main.themis");
    let util_path = lib.join("util.themis");
    let ignored_path = target.join("ignored.themis");
    let main_text = r#"module WsMain id "lsp.ws.main" generation 1 aliasing tree_borrows do
  fn alpha_helper (x: Int) -> Int effects none do
    ret x
  end
end
"#;
    let util_text = r#"module WsLib id "lsp.ws.lib" generation 1 aliasing tree_borrows do
  record beta_thing { field_one: Int }
  fn beta_helper (v: beta_thing) -> Int effects none do
    ret v.field_one
  end
end
"#;
    let ignored_text = r#"module Ignored id "lsp.ws.ignored" generation 1 aliasing tree_borrows do
  fn ignored_target_fn () -> Int effects none do
    ret 1
  end
end
"#;
    fs::write(&main_path, main_text).unwrap();
    fs::write(&util_path, util_text).unwrap();
    fs::write(&ignored_path, ignored_text).unwrap();

    let root_uri = themis_lsp::path_to_uri(&root.to_string_lossy());
    let init_params = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":{},"capabilities":{{}}}}}}"#,
        serde_like_string(&root_uri)
    );
    let mut state = ServerState::default();
    let _ = respond(&mut state, &init_params);
    // Open main.themis with an unsaved extra declaration.
    let overlay = main_text.replace(
        "  fn alpha_helper",
        "  fn gamma_open () -> Int effects none do\n    ret 3\n  end\n  fn alpha_helper",
    );
    let main_uri = themis_lsp::path_to_uri(&main_path.to_string_lossy());
    open(&mut state, &main_uri, &overlay);
    let query = |state: &mut ServerState, id: i64, query: &str| {
        respond(
            state,
            &format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"workspace/symbol","params":{{"query":{}}}}}"#,
                serde_like_string(query)
            ),
        )
    };
    let all = query(&mut state, 10, "helper");
    let items = all.get("result").unwrap().as_array().unwrap();
    let mut names: Vec<&str> = items
        .iter()
        .map(|item| item.get("name").unwrap().as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, vec!["alpha_helper", "beta_helper"]);
    let alpha = items
        .iter()
        .find(|item| item.get("name").and_then(Value::as_str) == Some("alpha_helper"))
        .unwrap();
    let beta = items
        .iter()
        .find(|item| item.get("name").and_then(Value::as_str) == Some("beta_helper"))
        .unwrap();
    assert_eq!(
        alpha
            .get("location")
            .and_then(|l| l.get("uri"))
            .and_then(Value::as_str),
        Some(main_uri.as_str())
    );
    assert_eq!(
        alpha.get("containerName").and_then(Value::as_str),
        Some("WsMain")
    );
    assert_eq!(
        beta.get("containerName").and_then(Value::as_str),
        Some("WsLib")
    );
    let first_range = alpha.get("location").and_then(|l| l.get("range")).unwrap();
    let alpha_start = overlay.find("alpha_helper").unwrap();
    assert_eq!(
        first_range,
        &range_of(&overlay, alpha_start, alpha_start + "alpha_helper".len())
    );
    let gamma = query(&mut state, 11, "gamma");
    let gamma_names: Vec<&str> = gamma
        .get("result")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.get("name").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(gamma_names, vec!["gamma_open"]);
    let ignored = query(&mut state, 12, "ignored_target");
    assert!(ignored
        .get("result")
        .unwrap()
        .as_array()
        .unwrap()
        .is_empty());
    let again = query(&mut state, 13, "helper");
    assert_eq!(all.get("result"), again.get("result"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn document_store_analysis_cache_tracks_version_text() {
    use themis_lsp::DocumentStore;
    let mut store = DocumentStore::default();
    let uri = "file:///tmp/cache.themis";
    store.insert(
        uri,
        1,
        CALC_TEXT.to_string(),
        "/tmp/cache.themis".to_string(),
    );
    let first = store.analysis(uri).unwrap();
    assert!(first.symbols.iter().any(|symbol| symbol.name == "combine"));
    let cached = store.analysis(uri).unwrap();
    assert!(std::rc::Rc::ptr_eq(&first, &cached));
    store.insert(
        uri,
        2,
        CALC_TEXT.replace("combine", "merged"),
        "/tmp/cache.themis".to_string(),
    );
    let second = store.analysis(uri).unwrap();
    assert!(!std::rc::Rc::ptr_eq(&first, &second));
    assert!(second.symbols.iter().any(|symbol| symbol.name == "merged"));
    assert!(!second.symbols.iter().any(|symbol| symbol.name == "combine"));
}

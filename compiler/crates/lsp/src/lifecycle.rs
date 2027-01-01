// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

use themis_tir::Value;

use crate::analysis::DocumentAnalysis;
use crate::diagnostics::{diagnostics_for_source, publish_diagnostics};
use crate::document::{uri_to_path, DocumentStore};
use crate::features;
use crate::json::{arr, b, obj as json_obj, s};
use crate::transport::{read_message, write_message, FrameError};
use crate::workspace::WorkspaceState;

const MAX_DISK_DOCUMENT_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Default, Clone)]
pub struct ServerState {
    pub initialized: bool,
    pub shutdown: bool,
    pub documents: DocumentStore,
    pub workspace: WorkspaceState,
}

#[derive(Debug)]
pub enum Action {
    Respond(Value),
    Notify(Value),
    Exit(i32),
    None,
}

pub fn error_response(id: Value, code: i64, message: &str) -> Value {
    let mut error = BTreeMap::new();
    error.insert("code".to_string(), Value::Int(code));
    error.insert("message".to_string(), Value::String(message.to_string()));
    let mut map = BTreeMap::new();
    map.insert("jsonrpc".to_string(), Value::String("2.0".to_string()));
    map.insert("id".to_string(), id);
    map.insert("error".to_string(), Value::Object(error));
    Value::Object(map)
}

pub fn parse_error_response() -> Value {
    error_response(Value::Null, -32700, "Parse error")
}

fn result_response(id: Value, result: Value) -> Value {
    let mut map = BTreeMap::new();
    map.insert("jsonrpc".to_string(), Value::String("2.0".to_string()));
    map.insert("id".to_string(), id);
    map.insert("result".to_string(), result);
    Value::Object(map)
}

fn valid_id(msg: &Value) -> Value {
    match msg.get("id") {
        Some(Value::Int(n)) => Value::Int(*n),
        Some(Value::String(s)) => Value::String(s.clone()),
        _ => Value::Null,
    }
}

fn workspace_roots_from_initialize(params: Option<&Value>) -> Vec<String> {
    let mut roots: Vec<String> = Vec::new();
    let Some(params) = params else {
        return roots;
    };
    let mut push_unique = |root: String| {
        if !roots.contains(&root) {
            roots.push(root);
        }
    };
    if let Some(uri) = params.get("rootUri").and_then(Value::as_str) {
        if let Some(path) = uri_to_path(uri) {
            push_unique(path);
        }
    }
    if let Some(folders) = params.get("workspaceFolders").and_then(Value::as_array) {
        for folder in folders {
            if let Some(uri) = folder.get("uri").and_then(Value::as_str) {
                if let Some(path) = uri_to_path(uri) {
                    push_unique(path);
                }
            }
        }
    }
    if let Some(path) = params.get("rootPath").and_then(Value::as_str) {
        if path.starts_with('/') {
            push_unique(path.to_string());
        }
    }
    roots
}

pub fn handle_message(state: &mut ServerState, msg: &Value) -> Action {
    handle_message_log(state, msg, &mut std::io::sink())
}

pub fn handle_message_log(state: &mut ServerState, msg: &Value, log: &mut dyn Write) -> Action {
    let obj = match msg.as_object() {
        Some(obj) => obj,
        None => return Action::Respond(error_response(Value::Null, -32600, "Invalid Request")),
    };
    let jsonrpc_ok = matches!(obj.get("jsonrpc"), Some(Value::String(s)) if s == "2.0");
    let method = match obj.get("method") {
        Some(Value::String(s)) => s.as_str(),
        _ => "",
    };
    if !jsonrpc_ok || method.is_empty() {
        return Action::Respond(error_response(valid_id(msg), -32600, "Invalid Request"));
    }
    let has_id = obj.contains_key("id");
    let id = obj.get("id").cloned().unwrap_or(Value::Null);

    if method == "exit" {
        return Action::Exit(if state.shutdown { 0 } else { 1 });
    }
    if method == "initialize" {
        if state.initialized {
            if has_id {
                return Action::Respond(error_response(
                    id,
                    -32600,
                    "Initialize request received more than once",
                ));
            }
            return Action::None;
        }
        state.initialized = true;
        state
            .workspace
            .set_roots(workspace_roots_from_initialize(obj.get("params")));
        if has_id {
            let mut capabilities = BTreeMap::new();
            capabilities.insert("textDocumentSync".to_string(), Value::Int(1));
            capabilities.insert(
                "completionProvider".to_string(),
                json_obj(vec![
                    ("triggerCharacters", arr(vec![s("."), s(":")])),
                    ("resolveProvider", b(false)),
                ]),
            );
            capabilities.insert("definitionProvider".to_string(), b(true));
            capabilities.insert("referencesProvider".to_string(), b(true));
            capabilities.insert("documentSymbolProvider".to_string(), b(true));
            capabilities.insert("hoverProvider".to_string(), b(true));
            capabilities.insert("workspaceSymbolProvider".to_string(), b(true));
            capabilities.insert("positionEncoding".to_string(), s("utf-16"));
            let mut server_info = BTreeMap::new();
            server_info.insert("name".to_string(), Value::String("themis-lsp".to_string()));
            server_info.insert("version".to_string(), Value::String("0.0.1".to_string()));
            let mut result = BTreeMap::new();
            result.insert("capabilities".to_string(), Value::Object(capabilities));
            result.insert("serverInfo".to_string(), Value::Object(server_info));
            return Action::Respond(result_response(id, Value::Object(result)));
        }
        return Action::None;
    }
    if !state.initialized && has_id {
        return Action::Respond(error_response(id, -32002, "Server not initialized"));
    }
    if method == "initialized" {
        return Action::None;
    }
    if method == "shutdown" {
        state.shutdown = true;
        if has_id {
            return Action::Respond(result_response(id, Value::Null));
        }
        return Action::None;
    }
    if state.initialized {
        match method {
            "textDocument/didOpen" => return handle_did_open(state, msg, log),
            "textDocument/didChange" => return handle_did_change(state, msg, log),
            "textDocument/didClose" => return handle_did_close(state, msg, log),
            "textDocument/completion"
            | "textDocument/definition"
            | "textDocument/references"
            | "textDocument/documentSymbol"
            | "textDocument/hover"
            | "workspace/symbol" => {
                if has_id {
                    return handle_nav_request(state, id, method, obj.get("params"));
                }
                return Action::None;
            }
            _ => {}
        }
    }
    // After shutdown, non-exit requests are not specially rejected in LSP-1 (deferred; LSP-2 may add).
    if has_id {
        return Action::Respond(error_response(id, -32601, "Method not found"));
    }
    Action::None
}

fn ok_response(id: Value, result: Value) -> Action {
    Action::Respond(result_response(id, result))
}

fn invalid_params(id: Value) -> Action {
    Action::Respond(error_response(id, -32602, "Invalid params"))
}

fn text_document_uri(params: Option<&Value>) -> Option<String> {
    params?
        .get("textDocument")?
        .get("uri")?
        .as_str()
        .map(str::to_string)
}

fn uri_and_position(params: Option<&Value>) -> Option<(String, u64, u64)> {
    let params = params?;
    let uri = text_document_uri(Some(params))?;
    let position = params.get("position")?;
    let line = position.get("line")?.as_i64()?;
    let character = position.get("character")?.as_i64()?;
    if line < 0 || character < 0 {
        return None;
    }
    Some((uri, line as u64, character as u64))
}

/// Analysis for a request: open documents use the cached in-memory analysis;
/// a `file:` uri that is not open is read from disk with a size cap so
/// `documentSymbol`/hover still work for unopened workspace files.
fn document_analysis(state: &mut ServerState, uri: &str) -> Option<Rc<DocumentAnalysis>> {
    if let Some(analysis) = state.documents.analysis(uri) {
        return Some(analysis);
    }
    let fs_path = uri_to_path(uri)?;
    let metadata = std::fs::metadata(&fs_path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_DISK_DOCUMENT_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(&fs_path).ok()?;
    Some(Rc::new(DocumentAnalysis::build(uri, &fs_path, &text, true)))
}

fn handle_nav_request(
    state: &mut ServerState,
    id: Value,
    method: &str,
    params: Option<&Value>,
) -> Action {
    match method {
        "workspace/symbol" => {
            let query = params
                .and_then(|params| params.get("query"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let result = state.workspace.workspace_symbols(&state.documents, query);
            ok_response(id, result)
        }
        "textDocument/documentSymbol" => {
            let Some(uri) = text_document_uri(params) else {
                return invalid_params(id);
            };
            let result = match document_analysis(state, &uri) {
                Some(analysis) => features::document_symbols(&analysis),
                None => Value::Null,
            };
            ok_response(id, result)
        }
        "textDocument/completion" | "textDocument/definition" | "textDocument/hover" => {
            let Some((uri, line, character)) = uri_and_position(params) else {
                return invalid_params(id);
            };
            let Some(analysis) = document_analysis(state, &uri) else {
                return ok_response(id, Value::Null);
            };
            let result = match method {
                "textDocument/completion" => features::completion(&analysis, line, character),
                "textDocument/definition" => features::definition(&analysis, line, character),
                _ => features::hover(&analysis, line, character),
            };
            ok_response(id, result)
        }
        "textDocument/references" => {
            let Some((uri, line, character)) = uri_and_position(params) else {
                return invalid_params(id);
            };
            let include_declaration = params
                .and_then(|params| params.get("context"))
                .and_then(|context| context.get("includeDeclaration"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let Some(analysis) = document_analysis(state, &uri) else {
                return ok_response(id, Value::Null);
            };
            ok_response(
                id,
                features::references(&analysis, line, character, include_declaration),
            )
        }
        _ => Action::Respond(error_response(id, -32601, "Method not found")),
    }
}

fn handle_did_open(state: &mut ServerState, msg: &Value, log: &mut dyn Write) -> Action {
    let doc = match msg.get("params").and_then(|p| p.get("textDocument")) {
        Some(doc) => doc,
        None => {
            let _ = writeln!(log, "themis-lsp: didOpen missing textDocument");
            return Action::None;
        }
    };
    let uri = match doc.get("uri").and_then(Value::as_str) {
        Some(uri) => uri,
        None => {
            let _ = writeln!(log, "themis-lsp: didOpen missing uri");
            return Action::None;
        }
    };
    let version = match doc.get("version").and_then(Value::as_i64) {
        Some(version) => version,
        None => {
            let _ = writeln!(log, "themis-lsp: didOpen missing version");
            return Action::None;
        }
    };
    let text = match doc.get("text").and_then(Value::as_str) {
        Some(text) => text.to_string(),
        None => {
            let _ = writeln!(log, "themis-lsp: didOpen missing text");
            return Action::None;
        }
    };
    let fs_path = match uri_to_path(uri) {
        Some(path) => path,
        None => {
            let _ = writeln!(log, "themis-lsp: non-file uri ignored: {uri}");
            return Action::None;
        }
    };
    state
        .documents
        .insert(uri, version, text.clone(), fs_path.clone());
    let diagnostics = diagnostics_for_source(&fs_path, &text);
    Action::Notify(publish_diagnostics(uri, Value::Int(version), diagnostics))
}

fn handle_did_change(state: &mut ServerState, msg: &Value, log: &mut dyn Write) -> Action {
    let params = match msg.get("params") {
        Some(params) => params,
        None => {
            let _ = writeln!(log, "themis-lsp: didChange missing params");
            return Action::None;
        }
    };
    let doc = match params.get("textDocument") {
        Some(doc) => doc,
        None => {
            let _ = writeln!(log, "themis-lsp: didChange missing textDocument");
            return Action::None;
        }
    };
    let uri = match doc.get("uri").and_then(Value::as_str) {
        Some(uri) => uri,
        None => {
            let _ = writeln!(log, "themis-lsp: didChange missing uri");
            return Action::None;
        }
    };
    let version = match doc.get("version").and_then(Value::as_i64) {
        Some(version) => version,
        None => {
            let _ = writeln!(log, "themis-lsp: didChange missing version");
            return Action::None;
        }
    };
    let changes = match params.get("contentChanges").and_then(Value::as_array) {
        Some(changes) => changes,
        None => {
            let _ = writeln!(log, "themis-lsp: didChange missing contentChanges");
            return Action::None;
        }
    };
    let fs_path = match uri_to_path(uri) {
        Some(path) => path,
        None => {
            let _ = writeln!(log, "themis-lsp: non-file uri ignored: {uri}");
            return Action::None;
        }
    };
    if state.documents.get(uri).is_none() {
        let _ = writeln!(log, "themis-lsp: didChange for unopened uri: {uri}");
        return Action::None;
    }
    let mut last_text: Option<String> = None;
    for change in changes {
        let obj = match change.as_object() {
            Some(obj) => obj,
            None => {
                let _ = writeln!(log, "themis-lsp: didChange change is not an object");
                return Action::None;
            }
        };
        if obj.contains_key("range") {
            let _ = writeln!(
                log,
                "themis-lsp: incremental change unsupported; draft skipped"
            );
            return Action::None;
        }
        let text = match change.get("text").and_then(Value::as_str) {
            Some(text) => text.to_string(),
            None => {
                let _ = writeln!(log, "themis-lsp: didChange change missing text");
                return Action::None;
            }
        };
        last_text = Some(text);
    }
    let text = match last_text {
        Some(text) => text,
        None => {
            let _ = writeln!(log, "themis-lsp: didChange has no changes");
            return Action::None;
        }
    };
    state
        .documents
        .insert(uri, version, text.clone(), fs_path.clone());
    let diagnostics = diagnostics_for_source(&fs_path, &text);
    Action::Notify(publish_diagnostics(uri, Value::Int(version), diagnostics))
}

fn handle_did_close(state: &mut ServerState, msg: &Value, log: &mut dyn Write) -> Action {
    let uri = match msg
        .get("params")
        .and_then(|p| p.get("textDocument"))
        .and_then(|d| d.get("uri"))
        .and_then(Value::as_str)
    {
        Some(uri) => uri,
        None => {
            let _ = writeln!(log, "themis-lsp: didClose missing uri");
            return Action::None;
        }
    };
    if uri_to_path(uri).is_none() {
        let _ = writeln!(log, "themis-lsp: non-file uri ignored: {uri}");
        return Action::None;
    }
    let version = match state.documents.remove(uri) {
        Some(doc) => Value::Int(doc.version),
        None => Value::Null,
    };
    Action::Notify(publish_diagnostics(uri, version, Vec::new()))
}

pub fn serve(mut input: impl BufRead, mut output: impl Write, mut log: impl Write) -> i32 {
    let mut state = ServerState::default();
    loop {
        match read_message(&mut input) {
            // Clean EOF before exit: treat as 0 so a closed pipe is not an error.
            Ok(None) => return 0,
            Ok(Some(msg)) => match handle_message_log(&mut state, &msg, &mut log) {
                Action::Respond(value) | Action::Notify(value) => {
                    if let Err(e) = write_message(&mut output, &value).and_then(|_| output.flush())
                    {
                        let _ = writeln!(log, "themis-lsp: write error: {e}");
                        return 1;
                    }
                }
                Action::Exit(code) => return code,
                Action::None => {}
            },
            Err(FrameError::InvalidJson(_)) => {
                let value = parse_error_response();
                if let Err(e) = write_message(&mut output, &value).and_then(|_| output.flush()) {
                    let _ = writeln!(log, "themis-lsp: write error: {e}");
                    return 1;
                }
            }
            Err(e) => {
                let _ = writeln!(log, "themis-lsp: frame error: {e}");
                return 1;
            }
        }
    }
}

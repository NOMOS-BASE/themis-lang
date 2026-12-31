// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io::{BufRead, Write};

use themis_tir::Value;

use crate::transport::{read_message, write_message, FrameError};

#[derive(Debug, Default, Clone)]
pub struct ServerState {
    pub initialized: bool,
    pub shutdown: bool,
}

#[derive(Debug)]
pub enum Action {
    Respond(Value),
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

pub fn handle_message(state: &mut ServerState, msg: &Value) -> Action {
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
        if has_id {
            let mut capabilities = BTreeMap::new();
            capabilities.insert("textDocumentSync".to_string(), Value::Int(1));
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
    // After shutdown, non-exit requests are not specially rejected in LSP-1 (deferred; LSP-2 may add).
    if has_id {
        return Action::Respond(error_response(id, -32601, "Method not found"));
    }
    Action::None
}

pub fn serve(mut input: impl BufRead, mut output: impl Write, mut log: impl Write) -> i32 {
    let mut state = ServerState::default();
    loop {
        match read_message(&mut input) {
            // Clean EOF before exit: treat as 0 so a closed pipe is not an error.
            Ok(None) => return 0,
            Ok(Some(msg)) => match handle_message(&mut state, &msg) {
                Action::Respond(value) => {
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

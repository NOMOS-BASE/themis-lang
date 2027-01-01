// SPDX-License-Identifier: Apache-2.0
//! Distributed runtime client used by the `themis-dist` CLI and tests.
//!
//! The client dials loopback only, sends closed `themis.dist_*` records and
//! validates every response envelope before returning it to the caller.

use std::time::Duration;

use themis_tir::Value;

use crate::error::{DistError, Result, DIST_ERR_CLIENT_TIMEOUT, DIST_ERR_PROTOCOL, DIST_ERR_USAGE};
use crate::http::{self, ClientTarget};
use crate::json::{
    check_closed, is_caller_id, is_export_name, is_node_id, is_request_id, need_bool, need_str,
    need_u64, need_value, parse_json,
};
use crate::protocol::{
    cancel_request_value, dispatch_request_value, DispatchRequest, CANCEL_RESPONSE_RECORD_KIND,
    DISPATCH_RESPONSE_RECORD_KIND, ERROR_RECORD_KIND, SCHEMA_VERSION,
    SHUTDOWN_RESPONSE_RECORD_KIND,
};

#[derive(Debug, Clone)]
pub struct DistClient {
    target: ClientTarget,
    timeout: Duration,
}

fn protocol_error(message: impl Into<String>) -> DistError {
    DistError::new(DIST_ERR_PROTOCOL, message)
}

fn parse_error_body(status: u16, body: &[u8]) -> DistError {
    let malformed = || {
        protocol_error(format!(
            "node returned HTTP status {} with an unrecognized error body",
            status
        ))
    };
    let value = match parse_json(body) {
        Ok(value) => value,
        Err(_) => return malformed(),
    };
    let ctx = "dist_error";
    if check_closed(
        &value,
        &["schema_version", "record_kind", "code", "message"],
        ctx,
    )
    .is_err()
    {
        return malformed();
    }
    let schema_version = match value.get("schema_version").and_then(Value::as_str) {
        Some(text) if text == SCHEMA_VERSION => text,
        _ => return malformed(),
    };
    let record_kind = match value.get("record_kind").and_then(Value::as_str) {
        Some(text) if text == ERROR_RECORD_KIND => text,
        _ => return malformed(),
    };
    let code = match value.get("code").and_then(Value::as_str) {
        Some(text) if !text.is_empty() && text.is_ascii() => text,
        _ => return malformed(),
    };
    let message = match value.get("message").and_then(Value::as_str) {
        Some(text) => text,
        None => return malformed(),
    };
    let _ = (schema_version, record_kind);
    DistError::remote(code, message, status)
}

impl DistClient {
    /// Build a client from a loopback node base URL.
    pub fn new(url: &str, client_timeout_ms: u64) -> Result<DistClient> {
        let target = http::parse_base_url(url)?;
        if client_timeout_ms == 0 {
            return Err(DistError::new(
                DIST_ERR_USAGE,
                "client-timeout-ms must be at least 1",
            ));
        }
        Ok(DistClient {
            target,
            timeout: Duration::from_millis(client_timeout_ms),
        })
    }

    pub fn target(&self) -> &ClientTarget {
        &self.target
    }

    pub fn client_timeout(&self) -> Duration {
        self.timeout
    }

    fn request_raw(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        bearer: Option<&str>,
    ) -> Result<(u16, Vec<u8>)> {
        http::request(&self.target, method, path, body, bearer, self.timeout)
    }

    fn request_json(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        bearer: Option<&str>,
    ) -> Result<Value> {
        let encoded = match body {
            Some(value) => crate::json::canonical(value)?,
            None => Vec::new(),
        };
        let (status, response) = self.request_raw(method, path, &encoded, bearer)?;
        if status >= 400 {
            return Err(parse_error_body(status, &response));
        }
        if !(200..300).contains(&status) {
            return Err(protocol_error(format!(
                "node returned unexpected HTTP status {} for {} {}",
                status, method, path
            )));
        }
        parse_json(&response).map_err(|e| {
            protocol_error(format!(
                "node response for {} {} is not valid JSON: {}",
                method, path, e.message
            ))
        })
    }

    pub fn health(&self) -> Result<Value> {
        let value = self.request_json("GET", "/v1/health", None, None)?;
        validate_health(&value)?;
        Ok(value)
    }

    pub fn exports(&self) -> Result<Value> {
        let value = self.request_json("GET", "/v1/exports", None, None)?;
        validate_exports(&value)?;
        Ok(value)
    }

    /// Send one dispatch request and validate the response envelope. A node
    /// error record is returned as the matching `DIST-ERR-*` error.
    pub fn dispatch(&self, request: &DispatchRequest) -> Result<Value> {
        let value = dispatch_request_value(request);
        let response = self.request_json("POST", "/v1/dispatch", Some(&value), None)?;
        validate_dispatch_response(&response, request)
    }

    /// Send a cancel request for an in-flight dispatch.
    pub fn cancel(&self, caller: &str, capability: &str, request_id: &str) -> Result<Value> {
        let value = cancel_request_value(caller, capability, request_id);
        let response = self.request_json("POST", "/v1/cancel", Some(&value), None)?;
        validate_cancel_response(&response, request_id)
    }

    /// Request a graceful node shutdown with the admin bearer token.
    pub fn shutdown(&self, admin_token: &str) -> Result<Value> {
        let response = self.request_json("POST", "/v1/shutdown", None, Some(admin_token))?;
        validate_shutdown_response(&response)
    }
}

/// Validate the closed record envelope: exact member set, schema version and
/// record kind. Each response kind passes its own exact member list; the
/// client never accepts the union of all record kinds.
fn validate_envelope(
    value: &Value,
    expected_kind: &str,
    ctx: &str,
    allowed: &[&str],
) -> Result<()> {
    check_closed(value, allowed, ctx).map_err(|e| protocol_error(e.message))?;
    let schema_version =
        need_str(value, "schema_version", ctx).map_err(|e| protocol_error(e.message))?;
    if schema_version != SCHEMA_VERSION {
        return Err(protocol_error(format!(
            "{}: unsupported schema_version '{}'",
            ctx, schema_version
        )));
    }
    let record_kind = need_str(value, "record_kind", ctx).map_err(|e| protocol_error(e.message))?;
    if record_kind != expected_kind {
        return Err(protocol_error(format!(
            "{}: record_kind must be '{}'",
            ctx, expected_kind
        )));
    }
    Ok(())
}

fn validate_node_id(value: &Value, ctx: &str, field: &str) -> Result<String> {
    let text = need_str(value, field, ctx).map_err(|e| protocol_error(e.message))?;
    if !is_node_id(text) {
        return Err(protocol_error(format!(
            "{}: {} '{}' is not a node identifier",
            ctx, field, text
        )));
    }
    Ok(text.to_string())
}

fn validate_health(value: &Value) -> Result<()> {
    let ctx = "dist_node_health";
    validate_envelope(
        value,
        crate::protocol::HEALTH_RECORD_KIND,
        ctx,
        &[
            "schema_version",
            "record_kind",
            "status",
            "node_id",
            "protocol",
        ],
    )?;
    if need_str(value, "status", ctx).map_err(|e| protocol_error(e.message))? != "ok" {
        return Err(protocol_error("dist_node_health: status must be 'ok'"));
    }
    validate_node_id(value, ctx, "node_id")?;
    let protocol = need_str(value, "protocol", ctx).map_err(|e| protocol_error(e.message))?;
    if protocol != crate::protocol::PROTOCOL_VERSION {
        return Err(protocol_error(format!(
            "dist_node_health: protocol '{}' is not '{}'",
            protocol,
            crate::protocol::PROTOCOL_VERSION
        )));
    }
    Ok(())
}

fn validate_export_entry(entry: &Value, ctx: &str) -> Result<()> {
    check_closed(
        entry,
        &[
            "name",
            "module_id",
            "generation",
            "kind",
            "params",
            "policy",
        ],
        ctx,
    )
    .map_err(|e| protocol_error(e.message))?;
    let name = need_str(entry, "name", ctx).map_err(|e| protocol_error(e.message))?;
    if !is_export_name(name) {
        return Err(protocol_error(format!(
            "{}: export name '{}' is invalid",
            ctx, name
        )));
    }
    let module_id = need_str(entry, "module_id", ctx).map_err(|e| protocol_error(e.message))?;
    if !is_export_name(module_id) {
        return Err(protocol_error(format!(
            "{}: module_id '{}' is invalid",
            ctx, module_id
        )));
    }
    let generation = need_str(entry, "generation", ctx).map_err(|e| protocol_error(e.message))?;
    let expected_prefix = format!("{}@g", module_id);
    let valid_generation = match generation.strip_prefix(&expected_prefix) {
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    };
    if !valid_generation {
        return Err(protocol_error(format!(
            "{}: generation '{}' is not '<module_id>@g<n>'",
            ctx, generation
        )));
    }
    let kind = need_str(entry, "kind", ctx).map_err(|e| protocol_error(e.message))?;
    if kind != "expr" && kind != "exec" {
        return Err(protocol_error(format!(
            "{}: kind '{}' is not expr or exec",
            ctx, kind
        )));
    }
    let params = need_value(entry, "params", ctx)
        .map_err(|e| protocol_error(e.message))?
        .as_array()
        .ok_or_else(|| protocol_error(format!("{}: params must be an array", ctx)))?;
    if params.len() > 8 {
        return Err(protocol_error(format!(
            "{}: params has {} entries, above the 8 parameter limit",
            ctx,
            params.len()
        )));
    }
    for (index, param) in params.iter().enumerate() {
        let param_ctx = format!("{}.params[{}]", ctx, index);
        check_closed(param, &["name", "type"], &param_ctx)
            .map_err(|e| protocol_error(e.message))?;
        let param_name =
            need_str(param, "name", &param_ctx).map_err(|e| protocol_error(e.message))?;
        if !crate::json::is_param_name(param_name) {
            return Err(protocol_error(format!(
                "{}: parameter name '{}' is invalid",
                param_ctx, param_name
            )));
        }
        let ty = need_str(param, "type", &param_ctx).map_err(|e| protocol_error(e.message))?;
        if !matches!(ty, "int" | "bool" | "text" | "value") {
            return Err(protocol_error(format!(
                "{}: parameter type '{}' is invalid",
                param_ctx, ty
            )));
        }
    }
    let policy_ctx = format!("{}.policy", ctx);
    let policy = need_value(entry, "policy", ctx).map_err(|e| protocol_error(e.message))?;
    check_closed(policy, &["class", "rights", "audit"], &policy_ctx)
        .map_err(|e| protocol_error(e.message))?;
    let class = need_str(policy, "class", &policy_ctx).map_err(|e| protocol_error(e.message))?;
    let class_is_root = matches!(class, "process_control" | "ffi" | "device");
    if !matches!(
        class,
        "generic" | "filesystem" | "network" | "process_control" | "ffi" | "device"
    ) {
        return Err(protocol_error(format!(
            "{}: capability class '{}' is invalid",
            policy_ctx, class
        )));
    }
    let rights = need_value(policy, "rights", &policy_ctx)
        .map_err(|e| protocol_error(e.message))?
        .as_array()
        .ok_or_else(|| protocol_error(format!("{}: rights must be an array", policy_ctx)))?;
    if rights.is_empty() || rights.len() > 4 {
        return Err(protocol_error(format!(
            "{}: rights must contain 1 to 4 entries",
            policy_ctx
        )));
    }
    let mut seen: Vec<&str> = Vec::new();
    for right in rights {
        let text = right.as_str().ok_or_else(|| {
            protocol_error(format!("{}: rights entries must be strings", policy_ctx))
        })?;
        if !matches!(text, "read" | "write" | "call" | "attenuate") || seen.contains(&text) {
            return Err(protocol_error(format!(
                "{}: right '{}' is invalid or duplicated",
                policy_ctx, text
            )));
        }
        seen.push(text);
    }
    if !seen.contains(&"call") {
        return Err(protocol_error(format!(
            "{}: policy must require the call right",
            policy_ctx
        )));
    }
    let audit = need_bool(policy, "audit", &policy_ctx).map_err(|e| protocol_error(e.message))?;
    if class_is_root && !audit {
        return Err(protocol_error(format!(
            "{}: policy on a non-attenuable root-grant class requires audit: true",
            policy_ctx
        )));
    }
    Ok(())
}

fn validate_exports(value: &Value) -> Result<()> {
    let ctx = "dist_export_list";
    validate_envelope(
        value,
        crate::protocol::EXPORT_LIST_RECORD_KIND,
        ctx,
        &["schema_version", "record_kind", "node_id", "exports"],
    )?;
    validate_node_id(value, ctx, "node_id")?;
    let exports = need_value(value, "exports", ctx)
        .map_err(|e| protocol_error(e.message))?
        .as_array()
        .ok_or_else(|| protocol_error("dist_export_list: exports must be an array"))?;
    let mut previous: Option<String> = None;
    for (index, entry) in exports.iter().enumerate() {
        let entry_ctx = format!("{}.exports[{}]", ctx, index);
        validate_export_entry(entry, &entry_ctx)?;
        let name = need_str(entry, "name", &entry_ctx)
            .map_err(|e| protocol_error(e.message))?
            .to_string();
        if let Some(previous) = &previous {
            if previous.as_bytes() >= name.as_bytes() {
                return Err(protocol_error(format!(
                    "{}: exports must be sorted strictly ascending by name",
                    ctx
                )));
            }
        }
        previous = Some(name);
    }
    Ok(())
}

fn validate_dispatch_response(response: &Value, request: &DispatchRequest) -> Result<Value> {
    let ctx = "dist_dispatch_response";
    validate_envelope(
        response,
        DISPATCH_RESPONSE_RECORD_KIND,
        ctx,
        &[
            "schema_version",
            "record_kind",
            "request_id",
            "node_id",
            "export",
            "caller",
            "status",
            "result",
            "timeout_ms",
        ],
    )?;
    let request_id =
        need_str(response, "request_id", ctx).map_err(|e| protocol_error(e.message))?;
    if !is_request_id(request_id) || request_id != request.request_id {
        return Err(protocol_error(format!(
            "{}: request_id '{}' does not match the sent request '{}'",
            ctx, request_id, request.request_id
        )));
    }
    let export = need_str(response, "export", ctx).map_err(|e| protocol_error(e.message))?;
    if !is_export_name(export) || export != request.export {
        return Err(protocol_error(format!(
            "{}: export '{}' does not match the sent export '{}'",
            ctx, export, request.export
        )));
    }
    let caller = need_str(response, "caller", ctx).map_err(|e| protocol_error(e.message))?;
    if !is_caller_id(caller) || caller != request.caller {
        return Err(protocol_error(format!(
            "{}: caller '{}' does not match the sent caller '{}'",
            ctx, caller, request.caller
        )));
    }
    validate_node_id(response, ctx, "node_id")?;
    if need_str(response, "status", ctx).map_err(|e| protocol_error(e.message))? != "ok" {
        return Err(protocol_error(
            "dist_dispatch_response: status must be 'ok'",
        ));
    }
    need_value(response, "result", ctx).map_err(|e| protocol_error(e.message))?;
    let timeout_ms =
        need_u64(response, "timeout_ms", ctx).map_err(|e| protocol_error(e.message))?;
    if timeout_ms == 0 || timeout_ms > request.timeout_ms {
        return Err(protocol_error(
            "dist_dispatch_response: timeout_ms is outside the requested invocation timeout",
        ));
    }
    Ok(response.clone())
}

fn validate_cancel_response(response: &Value, request_id: &str) -> Result<Value> {
    let ctx = "dist_cancel_response";
    validate_envelope(
        response,
        CANCEL_RESPONSE_RECORD_KIND,
        ctx,
        &[
            "schema_version",
            "record_kind",
            "request_id",
            "node_id",
            "status",
        ],
    )?;
    let echoed = need_str(response, "request_id", ctx).map_err(|e| protocol_error(e.message))?;
    if !is_request_id(echoed) || echoed != request_id {
        return Err(protocol_error(format!(
            "{}: request_id '{}' does not match the sent request '{}'",
            ctx, echoed, request_id
        )));
    }
    validate_node_id(response, ctx, "node_id")?;
    if need_str(response, "status", ctx).map_err(|e| protocol_error(e.message))? != "cancelled" {
        return Err(protocol_error(
            "dist_cancel_response: status must be 'cancelled'",
        ));
    }
    Ok(response.clone())
}

fn validate_shutdown_response(response: &Value) -> Result<Value> {
    let ctx = "dist_shutdown_response";
    validate_envelope(
        response,
        SHUTDOWN_RESPONSE_RECORD_KIND,
        ctx,
        &[
            "schema_version",
            "record_kind",
            "node_id",
            "status",
            "drain_timeout_ms",
        ],
    )?;
    validate_node_id(response, ctx, "node_id")?;
    if need_str(response, "status", ctx).map_err(|e| protocol_error(e.message))? != "draining" {
        return Err(protocol_error(
            "dist_shutdown_response: status must be 'draining'",
        ));
    }
    need_u64(response, "drain_timeout_ms", ctx).map_err(|e| protocol_error(e.message))?;
    Ok(response.clone())
}

/// A client-side transport timeout error helper exposed for tests.
pub fn client_timeout_error(what: &str, timeout_ms: u64) -> DistError {
    DistError::new(
        DIST_ERR_CLIENT_TIMEOUT,
        format!("{} timed out after {} ms", what, timeout_ms),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{
        dispatch_response_record, health_record, shutdown_record, DispatchRequest,
    };

    fn request() -> DispatchRequest {
        DispatchRequest {
            request_id: "r-1".to_string(),
            caller: "cli".to_string(),
            capability: "cap".to_string(),
            export: "math.add".to_string(),
            args: vec![],
            timeout_ms: 1000,
        }
    }

    #[test]
    fn dispatch_response_rejects_members_of_other_record_kinds() {
        let request = request();
        let valid = dispatch_response_record("node-a", &request, Value::Int(5), 1000);
        assert!(validate_dispatch_response(&valid, &request).is_ok());
        let mut object = valid.as_object().unwrap().clone();
        object.insert("exports".to_string(), Value::Array(Vec::new()));
        let error = validate_dispatch_response(&Value::Object(object), &request).unwrap_err();
        assert_eq!(error.code, DIST_ERR_PROTOCOL);
        let mut object = valid.as_object().unwrap().clone();
        object.insert("drain_timeout_ms".to_string(), Value::Int(1));
        assert_eq!(
            validate_dispatch_response(&Value::Object(object), &request)
                .unwrap_err()
                .code,
            DIST_ERR_PROTOCOL
        );
    }

    #[test]
    fn health_and_shutdown_envelopes_are_exact() {
        let health = health_record("node-a");
        validate_health(&health).unwrap();
        let mut object = health.as_object().unwrap().clone();
        object.insert("drain_timeout_ms".to_string(), Value::Int(1));
        assert_eq!(
            validate_health(&Value::Object(object)).unwrap_err().code,
            DIST_ERR_PROTOCOL
        );
        let shutdown = shutdown_record("node-a", 5000);
        validate_shutdown_response(&shutdown).unwrap();
        let mut object = shutdown.as_object().unwrap().clone();
        object.insert("exports".to_string(), Value::Array(Vec::new()));
        assert_eq!(
            validate_shutdown_response(&Value::Object(object))
                .unwrap_err()
                .code,
            DIST_ERR_PROTOCOL
        );
    }

    #[test]
    fn export_list_entries_are_validated() {
        let value = Value::Object(
            [
                (
                    "schema_version".to_string(),
                    Value::String(crate::protocol::SCHEMA_VERSION.to_string()),
                ),
                (
                    "record_kind".to_string(),
                    Value::String(crate::protocol::EXPORT_LIST_RECORD_KIND.to_string()),
                ),
                ("node_id".to_string(), Value::String("node-a".to_string())),
                (
                    "exports".to_string(),
                    Value::Array(vec![crate::json::obj(vec![
                        ("name", Value::String("math.add".to_string())),
                        ("module_id", Value::String("fixture.math".to_string())),
                        ("generation", Value::String("fixture.math@g1".to_string())),
                        ("kind", Value::String("expr".to_string())),
                        ("params", Value::Array(Vec::new())),
                        (
                            "policy",
                            crate::json::obj(vec![
                                ("class", Value::String("generic".to_string())),
                                (
                                    "rights",
                                    Value::Array(vec![Value::String("call".to_string())]),
                                ),
                                ("audit", Value::Bool(false)),
                            ]),
                        ),
                    ])]),
                ),
            ]
            .into_iter()
            .collect(),
        );
        validate_exports(&value).unwrap();
        let mut object = value.as_object().unwrap().clone();
        let mut exports = object.get("exports").unwrap().as_array().unwrap().clone();
        let mut entry = exports[0].as_object().unwrap().clone();
        entry.insert(
            "executable".to_string(),
            Value::String("/tmp/app".to_string()),
        );
        exports[0] = Value::Object(entry);
        object.insert("exports".to_string(), Value::Array(exports));
        assert_eq!(
            validate_exports(&Value::Object(object)).unwrap_err().code,
            DIST_ERR_PROTOCOL
        );
    }

    #[test]
    fn error_body_is_closed_and_typed() {
        let body = crate::json::canonical(&crate::json::obj(vec![
            ("schema_version", Value::String("1.0".to_string())),
            ("record_kind", Value::String("dist_error".to_string())),
            ("code", Value::String("DIST-ERR-ARGS".to_string())),
            ("message", Value::String("bad args".to_string())),
        ]))
        .unwrap();
        let error = parse_error_body(400, &body);
        assert_eq!(error.code, "DIST-ERR-ARGS");
        let body = crate::json::canonical(&crate::json::obj(vec![
            ("schema_version", Value::String("1.0".to_string())),
            ("record_kind", Value::String("dist_error".to_string())),
            ("code", Value::String("DIST-ERR-ARGS".to_string())),
            ("message", Value::String("bad args".to_string())),
            ("extra", Value::Int(1)),
        ]))
        .unwrap();
        assert_eq!(parse_error_body(400, &body).code, DIST_ERR_PROTOCOL);
    }
}

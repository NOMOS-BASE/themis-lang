// SPDX-License-Identifier: Apache-2.0
//! Closed wire records of THEMIS-DIST-001.
//!
//! Record kinds: `themis.dist_node_health.v1`, `themis.dist_export_list.v1`,
//! `themis.dist_dispatch_request.v1`, `themis.dist_dispatch_response.v1`,
//! `themis.dist_cancel_request.v1`, `themis.dist_cancel_response.v1`,
//! `themis.dist_shutdown_response.v1` and `themis.dist_error.v1`.

use themis_tir::Value;

use crate::config::NodeConfig;
use crate::error::{DistError, Result, DIST_ERR_SCHEMA};
use crate::json::{
    is_caller_id, is_export_name, is_request_id, need_str, need_u64, need_value, obj,
};

pub const SCHEMA_VERSION: &str = "1.0";
pub const PROTOCOL_VERSION: &str = "themis-dist/1.0";

pub const HEALTH_RECORD_KIND: &str = "dist_node_health";
pub const EXPORT_LIST_RECORD_KIND: &str = "dist_export_list";
pub const DISPATCH_REQUEST_RECORD_KIND: &str = "dist_dispatch_request";
pub const DISPATCH_RESPONSE_RECORD_KIND: &str = "dist_dispatch_response";
pub const CANCEL_REQUEST_RECORD_KIND: &str = "dist_cancel_request";
pub const CANCEL_RESPONSE_RECORD_KIND: &str = "dist_cancel_response";
pub const SHUTDOWN_RESPONSE_RECORD_KIND: &str = "dist_shutdown_response";
pub const ERROR_RECORD_KIND: &str = "dist_error";

fn schema(message: impl Into<String>) -> DistError {
    DistError::new(DIST_ERR_SCHEMA, message)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchRequest {
    pub request_id: String,
    pub caller: String,
    pub capability: String,
    pub export: String,
    pub args: Vec<Value>,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelRequest {
    pub request_id: String,
    pub caller: String,
    pub capability: String,
}

pub fn health_record(node_id: &str) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        ("record_kind", Value::String(HEALTH_RECORD_KIND.to_string())),
        ("status", Value::String("ok".to_string())),
        ("node_id", Value::String(node_id.to_string())),
        ("protocol", Value::String(PROTOCOL_VERSION.to_string())),
    ])
}

pub fn exports_record(config: &NodeConfig) -> Value {
    let exports = config
        .exports
        .values()
        .map(|export| export.to_value())
        .collect();
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(EXPORT_LIST_RECORD_KIND.to_string()),
        ),
        ("node_id", Value::String(config.node_id.clone())),
        ("exports", Value::Array(exports)),
    ])
}

pub fn error_record(error: &DistError) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        ("record_kind", Value::String(ERROR_RECORD_KIND.to_string())),
        ("code", Value::String(error.code.clone())),
        ("message", Value::String(error.message.clone())),
    ])
}

pub fn dispatch_response_record(
    node_id: &str,
    request: &DispatchRequest,
    result: Value,
    effective_timeout_ms: u64,
) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(DISPATCH_RESPONSE_RECORD_KIND.to_string()),
        ),
        ("request_id", Value::String(request.request_id.clone())),
        ("node_id", Value::String(node_id.to_string())),
        ("export", Value::String(request.export.clone())),
        ("caller", Value::String(request.caller.clone())),
        ("status", Value::String("ok".to_string())),
        ("result", result),
        (
            "timeout_ms",
            Value::Int(effective_timeout_ms.min(i64::MAX as u64) as i64),
        ),
    ])
}

pub fn cancel_response_record(node_id: &str, request_id: &str) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(CANCEL_RESPONSE_RECORD_KIND.to_string()),
        ),
        ("request_id", Value::String(request_id.to_string())),
        ("node_id", Value::String(node_id.to_string())),
        ("status", Value::String("cancelled".to_string())),
    ])
}

pub fn shutdown_record(node_id: &str, drain_timeout_ms: u64) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(SHUTDOWN_RESPONSE_RECORD_KIND.to_string()),
        ),
        ("node_id", Value::String(node_id.to_string())),
        ("status", Value::String("draining".to_string())),
        (
            "drain_timeout_ms",
            Value::Int(drain_timeout_ms.min(i64::MAX as u64) as i64),
        ),
    ])
}

fn check_dispatch_envelope(value: &Value) -> Result<()> {
    let ctx = DISPATCH_REQUEST_RECORD_KIND;
    let map = value
        .as_object()
        .ok_or_else(|| schema(format!("{}: expected JSON object", ctx)))?;
    let allowed = [
        "schema_version",
        "record_kind",
        "request_id",
        "caller",
        "capability",
        "export",
        "args",
        "timeout_ms",
    ];
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema(format!("{}: unknown member '{}'", ctx, key)));
        }
    }
    let schema_version = need_str(value, "schema_version", ctx)?;
    if schema_version != SCHEMA_VERSION {
        return Err(schema(format!(
            "{}: unsupported schema_version '{}'",
            ctx, schema_version
        )));
    }
    let record_kind = need_str(value, "record_kind", ctx)?;
    if record_kind != DISPATCH_REQUEST_RECORD_KIND {
        return Err(schema(format!(
            "{}: record_kind must be '{}'",
            ctx, DISPATCH_REQUEST_RECORD_KIND
        )));
    }
    Ok(())
}

pub fn parse_dispatch_request(value: &Value) -> Result<DispatchRequest> {
    let ctx = DISPATCH_REQUEST_RECORD_KIND;
    check_dispatch_envelope(value)?;
    let request_id = need_str(value, "request_id", ctx)?.to_string();
    if !is_request_id(&request_id) {
        return Err(schema(format!(
            "{}: request_id '{}' must match [A-Za-z0-9][A-Za-z0-9._-]{{0,63}}",
            ctx, request_id
        )));
    }
    let caller = need_str(value, "caller", ctx)?.to_string();
    if !is_caller_id(&caller) {
        return Err(schema(format!(
            "{}: caller '{}' must match [a-z][a-z0-9_-]{{0,31}}",
            ctx, caller
        )));
    }
    let capability = need_str(value, "capability", ctx)?.to_string();
    let export = need_str(value, "export", ctx)?.to_string();
    if !is_export_name(&export) {
        return Err(schema(format!(
            "{}: export '{}' must match [a-z][a-z0-9_.-]{{0,63}}",
            ctx, export
        )));
    }
    let args = need_value(value, "args", ctx)?
        .as_array()
        .ok_or_else(|| schema(format!("{}: args must be an array", ctx)))?
        .clone();
    if args.len() > 32 {
        return Err(DistError::new(
            crate::error::DIST_ERR_ARGS,
            format!(
                "{}: args has {} entries, above the 32 argument limit",
                ctx,
                args.len()
            ),
        ));
    }
    let timeout_ms = need_u64(value, "timeout_ms", ctx)?;
    if timeout_ms == 0 {
        return Err(schema(format!("{}: timeout_ms must be at least 1", ctx)));
    }
    if timeout_ms > 3_600_000 {
        return Err(schema(format!(
            "{}: timeout_ms {} exceeds the protocol maximum of 3600000",
            ctx, timeout_ms
        )));
    }
    Ok(DispatchRequest {
        request_id,
        caller,
        capability,
        export,
        args,
        timeout_ms,
    })
}

pub fn parse_cancel_request(value: &Value) -> Result<CancelRequest> {
    let ctx = CANCEL_REQUEST_RECORD_KIND;
    let map = value
        .as_object()
        .ok_or_else(|| schema(format!("{}: expected JSON object", ctx)))?;
    let allowed = [
        "schema_version",
        "record_kind",
        "request_id",
        "caller",
        "capability",
    ];
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema(format!("{}: unknown member '{}'", ctx, key)));
        }
    }
    let schema_version = need_str(value, "schema_version", ctx)?;
    if schema_version != SCHEMA_VERSION {
        return Err(schema(format!(
            "{}: unsupported schema_version '{}'",
            ctx, schema_version
        )));
    }
    let record_kind = need_str(value, "record_kind", ctx)?;
    if record_kind != CANCEL_REQUEST_RECORD_KIND {
        return Err(schema(format!(
            "{}: record_kind must be '{}'",
            ctx, CANCEL_REQUEST_RECORD_KIND
        )));
    }
    let request_id = need_str(value, "request_id", ctx)?.to_string();
    if !is_request_id(&request_id) {
        return Err(schema(format!(
            "{}: request_id '{}' must match [A-Za-z0-9][A-Za-z0-9._-]{{0,63}}",
            ctx, request_id
        )));
    }
    let caller = need_str(value, "caller", ctx)?.to_string();
    if !is_caller_id(&caller) {
        return Err(schema(format!(
            "{}: caller '{}' must match [a-z][a-z0-9_-]{{0,31}}",
            ctx, caller
        )));
    }
    let capability = need_str(value, "capability", ctx)?.to_string();
    Ok(CancelRequest {
        request_id,
        caller,
        capability,
    })
}

pub fn dispatch_request_value(request: &DispatchRequest) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(DISPATCH_REQUEST_RECORD_KIND.to_string()),
        ),
        ("request_id", Value::String(request.request_id.clone())),
        ("caller", Value::String(request.caller.clone())),
        ("capability", Value::String(request.capability.clone())),
        ("export", Value::String(request.export.clone())),
        ("args", Value::Array(request.args.clone())),
        (
            "timeout_ms",
            Value::Int(request.timeout_ms.min(i64::MAX as u64) as i64),
        ),
    ])
}

pub fn cancel_request_value(caller: &str, capability: &str, request_id: &str) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(CANCEL_REQUEST_RECORD_KIND.to_string()),
        ),
        ("request_id", Value::String(request_id.to_string())),
        ("caller", Value::String(caller.to_string())),
        ("capability", Value::String(capability.to_string())),
    ])
}

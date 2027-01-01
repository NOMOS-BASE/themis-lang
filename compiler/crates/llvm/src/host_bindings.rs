//! Closed host binding manifest loader and validator (THEMIS-ABI-001 0.6.0
//! section 3.4).
//!
//! The manifest is a closed top-level JSON object with exactly the keys
//! `schema` (`themis.host_bindings`), `schema_version` (`0.0.2`),
//! `abi_artifact_version` (`0.6.0`) and `bindings` (array). Each binding is a
//! closed object with exactly:
//! - `module_id`: a published stdlib module id `std.<area>.<name>` where
//!   `<area>` and `<name>` match `^[a-z][a-z0-9_]*$` (design choice: the
//!   published module set is the closed naming surface, so a binding cannot
//!   target an arbitrary module string), or the bootstrap module id
//!   `selfhost.compiler` whose only allowed symbols are the three output sink
//!   primitives (no generic file write is exposed to language modules);
//! - `function`: source-level function name, ASCII identifier
//!   `^[A-Za-z_][A-Za-z0-9_]*$`, matched against TIR `function.display_name`
//!   together with the current module id;
//! - `host_symbol`: one of the 69 C identifiers of ABI section 3.4 (0.6.0 symbol set)
//!   without the Darwin leading underscore; the three output sink symbols are
//!   published ABI 0.6.0 rows but are bindable only to `selfhost.compiler`;
//! - `signature`: closed object `{ "params": [<type>, ...], "result": <type> }`
//!   where params are `i64`/`i32`/`text` and the result is `i64`/`i32`/`void`.
//!   A `text` parameter expands to two i64 registers `(ptr, len)` per the ABI
//!   0.3.0 text argument convention.
//!
//! The shape stays closed because the host runtime symbol set of ABI 0.6.0 is
//! closed and grows only by a MINOR ABI artifact version. Reopening condition:
//! a future ABI artifact version that adds a host symbol, a new parameter or
//! result scalar class, or a machine-readable manifest extension must update
//! this loader and [`HOST_SYMBOLS`] together.
//!
//! [`stdlib_module_ids`] reads the live published stdlib artifact embedded at
//! compile time (`spec/stdlib/themis-stdlib.md`) and extracts the closed set of
//! `std.<area>.<name>` module ids. Reopening condition: replace this text scan
//! with parsing published module records when stdlib modules ship
//! machine-readable export tables.
//!
//! Call-site lowering rewrites only intra-module TIR `call` instructions whose
//! callee resolves to a function of the current module whose
//! `(module_id, display_name)` matches a binding. `dispatch` instructions are
//! NOT rewritten: TIR `call.callee` is a local function id `f<n>` only, while
//! cross-module calls are `dispatch` with an export name and go through the
//! dispatch slot per ABI 3.3 (DR-ARCH-D13 reloadable slot). A bound function's
//! own body and declaration are still lowered/emitted as usual because TIR
//! carries the body and module metadata references it; only call sites are
//! rewritten. Reopening condition: skip bodies when stdlib sources distinguish
//! intrinsics from ordinary functions.
//!
//! TIR 0.0.7 has only `i64` as an integer scalar. A binding `i32` parameter
//! accepts a TIR `i64` argument and truncates it to `i32` at the call because
//! it is in the integer class. Reopening condition: TIR gains an `i32` type.
//! An `i32` result is zero-extended to `i64` because all ABI 0.3.0 `i32`
//! results are non-negative status/flag codes; reopening condition: an ABI
//! `i32` return carries a negative value, which needs a sign extension.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use themis_tir::Value;

use crate::LowerError;

pub const BINDINGS_SCHEMA: &str = "themis.host_bindings";
pub const BINDINGS_SCHEMA_VERSION: &str = "0.0.2";
pub const BINDINGS_ABI_ARTIFACT_VERSION: &str = "0.6.0";
/// The only non-stdlib module allowed in the host-binding manifest. Its
/// bindings are restricted to the bootstrap output sink, so language modules
/// still have no generic file write.
pub const BOOTSTRAP_SELFHOST_MODULE_ID: &str = "selfhost.compiler";
/// The three output sink symbols published in ABI 0.6.0. They are the only
/// host symbols permitted for `BOOTSTRAP_SELFHOST_MODULE_ID` and are not
/// available to any published stdlib module (no generic file-write exposure).
pub const BOOTSTRAP_OUTPUT_SYMBOLS: [&str; 3] = [
    "themis_rt_output_open_path",
    "themis_rt_output_append",
    "themis_rt_output_close",
];

/// Closed sixty-nine C identifiers of ABI 0.6.0 section 3.4 (single source in crate).
pub const HOST_SYMBOLS: [&str; 69] = [
    "themis_rt_init",
    "themis_rt_fini",
    "themis_rt_alloc",
    "themis_rt_free",
    "themis_rt_arena_create",
    "themis_rt_arena_destroy",
    "themis_rt_capability_check",
    "themis_rt_capability_class",
    "themis_rt_capability_derive",
    "themis_rt_capability_revoke",
    "themis_rt_panic",
    "themis_rt_clock_monotonic",
    "themis_rt_clock_wall",
    "themis_rt_log_write",
    "themis_rt_task_spawn",
    "themis_rt_task_join",
    "themis_rt_task_cancel",
    "themis_rt_task_checkpoint",
    "themis_rt_module_meta",
    "themis_rt_module_meta_self",
    "themis_rt_module_meta_value",
    "themis_rt_fs_open",
    "themis_rt_fs_read",
    "themis_rt_fs_write",
    "themis_rt_fs_seek",
    "themis_rt_fs_stat",
    "themis_rt_fs_close",
    "themis_rt_fs_dir_open",
    "themis_rt_fs_dir_next",
    "themis_rt_fs_dir_create",
    "themis_rt_fs_dir_remove",
    "themis_rt_process_init",
    "themis_rt_process_arg_count",
    "themis_rt_process_args",
    "themis_rt_process_env",
    "themis_rt_process_identity",
    "themis_rt_process_terminate",
    "themis_rt_random",
    "themis_rt_capability_grant",
    "themis_rt_net_bind",
    "themis_rt_net_listen",
    "themis_rt_net_accept",
    "themis_rt_net_connect",
    "themis_rt_net_send",
    "themis_rt_net_recv",
    "themis_rt_net_close",
    "themis_rt_net_udp_send",
    "themis_rt_net_udp_recv",
    "themis_rt_tls_handshake",
    "themis_rt_net_resolve",
    "themis_rt_net_recv_bytes",
    "themis_rt_net_udp_recv_bytes",
    "themis_rt_tls_accept",
    "themis_rt_net_resolve_addr",
    "themis_rt_fs_read_bytes",
    "themis_rt_fs_dir_name_bytes",
    "themis_rt_buf_len",
    "themis_rt_buf_copy",
    "themis_rt_buf_release",
    "themis_rt_task_set_deadline",
    "themis_rt_tls_loopback",
    "themis_rt_alloc_checked",
    "themis_rt_net_recv_into",
    "themis_rt_net_udp_recv_into",
    "themis_rt_net_resolve_addr_into",
    "themis_rt_fs_dir_name_into",
    "themis_rt_output_open_path",
    "themis_rt_output_append",
    "themis_rt_output_close",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostType {
    I64,
    I32,
    Text,
    Void,
}

impl HostType {
    /// ABI i64 registers consumed by one host parameter (ABI 0.3.0 text
    /// argument convention: `text` expands to `(ptr, len)` = two i64 regs).
    pub fn register_count(self) -> usize {
        match self {
            HostType::I64 | HostType::I32 => 1,
            HostType::Text => 2,
            HostType::Void => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostBinding {
    pub module_id: String,
    pub function: String,
    pub host_symbol: String,
    pub params: Vec<HostType>, // I64, I32 or Text only
    pub result: HostType,      // I64, I32 or Void
}

impl HostBinding {
    /// Total ABI integer-class register arguments of this binding.
    pub fn abi_register_count(&self) -> usize {
        self.params.iter().map(|p| p.register_count()).sum()
    }
}

const STDLIB_SPEC: &str = include_str!("../../../../spec/stdlib/themis-stdlib.md");

fn schema_err(message: impl Into<String>) -> LowerError {
    LowerError::new("LLVM-E-BINDINGS-SCHEMA", message)
}

fn is_lower_snake(text: &str) -> bool {
    let bytes = text.as_bytes();
    match bytes.first() {
        Some(b) if b.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

fn valid_module_id(text: &str) -> bool {
    if text == BOOTSTRAP_SELFHOST_MODULE_ID {
        return true;
    }
    let mut parts = text.split('.');
    let first = parts.next();
    let area = parts.next();
    let name = parts.next();
    first == Some("std")
        && area.map(is_lower_snake).unwrap_or(false)
        && name.map(is_lower_snake).unwrap_or(false)
        && parts.next().is_none()
}

fn valid_function_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    match bytes.first() {
        Some(b) if b.is_ascii_alphabetic() || *b == b'_' => {}
        _ => return false,
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// Parse the live stdlib artifact embedded at compile time into the closed set
/// of published module ids.
pub fn stdlib_module_ids() -> BTreeSet<String> {
    let bytes = STDLIB_SPEC.as_bytes();
    let mut out = BTreeSet::new();
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        if &bytes[i..i + 4] == b"std." {
            let mut j = i + 4;
            while j < bytes.len() {
                let b = bytes[j];
                if b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.' {
                    j += 1;
                } else {
                    break;
                }
            }
            if let Ok(token) = std::str::from_utf8(&bytes[i..j]) {
                if valid_module_id(token) {
                    out.insert(token.to_string());
                }
            }
        }
        i += 1;
    }
    out
}

fn closed_object<'a>(
    value: &'a Value,
    allowed: &[&str],
    context: &str,
) -> Result<&'a BTreeMap<String, Value>, LowerError> {
    let map = value
        .as_object()
        .ok_or_else(|| schema_err(format!("{} must be a JSON object", context)))?;
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema_err(format!("{}: unknown field {}", context, key)));
        }
    }
    for key in allowed {
        if !map.contains_key(*key) {
            return Err(schema_err(format!("{}: missing field {}", context, key)));
        }
    }
    Ok(map)
}

fn string_field<'a>(
    map: &'a BTreeMap<String, Value>,
    field: &str,
    context: &str,
) -> Result<&'a str, LowerError> {
    map.get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| schema_err(format!("{}: field {} must be a string", context, field)))
}

fn parse_signature(value: &Value, context: &str) -> Result<(Vec<HostType>, HostType), LowerError> {
    let sig_context = format!("{} signature", context);
    let map = closed_object(value, &["params", "result"], &sig_context)?;
    let params_value = map.get("params").unwrap();
    let params_array = params_value
        .as_array()
        .ok_or_else(|| schema_err(format!("{}: field params must be an array", sig_context)))?;
    let mut params = Vec::with_capacity(params_array.len());
    for (index, param) in params_array.iter().enumerate() {
        let token = param.as_str().ok_or_else(|| {
            schema_err(format!(
                "{}: field params[{}] must be a string",
                sig_context, index
            ))
        })?;
        match token {
            "i64" => params.push(HostType::I64),
            "i32" => params.push(HostType::I32),
            "text" => params.push(HostType::Text),
            "void" => {
                return Err(schema_err(format!(
                    "{}: field params[{}] cannot be void",
                    sig_context, index
                )))
            }
            other => {
                return Err(schema_err(format!(
                    "{}: field params[{}] has unknown type token {}",
                    sig_context, index, other
                )))
            }
        }
    }
    let result_token = string_field(map, "result", &sig_context)?;
    let result = match result_token {
        "i64" => HostType::I64,
        "i32" => HostType::I32,
        "void" => HostType::Void,
        other => {
            return Err(schema_err(format!(
                "{}: field result has unknown type token {} (text is parameter-only)",
                sig_context, other
            )))
        }
    };
    Ok((params, result))
}

fn parse_host_bindings_inner(
    bytes: &[u8],
    stdlib: &BTreeSet<String>,
) -> Result<Vec<HostBinding>, LowerError> {
    let value = themis_tir::parse_json_strict(bytes).map_err(|error| {
        LowerError::new(
            "LLVM-E-BINDINGS-INPUT",
            format!("malformed host bindings JSON: {}", error),
        )
    })?;
    let top = closed_object(
        &value,
        &[
            "schema",
            "schema_version",
            "abi_artifact_version",
            "bindings",
        ],
        "host bindings manifest",
    )?;
    let schema = string_field(top, "schema", "host bindings manifest")?;
    if schema != BINDINGS_SCHEMA {
        return Err(schema_err(format!(
            "host bindings manifest: field schema must be {}, got {}",
            BINDINGS_SCHEMA, schema
        )));
    }
    let schema_version = string_field(top, "schema_version", "host bindings manifest")?;
    if schema_version != BINDINGS_SCHEMA_VERSION {
        return Err(schema_err(format!(
            "host bindings manifest: field schema_version must be {}, got {}",
            BINDINGS_SCHEMA_VERSION, schema_version
        )));
    }
    let abi_version = string_field(top, "abi_artifact_version", "host bindings manifest")?;
    if abi_version != BINDINGS_ABI_ARTIFACT_VERSION {
        return Err(schema_err(format!(
            "host bindings manifest: field abi_artifact_version must be {}, got {}",
            BINDINGS_ABI_ARTIFACT_VERSION, abi_version
        )));
    }
    let bindings_value = top.get("bindings").unwrap();
    let bindings = bindings_value
        .as_array()
        .ok_or_else(|| schema_err("host bindings manifest: field bindings must be an array"))?;
    let mut out = Vec::with_capacity(bindings.len());
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for (index, entry) in bindings.iter().enumerate() {
        let context = format!("binding[{}]", index);
        let map = closed_object(
            entry,
            &["module_id", "function", "host_symbol", "signature"],
            &context,
        )?;
        let module_id = string_field(map, "module_id", &context)?;
        if !valid_module_id(module_id) {
            return Err(schema_err(format!(
                "{}: field module_id has invalid module id pattern: {}",
                context, module_id
            )));
        }
        let function = string_field(map, "function", &context)?;
        if !valid_function_name(function) {
            return Err(schema_err(format!(
                "{}: field function has invalid identifier pattern: {}",
                context, function
            )));
        }
        let host_symbol = string_field(map, "host_symbol", &context)?;
        let (params, result) = parse_signature(map.get("signature").unwrap(), &context)?;
        let bootstrap_module = module_id == BOOTSTRAP_SELFHOST_MODULE_ID;
        let bootstrap_symbol = BOOTSTRAP_OUTPUT_SYMBOLS.contains(&host_symbol);
        if bootstrap_module {
            if !bootstrap_symbol {
                return Err(LowerError::new(
                    "LLVM-E-BINDINGS-SYMBOL",
                    format!(
                        "{}: module {} may only bind the three bootstrap output sink symbols, found {}",
                        context, BOOTSTRAP_SELFHOST_MODULE_ID, host_symbol
                    ),
                ));
            }
        } else if !HOST_SYMBOLS.contains(&host_symbol) || bootstrap_symbol {
            return Err(LowerError::new(
                "LLVM-E-BINDINGS-SYMBOL",
                format!(
                    "{}: field host_symbol is not an ABI host runtime symbol available to stdlib modules: {}",
                    context, host_symbol
                ),
            ));
        }
        if !bootstrap_module && !stdlib.contains(module_id) {
            return Err(LowerError::new(
                "LLVM-E-BINDINGS-MODULE",
                format!(
                    "{}: field module_id is not a published stdlib module: {}",
                    context, module_id
                ),
            ));
        }
        let key = (module_id.to_string(), function.to_string());
        if !seen.insert(key.clone()) {
            return Err(LowerError::new(
                "LLVM-E-BINDINGS-DUPLICATE",
                format!(
                    "{}: duplicate binding for module_id {} function {}",
                    context, key.0, key.1
                ),
            ));
        }
        out.push(HostBinding {
            module_id: key.0,
            function: key.1,
            host_symbol: host_symbol.to_string(),
            params,
            result,
        });
    }
    Ok(out)
}

pub fn parse_host_bindings(bytes: &[u8]) -> Result<Vec<HostBinding>, LowerError> {
    let stdlib = stdlib_module_ids();
    parse_host_bindings_inner(bytes, &stdlib)
}

pub fn load_host_bindings(path: &Path) -> Result<Vec<HostBinding>, LowerError> {
    let bytes = std::fs::read(path).map_err(|error| {
        LowerError::new(
            "LLVM-E-BINDINGS-INPUT",
            format!("cannot read host bindings {}: {}", path.display(), error),
        )
    })?;
    parse_host_bindings(&bytes)
}

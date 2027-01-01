// SPDX-License-Identifier: Apache-2.0
//! Node configuration (`themis.dist_node_config.v1`): declared exports with
//! typed parameters and capability policies, and the capability grant table
//! with its attenuation parent links.
//!
//! Configured authority is fail-closed and explicit. A caller is allowed only
//! when it appears in `allowed_callers`; a dispatch is authorized only when
//! the caller presents a configured capability token bound to that caller,
//! and the grant's class equals the export policy class and its rights cover
//! the policy rights. Root-grant classes (`process_control`, `ffi`, `device`)
//! require the audit marker and cannot be attenuated.
//!
//! The closed capability classes and rights are those of THEMIS-GRAMMAR-001
//! v1.2 / DR-LDS-O13: rights `read`, `write`, `call`, `attenuate`; classes
//! `filesystem`, `network`, `process_control`, `ffi`, `device` and the
//! default attenuable generic class (`generic` in this record).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use themis_tir::Value;

use crate::error::{
    DistError, Result, DIST_ERR_CAPABILITY_DENIED, DIST_ERR_CAPABILITY_POLICY, DIST_ERR_CONFIG,
};
use crate::eval::{parse_expr, Expr};
use crate::json::{
    check_closed, is_caller_id, is_export_name, is_node_id, is_param_name, is_token_form, need_str,
    need_value, parse_json,
};

pub const CONFIG_SCHEMA_VERSION: &str = "1.0";
pub const CONFIG_RECORD_KIND: &str = "dist_node_config";
pub const MAX_CONFIG_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_EXPORTS: usize = 256;
pub const MAX_CAPABILITIES: usize = 256;
pub const MAX_CALLERS: usize = 64;
pub const MAX_PARAMS: usize = 8;

fn config_error(message: impl Into<String>) -> DistError {
    DistError::new(DIST_ERR_CONFIG, message)
}

fn policy_error(message: impl Into<String>) -> DistError {
    DistError::new(DIST_ERR_CAPABILITY_POLICY, message)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapClass {
    Generic,
    Filesystem,
    Network,
    ProcessControl,
    Ffi,
    Device,
}

impl CapClass {
    pub fn parse(text: &str) -> Option<CapClass> {
        Some(match text {
            "generic" => CapClass::Generic,
            "filesystem" => CapClass::Filesystem,
            "network" => CapClass::Network,
            "process_control" => CapClass::ProcessControl,
            "ffi" => CapClass::Ffi,
            "device" => CapClass::Device,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CapClass::Generic => "generic",
            CapClass::Filesystem => "filesystem",
            CapClass::Network => "network",
            CapClass::ProcessControl => "process_control",
            CapClass::Ffi => "ffi",
            CapClass::Device => "device",
        }
    }

    /// The three non-attenuable root-grant classes of DR-LDS-O13.
    pub fn is_root_grant_class(self) -> bool {
        matches!(
            self,
            CapClass::ProcessControl | CapClass::Ffi | CapClass::Device
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Right {
    Read,
    Write,
    Call,
    Attenuate,
}

impl Right {
    pub const ALL: [Right; 4] = [Right::Read, Right::Write, Right::Call, Right::Attenuate];

    pub fn parse(text: &str) -> Option<Right> {
        Some(match text {
            "read" => Right::Read,
            "write" => Right::Write,
            "call" => Right::Call,
            "attenuate" => Right::Attenuate,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Right::Read => "read",
            Right::Write => "write",
            Right::Call => "call",
            Right::Attenuate => "attenuate",
        }
    }
}

/// Parse a non-empty duplicate-free rights list and return it in the canonical
/// order `read`, `write`, `call`, `attenuate`.
pub fn parse_rights(value: &Value, ctx: &str) -> Result<Vec<Right>> {
    let items = value
        .as_array()
        .ok_or_else(|| policy_error(format!("{}: rights must be an array", ctx)))?;
    if items.is_empty() {
        return Err(policy_error(format!("{}: rights must not be empty", ctx)));
    }
    let mut rights = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let text = item.as_str().ok_or_else(|| {
            policy_error(format!(
                "{}: rights[{}] must be a string capability right",
                ctx, index
            ))
        })?;
        let right = Right::parse(text).ok_or_else(|| {
            policy_error(format!(
                "{}: right '{}' is outside the closed rights set read|write|call|attenuate",
                ctx, text
            ))
        })?;
        if rights.contains(&right) {
            return Err(policy_error(format!("{}: duplicate right '{}'", ctx, text)));
        }
        rights.push(right);
    }
    rights.sort();
    Ok(rights)
}

pub fn rights_value(rights: &[Right]) -> Value {
    let mut sorted = rights.to_vec();
    sorted.sort();
    Value::Array(
        sorted
            .iter()
            .map(|right| Value::String(right.as_str().to_string()))
            .collect(),
    )
}

fn parse_class(text: &str, ctx: &str) -> Result<CapClass> {
    CapClass::parse(text).ok_or_else(|| {
        policy_error(format!(
            "{}: capability class '{}' is outside the closed set generic|filesystem|network|process_control|ffi|device",
            ctx, text
        ))
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub class: CapClass,
    pub rights: Vec<Right>,
    pub audit: bool,
}

impl Policy {
    pub fn to_value(&self) -> Value {
        crate::json::obj(vec![
            ("class", Value::String(self.class.as_str().to_string())),
            ("rights", rights_value(&self.rights)),
            ("audit", Value::Bool(self.audit)),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamType {
    Int,
    Bool,
    Text,
    Value,
}

impl ParamType {
    pub fn parse(text: &str) -> Option<ParamType> {
        Some(match text {
            "int" => ParamType::Int,
            "bool" => ParamType::Bool,
            "text" => ParamType::Text,
            "value" => ParamType::Value,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ParamType::Int => "int",
            ParamType::Bool => "bool",
            ParamType::Text => "text",
            ParamType::Value => "value",
        }
    }

    /// Validate one argument value against the declared parameter type.
    pub fn accepts(self, value: &Value) -> bool {
        match self {
            ParamType::Int => matches!(value, Value::Int(_)),
            ParamType::Bool => matches!(value, Value::Bool(_)),
            ParamType::Text => matches!(value, Value::String(_)),
            ParamType::Value => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: ParamType,
}

/// What an export executes when dispatched. An `expr` export evaluates the
/// closed deterministic expression language of [`crate::eval`]. An `exec`
/// export runs a host executable in a child process (the process-isolated
/// native executable bridge of THEMIS-DIST-001 section 7): a nullary
/// `themis_main () -> i64` entry point whose exit status is the integer
/// result, matching the `themis-runtime` executable bridge convention.
#[derive(Debug, Clone)]
pub enum ExportKind {
    Expr { body: Expr },
    Exec { executable: PathBuf },
}

#[derive(Debug, Clone)]
pub struct Export {
    pub name: String,
    pub module_id: String,
    pub generation: String,
    pub params: Vec<Param>,
    pub policy: Policy,
    pub kind: ExportKind,
}

impl Export {
    /// Validate and bind a dispatch argument list.
    pub fn bind(&self, args: &[Value]) -> Result<BTreeMap<String, Value>> {
        if args.len() != self.params.len() {
            return Err(DistError::new(
                crate::error::DIST_ERR_ARGS,
                format!(
                    "export '{}' takes {} arguments, got {}",
                    self.name,
                    self.params.len(),
                    args.len()
                ),
            ));
        }
        let mut bindings = BTreeMap::new();
        for (param, value) in self.params.iter().zip(args.iter()) {
            if !param.ty.accepts(value) {
                return Err(DistError::new(
                    crate::error::DIST_ERR_ARGS,
                    format!(
                        "argument '{}' of export '{}' must be {}, found {}",
                        param.name,
                        self.name,
                        param.ty.as_str(),
                        crate::eval::value_kind(value)
                    ),
                ));
            }
            bindings.insert(param.name.clone(), value.clone());
        }
        Ok(bindings)
    }

    pub fn param_names(&self) -> Vec<String> {
        self.params.iter().map(|param| param.name.clone()).collect()
    }

    pub fn to_value(&self) -> Value {
        let params = self
            .params
            .iter()
            .map(|param| {
                crate::json::obj(vec![
                    ("name", Value::String(param.name.clone())),
                    ("type", Value::String(param.ty.as_str().to_string())),
                ])
            })
            .collect();
        let kind = match &self.kind {
            ExportKind::Expr { .. } => "expr",
            ExportKind::Exec { .. } => "exec",
        };
        crate::json::obj(vec![
            ("name", Value::String(self.name.clone())),
            ("module_id", Value::String(self.module_id.clone())),
            ("generation", Value::String(self.generation.clone())),
            ("kind", Value::String(kind.to_string())),
            ("params", Value::Array(params)),
            ("policy", self.policy.to_value()),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityGrant {
    pub caller_id: String,
    pub token: String,
    pub class: CapClass,
    pub rights: Vec<Right>,
    pub parent: Option<String>,
    pub audit: bool,
}

/// Read a node configuration with its length checked before allocation: the
/// metadata length is compared with `limit` first and the reader is capped at
/// `limit + 1` bytes so a file that grows after the check cannot be allocated
/// without bound.
fn read_config_bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let metadata = fs::metadata(path).map_err(|e| {
        config_error(format!(
            "cannot read node config {}: {}",
            path.display(),
            e.kind()
        ))
    })?;
    if metadata.len() > limit as u64 {
        return Err(config_error(format!(
            "node config {} is {} bytes, above the {} byte limit",
            path.display(),
            metadata.len(),
            limit
        )));
    }
    let file = fs::File::open(path).map_err(|e| {
        config_error(format!(
            "cannot read node config {}: {}",
            path.display(),
            e.kind()
        ))
    })?;
    let mut handle = file.take((limit as u64).saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    handle.read_to_end(&mut bytes).map_err(|e| {
        config_error(format!(
            "cannot read node config {}: {}",
            path.display(),
            e.kind()
        ))
    })?;
    if bytes.len() > limit {
        return Err(config_error(format!(
            "node config {} exceeds the {} byte limit",
            path.display(),
            limit
        )));
    }
    Ok(bytes)
}

#[derive(Debug, Clone)]
pub struct NodeConfig {
    pub node_id: String,
    pub allowed_callers: BTreeSet<String>,
    pub exports: BTreeMap<String, Export>,
    pub capabilities: BTreeMap<String, CapabilityGrant>,
}

impl NodeConfig {
    /// Read, parse and validate a node configuration file.
    pub fn from_file(path: &Path) -> Result<NodeConfig> {
        let bytes = read_config_bounded(path, MAX_CONFIG_BYTES)?;
        let value = parse_json(&bytes)
            .map_err(|e| config_error(format!("node config is not valid JSON: {}", e.message)))?;
        NodeConfig::from_value(value)
    }

    pub fn from_value(value: Value) -> Result<NodeConfig> {
        let ctx = "dist_node_config";
        check_closed(
            &value,
            &[
                "schema_version",
                "record_kind",
                "node_id",
                "allowed_callers",
                "exports",
                "capabilities",
            ],
            ctx,
        )
        .map_err(|e| config_error(e.message))?;
        let schema_version =
            need_str(&value, "schema_version", ctx).map_err(|e| config_error(e.message))?;
        if schema_version != CONFIG_SCHEMA_VERSION {
            return Err(config_error(format!(
                "{}: unsupported schema_version '{}'",
                ctx, schema_version
            )));
        }
        let record_kind =
            need_str(&value, "record_kind", ctx).map_err(|e| config_error(e.message))?;
        if record_kind != CONFIG_RECORD_KIND {
            return Err(config_error(format!(
                "{}: record_kind must be '{}'",
                ctx, CONFIG_RECORD_KIND
            )));
        }
        let node_id = need_str(&value, "node_id", ctx)
            .map_err(|e| config_error(e.message))?
            .to_string();
        if !is_node_id(&node_id) {
            return Err(config_error(format!(
                "{}: node_id '{}' must match [a-z][a-z0-9-]{{0,31}}",
                ctx, node_id
            )));
        }
        let caller_values = need_value(&value, "allowed_callers", ctx)
            .map_err(|e| config_error(e.message))?
            .as_array()
            .ok_or_else(|| config_error("allowed_callers must be an array"))?;
        if caller_values.len() > MAX_CALLERS {
            return Err(config_error(format!(
                "allowed_callers has {} entries, above the {} limit",
                caller_values.len(),
                MAX_CALLERS
            )));
        }
        let mut allowed_callers = BTreeSet::new();
        for (index, caller) in caller_values.iter().enumerate() {
            let text = caller.as_str().ok_or_else(|| {
                config_error(format!("allowed_callers[{}] must be a string", index))
            })?;
            if !is_caller_id(text) {
                return Err(config_error(format!(
                    "allowed_callers[{}] '{}' must match [a-z][a-z0-9_-]{{0,31}}",
                    index, text
                )));
            }
            if !allowed_callers.insert(text.to_string()) {
                return Err(config_error(format!(
                    "allowed_callers contains duplicate caller '{}'",
                    text
                )));
            }
        }

        let export_values = need_value(&value, "exports", ctx)
            .map_err(|e| config_error(e.message))?
            .as_array()
            .ok_or_else(|| config_error("exports must be an array"))?;
        if export_values.len() > MAX_EXPORTS {
            return Err(config_error(format!(
                "exports has {} entries, above the {} limit",
                export_values.len(),
                MAX_EXPORTS
            )));
        }
        let mut exports = BTreeMap::new();
        for (index, item) in export_values.iter().enumerate() {
            let export = parse_export(item, index)?;
            if exports.contains_key(&export.name) {
                return Err(config_error(format!(
                    "exports contains duplicate export '{}'",
                    export.name
                )));
            }
            exports.insert(export.name.clone(), export);
        }

        let capability_values = need_value(&value, "capabilities", ctx)
            .map_err(|e| config_error(e.message))?
            .as_array()
            .ok_or_else(|| config_error("capabilities must be an array"))?;
        if capability_values.len() > MAX_CAPABILITIES {
            return Err(config_error(format!(
                "capabilities has {} entries, above the {} limit",
                capability_values.len(),
                MAX_CAPABILITIES
            )));
        }
        let mut capabilities = BTreeMap::new();
        for (index, item) in capability_values.iter().enumerate() {
            let grant = parse_grant(item, index, &allowed_callers)?;
            if capabilities.contains_key(&grant.token) {
                return Err(policy_error(format!(
                    "capabilities contains duplicate token '{}'",
                    grant.token
                )));
            }
            capabilities.insert(grant.token.clone(), grant);
        }
        validate_grants(&capabilities)?;

        Ok(NodeConfig {
            node_id,
            allowed_callers,
            exports,
            capabilities,
        })
    }

    pub fn export(&self, name: &str) -> Option<&Export> {
        self.exports.get(name)
    }

    pub fn capability(&self, token: &str) -> Option<&CapabilityGrant> {
        self.capabilities.get(token)
    }

    pub fn caller_allowed(&self, caller: &str) -> bool {
        self.allowed_callers.contains(caller)
    }
}

fn parse_export(value: &Value, index: usize) -> Result<Export> {
    let ctx = format!("exports[{}]", index);
    check_closed(
        value,
        &[
            "name",
            "module_id",
            "generation",
            "kind",
            "params",
            "policy",
            "body",
            "executable",
        ],
        &ctx,
    )
    .map_err(|e| config_error(e.message))?;
    let name = need_str(value, "name", &ctx)
        .map_err(|e| config_error(e.message))?
        .to_string();
    if !is_export_name(&name) {
        return Err(config_error(format!(
            "{}: export name '{}' must match [a-z][a-z0-9_.-]{{0,63}}",
            ctx, name
        )));
    }
    let module_id = need_str(value, "module_id", &ctx)
        .map_err(|e| config_error(e.message))?
        .to_string();
    if !is_export_name(&module_id) {
        return Err(config_error(format!(
            "{}: module_id '{}' must match [a-z][a-z0-9_.-]{{0,63}}",
            ctx, module_id
        )));
    }
    let generation = need_str(value, "generation", &ctx)
        .map_err(|e| config_error(e.message))?
        .to_string();
    let expected_prefix = format!("{}@g", module_id);
    let valid_generation = match generation.strip_prefix(&expected_prefix) {
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    };
    if !valid_generation {
        return Err(config_error(format!(
            "{}: generation '{}' must be '<module_id>@g<n>' for module '{}'",
            ctx, generation, module_id
        )));
    }

    let param_values = need_value(value, "params", &ctx)
        .map_err(|e| config_error(e.message))?
        .as_array()
        .ok_or_else(|| config_error(format!("{}: params must be an array", ctx)))?;
    if param_values.len() > MAX_PARAMS {
        return Err(config_error(format!(
            "{}: params has {} entries, above the {} limit",
            ctx,
            param_values.len(),
            MAX_PARAMS
        )));
    }
    let mut params: Vec<Param> = Vec::with_capacity(param_values.len());
    let mut names: Vec<String> = Vec::with_capacity(param_values.len());
    for (param_index, item) in param_values.iter().enumerate() {
        let param_ctx = format!("{}.params[{}]", ctx, param_index);
        check_closed(item, &["name", "type"], &param_ctx).map_err(|e| config_error(e.message))?;
        let param_name = need_str(item, "name", &param_ctx)
            .map_err(|e| config_error(e.message))?
            .to_string();
        if !is_param_name(&param_name) {
            return Err(config_error(format!(
                "{}: parameter name '{}' must match [a-z][a-z0-9_]{{0,31}}",
                param_ctx, param_name
            )));
        }
        if names.iter().any(|existing| existing == &param_name) {
            return Err(config_error(format!(
                "{}: duplicate parameter name '{}'",
                ctx, param_name
            )));
        }
        let type_text = need_str(item, "type", &param_ctx).map_err(|e| config_error(e.message))?;
        let ty = ParamType::parse(type_text).ok_or_else(|| {
            config_error(format!(
                "{}: parameter type '{}' is outside the closed set int|bool|text|value",
                param_ctx, type_text
            ))
        })?;
        names.push(param_name.clone());
        params.push(Param {
            name: param_name,
            ty,
        });
    }

    let policy = parse_policy(
        need_value(value, "policy", &ctx).map_err(|e| config_error(e.message))?,
        &format!("{}.policy", ctx),
    )?;

    let kind_text = match value.get("kind") {
        None => "expr",
        Some(Value::String(text)) => text.as_str(),
        Some(_) => {
            return Err(config_error(format!(
                "{}: kind must be 'expr' or 'exec'",
                ctx
            )))
        }
    };
    let kind = match kind_text {
        "expr" => {
            if value.get("executable").is_some() {
                return Err(config_error(format!(
                    "{}: executable is only valid for kind 'exec'",
                    ctx
                )));
            }
            let body_value =
                need_value(value, "body", &ctx).map_err(|e| config_error(e.message))?;
            let body = parse_expr(body_value, &names)
                .map_err(|e| config_error(format!("{}: body: {}", ctx, e.message)))?;
            ExportKind::Expr { body }
        }
        "exec" => {
            if value.get("body").is_some() {
                return Err(config_error(format!(
                    "{}: body is only valid for kind 'expr'",
                    ctx
                )));
            }
            if !params.is_empty() {
                return Err(config_error(format!(
                    "{}: exec exports take no parameters; the executable bridge entry point is nullary",
                    ctx
                )));
            }
            if policy.class != CapClass::ProcessControl || !policy.audit {
                return Err(policy_error(format!(
                    "{}: exec exports require a 'process_control' policy with audit: true",
                    ctx
                )));
            }
            let executable_text =
                need_str(value, "executable", &ctx).map_err(|e| config_error(e.message))?;
            let executable = validate_executable(executable_text, &ctx)?;
            ExportKind::Exec { executable }
        }
        other => {
            return Err(config_error(format!(
                "{}: kind '{}' is outside the closed set expr|exec",
                ctx, other
            )))
        }
    };

    Ok(Export {
        name,
        module_id,
        generation,
        params,
        policy,
        kind,
    })
}

/// Validate an executable path at configuration load.
///
/// The load-time check is the only metadata validation; the validated path is
/// retained exactly as configured (it is not canonicalized and no metadata or
/// resolved symlink target is cached). Each dispatch spawn resolves the path
/// afresh through the OS, so removing, chmodding or repointing the file after
/// load is observed at spawn as `DIST-ERR-EXEC`, with no stale-cache TOCTOU
/// window introduced here.
fn validate_executable(path_text: &str, ctx: &str) -> Result<PathBuf> {
    if path_text.is_empty() || !path_text.is_ascii() {
        return Err(config_error(format!(
            "{}: executable path must be a non-empty ASCII path",
            ctx
        )));
    }
    let path = PathBuf::from(path_text);
    if !path.is_absolute() {
        return Err(config_error(format!(
            "{}: executable path '{}' must be absolute",
            ctx, path_text
        )));
    }
    let metadata = fs::metadata(&path).map_err(|_| {
        config_error(format!(
            "{}: executable path '{}' does not exist",
            ctx, path_text
        ))
    })?;
    if !metadata.is_file() {
        return Err(config_error(format!(
            "{}: executable path '{}' is not a regular file",
            ctx, path_text
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(config_error(format!(
                "{}: executable path '{}' is not executable",
                ctx, path_text
            )));
        }
    }
    Ok(path)
}

fn parse_policy(value: &Value, ctx: &str) -> Result<Policy> {
    check_closed(value, &["class", "rights", "audit"], ctx).map_err(|e| config_error(e.message))?;
    let class_text = need_str(value, "class", ctx).map_err(|e| config_error(e.message))?;
    let class = parse_class(class_text, ctx)?;
    let rights = parse_rights(
        need_value(value, "rights", ctx).map_err(|e| config_error(e.message))?,
        ctx,
    )?;
    if !rights.contains(&Right::Call) {
        return Err(policy_error(format!(
            "{}: a dispatch policy must require the 'call' right",
            ctx
        )));
    }
    let audit = match value.get("audit") {
        None => false,
        Some(Value::Bool(audit)) => *audit,
        Some(_) => return Err(config_error(format!("{}: audit must be a boolean", ctx))),
    };
    if class.is_root_grant_class() && !audit {
        return Err(policy_error(format!(
            "{}: policy on non-attenuable root-grant class '{}' requires audit: true",
            ctx,
            class.as_str()
        )));
    }
    Ok(Policy {
        class,
        rights,
        audit,
    })
}

fn parse_grant(
    value: &Value,
    index: usize,
    allowed_callers: &BTreeSet<String>,
) -> Result<CapabilityGrant> {
    let ctx = format!("capabilities[{}]", index);
    check_closed(
        value,
        &["caller_id", "token", "class", "rights", "parent", "audit"],
        &ctx,
    )
    .map_err(|e| config_error(e.message))?;
    let caller_id = need_str(value, "caller_id", &ctx)
        .map_err(|e| config_error(e.message))?
        .to_string();
    if !is_caller_id(&caller_id) {
        return Err(config_error(format!(
            "{}: caller_id '{}' must match [a-z][a-z0-9_-]{{0,31}}",
            ctx, caller_id
        )));
    }
    if !allowed_callers.contains(&caller_id) {
        return Err(policy_error(format!(
            "{}: capability is bound to caller '{}' which is not in allowed_callers",
            ctx, caller_id
        )));
    }
    let token = need_str(value, "token", &ctx)
        .map_err(|e| config_error(e.message))?
        .to_string();
    if !is_token_form(&token) {
        return Err(config_error(format!(
            "{}: token must be 1 to 128 printable ASCII characters without whitespace",
            ctx
        )));
    }
    let class_text = need_str(value, "class", &ctx).map_err(|e| config_error(e.message))?;
    let class = parse_class(class_text, &ctx)?;
    let rights = parse_rights(
        need_value(value, "rights", &ctx).map_err(|e| config_error(e.message))?,
        &ctx,
    )?;
    let parent = match value.get("parent") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => {
            if !is_token_form(text) {
                return Err(config_error(format!(
                    "{}: parent token must be 1 to 128 printable ASCII characters without whitespace",
                    ctx
                )));
            }
            Some(text.clone())
        }
        Some(_) => {
            return Err(config_error(format!(
                "{}: parent must be a token string or null",
                ctx
            )))
        }
    };
    let audit = match value.get("audit") {
        None => false,
        Some(Value::Bool(audit)) => *audit,
        Some(_) => return Err(config_error(format!("{}: audit must be a boolean", ctx))),
    };
    Ok(CapabilityGrant {
        caller_id,
        token,
        class,
        rights,
        parent,
        audit,
    })
}

fn validate_grants(capabilities: &BTreeMap<String, CapabilityGrant>) -> Result<()> {
    for grant in capabilities.values() {
        // Parent chains must be acyclic and terminate at a root grant.
        let mut seen = BTreeSet::new();
        let mut current = Some(grant);
        while let Some(node) = current {
            if !seen.insert(node.token.clone()) {
                return Err(policy_error(format!(
                    "capability grant '{}' is part of a parent cycle",
                    grant.token
                )));
            }
            current = match &node.parent {
                Some(parent) => Some(capabilities.get(parent).ok_or_else(|| {
                    policy_error(format!(
                        "capability grant '{}' names missing parent '{}'",
                        node.token, parent
                    ))
                })?),
                None => None,
            };
        }
        match &grant.parent {
            Some(parent_token) => {
                let parent = capabilities.get(parent_token).ok_or_else(|| {
                    policy_error(format!(
                        "capability grant '{}' names missing parent '{}'",
                        grant.token, parent_token
                    ))
                })?;
                if parent.class.is_root_grant_class() {
                    return Err(policy_error(format!(
                        "capability grant '{}' is derived from non-attenuable root-grant class '{}'; derivation is rejected",
                        grant.token,
                        parent.class.as_str()
                    )));
                }
                if parent.class != grant.class {
                    return Err(policy_error(format!(
                        "capability grant '{}' class '{}' differs from parent '{}' class '{}'",
                        grant.token,
                        grant.class.as_str(),
                        parent.token,
                        parent.class.as_str()
                    )));
                }
                if parent.caller_id != grant.caller_id {
                    return Err(policy_error(format!(
                        "capability grant '{}' caller '{}' differs from parent '{}' caller '{}'",
                        grant.token, grant.caller_id, parent.token, parent.caller_id
                    )));
                }
                if !grant
                    .rights
                    .iter()
                    .all(|right| parent.rights.contains(right))
                {
                    return Err(policy_error(format!(
                        "capability grant '{}' widens parent '{}' rights; attenuation must be a subset",
                        grant.token, parent.token
                    )));
                }
                if grant.audit {
                    return Err(policy_error(format!(
                        "capability grant '{}' is derived and must not carry the audit marker; the marker belongs to a root grant",
                        grant.token
                    )));
                }
            }
            None => {
                if grant.class.is_root_grant_class() && !grant.audit {
                    return Err(policy_error(format!(
                        "root grant '{}' of non-attenuable class '{}' requires audit: true",
                        grant.token,
                        grant.class.as_str()
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Check that a capability grant satisfies an export's capability policy.
/// Denial never discloses a token; the message names only the class or rights.
pub fn check_policy(grant: &CapabilityGrant, export: &Export) -> Result<()> {
    let policy = &export.policy;
    if grant.class != policy.class {
        return Err(DistError::new(
            DIST_ERR_CAPABILITY_DENIED,
            format!(
                "capability class '{}' does not satisfy export '{}' policy class '{}'",
                grant.class.as_str(),
                export.name,
                policy.class.as_str()
            ),
        ));
    }
    let missing: Vec<&str> = policy
        .rights
        .iter()
        .filter(|right| !grant.rights.contains(right))
        .map(|right| right.as_str())
        .collect();
    if !missing.is_empty() {
        return Err(DistError::new(
            DIST_ERR_CAPABILITY_DENIED,
            format!(
                "capability lacks required right(s) [{}] for export '{}' policy",
                missing.join(", "),
                export.name
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_config_json() -> &'static str {
        r#"{"schema_version":"1.0","record_kind":"dist_node_config","node_id":"node-a","allowed_callers":["cli","other"],"exports":[{"name":"math.add","module_id":"fixture.math","generation":"fixture.math@g1","params":[{"name":"a","type":"int"},{"name":"b","type":"int"}],"policy":{"class":"generic","rights":["call"],"audit":false},"body":{"op":"add","args":[{"var":"a"},{"var":"b"}]}},{"name":"guarded.export","module_id":"fixture.guard","generation":"fixture.guard@g1","params":[],"policy":{"class":"network","rights":["call","write"],"audit":false},"body":{"const":"guarded"}}],"capabilities":[{"caller_id":"cli","token":"cap-generic-all","class":"generic","rights":["call","read","write","attenuate"],"parent":null,"audit":false},{"caller_id":"cli","token":"cap-generic-call","class":"generic","rights":["call"],"parent":"cap-generic-all","audit":false},{"caller_id":"cli","token":"cap-generic-read","class":"generic","rights":["read"],"parent":"cap-generic-all","audit":false},{"caller_id":"cli","token":"cap-net-call","class":"network","rights":["call"],"parent":null,"audit":false},{"caller_id":"cli","token":"cap-root-proc","class":"process_control","rights":["call"],"parent":null,"audit":true},{"caller_id":"other","token":"cap-other-call","class":"generic","rights":["call"],"parent":null,"audit":false}]}"#
    }

    fn parse_config(text: &str) -> Result<NodeConfig> {
        let value = parse_json(text.as_bytes())?;
        NodeConfig::from_value(value)
    }

    const ROOT_PROC: &str = r#"{"caller_id":"cli","token":"cap-root-proc","class":"process_control","rights":["call"],"parent":null,"audit":true}"#;
    const OTHER_CALL: &str = r#"{"caller_id":"other","token":"cap-other-call","class":"generic","rights":["call"],"parent":null,"audit":false}"#;
    const GUARDED: &str = r#"{"name":"guarded.export","module_id":"fixture.guard","generation":"fixture.guard@g1","params":[],"policy":{"class":"network","rights":["call","write"],"audit":false},"body":{"const":"guarded"}}"#;

    #[test]
    fn valid_config_parses_and_validates_parent_chains() {
        let config = parse_config(valid_config_json()).unwrap();
        assert_eq!(config.node_id, "node-a");
        assert_eq!(config.exports.len(), 2);
        assert_eq!(config.capabilities.len(), 6);
        assert!(config.caller_allowed("cli"));
        assert!(!config.caller_allowed("mallory"));
        let add = config.export("math.add").unwrap();
        let call = config.capability("cap-generic-call").unwrap();
        check_policy(call, add).unwrap();
        let read = config.capability("cap-generic-read").unwrap();
        let error = check_policy(read, add).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
        assert!(error.message.contains("call"));
        let all = config.capability("cap-generic-all").unwrap();
        check_policy(all, add).unwrap();
        let network = config.export("guarded.export").unwrap();
        let net_call = config.capability("cap-net-call").unwrap();
        let error = check_policy(net_call, network).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
        assert!(error.message.contains("write"));
        let error = check_policy(all, network).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_DENIED);
        assert!(error.message.contains("class"));
    }

    #[test]
    fn widening_parent_rights_is_rejected() {
        let text = valid_config_json().replace(
            r#"{"caller_id":"cli","token":"cap-generic-call","class":"generic","rights":["call"],"parent":"cap-generic-all","audit":false}"#,
            r#"{"caller_id":"cli","token":"cap-generic-call","class":"generic","rights":["call","read","write","attenuate"],"parent":"cap-generic-read","audit":false}"#,
        );
        assert_ne!(text, valid_config_json(), "replacement must match");
        let error = parse_config(&text).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("widen"));
    }

    #[test]
    fn root_grant_requires_audit_and_cannot_be_attenuated() {
        let missing_audit = valid_config_json().replace(
            ROOT_PROC,
            r#"{"caller_id":"cli","token":"cap-root-proc","class":"process_control","rights":["call"],"parent":null,"audit":false}"#,
        );
        assert_ne!(missing_audit, valid_config_json(), "replacement must match");
        let error = parse_config(&missing_audit).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("audit"));

        let derived = valid_config_json().replace(
            OTHER_CALL,
            &(OTHER_CALL.to_string()
                + r#",{"caller_id":"cli","token":"cap-root-derived","class":"process_control","rights":["call"],"parent":"cap-root-proc","audit":false}"#),
        );
        assert_ne!(derived, valid_config_json(), "replacement must match");
        let error = parse_config(&derived).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("derivation"));

        let policy_without_audit = valid_config_json().replace(
            GUARDED,
            r#"{"name":"guarded.export","module_id":"fixture.guard","generation":"fixture.guard@g1","params":[],"policy":{"class":"device","rights":["call"],"audit":false},"body":{"const":"guarded"}}"#,
        );
        assert_ne!(
            policy_without_audit,
            valid_config_json(),
            "replacement must match"
        );
        let error = parse_config(&policy_without_audit).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("audit"));
    }

    #[test]
    fn policy_and_grant_vocabulary_is_closed() {
        let bad_right = valid_config_json().replace(
            r#""rights":["call","read","write","attenuate"]"#,
            r#""rights":["call","admin"]"#,
        );
        assert_ne!(bad_right, valid_config_json(), "replacement must match");
        let error = parse_config(&bad_right).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("admin"));

        let bad_class = valid_config_json().replace(
            r#""class":"network","rights":["call","write"]"#,
            r#""class":"magic","rights":["call"]"#,
        );
        assert_ne!(bad_class, valid_config_json(), "replacement must match");
        let error = parse_config(&bad_class).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("magic"));

        let bad_policy = valid_config_json().replace(
            r#""policy":{"class":"network","rights":["call","write"],"audit":false}"#,
            r#""policy":{"class":"network","rights":["write"],"audit":false}"#,
        );
        assert_ne!(bad_policy, valid_config_json(), "replacement must match");
        let error = parse_config(&bad_policy).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("call"));
    }

    #[test]
    fn duplicate_exports_and_unknown_members_are_config_errors() {
        let duplicate = valid_config_json().replace(
            GUARDED,
            r#"{"name":"math.add","module_id":"fixture.guard","generation":"fixture.guard@g1","params":[],"policy":{"class":"network","rights":["call","write"],"audit":false},"body":{"const":"guarded"}}"#,
        );
        assert_ne!(duplicate, valid_config_json(), "replacement must match");
        let error = parse_config(&duplicate).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CONFIG);
        assert!(error.message.contains("duplicate"));
        let unknown = valid_config_json()
            .replace(r#""node_id":"node-a","#, r#""node_id":"node-a","extra":1,"#);
        assert_ne!(unknown, valid_config_json(), "replacement must match");
        let error = parse_config(&unknown).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CONFIG);
        assert!(error.message.contains("extra"));
    }

    #[test]
    fn grant_for_unlisted_caller_and_missing_parent_are_policy_errors() {
        let unlisted = valid_config_json().replace(
            OTHER_CALL,
            r#"{"caller_id":"mallory","token":"cap-other-call","class":"generic","rights":["call"],"parent":null,"audit":false}"#,
        );
        assert_ne!(unlisted, valid_config_json(), "replacement must match");
        let error = parse_config(&unlisted).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("allowed_callers"));

        let missing_parent = valid_config_json().replace(
            r#""parent":"cap-generic-all""#,
            r#""parent":"cap-does-not-exist""#,
        );
        assert_ne!(
            missing_parent,
            valid_config_json(),
            "replacement must match"
        );
        let error = parse_config(&missing_parent).unwrap_err();
        assert_eq!(error.code, DIST_ERR_CAPABILITY_POLICY);
        assert!(error.message.contains("missing parent"));
    }
}

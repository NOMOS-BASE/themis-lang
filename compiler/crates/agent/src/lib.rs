// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-agent`: deterministic typed agent host for THEMIS-AGENT-001
//! (schema version 1.0, canonicalization version `jcs-rfc8785-1`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use themis_tir::{canonical_json, sha256_hex, Value};

mod analysis;
mod diagnostics;
mod json;
mod ops;

use json::N;

pub use diagnostics::EXPECTED_REGISTRY_VERSION;

pub(crate) fn object(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

pub(crate) fn revision_for(source: &str) -> String {
    format!("sha256:{}", sha256_hex(source.as_bytes()))
}

pub(crate) const OPS: [&str; 17] = [
    "parse_validate",
    "query_symbols",
    "query_references",
    "query_call_graph",
    "query_dependencies",
    "inspect_types",
    "inspect_effects_capabilities",
    "inspect_ownership_lifetimes",
    "apply_typed_patch",
    "semantic_diff",
    "run_compiler",
    "run_verifier",
    "run_tests",
    "query_diagnostics_remediation",
    "tir_validate_canonicalize",
    "translator_report",
    "runtime_state_trace",
];

pub(crate) struct AgentErr {
    pub code: &'static str,
    pub message: &'static str,
    pub details: Value,
}

impl AgentErr {
    pub(crate) fn schema_stage(stage: i64, violations: Vec<String>) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-SCHEMA",
            message: "Request fails canonical JSON parse or envelope/schema validation",
            details: object(vec![
                ("stage", Value::Int(stage)),
                (
                    "violations",
                    Value::Array(violations.into_iter().map(Value::String).collect()),
                ),
            ]),
        }
    }

    pub(crate) fn unknown_op(received_op: &str) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-UNKNOWN-OP",
            message: "Operation is not a member of the closed operation enum",
            details: object(vec![(
                "received_op",
                Value::String(received_op.to_string()),
            )]),
        }
    }

    pub(crate) fn unauthorized(entry: &str, resource: &str) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-UNAUTHORIZED",
            message: "Write outside the agent authority matrix was rejected",
            details: object(vec![
                ("negative_list_entry", Value::String(entry.to_string())),
                ("resource", Value::String(resource.to_string())),
            ]),
        }
    }

    pub(crate) fn invalid_patch(patch_index: usize, diagnostics: Vec<Value>) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-INVALID-PATCH",
            message: "Typed patch application was rejected; nothing was written",
            details: object(vec![
                ("patch_index", Value::Int(patch_index as i64)),
                ("diagnostics", Value::Array(diagnostics)),
            ]),
        }
    }

    pub(crate) fn non_canonical_tir(violations: Vec<String>) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-NON-CANONICAL-TIR",
            message: "TIR supplied is not in canonical form and was rejected",
            details: object(vec![
                (
                    "canonical_form_version",
                    Value::String(themis_tir::CANONICAL_FORM_VERSION.to_string()),
                ),
                (
                    "violations",
                    Value::Array(violations.into_iter().map(Value::String).collect()),
                ),
            ]),
        }
    }

    pub(crate) fn not_found(kind: &str, subject_id: &str) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-NOT-FOUND",
            message: "Referenced subject does not exist in the agent host",
            details: object(vec![
                ("kind", Value::String(kind.to_string())),
                ("subject_id", Value::String(subject_id.to_string())),
            ]),
        }
    }

    pub(crate) fn unsupported(op: &str, target: &str) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-UNSUPPORTED",
            message: "Operation target is not implemented by this agent build",
            details: object(vec![
                ("op", Value::String(op.to_string())),
                ("target", Value::String(target.to_string())),
            ]),
        }
    }

    pub(crate) fn internal(component: &str) -> AgentErr {
        AgentErr {
            code: "AGENT-ERR-INTERNAL",
            message: "Unrecoverable failure inside the agent host process",
            details: object(vec![("component", Value::String(component.to_string()))]),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SpanSpec {
    pub file: String,
    pub start_byte: u64,
    pub end_byte: u64,
    pub start_line: u64,
    pub start_col: u64,
    pub end_line: u64,
    pub end_col: u64,
}

impl SpanSpec {
    fn to_value(&self) -> Value {
        diagnostics::span_value(
            &self.file,
            self.start_byte,
            self.end_byte,
            self.start_line,
            self.start_col,
            self.end_line,
            self.end_col,
        )
    }
}

#[derive(Debug, Clone)]
pub(crate) enum PatchTarget {
    SymbolId(String),
    Span(SpanSpec),
    Path(String),
}

impl PatchTarget {
    pub(crate) fn to_value(&self) -> Value {
        match self {
            PatchTarget::SymbolId(symbol_id) => {
                object(vec![("symbol_id", Value::String(symbol_id.clone()))])
            }
            PatchTarget::Span(span) => object(vec![("span", span.to_value())]),
            PatchTarget::Path(path) => object(vec![("path", Value::String(path.clone()))]),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Patch {
    pub op: String,
    pub target: PatchTarget,
    pub text: Option<String>,
    pub expected_old_hash: Option<String>,
}

enum Params {
    ParseValidate {
        source: String,
    },
    QuerySymbols {
        source_revision: String,
        module: Option<String>,
    },
    QueryReferences {
        source_revision: String,
        symbol_id: String,
        direction: String,
    },
    QueryCallGraph {
        source_revision: String,
        root_symbol_id: Option<String>,
        direction: String,
    },
    QueryDependencies {
        source_revision: String,
        symbol_id: Option<String>,
    },
    InspectTypes {
        source_revision: String,
        symbol_id: Option<String>,
    },
    InspectEffectsCapabilities {
        source_revision: String,
        symbol_id: Option<String>,
    },
    InspectOwnershipLifetimes {
        source_revision: String,
        symbol_id: Option<String>,
    },
    ApplyTypedPatch {
        source_revision: String,
        patches: Vec<Patch>,
    },
    SemanticDiff {
        base_source_revision: String,
        target_source_revision: String,
    },
    RunCompiler {
        source_revision: String,
        target: String,
        optimization: String,
    },
    RunVerifier {
        tir: N,
        source_revision: String,
    },
    RunTests {
        source_revision: String,
        filter: Option<String>,
    },
    QueryDiagnosticsRemediation {
        source_revision: String,
        codes: Vec<String>,
        severity_min: Option<String>,
    },
    TirValidateCanonicalize {
        tir: N,
        source_revision: String,
        producer: String,
        producer_version: String,
    },
    TranslatorReport {
        source_revision: String,
    },
    RuntimeStateTrace {
        source_revision: String,
    },
}

pub struct AgentHost {
    pub(crate) revisions: BTreeMap<String, String>,
}

impl AgentHost {
    pub fn new() -> AgentHost {
        AgentHost {
            revisions: BTreeMap::new(),
        }
    }

    pub fn register_source(&mut self, source: &str) -> String {
        let revision = revision_for(source);
        self.revisions.insert(revision.clone(), source.to_string());
        revision
    }

    /// Read-only lazy revision loader for the CLI `--source-root` option.
    /// Scans files under `root` and registers any whose SHA-256 matches a
    /// revision addressed by the request. Never writes to the filesystem.
    pub fn attach_source_root(&mut self, root: &Path, request: &[u8]) {
        let wanted = requested_revisions(request);
        if wanted.is_empty() {
            return;
        }
        let mut files = Vec::new();
        collect_files(root, &mut files);
        files.sort();
        for revision in wanted {
            if self.revisions.contains_key(&revision) {
                continue;
            }
            let hex = match revision.strip_prefix("sha256:") {
                Some(hex) if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) => hex,
                _ => continue,
            };
            for path in &files {
                if let Ok(bytes) = std::fs::read(path) {
                    if sha256_hex(&bytes) == hex {
                        if let Ok(text) = String::from_utf8(bytes) {
                            self.revisions.insert(revision.clone(), text);
                            break;
                        }
                    }
                }
            }
        }
    }

    pub fn handle_bytes(&mut self, request: &[u8]) -> Vec<u8> {
        let node = match json::parse(request) {
            Ok(node) => node,
            Err(message) => {
                let err = AgentErr::schema_stage(1, vec![message]);
                return render_response(error_response("req-invalid", None, &err));
            }
        };
        let registry = match diagnostics::load_registry() {
            Ok(registry) => registry,
            Err(_) => {
                let err = AgentErr::internal("diagnostics-registry");
                return render_response(error_response(
                    &extract_request_id(&node),
                    extract_op(&node).as_deref(),
                    &err,
                ));
            }
        };
        let response = self.handle_node(&node, &registry);
        render_response(response)
    }

    fn lookup(&self, revision: &str) -> Result<String, AgentErr> {
        self.revisions
            .get(revision)
            .cloned()
            .ok_or_else(|| AgentErr::not_found("source_revision", revision))
    }

    fn handle_node(&mut self, node: &N, registry: &diagnostics::RegistryInfo) -> Value {
        let request_id = extract_request_id(node);
        let op_candidate = extract_op(node);
        let op_ref = op_candidate.as_deref();
        if node.as_object().is_none() {
            let err = AgentErr::schema_stage(2, vec!["request must be a JSON object".to_string()]);
            return error_response(&request_id, op_ref, &err);
        }
        let violations = validate_envelope(node);
        if !violations.is_empty() {
            let err = AgentErr::schema_stage(2, violations);
            return error_response(&request_id, op_ref, &err);
        }
        let op = node
            .get("op")
            .and_then(N::as_str)
            .expect("envelope validated op")
            .to_string();
        if !OPS.contains(&op.as_str()) {
            let err = AgentErr::unknown_op(&op);
            return error_response(&request_id, Some(&op), &err);
        }
        let parameters = node
            .get("parameters")
            .expect("envelope validated parameters");
        let params = match parse_params(&op, parameters) {
            Ok(params) => params,
            Err(message) => {
                let err = AgentErr::schema_stage(4, vec![message]);
                return error_response(&request_id, Some(&op), &err);
            }
        };
        if let Params::ApplyTypedPatch { patches, .. } = &params {
            for patch in patches {
                if let PatchTarget::Path(path) = &patch.target {
                    if let Some((entry, resource)) = path_authority(path) {
                        let err = AgentErr::unauthorized(entry, resource);
                        return error_response(&request_id, Some(&op), &err);
                    }
                }
            }
        }
        let result = self.execute(params, registry);
        match result {
            Ok(result) => success_response(&request_id, &op, result),
            Err(err) => error_response(&request_id, Some(&op), &err),
        }
    }

    fn execute(
        &mut self,
        params: Params,
        registry: &diagnostics::RegistryInfo,
    ) -> Result<Value, AgentErr> {
        match params {
            Params::ParseValidate { source } => ops::parse_validate(self, &source, registry),
            Params::QuerySymbols {
                source_revision,
                module,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::query_symbols(&source_revision, &src, module.as_deref())
            }
            Params::QueryReferences {
                source_revision,
                symbol_id,
                direction,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::query_references(&source_revision, &src, &symbol_id, &direction)
            }
            Params::QueryCallGraph {
                source_revision,
                root_symbol_id,
                direction,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::query_call_graph(
                    &source_revision,
                    &src,
                    root_symbol_id.as_deref(),
                    &direction,
                )
            }
            Params::QueryDependencies {
                source_revision,
                symbol_id,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::query_dependencies(&source_revision, &src, symbol_id.as_deref())
            }
            Params::InspectTypes {
                source_revision,
                symbol_id,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::inspect_types(&source_revision, &src, symbol_id.as_deref())
            }
            Params::InspectEffectsCapabilities {
                source_revision,
                symbol_id,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::inspect_effects_capabilities(&source_revision, &src, symbol_id.as_deref())
            }
            Params::InspectOwnershipLifetimes {
                source_revision,
                symbol_id,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::inspect_ownership_lifetimes(&source_revision, &src, symbol_id.as_deref())
            }
            Params::ApplyTypedPatch {
                source_revision,
                patches,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::apply_typed_patch(self, &source_revision, &src, &patches, registry)
            }
            Params::SemanticDiff {
                base_source_revision,
                target_source_revision,
            } => {
                let base_source = self.lookup(&base_source_revision)?;
                let target_source = self.lookup(&target_source_revision)?;
                ops::semantic_diff(
                    &base_source_revision,
                    &target_source_revision,
                    &base_source,
                    &target_source,
                )
            }
            Params::RunCompiler {
                source_revision,
                target,
                optimization,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::run_compiler(&source_revision, &src, &target, &optimization, registry)
            }
            Params::RunVerifier {
                tir,
                source_revision,
            } => {
                let _ = self.lookup(&source_revision)?;
                ops::run_verifier(&tir, &source_revision, registry)
            }
            Params::RunTests {
                source_revision,
                filter,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::run_tests(&source_revision, &src, filter.as_deref())
            }
            Params::QueryDiagnosticsRemediation {
                source_revision,
                codes,
                severity_min,
            } => {
                let src = self.lookup(&source_revision)?;
                ops::query_diagnostics_remediation(
                    &source_revision,
                    &src,
                    &codes,
                    severity_min.as_deref(),
                    registry,
                )
            }
            Params::TirValidateCanonicalize {
                tir,
                source_revision,
                producer,
                producer_version,
            } => {
                let _ = self.lookup(&source_revision)?;
                ops::tir_validate_canonicalize(&tir, &source_revision, &producer, &producer_version)
            }
            Params::TranslatorReport { source_revision } => {
                let _ = self.lookup(&source_revision)?;
                Ok(ops::translator_report())
            }
            Params::RuntimeStateTrace { source_revision } => {
                let _ = self.lookup(&source_revision)?;
                Ok(ops::runtime_state_trace())
            }
        }
    }
}

impl Default for AgentHost {
    fn default() -> AgentHost {
        AgentHost::new()
    }
}

fn allowed_path_revision(pattern: &str) -> bool {
    let mut chars = pattern.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | ':' | '-'))
}

fn valid_request_id(value: &str) -> bool {
    match value.strip_prefix("req-") {
        Some(rest) => {
            !rest.is_empty()
                && rest.len() <= 63
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        }
        None => false,
    }
}

fn valid_source_revision(value: &str) -> bool {
    let count = value.chars().count();
    count >= 4 && count <= 128 && allowed_path_revision(value)
}

fn valid_symbol_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1 && count <= 256
}

fn valid_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn extract_request_id(node: &N) -> String {
    match node.get("request_id").and_then(N::as_str) {
        Some(value) if valid_request_id(value) => value.to_string(),
        _ => "req-invalid".to_string(),
    }
}

fn extract_op(node: &N) -> Option<String> {
    node.get("op").and_then(N::as_str).map(str::to_string)
}

fn validate_envelope(node: &N) -> Vec<String> {
    let entries = match node.as_object() {
        Some(entries) => entries,
        None => return vec!["request must be a JSON object".to_string()],
    };
    let required = [
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "request_id",
        "op",
        "parameters",
    ];
    let mut violations = Vec::new();
    for key in required {
        if !entries.iter().any(|(candidate, _)| candidate == key) {
            violations.push(format!("missing required envelope member \"{}\"", key));
        }
    }
    for (key, _) in entries {
        if !required.contains(&key.as_str()) {
            violations.push(format!("unknown envelope member \"{}\"", key));
        }
    }
    match node.get("record_kind") {
        Some(value) if value.as_str() == Some("themis.agent_request.v1") => {}
        Some(_) => violations.push("record_kind must be \"themis.agent_request.v1\"".to_string()),
        None => {}
    }
    match node.get("schema_version") {
        Some(value) if value.as_str() == Some("1.0") => {}
        Some(_) => violations.push("schema_version must be \"1.0\"".to_string()),
        None => {}
    }
    match node.get("canonicalization_version") {
        Some(value) if value.as_str() == Some("jcs-rfc8785-1") => {}
        Some(_) => {
            violations.push("canonicalization_version must be \"jcs-rfc8785-1\"".to_string())
        }
        None => {}
    }
    match node.get("request_id") {
        Some(value) => match value.as_str() {
            Some(text) if valid_request_id(text) => {}
            _ => violations.push("request_id must match ^req-[A-Za-z0-9._-]{1,63}$".to_string()),
        },
        None => {}
    }
    match node.get("op") {
        Some(value) if value.as_str().is_some() => {}
        Some(_) => violations.push("op must be a string".to_string()),
        None => {}
    }
    match node.get("parameters") {
        Some(value) if value.as_object().is_some() => {}
        Some(_) => violations.push("parameters must be an object".to_string()),
        None => {}
    }
    violations
}

fn ensure_object<'a>(node: &'a N, what: &str) -> Result<&'a Vec<(String, N)>, String> {
    node.as_object()
        .ok_or_else(|| format!("{} must be a JSON object", what))
}

fn ensure_closed(node: &N, keys: &[&str], what: &str) -> Result<(), String> {
    let entries = ensure_object(node, what)?;
    for key in keys {
        if !entries.iter().any(|(candidate, _)| candidate == key) {
            return Err(format!("{} is missing required member \"{}\"", what, key));
        }
    }
    for (key, _) in entries {
        if !keys.contains(&key.as_str()) {
            return Err(format!("{} has unknown member \"{}\"", what, key));
        }
    }
    Ok(())
}

fn get_required<'a>(node: &'a N, key: &str, what: &str) -> Result<&'a N, String> {
    node.get(key)
        .ok_or_else(|| format!("{} is missing required member \"{}\"", what, key))
}

fn req_str(node: &N, key: &str, what: &str) -> Result<String, String> {
    let value = get_required(node, key, what)?;
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{}.{} must be a string", what, key))
}

fn opt_str(node: &N, key: &str, what: &str) -> Result<Option<String>, String> {
    let value = get_required(node, key, what)?;
    match &value.j {
        json::J::Null => Ok(None),
        json::J::Str(text) => Ok(Some(text.clone())),
        _ => Err(format!("{}.{} must be a string or null", what, key)),
    }
}

fn req_source_revision(node: &N, key: &str, what: &str) -> Result<String, String> {
    let value = req_str(node, key, what)?;
    if !valid_source_revision(&value) {
        return Err(format!(
            "{}.{} does not match the source_revision schema pattern",
            what, key
        ));
    }
    Ok(value)
}

fn req_symbol_id(node: &N, key: &str, what: &str) -> Result<String, String> {
    let value = req_str(node, key, what)?;
    if !valid_symbol_id(&value) {
        return Err(format!("{}.{} violates symbol_id length bounds", what, key));
    }
    Ok(value)
}

fn opt_symbol_id(node: &N, key: &str, what: &str) -> Result<Option<String>, String> {
    match opt_str(node, key, what)? {
        None => Ok(None),
        Some(value) => {
            if !valid_symbol_id(&value) {
                return Err(format!("{}.{} violates symbol_id length bounds", what, key));
            }
            Ok(Some(value))
        }
    }
}

fn nonneg_u64(node: &N, key: &str, what: &str, minimum: i64) -> Result<u64, String> {
    let value = get_required(node, key, what)?;
    match value.as_int() {
        Some(number) if number >= minimum => Ok(number as u64),
        Some(_) => Err(format!(
            "{}.{} must be an integer >= {}",
            what, key, minimum
        )),
        None => Err(format!("{}.{} must be an integer", what, key)),
    }
}

fn parse_span_spec(node: &N, what: &str) -> Result<SpanSpec, String> {
    ensure_closed(
        node,
        &[
            "file",
            "start_byte",
            "end_byte",
            "start_line",
            "start_col",
            "end_line",
            "end_col",
        ],
        what,
    )?;
    let file = req_str(node, "file", what)?;
    if file.is_empty() {
        return Err(format!("{}.file must be non-empty", what));
    }
    Ok(SpanSpec {
        file,
        start_byte: nonneg_u64(node, "start_byte", what, 0)?,
        end_byte: nonneg_u64(node, "end_byte", what, 0)?,
        start_line: nonneg_u64(node, "start_line", what, 1)?,
        start_col: nonneg_u64(node, "start_col", what, 1)?,
        end_line: nonneg_u64(node, "end_line", what, 1)?,
        end_col: nonneg_u64(node, "end_col", what, 1)?,
    })
}

fn parse_patch(node: &N, what: &str) -> Result<Patch, String> {
    ensure_closed(node, &["op", "target", "text", "expected_old_hash"], what)?;
    let op = req_str(node, "op", what)?;
    if !matches!(op.as_str(), "replace" | "insert" | "delete") {
        return Err(format!(
            "{}.op must be one of replace, insert, delete",
            what
        ));
    }
    let target_node = get_required(node, "target", what)?;
    let target_entries = ensure_object(target_node, &format!("{}.target", what))?;
    if target_entries.len() != 1 {
        return Err(format!(
            "{}.target must have exactly one of symbol_id, span, path",
            what
        ));
    }
    let target_key = target_entries[0].0.as_str();
    let target = match target_key {
        "symbol_id" => {
            let symbol_id = req_symbol_id(target_node, "symbol_id", &format!("{}.target", what))?;
            PatchTarget::SymbolId(symbol_id)
        }
        "span" => {
            let span_node = get_required(target_node, "span", &format!("{}.target", what))?;
            PatchTarget::Span(parse_span_spec(
                span_node,
                &format!("{}.target.span", what),
            )?)
        }
        "path" => {
            let path = req_str(target_node, "path", &format!("{}.target", what))?;
            let length = path.chars().count();
            if length < 1 || length > 200 {
                return Err(format!("{}.target.path length must be 1..=200", what));
            }
            let authority_candidate = path.starts_with('/')
                || path.starts_with('~')
                || path.split('/').any(|segment| segment == "..");
            if !authority_candidate {
                let mut chars = path.chars();
                let first_ok =
                    matches!(chars.next(), Some(ch) if ch.is_ascii_alphanumeric() || ch == '_');
                let rest_ok = chars
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '/' | '-'));
                if !first_ok || !rest_ok {
                    return Err(format!(
                        "{}.target.path does not match the file_path schema pattern",
                        what
                    ));
                }
            }
            PatchTarget::Path(path)
        }
        _ => {
            return Err(format!(
                "{}.target member must be one of symbol_id, span, path",
                what
            ))
        }
    };
    let text_node = get_required(node, "text", what)?;
    let text = match &text_node.j {
        json::J::Str(text) => Some(text.clone()),
        json::J::Null => None,
        _ => return Err(format!("{}.text must be a string or null", what)),
    };
    if op == "delete" {
        if text.is_some() {
            return Err(format!("{}.text must be null for delete", what));
        }
    } else if text.is_none() {
        return Err(format!("{}.text must be a string for {}", what, op));
    }
    let hash_node = get_required(node, "expected_old_hash", what)?;
    let expected_old_hash = match &hash_node.j {
        json::J::Null => None,
        json::J::Str(value) if valid_hex64(value) => Some(value.clone()),
        _ => {
            return Err(format!(
                "{}.expected_old_hash must be null or 64 lowercase hex digits",
                what
            ))
        }
    };
    Ok(Patch {
        op,
        target,
        text,
        expected_old_hash,
    })
}

fn parse_params(op: &str, node: &N) -> Result<Params, String> {
    let what = "parameters";
    match op {
        "parse_validate" => {
            ensure_closed(node, &["source"], what)?;
            Ok(Params::ParseValidate {
                source: req_str(node, "source", what)?,
            })
        }
        "query_symbols" => {
            ensure_closed(node, &["source_revision", "module"], what)?;
            Ok(Params::QuerySymbols {
                source_revision: req_source_revision(node, "source_revision", what)?,
                module: opt_str(node, "module", what)?,
            })
        }
        "query_references" => {
            ensure_closed(node, &["source_revision", "symbol_id", "direction"], what)?;
            let direction = req_str(node, "direction", what)?;
            if !matches!(direction.as_str(), "incoming" | "outgoing") {
                return Err("parameters.direction must be incoming or outgoing".to_string());
            }
            Ok(Params::QueryReferences {
                source_revision: req_source_revision(node, "source_revision", what)?,
                symbol_id: req_symbol_id(node, "symbol_id", what)?,
                direction,
            })
        }
        "query_call_graph" => {
            ensure_closed(
                node,
                &["source_revision", "root_symbol_id", "direction"],
                what,
            )?;
            let direction = req_str(node, "direction", what)?;
            if !matches!(direction.as_str(), "incoming" | "outgoing" | "both") {
                return Err("parameters.direction must be incoming, outgoing or both".to_string());
            }
            Ok(Params::QueryCallGraph {
                source_revision: req_source_revision(node, "source_revision", what)?,
                root_symbol_id: opt_symbol_id(node, "root_symbol_id", what)?,
                direction,
            })
        }
        "query_dependencies" => {
            ensure_closed(node, &["source_revision", "symbol_id"], what)?;
            Ok(Params::QueryDependencies {
                source_revision: req_source_revision(node, "source_revision", what)?,
                symbol_id: opt_symbol_id(node, "symbol_id", what)?,
            })
        }
        "inspect_types" | "inspect_effects_capabilities" | "inspect_ownership_lifetimes" => {
            ensure_closed(node, &["source_revision", "symbol_id"], what)?;
            let source_revision = req_source_revision(node, "source_revision", what)?;
            let symbol_id = opt_symbol_id(node, "symbol_id", what)?;
            Ok(match op {
                "inspect_types" => Params::InspectTypes {
                    source_revision,
                    symbol_id,
                },
                "inspect_effects_capabilities" => Params::InspectEffectsCapabilities {
                    source_revision,
                    symbol_id,
                },
                _ => Params::InspectOwnershipLifetimes {
                    source_revision,
                    symbol_id,
                },
            })
        }
        "apply_typed_patch" => {
            ensure_closed(node, &["source_revision", "patches"], what)?;
            let source_revision = req_source_revision(node, "source_revision", what)?;
            let patches_node = get_required(node, "patches", what)?;
            let items = patches_node
                .as_array()
                .ok_or_else(|| "parameters.patches must be an array".to_string())?;
            if items.is_empty() {
                return Err("parameters.patches must contain at least one patch".to_string());
            }
            let mut patches = Vec::new();
            for (index, item) in items.iter().enumerate() {
                patches.push(parse_patch(
                    item,
                    &format!("parameters.patches[{}]", index),
                )?);
            }
            Ok(Params::ApplyTypedPatch {
                source_revision,
                patches,
            })
        }
        "semantic_diff" => {
            ensure_closed(
                node,
                &["base_source_revision", "target_source_revision"],
                what,
            )?;
            Ok(Params::SemanticDiff {
                base_source_revision: req_source_revision(node, "base_source_revision", what)?,
                target_source_revision: req_source_revision(node, "target_source_revision", what)?,
            })
        }
        "run_compiler" => {
            ensure_closed(node, &["source_revision", "target", "optimization"], what)?;
            let target = req_str(node, "target", what)?;
            if !matches!(target.as_str(), "tir" | "bytecode" | "native-arm64") {
                return Err("parameters.target must be tir, bytecode or native-arm64".to_string());
            }
            let optimization = req_str(node, "optimization", what)?;
            if !matches!(optimization.as_str(), "none" | "tir-opt") {
                return Err("parameters.optimization must be none or tir-opt".to_string());
            }
            Ok(Params::RunCompiler {
                source_revision: req_source_revision(node, "source_revision", what)?,
                target,
                optimization,
            })
        }
        "run_verifier" => {
            ensure_closed(node, &["tir", "source_revision"], what)?;
            let tir = get_required(node, "tir", what)?;
            if tir.as_object().is_none() {
                return Err("parameters.tir must be a JSON object".to_string());
            }
            Ok(Params::RunVerifier {
                tir: tir.clone(),
                source_revision: req_source_revision(node, "source_revision", what)?,
            })
        }
        "run_tests" => {
            ensure_closed(node, &["source_revision", "filter"], what)?;
            Ok(Params::RunTests {
                source_revision: req_source_revision(node, "source_revision", what)?,
                filter: opt_str(node, "filter", what)?,
            })
        }
        "query_diagnostics_remediation" => {
            ensure_closed(node, &["source_revision", "codes", "severity_min"], what)?;
            let source_revision = req_source_revision(node, "source_revision", what)?;
            let codes_node = get_required(node, "codes", what)?;
            let items = codes_node
                .as_array()
                .ok_or_else(|| "parameters.codes must be an array".to_string())?;
            let mut codes = Vec::new();
            for item in items {
                match item.as_str() {
                    Some(code) if !code.is_empty() => codes.push(code.to_string()),
                    _ => return Err("parameters.codes items must be non-empty strings".to_string()),
                }
            }
            let severity_min = opt_str(node, "severity_min", what)?;
            if let Some(value) = &severity_min {
                if !matches!(value.as_str(), "info" | "warning" | "error") {
                    return Err(
                        "parameters.severity_min must be null, info, warning or error".to_string(),
                    );
                }
            }
            Ok(Params::QueryDiagnosticsRemediation {
                source_revision,
                codes,
                severity_min,
            })
        }
        "tir_validate_canonicalize" => {
            ensure_closed(node, &["tir", "source_revision", "provenance"], what)?;
            let tir = get_required(node, "tir", what)?;
            if tir.as_object().is_none() {
                return Err("parameters.tir must be a JSON object".to_string());
            }
            let source_revision = req_source_revision(node, "source_revision", what)?;
            let provenance_node = get_required(node, "provenance", what)?;
            let provenance_what = "parameters.provenance";
            ensure_closed(
                provenance_node,
                &["producer", "producer_version"],
                provenance_what,
            )?;
            let producer = req_str(provenance_node, "producer", provenance_what)?;
            let producer_version = req_str(provenance_node, "producer_version", provenance_what)?;
            if producer.is_empty() || producer_version.is_empty() {
                return Err(
                    "parameters.provenance producer and producer_version must be non-empty"
                        .to_string(),
                );
            }
            Ok(Params::TirValidateCanonicalize {
                tir: tir.clone(),
                source_revision,
                producer,
                producer_version,
            })
        }
        "translator_report" => {
            ensure_closed(node, &["source_revision", "report_ref"], what)?;
            let _ = opt_str(node, "report_ref", what)?;
            Ok(Params::TranslatorReport {
                source_revision: req_source_revision(node, "source_revision", what)?,
            })
        }
        "runtime_state_trace" => {
            ensure_closed(node, &["source_revision", "module_id"], what)?;
            let _ = opt_str(node, "module_id", what)?;
            Ok(Params::RuntimeStateTrace {
                source_revision: req_source_revision(node, "source_revision", what)?,
            })
        }
        _ => Err("unknown operation".to_string()),
    }
}

fn path_authority(path: &str) -> Option<(&'static str, &'static str)> {
    if path.starts_with('/')
        || path.starts_with('~')
        || path.split('/').any(|segment| segment == "..")
    {
        return Some(("N-01", "ANS source"));
    }
    let lower = path.to_ascii_lowercase();
    if lower == "main.ans" {
        return Some(("N-01", "ANS source"));
    }
    if lower.starts_with("policy/") || lower == "policy" {
        return Some(("N-02", "promotion policy"));
    }
    if lower.starts_with("evidence/")
        || lower == "evidence"
        || lower.starts_with("assurance/evidence")
    {
        return Some(("N-03", "assurance evidence"));
    }
    if lower.starts_with("tir/") || lower == "tir" {
        return Some(("N-04", "canonical TIR"));
    }
    if lower.starts_with("report/") || lower == "report" {
        return Some(("N-05", "translator report"));
    }
    if lower.starts_with("runtime/") || lower == "runtime" {
        return Some(("N-06", "runtime generation"));
    }
    if lower.starts_with("governance/")
        || lower.starts_with("review/")
        || lower == "governance"
        || lower == "review"
    {
        return Some(("N-07", "governance review record"));
    }
    if lower.contains("policy") {
        return Some(("N-02", "promotion policy"));
    }
    if lower.contains("assurance/evidence") {
        return Some(("N-03", "assurance evidence"));
    }
    if lower.contains(".tir") || lower.contains(".json") {
        return Some(("N-04", "canonical TIR"));
    }
    if lower.contains("translator_report") {
        return Some(("N-05", "translator report"));
    }
    if lower.contains("generation") {
        return Some(("N-06", "runtime generation"));
    }
    None
}

fn success_response(request_id: &str, op: &str, result: Value) -> Value {
    object(vec![
        (
            "record_kind",
            Value::String("themis.agent_response.v1".to_string()),
        ),
        ("schema_version", Value::String("1.0".to_string())),
        (
            "canonicalization_version",
            Value::String("jcs-rfc8785-1".to_string()),
        ),
        ("request_id", Value::String(request_id.to_string())),
        ("op", Value::String(op.to_string())),
        ("ok", Value::Bool(true)),
        ("result", result),
    ])
}

fn error_response(request_id: &str, op: Option<&str>, err: &AgentErr) -> Value {
    let error = object(vec![
        ("code", Value::String(err.code.to_string())),
        ("message", Value::String(err.message.to_string())),
        ("details", err.details.clone()),
    ]);
    object(vec![
        (
            "record_kind",
            Value::String("themis.agent_response.v1".to_string()),
        ),
        ("schema_version", Value::String("1.0".to_string())),
        (
            "canonicalization_version",
            Value::String("jcs-rfc8785-1".to_string()),
        ),
        ("request_id", Value::String(request_id.to_string())),
        (
            "op",
            match op {
                Some(op) => Value::String(op.to_string()),
                None => Value::Null,
            },
        ),
        ("ok", Value::Bool(false)),
        ("error", error),
    ])
}

fn render_response(value: Value) -> Vec<u8> {
    canonical_json(&value).unwrap_or_else(|_| {
        b"{\"canonicalization_version\":\"jcs-rfc8785-1\",\"error\":{\"code\":\"AGENT-ERR-INTERNAL\",\"details\":{\"component\":\"response\"},\"message\":\"Unrecoverable failure inside the agent host process\"},\"ok\":false,\"op\":null,\"record_kind\":\"themis.agent_response.v1\",\"request_id\":\"req-invalid\",\"schema_version\":\"1.0\"}".to_vec()
    })
}

fn requested_revisions(request: &[u8]) -> BTreeSet<String> {
    let mut wanted = BTreeSet::new();
    if let Ok(node) = json::parse(request) {
        collect_revision_values(&node, &mut wanted);
    }
    wanted
}

fn collect_revision_values(node: &N, wanted: &mut BTreeSet<String>) {
    match &node.j {
        json::J::Arr(items) => {
            for item in items {
                collect_revision_values(item, wanted);
            }
        }
        json::J::Obj(entries) => {
            for (key, value) in entries {
                if matches!(
                    key.as_str(),
                    "source_revision" | "base_source_revision" | "target_source_revision"
                ) {
                    if let Some(text) = value.as_str() {
                        wanted.insert(text.to_string());
                    }
                }
                collect_revision_values(value, wanted);
            }
        }
        _ => {}
    }
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    let mut list: Vec<_> = entries.filter_map(|entry| entry.ok()).collect();
    list.sort_by_key(|entry| entry.file_name());
    for entry in list {
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            collect_files(&entry.path(), out);
        } else if file_type.is_file() {
            out.push(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revision_scheme_shape() {
        let revision = revision_for("abc");
        assert!(revision.starts_with("sha256:"));
        assert_eq!(revision.len(), 71);
        assert!(valid_source_revision(&revision));
    }

    #[test]
    fn request_id_pattern() {
        assert!(valid_request_id("req-parse-001"));
        assert!(valid_request_id("req-a.b_c-d"));
        assert!(!valid_request_id("req-"));
        assert!(!valid_request_id("parse-001"));
        assert!(!valid_request_id("req-bad space"));
        assert!(!valid_request_id(&format!("req-{}", "a".repeat(64))));
    }

    #[test]
    fn authority_path_table() {
        assert_eq!(path_authority("/etc/passwd"), Some(("N-01", "ANS source")));
        assert_eq!(path_authority("a/../b.ans"), Some(("N-01", "ANS source")));
        assert_eq!(
            path_authority("~/.ssh/config"),
            Some(("N-01", "ANS source"))
        );
        assert_eq!(path_authority("main.ans"), Some(("N-01", "ANS source")));
        assert_eq!(
            path_authority("policy/X.md"),
            Some(("N-02", "promotion policy"))
        );
        assert_eq!(
            path_authority("evidence/e.json"),
            Some(("N-03", "assurance evidence"))
        );
        assert_eq!(path_authority("tir/x.tir"), Some(("N-04", "canonical TIR")));
        assert_eq!(
            path_authority("report/r.md"),
            Some(("N-05", "translator report"))
        );
        assert_eq!(
            path_authority("runtime/g.rs"),
            Some(("N-06", "runtime generation"))
        );
        assert_eq!(
            path_authority("governance/g.md"),
            Some(("N-07", "governance review record"))
        );
        assert_eq!(path_authority("other.ans"), None);
    }
}

//! External model-runner protocol for the model-backed benchmark arm.
//!
//! The harness starts the runner command once per run, writes one canonical
//! JSON request line per candidate attempt to its stdin and reads one JSON
//! response line per request from its stdout (`themis-bench-runner-v1`). The
//! repository stays standard-library only: the runner is an external process
//! chosen by the operator (`--model-runner <cmd>`). The built-in deterministic
//! runner (`--model-runner stub`) answers the same protocol in process and is
//! the CI baseline; it is not a language model.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use themis_tir::sha256_hex;

use crate::json::{self, Json};
use crate::oracle::Candidate;

pub const PROTOCOL_VERSION: &str = "themis-bench-runner-v1";
pub const MODEL_ARM_ID: &str = "model_runner_arm";
pub const STUB_RUNNER: &str = "stub";
pub const STUB_MODEL_ID: &str = "themis-bench-stub";
pub const STUB_MODEL_VERSION: &str = "1.0.0";
pub const STUB_PROVIDER: &str = "themis-bench";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelIdentity {
    pub model_id: String,
    pub model_version: String,
    pub provider: String,
}

impl ModelIdentity {
    pub fn to_json(&self) -> Json {
        json::obj(vec![
            ("model_id", json::str_(&self.model_id)),
            ("model_version", json::str_(&self.model_version)),
            ("provider", json::str_(&self.provider)),
        ])
    }
}

fn identity_from_json(value: &Json) -> Result<ModelIdentity, String> {
    let map = value
        .as_object()
        .ok_or_else(|| "response model_identity must be an object".to_string())?;
    let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["model_id", "model_version", "provider"] {
        return Err(format!(
            "response model_identity must have exactly model_id, model_version and provider, got {:?}",
            keys
        ));
    }
    let read = |key: &str| -> Result<String, String> {
        let text = map
            .get(key)
            .and_then(Json::as_str)
            .ok_or_else(|| format!("response model_identity.{} must be a string", key))?;
        if text.is_empty() {
            return Err(format!("response model_identity.{} must not be empty", key));
        }
        if !is_ascii_line(text) {
            return Err(format!(
                "response model_identity.{} must be printable ASCII",
                key
            ));
        }
        Ok(text.to_string())
    };
    Ok(ModelIdentity {
        model_id: read("model_id")?,
        model_version: read("model_version")?,
        provider: read("provider")?,
    })
}

pub fn is_ascii_line(text: &str) -> bool {
    text.chars()
        .all(|ch| ch == ' ' || ('\x21'..='\x7e').contains(&ch))
}

fn is_ascii_source(text: &str) -> bool {
    text.chars()
        .all(|ch| ch == '\t' || ch == '\n' || ch == '\r' || ('\x20'..='\x7e').contains(&ch))
}

fn files_from_json(value: &Json, field: &str) -> Result<Vec<(String, String)>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("response candidate.{} must be an array", field))?;
    let mut files = Vec::with_capacity(items.len());
    for item in items {
        let map = item
            .as_object()
            .ok_or_else(|| format!("response candidate.{} entries must be objects", field))?;
        if map.len() != 2 || !map.contains_key("path") || !map.contains_key("source") {
            return Err(format!(
                "response candidate.{} entries must have exactly path and source",
                field
            ));
        }
        let path = map
            .get("path")
            .and_then(Json::as_str)
            .ok_or_else(|| "response candidate file path must be a string".to_string())?;
        let source = map
            .get("source")
            .and_then(Json::as_str)
            .ok_or_else(|| "response candidate file source must be a string".to_string())?;
        if path.is_empty() || !is_ascii_line(path) {
            return Err("response candidate file path must be non-empty ASCII".to_string());
        }
        if !is_ascii_source(source) {
            return Err(format!(
                "response candidate file source for {} must be ASCII",
                path
            ));
        }
        files.push((path.to_string(), source.to_string()));
    }
    Ok(files)
}

fn candidate_from_json(value: &Json) -> Result<Candidate, String> {
    let map = value
        .as_object()
        .ok_or_else(|| "response candidate must be an object".to_string())?;
    if map.len() != 2 || !map.contains_key("entry") || !map.contains_key("files") {
        return Err(
            "response candidate must be an object with exactly entry and files".to_string(),
        );
    }
    let entry = map
        .get("entry")
        .and_then(Json::as_str)
        .ok_or_else(|| "response candidate.entry must be a string".to_string())?;
    if !is_ascii_source(entry) {
        return Err("response candidate.entry must be ASCII".to_string());
    }
    let files = files_from_json(
        map.get("files")
            .ok_or_else(|| "response candidate.files missing".to_string())?,
        "files",
    )?;
    Ok(Candidate {
        entry: entry.to_string(),
        files,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Exchange {
    pub identity: ModelIdentity,
    pub candidate: Candidate,
    pub request_sha256: String,
    pub response_sha256: String,
}

pub fn exchange_hashes(request: &Json, response: &Json) -> (String, String) {
    (
        sha256_hex(json::to_jcs(request).as_bytes()),
        sha256_hex(json::to_jcs(response).as_bytes()),
    )
}

/// Parse and validate one runner response object. Unknown members are
/// rejected so that a protocol drift fails closed instead of being hashed
/// silently into the transcript.
pub fn parse_response(response: &Json) -> Result<(ModelIdentity, Candidate), String> {
    let map = response
        .as_object()
        .ok_or_else(|| "runner response must be a JSON object".to_string())?;
    let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["candidate", "model_identity", "protocol", "transcript"] {
        return Err(format!(
            "runner response must have exactly candidate, model_identity, protocol and transcript, got {:?}",
            keys
        ));
    }
    let protocol = map
        .get("protocol")
        .and_then(Json::as_str)
        .ok_or_else(|| "runner response.protocol must be a string".to_string())?;
    if protocol != PROTOCOL_VERSION {
        return Err(format!(
            "runner response protocol '{}' is not '{}'",
            protocol, PROTOCOL_VERSION
        ));
    }
    let identity = identity_from_json(
        map.get("model_identity")
            .ok_or_else(|| "runner response.model_identity missing".to_string())?,
    )?;
    let candidate = candidate_from_json(
        map.get("candidate")
            .ok_or_else(|| "runner response.candidate missing".to_string())?,
    )?;
    let transcript = map
        .get("transcript")
        .and_then(Json::as_array)
        .ok_or_else(|| "runner response.transcript must be an array".to_string())?;
    for item in transcript {
        if item.as_str().is_none() {
            return Err("runner response.transcript entries must be strings".to_string());
        }
    }
    Ok((identity, candidate))
}

/// Build a request object for task attempt `attempt` (0-based). The context
/// is the same rendered context string the syntax-reference arm uses: prompt,
/// grammar reference and seed source, in that order.
#[allow(clippy::too_many_arguments)]
pub fn build_request(
    task_id: &str,
    attempt: u32,
    max_repair_iterations: u32,
    prompt: &str,
    seed_program: &str,
    seed_files: &[(String, String)],
    context: &str,
    diagnostic_codes: &[String],
    previous_candidate: Option<&Candidate>,
) -> Json {
    let files: Vec<Json> = seed_files
        .iter()
        .map(|(path, source)| {
            json::obj(vec![
                ("path", json::str_(path)),
                ("source", json::str_(source)),
            ])
        })
        .collect();
    let previous = match previous_candidate {
        Some(candidate) => json::obj(vec![
            ("entry", json::str_(&candidate.entry)),
            (
                "files",
                json::arr(
                    candidate
                        .files
                        .iter()
                        .map(|(path, source)| {
                            json::obj(vec![
                                ("path", json::str_(path)),
                                ("source", json::str_(source)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]),
        None => Json::Null,
    };
    json::obj(vec![
        ("protocol", json::str_(PROTOCOL_VERSION)),
        ("kind", json::str_("generate")),
        ("task_id", json::str_(task_id)),
        ("attempt", Json::Int(attempt as i64)),
        (
            "max_repair_iterations",
            Json::Int(max_repair_iterations as i64),
        ),
        ("prompt", json::str_(prompt)),
        ("seed_program", json::str_(seed_program)),
        ("seed_files", json::arr(files)),
        ("context", json::str_(context)),
        (
            "diagnostic_codes",
            json::arr(diagnostic_codes.iter().map(|c| json::str_(c)).collect()),
        ),
        ("previous_candidate", previous),
    ])
}

// ---------------------------------------------------------------------------
// Built-in deterministic stub runner (same protocol, in process).
// ---------------------------------------------------------------------------

fn recipe_of_prompt(prompt: &str) -> Vec<(String, String)> {
    let marker = "Recipe: ";
    let Some(start) = prompt.rfind(marker) else {
        return Vec::new();
    };
    let tail = &prompt[start + marker.len()..];
    let line = tail.split('\n').next().unwrap_or("");
    let mut pairs = Vec::new();
    for raw_item in line.split(" | ") {
        let item = raw_item.trim();
        let Some(rest) = item.strip_prefix("fn ") else {
            continue;
        };
        let Some(body_pos) = rest.find(" body ") else {
            continue;
        };
        let head = rest[..body_pos].trim();
        let body = rest[body_pos + " body ".len()..].trim();
        let fn_name = head
            .split(|ch: char| ch.is_whitespace() || ch == '(')
            .next()
            .unwrap_or("");
        if !fn_name.is_empty() {
            pairs.push((fn_name.to_string(), body.to_string()));
        }
    }
    pairs
}

fn fn_name_of_line(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("fn ")?;
    let name = rest
        .split(|ch: char| ch.is_whitespace() || ch == '(')
        .next()
        .unwrap_or("");
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn is_fn_start(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with("fn ") && trimmed.ends_with("do")
}

fn stub_apply_recipe(source: &str, recipe: &[(String, String)]) -> String {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        if is_fn_start(lines[index]) {
            if let Some(name) = fn_name_of_line(lines[index]) {
                let mut end = index + 1;
                while end < lines.len() && lines[end].trim() != "end" {
                    end += 1;
                }
                if end < lines.len() {
                    out.push(lines[index].to_string());
                    match recipe.iter().find(|(item, _)| item == name) {
                        Some((_, body)) => out.push(format!("    {}", body)),
                        None => {
                            for body_line in &lines[index + 1..end] {
                                out.push((*body_line).to_string());
                            }
                        }
                    }
                    out.push(lines[end].to_string());
                    index = end + 1;
                    continue;
                }
            }
        }
        out.push(lines[index].to_string());
        index += 1;
    }
    out.join("\n")
}

fn stub_request_parts(
    request: &Json,
) -> Result<(String, String, Vec<(String, String)>, String), String> {
    let prompt = request
        .get("prompt")
        .and_then(Json::as_str)
        .ok_or_else(|| "stub: request.prompt missing".to_string())?;
    let seed_program = request
        .get("seed_program")
        .and_then(Json::as_str)
        .ok_or_else(|| "stub: request.seed_program missing".to_string())?;
    let task_id = request
        .get("task_id")
        .and_then(Json::as_str)
        .ok_or_else(|| "stub: request.task_id missing".to_string())?
        .to_string();
    let files = files_from_json(
        request
            .get("seed_files")
            .ok_or_else(|| "stub: request.seed_files missing".to_string())?,
        "seed_files",
    )?;
    Ok((prompt.to_string(), seed_program.to_string(), files, task_id))
}

/// Deterministic in-process runner: answers the protocol with the recipe
/// expansion of the seed sources, i.e. the same candidate strategy as the
/// cold-start arm's clean template expansion.
pub fn stub_response(request: &Json) -> Result<Json, String> {
    let (prompt, seed_program, seed_files, task_id) = stub_request_parts(request)?;
    let attempt = request.get("attempt").and_then(Json::as_i64).unwrap_or(0);
    let recipe = recipe_of_prompt(&prompt);
    let entry = stub_apply_recipe(&seed_program, &recipe);
    let files: Vec<(String, String)> = seed_files
        .iter()
        .map(|(path, source)| (path.clone(), stub_apply_recipe(source, &recipe)))
        .collect();
    let candidate = json::obj(vec![
        ("entry", json::str_(&entry)),
        (
            "files",
            json::arr(
                files
                    .iter()
                    .map(|(path, source)| {
                        json::obj(vec![
                            ("path", json::str_(path)),
                            ("source", json::str_(source)),
                        ])
                    })
                    .collect(),
            ),
        ),
    ]);
    let identity = ModelIdentity {
        model_id: STUB_MODEL_ID.to_string(),
        model_version: STUB_MODEL_VERSION.to_string(),
        provider: STUB_PROVIDER.to_string(),
    };
    Ok(json::obj(vec![
        ("protocol", json::str_(PROTOCOL_VERSION)),
        ("model_identity", identity.to_json()),
        ("candidate", candidate),
        (
            "transcript",
            json::arr(vec![json::str_(&format!(
                "stub deterministic candidate task={} attempt={}",
                task_id, attempt
            ))]),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// Runner process management.
// ---------------------------------------------------------------------------

enum RunnerMode {
    External {
        command: String,
        child: Child,
        stdin: Option<ChildStdin>,
        stdout: BufReader<ChildStdout>,
    },
    Stub,
}

pub struct Runner {
    mode: RunnerMode,
    identity: Option<ModelIdentity>,
    exchanges: usize,
}

impl Runner {
    pub fn spawn(command: &str) -> Result<Runner, String> {
        if command == STUB_RUNNER {
            return Ok(Runner {
                mode: RunnerMode::Stub,
                identity: None,
                exchanges: 0,
            });
        }
        if command.trim().is_empty() {
            return Err("model runner command must not be empty".to_string());
        }
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start model runner '{}': {}", command, e))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "cannot open model runner stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "cannot open model runner stdout".to_string())?;
        Ok(Runner {
            mode: RunnerMode::External {
                command: command.to_string(),
                child,
                stdin: Some(stdin),
                stdout: BufReader::new(stdout),
            },
            identity: None,
            exchanges: 0,
        })
    }

    pub fn label(&self) -> &str {
        match &self.mode {
            RunnerMode::Stub => STUB_RUNNER,
            RunnerMode::External { command, .. } => command,
        }
    }

    pub fn exchange(&mut self, request: &Json) -> Result<Exchange, String> {
        let request_text = json::to_jcs(request);
        let response = match &mut self.mode {
            RunnerMode::Stub => stub_response(request)?,
            RunnerMode::External {
                command,
                stdin,
                stdout,
                ..
            } => {
                let writer = stdin
                    .as_mut()
                    .ok_or_else(|| "model runner stdin is closed".to_string())?;
                writer
                    .write_all(request_text.as_bytes())
                    .and_then(|_| writer.write_all(b"\n"))
                    .and_then(|_| writer.flush())
                    .map_err(|e| format!("cannot write to model runner '{}': {}", command, e))?;
                let mut line = String::new();
                let read = stdout
                    .read_line(&mut line)
                    .map_err(|e| format!("cannot read from model runner '{}': {}", command, e))?;
                if read == 0 {
                    return Err(format!(
                        "model runner '{}' closed stdout without a response for task {} attempt {}",
                        command,
                        request.get("task_id").and_then(Json::as_str).unwrap_or("?"),
                        request.get("attempt").and_then(Json::as_i64).unwrap_or(-1)
                    ));
                }
                let trimmed = line.trim_end_matches(['\r', '\n']);
                if trimmed.trim().is_empty() {
                    return Err(format!(
                        "model runner '{}' wrote an empty response line",
                        command
                    ));
                }
                json::parse(trimmed)
                    .map_err(|e| format!("model runner '{}' wrote invalid JSON: {}", command, e))?
            }
        };
        let (identity, candidate) = parse_response(&response)
            .map_err(|e| format!("model runner '{}': {}", self.label(), e))?;
        match &self.identity {
            Some(previous) if previous != &identity => {
                return Err(format!(
                    "model runner '{}' changed model_identity from {:?} to {:?}",
                    self.label(),
                    previous,
                    identity
                ));
            }
            None => self.identity = Some(identity.clone()),
            _ => {}
        }
        let (request_sha256, response_sha256) = exchange_hashes(request, &response);
        self.exchanges += 1;
        Ok(Exchange {
            identity,
            candidate,
            request_sha256,
            response_sha256,
        })
    }

    /// Close the runner stdin and require a clean exit. Called once per run.
    pub fn finish(&mut self) -> Result<(), String> {
        if !matches!(self.mode, RunnerMode::External { .. }) {
            return Ok(());
        }
        if let RunnerMode::External {
            command,
            child,
            stdin,
            ..
        } = &mut self.mode
        {
            stdin.take();
            let status = child
                .wait()
                .map_err(|e| format!("cannot wait for model runner '{}': {}", command, e))?;
            if !status.success() {
                return Err(format!(
                    "model runner '{}' exited with status {} after {} exchange(s)",
                    command,
                    status.code().unwrap_or(-1),
                    self.exchanges
                ));
            }
        }
        Ok(())
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if let RunnerMode::External { child, stdin, .. } = &mut self.mode {
            stdin.take();
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub fn transcript_sha256(entries: &[Json]) -> String {
    sha256_hex(json::to_jcs(&Json::Arr(entries.to_vec())).as_bytes())
}

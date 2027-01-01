// SPDX-License-Identifier: Apache-2.0
//! Command line interface of `themis-dist`.
//!
//! Exit codes: `0` success, `2` usage error (`DIST-ERR-USAGE`), `1` every other
//! error. Error codes and messages are deterministic for a given input.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use themis_tir::Value;

use crate::client::DistClient;
use crate::config::NodeConfig;
use crate::error::{DistError, Result, DIST_ERR_UNKNOWN_REQUEST, DIST_ERR_USAGE};
use crate::json::{
    canonical_string, is_caller_id, is_export_name, is_request_id, is_token_form, parse_json,
};
use crate::protocol::{DispatchRequest, SCHEMA_VERSION};
use crate::server::{
    self, ServeConfig, DEFAULT_BIND, DEFAULT_DRAIN_TIMEOUT_MS, DEFAULT_MAX_BODY_BYTES,
    DEFAULT_MAX_CONNECTIONS, DEFAULT_MAX_TIMEOUT_MS, DEFAULT_REQUEST_TIMEOUT_MS,
    DEFAULT_RESPONSE_TIMEOUT_MS, MAX_CONNECTIONS, MAX_DRAIN_TIMEOUT_MS, MAX_TIMEOUT_MS,
};

const DEFAULT_CALL_TIMEOUT_MS: u64 = 5000;
const DEFAULT_CLIENT_TIMEOUT_MS: u64 = 10_000;
const DEFAULT_CANCEL_AFTER_RETRY_MS: u64 = 20;

const USAGE: &str = "\
themis-dist <command> [options]

Commands:
  serve --config FILE [--bind 127.0.0.1:0] [--admin-token TOKEN]
        [--max-body-bytes N] [--max-connections N] [--max-timeout-ms N]
        [--request-timeout-ms N] [--response-timeout-ms N] [--drain-timeout-ms N]
  call --node URL --export NAME [--args JSON] [--caller ID] [--capability TOKEN]
       [--request-id ID] [--timeout-ms N] [--cancel-after-ms N] [--client-timeout-ms N]
  cluster --node URL [--node URL]... --export NAME [--args JSON] [--caller ID]
          [--capability TOKEN] [--request-id ID] [--timeout-ms N]
          [--cancel-after-ms N] [--client-timeout-ms N]
  cancel --node URL --request-id ID [--caller ID] [--capability TOKEN]
         [--client-timeout-ms N]
  health --node URL [--client-timeout-ms N]
  exports --node URL [--client-timeout-ms N]
  shutdown --node URL --admin-token TOKEN [--client-timeout-ms N]
  check-config --config FILE
";

fn usage_error(message: impl Into<String>) -> DistError {
    DistError::new(DIST_ERR_USAGE, message)
}

#[derive(Debug)]
struct Flags {
    values: BTreeMap<String, Vec<String>>,
    bools: BTreeSet<String>,
}

impl Flags {
    fn one(&self, name: &str) -> Option<&str> {
        self.values
            .get(name)
            .and_then(|items| items.last())
            .map(String::as_str)
    }

    fn all(&self, name: &str) -> &[String] {
        self.values.get(name).map(Vec::as_slice).unwrap_or(&[])
    }
}

fn parse_flags(
    args: &[String],
    value_flags: &[&str],
    bool_flags: &[&str],
    usage: &str,
) -> Result<Flags> {
    let mut flags = Flags {
        values: BTreeMap::new(),
        bools: BTreeSet::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if !arg.starts_with("--") || arg.len() <= 2 {
            return Err(usage_error(format!(
                "unexpected argument '{}' (usage: {})",
                arg, usage
            )));
        }
        let body = &arg[2..];
        let (name, inline_value) = match body.find('=') {
            Some(position) => (&body[..position], Some(body[position + 1..].to_string())),
            None => (body, None),
        };
        if bool_flags.contains(&name) {
            if inline_value.is_some() {
                return Err(usage_error(format!(
                    "flag --{} does not take a value (usage: {})",
                    name, usage
                )));
            }
            flags.bools.insert(name.to_string());
            index += 1;
            continue;
        }
        if value_flags.contains(&name) {
            let value = match inline_value {
                Some(value) => value,
                None => {
                    index += 1;
                    let next = args.get(index).ok_or_else(|| {
                        usage_error(format!(
                            "flag --{} requires a value (usage: {})",
                            name, usage
                        ))
                    })?;
                    next.clone()
                }
            };
            flags
                .values
                .entry(name.to_string())
                .or_default()
                .push(value);
            index += 1;
            continue;
        }
        return Err(usage_error(format!(
            "unknown flag --{} (usage: {})",
            name, usage
        )));
    }
    Ok(flags)
}

fn required(flags: &Flags, name: &str, usage: &str) -> Result<String> {
    flags
        .one(name)
        .map(str::to_string)
        .ok_or_else(|| usage_error(format!("--{} is required (usage: {})", name, usage)))
}

fn parse_u64(flags: &Flags, name: &str, default: u64) -> Result<u64> {
    match flags.one(name) {
        Some(text) => text.parse::<u64>().map_err(|_| {
            usage_error(format!(
                "invalid --{} value '{}': expected an integer",
                name, text
            ))
        }),
        None => Ok(default),
    }
}

/// Parse a millisecond timeout flag and enforce the shared upper bound. The
/// bound keeps a duration usable in a response record and prevents an
/// overflowing `Instant` addition from a hostile or mistaken flag value.
fn bounded_timeout(flags: &Flags, name: &str, default: u64) -> Result<u64> {
    let value = parse_u64(flags, name, default)?;
    if value == 0 {
        return Err(usage_error(format!("--{} must be at least 1", name)));
    }
    if value > MAX_TIMEOUT_MS {
        return Err(usage_error(format!(
            "--{} {} exceeds the {} ms limit",
            name, value, MAX_TIMEOUT_MS
        )));
    }
    Ok(value)
}

fn bounded_drain(flags: &Flags) -> Result<u64> {
    let value = parse_u64(flags, "drain-timeout-ms", DEFAULT_DRAIN_TIMEOUT_MS)?;
    if value > MAX_DRAIN_TIMEOUT_MS {
        return Err(usage_error(format!(
            "--drain-timeout-ms {} exceeds the {} ms limit",
            value, MAX_DRAIN_TIMEOUT_MS
        )));
    }
    Ok(value)
}

fn parse_usize(flags: &Flags, name: &str, default: usize) -> Result<usize> {
    match flags.one(name) {
        Some(text) => text.parse::<usize>().map_err(|_| {
            usage_error(format!(
                "invalid --{} value '{}': expected an integer",
                name, text
            ))
        }),
        None => Ok(default),
    }
}

fn print_json(value: &Value) -> Result<()> {
    println!("{}", canonical_string(value)?);
    Ok(())
}

fn parse_args(flags: &Flags) -> Result<Vec<Value>> {
    match flags.one("args") {
        Some(text) => {
            let value = parse_json(text.as_bytes())
                .map_err(|e| usage_error(format!("--args is not valid JSON: {}", e.message)))?;
            match value {
                Value::Array(items) => Ok(items),
                _ => Err(usage_error("--args must be a JSON array")),
            }
        }
        None => Ok(Vec::new()),
    }
}

fn parse_caller(flags: &Flags) -> Result<String> {
    let caller = flags.one("caller").unwrap_or("cli").to_string();
    if !is_caller_id(&caller) {
        return Err(usage_error(format!(
            "invalid --caller '{}': expected [a-z][a-z0-9_-]{{0,31}}",
            caller
        )));
    }
    Ok(caller)
}

fn parse_capability(flags: &Flags) -> Result<String> {
    let capability = flags.one("capability").unwrap_or("").to_string();
    if !capability.is_empty() && !is_token_form(&capability) {
        return Err(usage_error(
            "--capability must be 1 to 128 printable ASCII characters without whitespace",
        ));
    }
    Ok(capability)
}

fn parse_request_id(flags: &Flags) -> Result<String> {
    let request_id = flags.one("request-id").unwrap_or("cli-default").to_string();
    if !is_request_id(&request_id) {
        return Err(usage_error(format!(
            "invalid --request-id '{}': expected [A-Za-z0-9][A-Za-z0-9._-]{{0,63}}",
            request_id
        )));
    }
    Ok(request_id)
}

fn cmd_serve(args: &[String]) -> Result<()> {
    let usage = "themis-dist serve";
    let flags = parse_flags(
        args,
        &[
            "config",
            "bind",
            "admin-token",
            "max-body-bytes",
            "max-connections",
            "max-timeout-ms",
            "request-timeout-ms",
            "response-timeout-ms",
            "drain-timeout-ms",
        ],
        &[],
        usage,
    )?;
    let config_path = PathBuf::from(required(&flags, "config", usage)?);
    let bind = server::parse_bind(flags.one("bind").unwrap_or(DEFAULT_BIND))?;
    let admin_token = match flags.one("admin-token") {
        Some(text) => {
            if !is_token_form(text) {
                return Err(usage_error(
                    "--admin-token must be 1 to 128 printable ASCII characters without whitespace",
                ));
            }
            Some(text.to_string())
        }
        None => None,
    };
    let max_body_bytes = parse_usize(&flags, "max-body-bytes", DEFAULT_MAX_BODY_BYTES)?;
    if max_body_bytes == 0 {
        return Err(usage_error("--max-body-bytes must be at least 1"));
    }
    let max_connections = parse_usize(&flags, "max-connections", DEFAULT_MAX_CONNECTIONS)?;
    if max_connections == 0 {
        return Err(usage_error("--max-connections must be at least 1"));
    }
    if max_connections > MAX_CONNECTIONS {
        return Err(usage_error(format!(
            "--max-connections {} exceeds the {} connection limit",
            max_connections, MAX_CONNECTIONS
        )));
    }
    let max_timeout_ms = bounded_timeout(&flags, "max-timeout-ms", DEFAULT_MAX_TIMEOUT_MS)?;
    let request_timeout_ms =
        bounded_timeout(&flags, "request-timeout-ms", DEFAULT_REQUEST_TIMEOUT_MS)?;
    let response_timeout_ms =
        bounded_timeout(&flags, "response-timeout-ms", DEFAULT_RESPONSE_TIMEOUT_MS)?;
    let drain_timeout_ms = bounded_drain(&flags)?;
    let mut config = ServeConfig::new(bind, config_path);
    config.admin_token = admin_token;
    config.max_body_bytes = max_body_bytes;
    config.max_connections = max_connections;
    config.max_timeout_ms = max_timeout_ms;
    config.request_timeout_ms = request_timeout_ms;
    config.response_timeout_ms = response_timeout_ms;
    config.drain_timeout_ms = drain_timeout_ms;
    server::serve(config)
}

fn run_dispatch(
    client: &DistClient,
    request: DispatchRequest,
    caller: &str,
    capability: &str,
    cancel_after_ms: Option<u64>,
    node_url: Option<&str>,
    client_timeout_ms: u64,
) -> Result<()> {
    match cancel_after_ms {
        None => {
            let response = client.dispatch(&request)?;
            print_json(&response)
        }
        Some(delay_ms) => {
            let done = Arc::new(AtomicBool::new(false));
            let cancel_done = Arc::clone(&done);
            let cancel_url = node_url.map(str::to_string);
            let cancel_caller = caller.to_string();
            let cancel_capability = capability.to_string();
            let cancel_request_id = request.request_id.clone();
            let cancel_timeout = client_timeout_ms.min(500).max(100);
            let helper = thread::spawn(move || {
                let body = || {
                    // Wait until the delay elapses, polling the done flag so a
                    // fast dispatch never leaves a lingering thread.
                    let mut waited = 0u64;
                    while waited < delay_ms {
                        if cancel_done.load(Ordering::SeqCst) {
                            return;
                        }
                        let slice = (delay_ms - waited).min(10);
                        thread::sleep(Duration::from_millis(slice));
                        waited += slice;
                    }
                    loop {
                        if cancel_done.load(Ordering::SeqCst) {
                            return;
                        }
                        let url = match &cancel_url {
                            Some(url) => url.clone(),
                            None => return,
                        };
                        let cancelled = DistClient::new(&url, cancel_timeout).and_then(|client| {
                            client.cancel(&cancel_caller, &cancel_capability, &cancel_request_id)
                        });
                        match cancelled {
                            Ok(_) => return,
                            Err(error)
                                if error.code == DIST_ERR_UNKNOWN_REQUEST
                                    || error.code == crate::error::DIST_ERR_CLIENT_TIMEOUT
                                    || error.code == crate::error::DIST_ERR_CONNECTION =>
                            {
                                // The dispatch may not have registered yet, or a
                                // transient transport failure may have occurred;
                                // retry until the dispatch completes or the cancel
                                // succeeds.
                                thread::sleep(Duration::from_millis(DEFAULT_CANCEL_AFTER_RETRY_MS));
                            }
                            Err(_) => return,
                        }
                    }
                };
                body();
            });
            let outcome = client.dispatch(&request);
            done.store(true, Ordering::SeqCst);
            // Do not join the cancel helper on either outcome. The helper
            // observes `done` and exits after its in-flight request (bounded
            // by its own client timeout) or its retry sleep; the command
            // returns as soon as the dispatch itself completes.
            drop(helper);
            let response = outcome?;
            print_json(&response)
        }
    }
}

fn single_node(flags: &Flags) -> Result<String> {
    let nodes = flags.all("node");
    if nodes.len() != 1 {
        return Err(usage_error(
            "exactly one --node URL is required for this command",
        ));
    }
    Ok(nodes[0].clone())
}

fn cmd_call(args: &[String]) -> Result<()> {
    let usage = "themis-dist call";
    let flags = parse_flags(
        args,
        &[
            "node",
            "export",
            "args",
            "caller",
            "capability",
            "request-id",
            "timeout-ms",
            "cancel-after-ms",
            "client-timeout-ms",
        ],
        &[],
        usage,
    )?;
    let node = single_node(&flags)?;
    let export = required(&flags, "export", usage)?;
    if !is_export_name(&export) {
        return Err(usage_error(format!(
            "invalid --export '{}': expected [a-z][a-z0-9_.-]{{0,63}}",
            export
        )));
    }
    let call_args = parse_args(&flags)?;
    let caller = parse_caller(&flags)?;
    let capability = parse_capability(&flags)?;
    let request_id = parse_request_id(&flags)?;
    let timeout_ms = bounded_timeout(&flags, "timeout-ms", DEFAULT_CALL_TIMEOUT_MS)?;
    let client_timeout_ms =
        bounded_timeout(&flags, "client-timeout-ms", DEFAULT_CLIENT_TIMEOUT_MS)?;
    let cancel_after_ms = match flags.one("cancel-after-ms") {
        Some(_) => Some(parse_u64(&flags, "cancel-after-ms", 0)?),
        None => None,
    };
    let client = DistClient::new(&node, client_timeout_ms)?;
    let request = DispatchRequest {
        request_id,
        caller: caller.clone(),
        capability: capability.clone(),
        export,
        args: call_args,
        timeout_ms,
    };
    run_dispatch(
        &client,
        request,
        &caller,
        &capability,
        cancel_after_ms,
        Some(&node),
        client_timeout_ms,
    )
}

/// Deterministic cluster routing: the first eight bytes of
/// `SHA-256(request_id)` as a big-endian u64 modulo the number of nodes in the
/// order the `--node` options were given.
pub fn cluster_index(request_id: &str, node_count: usize) -> usize {
    if node_count == 0 {
        return 0;
    }
    let digest = themis_tir::sha256(request_id.as_bytes());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    (u64::from_be_bytes(bytes) % node_count as u64) as usize
}

fn cmd_cluster(args: &[String]) -> Result<()> {
    let usage = "themis-dist cluster";
    let flags = parse_flags(
        args,
        &[
            "node",
            "export",
            "args",
            "caller",
            "capability",
            "request-id",
            "timeout-ms",
            "cancel-after-ms",
            "client-timeout-ms",
        ],
        &[],
        usage,
    )?;
    let nodes = flags.all("node");
    if nodes.is_empty() {
        return Err(usage_error("at least one --node URL is required"));
    }
    let export = required(&flags, "export", usage)?;
    if !is_export_name(&export) {
        return Err(usage_error(format!(
            "invalid --export '{}': expected [a-z][a-z0-9_.-]{{0,63}}",
            export
        )));
    }
    let call_args = parse_args(&flags)?;
    let caller = parse_caller(&flags)?;
    let capability = parse_capability(&flags)?;
    let request_id = parse_request_id(&flags)?;
    let timeout_ms = bounded_timeout(&flags, "timeout-ms", DEFAULT_CALL_TIMEOUT_MS)?;
    let client_timeout_ms =
        bounded_timeout(&flags, "client-timeout-ms", DEFAULT_CLIENT_TIMEOUT_MS)?;
    let cancel_after_ms = match flags.one("cancel-after-ms") {
        Some(_) => Some(parse_u64(&flags, "cancel-after-ms", 0)?),
        None => None,
    };
    let index = cluster_index(&request_id, nodes.len());
    let node = nodes[index].clone();
    let client = DistClient::new(&node, client_timeout_ms)?;
    let request = DispatchRequest {
        request_id,
        caller: caller.clone(),
        capability: capability.clone(),
        export,
        args: call_args,
        timeout_ms,
    };
    run_dispatch(
        &client,
        request,
        &caller,
        &capability,
        cancel_after_ms,
        Some(&node),
        client_timeout_ms,
    )
}

fn cmd_cancel(args: &[String]) -> Result<()> {
    let usage = "themis-dist cancel";
    let flags = parse_flags(
        args,
        &[
            "node",
            "request-id",
            "caller",
            "capability",
            "client-timeout-ms",
        ],
        &[],
        usage,
    )?;
    let node = single_node(&flags)?;
    let request_id = parse_request_id(&flags)?;
    let caller = parse_caller(&flags)?;
    let capability = parse_capability(&flags)?;
    let client_timeout_ms =
        bounded_timeout(&flags, "client-timeout-ms", DEFAULT_CLIENT_TIMEOUT_MS)?;
    let client = DistClient::new(&node, client_timeout_ms)?;
    let response = client.cancel(&caller, &capability, &request_id)?;
    print_json(&response)
}

fn cmd_health(args: &[String]) -> Result<()> {
    let usage = "themis-dist health";
    let flags = parse_flags(args, &["node", "client-timeout-ms"], &[], usage)?;
    let node = single_node(&flags)?;
    let client_timeout_ms =
        bounded_timeout(&flags, "client-timeout-ms", DEFAULT_CLIENT_TIMEOUT_MS)?;
    let client = DistClient::new(&node, client_timeout_ms)?;
    let value = client.health()?;
    print_json(&value)
}

fn cmd_exports(args: &[String]) -> Result<()> {
    let usage = "themis-dist exports";
    let flags = parse_flags(args, &["node", "client-timeout-ms"], &[], usage)?;
    let node = single_node(&flags)?;
    let client_timeout_ms =
        bounded_timeout(&flags, "client-timeout-ms", DEFAULT_CLIENT_TIMEOUT_MS)?;
    let client = DistClient::new(&node, client_timeout_ms)?;
    let value = client.exports()?;
    print_json(&value)
}

fn cmd_shutdown(args: &[String]) -> Result<()> {
    let usage = "themis-dist shutdown";
    let flags = parse_flags(
        args,
        &["node", "admin-token", "client-timeout-ms"],
        &[],
        usage,
    )?;
    let node = single_node(&flags)?;
    let admin_token = flags
        .one("admin-token")
        .ok_or_else(|| usage_error(format!("--admin-token is required (usage: {})", usage)))?;
    if !is_token_form(admin_token) {
        return Err(usage_error(
            "--admin-token must be 1 to 128 printable ASCII characters without whitespace",
        ));
    }
    let client_timeout_ms =
        bounded_timeout(&flags, "client-timeout-ms", DEFAULT_CLIENT_TIMEOUT_MS)?;
    let client = DistClient::new(&node, client_timeout_ms)?;
    let value = client.shutdown(admin_token)?;
    print_json(&value)
}

fn cmd_check_config(args: &[String]) -> Result<()> {
    let usage = "themis-dist check-config";
    let flags = parse_flags(args, &["config"], &[], usage)?;
    let path = PathBuf::from(required(&flags, "config", usage)?);
    let config = NodeConfig::from_file(&path)?;
    println!(
        "configuration ok: node {} exports {} capabilities {}",
        config.node_id,
        config.exports.len(),
        config.capabilities.len()
    );
    Ok(())
}

fn run_inner(args: &[String]) -> Result<()> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print!("{}", USAGE);
        return Ok(());
    }
    match args[0].as_str() {
        "serve" => cmd_serve(&args[1..]),
        "call" => cmd_call(&args[1..]),
        "cluster" => cmd_cluster(&args[1..]),
        "cancel" => cmd_cancel(&args[1..]),
        "health" => cmd_health(&args[1..]),
        "exports" => cmd_exports(&args[1..]),
        "shutdown" => cmd_shutdown(&args[1..]),
        "check-config" => cmd_check_config(&args[1..]),
        other => Err(usage_error(format!(
            "unknown command '{}' (usage: themis-dist serve|call|cluster|cancel|health|exports|shutdown|check-config)",
            other
        ))),
    }
}

/// Run the CLI and return the process exit code.
pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}", error);
            if error.is_usage() {
                2
            } else {
                1
            }
        }
    }
}

/// Record schema version re-exported for tests.
pub const RECORD_SCHEMA_VERSION: &str = SCHEMA_VERSION;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_and_cluster_routing_are_deterministic() {
        let flags = parse_flags(
            &[
                "--node=http://127.0.0.1:1".to_string(),
                "--export=math.add".to_string(),
            ],
            &["node", "export"],
            &[],
            "test",
        )
        .unwrap();
        assert_eq!(flags.one("export"), Some("math.add"));
        assert_eq!(flags.all("node").len(), 1);
        assert_eq!(cluster_index("r1", 2), cluster_index("r1", 2));
        let indexes: Vec<usize> = (0..8)
            .map(|index| cluster_index(&format!("req-{}", index), 3))
            .collect();
        assert!(indexes.iter().all(|index| *index < 3));
        assert!(run(&["bogus".to_string()]) == 2);
        assert!(run(&["--help".to_string()]) == 0);
    }

    #[test]
    fn max_connections_flag_is_bounded() {
        let base = [
            "serve".to_string(),
            "--config".to_string(),
            "/tmp/themis-dist-flag-test.json".to_string(),
            "--bind".to_string(),
            "127.0.0.1:0".to_string(),
            "--max-connections".to_string(),
        ];
        let mut zero = base.to_vec();
        zero.push("0".to_string());
        assert_eq!(run(&zero), 2);
        let mut too_large = base.to_vec();
        too_large.push("4097".to_string());
        assert_eq!(run(&too_large), 2);
        let mut not_a_number = base.to_vec();
        not_a_number.push("many".to_string());
        assert_eq!(run(&not_a_number), 2);
    }

    #[test]
    fn response_timeout_flag_is_bounded() {
        let base = [
            "serve".to_string(),
            "--config".to_string(),
            "/tmp/themis-dist-flag-test.json".to_string(),
            "--bind".to_string(),
            "127.0.0.1:0".to_string(),
            "--response-timeout-ms".to_string(),
        ];
        let mut zero = base.to_vec();
        zero.push("0".to_string());
        assert_eq!(run(&zero), 2);
        let mut too_large = base.to_vec();
        too_large.push("3600001".to_string());
        assert_eq!(run(&too_large), 2);
    }

    #[test]
    fn args_must_be_a_json_array() {
        let flags = parse_flags(&["--args={\"a\":1}".to_string()], &["args"], &[], "test").unwrap();
        assert!(parse_args(&flags).is_err());
        let flags = parse_flags(&["--args=[1,2]".to_string()], &["args"], &[], "test").unwrap();
        assert_eq!(parse_args(&flags).unwrap().len(), 2);
    }
}

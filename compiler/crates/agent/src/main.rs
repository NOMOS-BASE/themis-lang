// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process;

use themis_agent::AgentHost;

const USAGE: &str = "usage: themis-agent --request FILE | --ndjson [--source-root DIR]\n";

fn usage_exit() -> ! {
    let _ = io::stderr().write_all(USAGE.as_bytes());
    process::exit(2);
}

fn response_ok(bytes: &[u8]) -> bool {
    themis_tir::parse_json_strict(bytes)
        .ok()
        .and_then(|value| value.get("ok").and_then(themis_tir::Value::as_bool))
        .unwrap_or(false)
}

fn read_stdin() -> Vec<u8> {
    let mut bytes = Vec::new();
    if io::stdin().read_to_end(&mut bytes).is_err() {
        usage_exit();
    }
    bytes
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut request: Option<String> = None;
    let mut ndjson = false;
    let mut source_root: Option<PathBuf> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--request" => {
                index += 1;
                if index >= args.len() || request.is_some() {
                    usage_exit();
                }
                request = Some(args[index].clone());
            }
            "--ndjson" => {
                if ndjson {
                    usage_exit();
                }
                ndjson = true;
            }
            "--source-root" => {
                index += 1;
                if index >= args.len() || source_root.is_some() {
                    usage_exit();
                }
                source_root = Some(PathBuf::from(&args[index]));
            }
            _ => usage_exit(),
        }
        index += 1;
    }
    if request.is_some() == ndjson {
        usage_exit();
    }
    if let Some(root) = &source_root {
        if !root.is_dir() {
            usage_exit();
        }
    }
    if ndjson {
        let input = read_stdin();
        let mut host = AgentHost::new();
        let mut any_error = false;
        let stdout = io::stdout();
        let mut locked = stdout.lock();
        for raw_line in input.split(|byte| *byte == b'\n') {
            let mut line = raw_line;
            if let Some((&b'\r', rest)) = line.split_last() {
                line = rest;
            }
            if line.is_empty() || line.iter().all(|byte| byte.is_ascii_whitespace()) {
                continue;
            }
            if let Some(root) = &source_root {
                host.attach_source_root(root, line);
            }
            let response = host.handle_bytes(line);
            if !response_ok(&response) {
                any_error = true;
            }
            if locked.write_all(&response).is_err() || locked.write_all(b"\n").is_err() {
                process::exit(2);
            }
        }
        if locked.flush().is_err() {
            process::exit(2);
        }
        process::exit(if any_error { 1 } else { 0 });
    }
    let request_path = request.expect("request mode checked");
    let bytes = if request_path == "-" {
        read_stdin()
    } else {
        match std::fs::read(Path::new(&request_path)) {
            Ok(bytes) => bytes,
            Err(_) => usage_exit(),
        }
    };
    let mut host = AgentHost::new();
    if let Some(root) = &source_root {
        host.attach_source_root(root, &bytes);
    }
    let response = host.handle_bytes(&bytes);
    let ok = response_ok(&response);
    let stdout = io::stdout();
    let mut locked = stdout.lock();
    if locked.write_all(&response).is_err()
        || locked.write_all(b"\n").is_err()
        || locked.flush().is_err()
    {
        process::exit(2);
    }
    process::exit(if ok { 0 } else { 1 });
}

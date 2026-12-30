// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-parse` conformance CLI for the C2 `kw-record-delimited` parser.
//!
//! Usage: `themis-parse [--json] [--check] [--canonical] [FILE|-]`.
//!
//! Input is either Themis source, or a Stage 0 task JSON from
//! `experiments/grammar-v1/tasks/` (the `golden.C2` field is parsed: a string
//! is one module named `main`; an object `{"files": {"main": ..., "lib": ...}}`
//! is a T4 multi-file task and every file is parsed in sorted key order).
//!
//! `--json` prints one line
//! `{"ok":..,"schema_version":..,"diagnostics":[..],"symbols":[..]}`.
//! `--check` makes the exit code 0 when every module parsed and 1 otherwise;
//! without `--check` the exit code is 0 for any completed parse.
//!
//! `--canonical` prints the canonical C2 text of every parsed module
//! (canonical-format.md v0.0.23) instead of the `ok`/`error` line: one
//! module output is the canonical text verbatim, a multi-file task prints each
//! file's canonical text in sorted file order. With `--json` the same result
//! is added as the `canonical` field (a JSON string for one module, or
//! `{"files":{"lib":..,"main":..}}` for a multi-file task; null when the
//! parse failed).

use std::env;
use std::fs;
use std::io::{self, Read};
use std::process::exit;

use themis_parser::json::stringify as stringify_json;
use themis_parser::{
    canonical_text, parse_json, parse_module, symbols_to_json, Json, ParseResult,
    DIAGNOSTIC_SCHEMA_VERSION,
};

const HELP: &str = "usage: themis-parse [--json] [--check] [--canonical] [FILE|-]";

fn main() {
    let mut json_mode = false;
    let mut check = false;
    let mut canonical = false;
    let mut path: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json_mode = true,
            "--check" => check = true,
            "--canonical" => canonical = true,
            "-h" | "--help" => {
                println!("{}", HELP);
                return;
            }
            a if a.starts_with("--") => {
                eprintln!("themis-parse: unknown option {}", a);
                eprintln!("{}", HELP);
                exit(2);
            }
            a => {
                if path.is_some() {
                    eprintln!("themis-parse: at most one input path is accepted");
                    exit(2);
                }
                path = Some(a.to_string());
            }
        }
    }

    let raw = match read_input(path.as_deref()) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("themis-parse: {}", message);
            exit(2);
        }
    };

    let results = parse_input(&raw);
    let ok = results.iter().all(|(_, result)| result.ok);

    if json_mode {
        println!("{}", json_output(ok, &results, canonical));
    } else {
        for (file, result) in &results {
            for diagnostic in &result.diagnostics {
                eprintln!("{}: {}", file, diagnostic.rendered);
            }
        }
        if canonical {
            for (_, result) in &results {
                if let Some(module) = &result.module {
                    print!("{}", canonical_text(module));
                }
            }
        } else {
            eprintln!("{}", if ok { "ok" } else { "error" });
        }
    }

    if check && !ok {
        exit(1);
    }
}

fn read_input(path: Option<&str>) -> Result<Vec<u8>, String> {
    match path {
        Some(p) if p != "-" => fs::read(p).map_err(|error| format!("cannot read {}: {}", p, error)),
        _ => {
            let mut bytes = Vec::new();
            io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|error| format!("cannot read stdin: {}", error))?;
            Ok(bytes)
        }
    }
}

fn parse_input(raw: &[u8]) -> Vec<(String, ParseResult)> {
    let starts_with_brace = raw
        .iter()
        .find(|byte| !byte.is_ascii_whitespace())
        .map(|byte| *byte == b'{')
        .unwrap_or(false);
    if starts_with_brace {
        if let Ok(text) = std::str::from_utf8(raw) {
            if let Ok(json) = parse_json(text) {
                if let Some(c2) = json.get("golden").and_then(|golden| golden.get("C2")) {
                    return parse_c2(c2);
                }
            }
        }
    }
    vec![("main".to_string(), parse_module(raw, "main"))]
}

fn parse_c2(c2: &Json) -> Vec<(String, ParseResult)> {
    match c2 {
        Json::Str(source) => vec![("main".to_string(), parse_module(source.as_bytes(), "main"))],
        Json::Obj(_) => {
            let mut files: Vec<(String, String)> =
                match c2.get("files").and_then(|files| files.as_obj()) {
                    Some(entries) => entries
                        .iter()
                        .filter_map(|(name, value)| {
                            value.as_str().map(|text| (name.clone(), text.to_string()))
                        })
                        .collect(),
                    None => Vec::new(),
                };
            files.sort_by(|a, b| a.0.cmp(&b.0));
            files
                .into_iter()
                .map(|(name, source)| {
                    let result = parse_module(source.as_bytes(), &name);
                    (name, result)
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn json_output(ok: bool, results: &[(String, ParseResult)], canonical: bool) -> String {
    let mut out = String::from("{\"ok\":");
    out.push_str(if ok { "true" } else { "false" });
    out.push_str(",\"schema_version\":");
    out.push_str(&stringify_json(&Json::Str(
        DIAGNOSTIC_SCHEMA_VERSION.to_string(),
    )));
    out.push_str(",\"diagnostics\":[");
    let mut first = true;
    for (_, result) in results {
        for diagnostic in &result.diagnostics {
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str(&diagnostic.to_json());
        }
    }
    out.push_str("],\"symbols\":[");
    let mut first_symbol = true;
    for (_, result) in results {
        for symbol in &result.symbols {
            if !first_symbol {
                out.push(',');
            }
            first_symbol = false;
            let rendered = symbols_to_json(std::slice::from_ref(symbol));
            let inner = rendered
                .strip_prefix('[')
                .and_then(|text| text.strip_suffix(']'))
                .unwrap_or("");
            out.push_str(inner);
        }
    }
    out.push_str("]");
    if canonical {
        out.push_str(",\"canonical\":");
        if ok && !results.is_empty() {
            if results.len() == 1 {
                let module = results[0].1.module.as_ref().expect("ok result has module");
                let text = canonical_text(module);
                out.push_str(&stringify_json(&Json::Str(text)));
            } else {
                out.push_str("{\"files\":{");
                for (index, (file, result)) in results.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    let module = result.module.as_ref().expect("ok result has module");
                    let text = canonical_text(module);
                    out.push_str(&stringify_json(&Json::Str(file.clone())));
                    out.push(':');
                    out.push_str(&stringify_json(&Json::Str(text)));
                }
                out.push_str("}}");
            }
        } else {
            out.push_str("null");
        }
    }
    out.push('}');
    out
}

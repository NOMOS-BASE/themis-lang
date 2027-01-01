// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-interface`: extract, hash and verify `themis.module_interface.v1`
//! records (stage 2a prototype).
//!
//! ```text
//! themis-interface extract <source.themis> [--provider <record.json>]... [--emit-record <file>]
//! themis-interface hash <source.themis> [--provider <record.json>]...
//! themis-interface workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--out-dir <dir>]
//! themis-interface verify <record.json>
//! ```
//!
//! Extraction reads only the exported surface of the module (signatures,
//! exported type definitions, exported constants and capabilities and the
//! sorted import list). Private declarations and bodies never enter the
//! interface hash.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use themis_modules::interface::{
    extract_module_interface, verify_interface_json, InterfaceHash, ModuleInterface,
};
use themis_parser::{parse_module, rendered_text, Diagnostic};

const USAGE: &str = "usage: themis-interface extract <source.themis> [--provider <record.json>]... [--emit-record <file>]\n       themis-interface hash <source.themis> [--provider <record.json>]...\n       themis-interface workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--out-dir <dir>]\n       themis-interface verify <record.json>";

fn usage() -> i32 {
    eprintln!("{}", USAGE);
    2
}

fn main() {
    std::process::exit(run());
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn print_diagnostics(diagnostics: &[Diagnostic]) {
    for diagnostic in diagnostics {
        eprintln!("{}: {}", diagnostic.span.file, diagnostic.rendered);
    }
    let items: Vec<String> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.to_json())
        .collect();
    println!(
        "{{\"ok\":false,\"diagnostics\":[{}]}}",
        items.join(",")
    );
}

fn fail_io(message: &str) -> i32 {
    eprintln!("themis-interface: {}", message);
    let body = format!(
        "{{\"ok\":false,\"error\":{}}}",
        json_string(message)
    );
    println!("{}", body);
    1
}

fn read_source(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {}: {}", path.display(), error))
}

fn load_providers(paths: &[PathBuf]) -> Result<BTreeMap<String, InterfaceHash>, Vec<Diagnostic>> {
    let mut providers: BTreeMap<String, InterfaceHash> = BTreeMap::new();
    for path in paths {
        let display = path.to_string_lossy().replace('\\', "/");
        let text = match read_source(path) {
            Ok(text) => text,
            Err(message) => {
                return Err(vec![Diagnostic {
                    schema_version: themis_parser::DIAGNOSTIC_SCHEMA_VERSION.to_string(),
                    code: "MOD-ERR-IO".to_string(),
                    severity: "error".to_string(),
                    category: "module".to_string(),
                    span: themis_modules::file_span(&display),
                    subject: None,
                    expected: vec!["a readable provider interface record".to_string()],
                    actual: message,
                    constraints: vec![
                        "provider interface records are read from --provider files".to_string(),
                    ],
                    related: Vec::new(),
                    remediation: None,
                    rendered: rendered_text(
                        "MOD-ERR-IO",
                        &themis_modules::file_span(&display),
                        &["a readable provider interface record".to_string()],
                        "unreadable provider record",
                    ),
                }]);
            }
        };
        match verify_interface_json(&text, &display) {
            Ok(verified) => {
                providers.insert(verified.module_id, verified.hash);
            }
            Err(diags) => return Err(diags),
        }
    }
    Ok(providers)
}

fn parse_source_module(path: &Path) -> Result<themis_parser::Module, Vec<Diagnostic>> {
    let display = path.to_string_lossy().replace('\\', "/");
    let source = match read_source(path) {
        Ok(source) => source,
        Err(message) => {
            let span = themis_modules::file_span(&display);
            return Err(vec![Diagnostic {
                schema_version: themis_parser::DIAGNOSTIC_SCHEMA_VERSION.to_string(),
                code: "MOD-ERR-IO".to_string(),
                severity: "error".to_string(),
                category: "module".to_string(),
                span: span.clone(),
                subject: None,
                expected: vec!["a readable UTF-8 Themis source file".to_string()],
                actual: message,
                constraints: vec!["the interface tool reads the given source file".to_string()],
                related: Vec::new(),
                remediation: None,
                rendered: rendered_text(
                    "MOD-ERR-IO",
                    &span,
                    &["a readable UTF-8 Themis source file".to_string()],
                    "unreadable source",
                ),
            }]);
        }
    };
    let parsed = parse_module(source.as_bytes(), &display);
    if parsed.ok && parsed.diagnostics.is_empty() {
        return parsed.module.ok_or_else(|| Vec::new());
    }
    Err(parsed.diagnostics)
}

fn canonical(value: &themis_tir::Value) -> String {
    themis_tir::canonical_json(value)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default()
}

fn find_provider_flags(args: &[String]) -> (Vec<PathBuf>, Vec<String>) {
    let mut providers = Vec::new();
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--provider" {
            if let Some(value) = args.get(index + 1) {
                providers.push(PathBuf::from(value));
                index += 2;
                continue;
            }
        }
        rest.push(args[index].clone());
        index += 1;
    }
    (providers, rest)
}

fn run_extract_or_hash(args: &[String], hash_only: bool) -> i32 {
    let (provider_paths, rest) = find_provider_flags(args);
    let mut source: Option<PathBuf> = None;
    let mut emit_record: Option<PathBuf> = None;
    let mut index = 0;
    while index < rest.len() {
        match rest[index].as_str() {
            "--emit-record" => {
                let Some(value) = rest.get(index + 1) else {
                    return usage();
                };
                emit_record = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with('-') => {
                eprintln!("themis-interface: unknown option {}", other);
                return usage();
            }
            other => {
                if source.is_some() {
                    eprintln!("themis-interface: exactly one source path is allowed");
                    return 2;
                }
                source = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let Some(source) = source else {
        return usage();
    };
    if hash_only && emit_record.is_some() {
        eprintln!("themis-interface: --emit-record is only valid with `extract`");
        return 2;
    }
    let providers = match load_providers(&provider_paths) {
        Ok(providers) => providers,
        Err(diags) => {
            print_diagnostics(&diags);
            return 1;
        }
    };
    let module = match parse_source_module(&source) {
        Ok(module) => module,
        Err(diags) => {
            print_diagnostics(&diags);
            return 1;
        }
    };
    match extract_module_interface(&module, &providers) {
        Ok(interface) => {
            if hash_only {
                println!("{}", canonical(&interface.hash.to_value()));
            } else {
                if let Some(path) = emit_record {
                    let mut text = interface.record_json.clone();
                    text.push('\n');
                    if let Err(error) = fs::write(&path, text) {
                        return fail_io(&format!("cannot write {}: {}", path.display(), error));
                    }
                }
                println!("{}", interface.record_json);
            }
            0
        }
        Err(diags) => {
            print_diagnostics(&diags);
            1
        }
    }
}

fn run_workspace(args: &[String]) -> i32 {
    let mut input: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--entry" => {
                let Some(value) = args.get(index + 1) else {
                    return usage();
                };
                entry = Some(value.clone());
                index += 2;
            }
            "--out-dir" => {
                let Some(value) = args.get(index + 1) else {
                    return usage();
                };
                out_dir = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with('-') => {
                eprintln!("themis-interface: unknown option {}", other);
                return usage();
            }
            other => {
                if input.is_some() {
                    eprintln!("themis-interface: exactly one workspace path is allowed");
                    return 2;
                }
                input = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let Some(input) = input else {
        return usage();
    };
    let interfaces: BTreeMap<String, ModuleInterface> =
        match themis_modules::extract_workspace_interfaces(&input, entry.as_deref()) {
            Ok(interfaces) => interfaces,
            Err(diags) => {
                print_diagnostics(&diags);
                return 1;
            }
        };
    if let Some(dir) = &out_dir {
        if let Err(error) = fs::create_dir_all(dir) {
            return fail_io(&format!("cannot create {}: {}", dir.display(), error));
        }
        for (module_id, interface) in &interfaces {
            let path = dir.join(format!("{}.interface.json", module_id));
            let mut text = interface.record_json.clone();
            text.push('\n');
            if let Err(error) = fs::write(&path, text) {
                return fail_io(&format!("cannot write {}: {}", path.display(), error));
            }
        }
    }
    let modules: Vec<themis_tir::Value> = interfaces
        .iter()
        .map(|(module_id, interface)| {
            let mut map = std::collections::BTreeMap::new();
            map.insert(
                "module_id".to_string(),
                themis_tir::Value::String(module_id.clone()),
            );
            map.insert(
                "interface_hash".to_string(),
                interface.hash.to_value(),
            );
            themis_tir::Value::Object(map)
        })
        .collect();
    let mut summary = std::collections::BTreeMap::new();
    summary.insert(
        "ok".to_string(),
        themis_tir::Value::Bool(true),
    );
    summary.insert(
        "modules".to_string(),
        themis_tir::Value::Array(modules),
    );
    println!("{}", canonical(&themis_tir::Value::Object(summary)));
    0
}

fn run_verify(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    for arg in args {
        if arg.starts_with('-') {
            eprintln!("themis-interface: unknown option {}", arg);
            return usage();
        }
        if path.is_some() {
            eprintln!("themis-interface: exactly one record path is allowed");
            return 2;
        }
        path = Some(PathBuf::from(arg));
    }
    let Some(path) = path else {
        return usage();
    };
    let display = path.to_string_lossy().replace('\\', "/");
    let text = match read_source(&path) {
        Ok(text) => text,
        Err(message) => return fail_io(&message),
    };
    match verify_interface_json(&text, &display) {
        Ok(verified) => {
            let mut map = std::collections::BTreeMap::new();
            map.insert("ok".to_string(), themis_tir::Value::Bool(true));
            map.insert(
                "module_id".to_string(),
                themis_tir::Value::String(verified.module_id),
            );
            map.insert(
                "interface_hash".to_string(),
                verified.hash.to_value(),
            );
            println!("{}", canonical(&themis_tir::Value::Object(map)));
            0
        }
        Err(diags) => {
            print_diagnostics(&diags);
            1
        }
    }
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return usage();
    }
    match args[0].as_str() {
        "-h" | "--help" => {
            println!("{}", USAGE);
            0
        }
        "extract" => run_extract_or_hash(&args[1..], false),
        "hash" => run_extract_or_hash(&args[1..], true),
        "workspace" => run_workspace(&args[1..]),
        "verify" => run_verify(&args[1..]),
        other => {
            eprintln!("themis-interface: unknown command {}", other);
            usage()
        }
    }
}

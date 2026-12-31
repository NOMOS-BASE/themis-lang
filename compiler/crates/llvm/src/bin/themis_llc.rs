#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io::{Read, Write};

use themis_llvm::LowerError;
use themis_tir::Value;

const USAGE: &str = "usage: themis-llc [--meta] [--host-bindings <FILE>] [FILE|-]";

fn usage_error() -> i32 {
    eprintln!("{}", USAGE);
    2
}

fn main() {
    std::process::exit(run());
}

fn lower_input(
    bytes: &[u8],
    host_bindings: Option<&str>,
) -> Result<themis_llvm::Lowered, LowerError> {
    let Some(path) = host_bindings else {
        return themis_llvm::lower_tir_bytes(bytes);
    };
    let document = themis_tir::parse_json_strict(bytes).map_err(|error| LowerError {
        code: "LLVM-E-INPUT".to_string(),
        message: error.to_string(),
    })?;
    let bindings = themis_llvm::host_bindings::load_host_bindings(std::path::Path::new(path))?;
    let options = themis_llvm::Options {
        host_bindings: bindings,
        ..themis_llvm::Options::default()
    };
    themis_llvm::lower_document_with(&document, &options)
}

fn run() -> i32 {
    let mut meta = false;
    let mut file: Option<String> = None;
    let mut host_bindings: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--meta" {
            if meta {
                return usage_error();
            }
            meta = true;
        } else if arg == "--host-bindings" {
            if host_bindings.is_some() {
                return usage_error();
            }
            match args.next() {
                Some(value) => host_bindings = Some(value),
                None => return usage_error(),
            }
        } else if arg == "-" {
            if file.is_some() {
                return usage_error();
            }
            file = Some(arg);
        } else if arg.starts_with('-') {
            return usage_error();
        } else {
            if file.is_some() {
                return usage_error();
            }
            file = Some(arg);
        }
    }

    let bytes = match file.as_deref() {
        None | Some("-") => {
            let mut buffer = Vec::new();
            if let Err(error) = std::io::stdin().read_to_end(&mut buffer) {
                let err = LowerError {
                    code: "LLVM-E-INPUT".to_string(),
                    message: error.to_string(),
                };
                eprintln!("themis-llc: {}", err);
                return 1;
            }
            buffer
        }
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                let err = LowerError {
                    code: "LLVM-E-INPUT".to_string(),
                    message: format!("cannot read {}: {}", path, error),
                };
                eprintln!("themis-llc: {}", err);
                return 1;
            }
        },
    };

    let lowered = match lower_input(&bytes, host_bindings.as_deref()) {
        Ok(lowered) => lowered,
        Err(error) => {
            eprintln!("themis-llc: {}", error);
            return 1;
        }
    };

    if meta {
        match meta_output(&lowered) {
            Ok(output) => {
                if let Err(error) = write_stdout(&output) {
                    eprintln!("themis-llc: LLVM-E-INPUT: {}", error);
                    return 1;
                }
            }
            Err(error) => {
                eprintln!("themis-llc: {}", error);
                return 1;
            }
        }
    } else if let Err(error) = write_stdout(&lowered.ir) {
        eprintln!("themis-llc: LLVM-E-INPUT: {}", error);
        return 1;
    }
    0
}

fn meta_output(lowered: &themis_llvm::Lowered) -> Result<String, LowerError> {
    let span_value =
        themis_tir::parse_json_strict(lowered.span_table.as_bytes()).map_err(|e| LowerError {
            code: "LLVM-E-INPUT".to_string(),
            message: e.to_string(),
        })?;
    let meta_value =
        themis_tir::parse_json_strict(lowered.module_meta.as_bytes()).map_err(|e| LowerError {
            code: "LLVM-E-INPUT".to_string(),
            message: e.to_string(),
        })?;
    let transform_value = themis_tir::parse_json_strict(lowered.transform_record.as_bytes())
        .map_err(|e| LowerError {
            code: "LLVM-E-INPUT".to_string(),
            message: e.to_string(),
        })?;
    let mut object = BTreeMap::new();
    object.insert("span_table".to_string(), span_value);
    object.insert(
        "span_table_sha256".to_string(),
        Value::String(lowered.span_table_sha256.clone()),
    );
    object.insert("module_meta".to_string(), meta_value);
    object.insert("transform_record".to_string(), transform_value);
    let bytes = themis_tir::canonical_json(&Value::Object(object)).map_err(|e| LowerError {
        code: "LLVM-E-INPUT".to_string(),
        message: e.to_string(),
    })?;
    let mut text = String::from_utf8(bytes).map_err(|_| LowerError {
        code: "LLVM-E-INPUT".to_string(),
        message: "canonical JSON is not UTF-8".to_string(),
    })?;
    text.push('\n');
    Ok(text)
}

fn write_stdout(text: &str) -> std::io::Result<()> {
    let stdout = std::io::stdout();
    let mut handle = stdout.lock();
    handle.write_all(text.as_bytes())?;
    handle.flush()
}

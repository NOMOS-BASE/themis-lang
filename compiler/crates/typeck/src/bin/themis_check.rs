// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-check [--json] [--check] [FILE|-]`.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::process::exit;

use themis_typeck::{check_source, document_json};

const HELP: &str = "usage: themis-check [--json] [--check] [FILE|-]";

fn main() {
    let mut json_mode = false;
    let mut check = false;
    let mut path: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json_mode = true,
            "--check" => check = true,
            "-h" | "--help" => {
                println!("{}", HELP);
                return;
            }
            a if a.starts_with('-') && a != "-" => {
                eprintln!("themis-check: unknown option {}", a);
                eprintln!("{}", HELP);
                exit(2);
            }
            a => {
                if path.is_some() {
                    eprintln!("themis-check: at most one input path is accepted");
                    eprintln!("{}", HELP);
                    exit(2);
                }
                path = Some(a.to_string());
            }
        }
    }

    let (file_name, source) = match read_input(path.as_deref()) {
        Ok(input) => input,
        Err(message) => {
            eprintln!("themis-check: {}", message);
            exit(2);
        }
    };

    let result = check_source(&file_name, &source);

    if json_mode {
        println!("{}", document_json(&result));
    } else {
        for diagnostic in &result.diagnostics {
            eprintln!("{}: {}", diagnostic.span.file, diagnostic.rendered);
        }
        eprintln!("{}", if result.ok { "ok" } else { "error" });
    }

    if check && !result.ok {
        exit(1);
    }
}

fn read_input(path: Option<&str>) -> Result<(String, String), String> {
    let (file_name, bytes) = match path {
        Some(p) if p != "-" => {
            let bytes = fs::read(p).map_err(|error| format!("cannot read {}: {}", p, error))?;
            (p.to_string(), bytes)
        }
        _ => {
            let mut bytes = Vec::new();
            io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|error| format!("cannot read stdin: {}", error))?;
            ("<stdin>".to_string(), bytes)
        }
    };
    let source = String::from_utf8(bytes)
        .map_err(|error| format!("{} is not valid UTF-8: {}", file_name, error))?;
    Ok((file_name, source))
}

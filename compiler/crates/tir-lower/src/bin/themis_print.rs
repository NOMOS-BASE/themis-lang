// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-print [FILE|-]`.

use std::env;
use std::fs;
use std::io::{self, Read};

use themis_tir::{parse_json_strict, validate_document};
use themis_tir_lower::tir_to_ans;

const HELP: &str = "usage: themis-print [FILE|-]";

fn main() {
    std::process::exit(run());
}

fn usage_error(message: &str) -> i32 {
    eprintln!("themis-print: {}", message);
    eprintln!("{}", HELP);
    2
}

fn read_input(path: &str) -> Result<Vec<u8>, String> {
    if path != "-" {
        fs::read(path).map_err(|error| format!("cannot read {}: {}", path, error))
    } else {
        let mut bytes = Vec::new();
        io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|error| format!("cannot read stdin: {}", error))?;
        Ok(bytes)
    }
}

fn run() -> i32 {
    let mut paths: Vec<String> = Vec::new();
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{}", HELP);
                return 0;
            }
            a if a.starts_with('-') && a != "-" => {
                return usage_error(&format!("unknown option {}", a));
            }
            a => paths.push(a.to_string()),
        }
    }
    if paths.len() != 1 {
        return usage_error("exactly one input path is required");
    }
    let bytes = match read_input(&paths[0]) {
        Ok(bytes) => bytes,
        Err(message) => return usage_error(&message),
    };
    let document = match parse_json_strict(&bytes) {
        Ok(document) => document,
        Err(error) => {
            eprintln!("themis-print: {}", error);
            return 1;
        }
    };
    let errors = validate_document(&document);
    if let Some(first) = errors.first() {
        eprintln!(
            "themis-print: invalid TIR document: {} {}: {}",
            first.code.as_str(),
            first.path,
            first.message
        );
        return 1;
    }
    match tir_to_ans(&document) {
        Ok(text) => {
            print!("{}", text);
            0
        }
        Err(message) => {
            eprintln!("themis-print: {}", message);
            1
        }
    }
}

// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::io::{self, BufReader, BufWriter};
use std::process::ExitCode;

const USAGE: &str =
    "Usage: themis-lsp [--version | --help]\n\nRuns the Themis language server over stdio.\n";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 && args[0] == "--version" {
        print!("themis-lsp 0.0.1\n");
        return ExitCode::SUCCESS;
    }
    if args.len() == 1 && args[0] == "--help" {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if !args.is_empty() {
        eprintln!("themis-lsp: unexpected argument: {}", args[0]);
        return ExitCode::from(2);
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let rc = themis_lsp::serve(
        BufReader::new(stdin.lock()),
        BufWriter::new(stdout.lock()),
        stderr.lock(),
    );
    ExitCode::from(rc as u8)
}

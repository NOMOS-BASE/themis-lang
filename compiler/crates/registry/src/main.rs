// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = themis_registry::cli::run(&args);
    std::process::exit(code);
}

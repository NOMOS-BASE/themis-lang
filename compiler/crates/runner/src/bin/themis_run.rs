// SPDX-License-Identifier: Apache-2.0

//! `themis-run [OPTIONS] [--] <program> [args...]` - runtime resource wrapper.

use std::ffi::OsString;

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    std::process::exit(themis_runner::run::run(args));
}

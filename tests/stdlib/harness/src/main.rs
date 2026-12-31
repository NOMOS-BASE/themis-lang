// Skeleton QA harness for tests/stdlib.
//
// The fixture execution design card replaces this stub with the module
// loading and rich-typed fixture driver. Until then the harness only links
// the repository runtime, TIR, bytecode and VM crates and answers
// --self-check.

use std::env;
use std::process;

// Keep the path dependencies referenced while the driver is still a stub.
use themis_bytecode as _;
use themis_runtime as _;
use themis_tir as _;
use themis_vm as _;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() == 1 && args[0] == "--self-check" {
        println!("stdlib-qa-harness self-check ok");
        return;
    }
    eprintln!("usage: stdlib-qa-harness --self-check");
    process::exit(2);
}

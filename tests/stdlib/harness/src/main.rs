#![forbid(unsafe_code)]

use std::env;
use std::process;

use stdlib_qa_harness::{modes, USAGE};

fn main() {
    process::exit(run());
}

fn run() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("{}", USAGE);
        return 2;
    }
    match args[0].as_str() {
        "--self-check" => {
            if args.len() != 1 {
                eprintln!("stdlib-qa-harness: --self-check takes no arguments");
                eprintln!("{}", USAGE);
                return 2;
            }
            println!("stdlib-qa-harness self-check ok");
            0
        }
        "self-check" => modes::run_self_check(&args[1..]),
        "meta" => modes::run_meta(&args[1..]),
        "load01" => modes::run_load01(&args[1..]),
        "call" => modes::run_call(&args[1..]),
        "check" => modes::run_check(&args[1..]),
        "load" => modes::run_load(&args[1..]),
        "load05" => modes::run_load05(&args[1..]),
        other => {
            eprintln!("stdlib-qa-harness: unknown mode `{}`", other);
            eprintln!("{}", USAGE);
            2
        }
    }
}

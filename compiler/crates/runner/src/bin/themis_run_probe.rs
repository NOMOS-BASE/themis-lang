// SPDX-License-Identifier: Apache-2.0

//! Small deterministic probe program used by `themis-run` tests and the
//! `tests/runtime-resources` suite. It is a test fixture, not a Themis
//! application; it lets the wrapper's environment contract, argument
//! pass-through, exit-status mapping and watchdog be exercised without
//! building an application or touching the native host runtime.

use std::io::{Read, Write};
use std::time::{Duration, Instant};

fn arg(args: &[String], index: usize, fallback: &str) -> String {
    args.get(index)
        .cloned()
        .unwrap_or_else(|| fallback.to_string())
}

fn parse_ms(args: &[String], index: usize, fallback: u64) -> u64 {
    arg(args, index, &fallback.to_string())
        .parse::<u64>()
        .unwrap_or(fallback)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().cloned().unwrap_or_else(|| "env".to_string());
    match mode.as_str() {
        "env" => {
            let mut vars: Vec<(String, String)> = std::env::vars()
                .filter(|(key, _)| key.starts_with("THEMIS_RESOURCE_"))
                .collect();
            vars.sort();
            for (key, value) in vars {
                println!("{}={}", key, value);
            }
            for value in args.iter().skip(1) {
                println!("ARG={}", value);
            }
        }
        "args" => {
            for value in args.iter().skip(1) {
                println!("{}", value);
            }
        }
        "exit" => {
            let code = parse_ms(&args, 1, 0) & 0xFF;
            std::process::exit(code as i32);
        }
        "sleep" => {
            let millis = parse_ms(&args, 1, 100);
            std::thread::sleep(Duration::from_millis(millis));
        }
        "alloc-mb" => {
            let mib = parse_ms(&args, 1, 16);
            let hold_ms = parse_ms(&args, 2, 5000);
            let bytes = (mib as usize).saturating_mul(1024 * 1024);
            // Touch every page so the resident footprint reflects the request.
            let mut block = vec![1u8; bytes];
            let mut checksum: u64 = 0;
            for index in (0..bytes).step_by(4096) {
                block[index] = block[index].wrapping_add(1);
                checksum = checksum.wrapping_add(block[index] as u64);
            }
            std::thread::sleep(Duration::from_millis(hold_ms));
            std::hint::black_box(checksum);
        }
        "busy-ms" => {
            let millis = parse_ms(&args, 1, 1000);
            let deadline = Instant::now() + Duration::from_millis(millis);
            let mut spins: u64 = 0;
            while Instant::now() < deadline {
                spins = spins.wrapping_add(1);
            }
            std::hint::black_box(spins);
        }
        "abort" => {
            std::process::abort();
        }
        "stdin" => {
            let mut data = Vec::new();
            let _ = std::io::stdin().read_to_end(&mut data);
            let _ = std::io::stdout().write_all(&data);
        }
        "hello" => {
            println!("hello");
        }
        "oom-fail-fast" => {
            eprintln!(
                "themis-runtime: RES-E-MEMORY-QUOTA: simulated implicit allocation fail-fast (limit reached)"
            );
            std::process::exit(70);
        }
        "cpu-fail-fast" => {
            eprintln!(
                "themis-runtime: RES-E-CPU-BUDGET: simulated CPU budget fail-fast (budget reached)"
            );
            std::process::exit(71);
        }
        "task-fail-fast" => {
            std::process::exit(72);
        }
        "env-value" => {
            let name = arg(&args, 1, "");
            match std::env::var(&name) {
                Ok(value) => println!("{}={}", name, value),
                Err(_) => println!("{}=<unset>", name),
            }
        }
        "print-arg" => {
            println!("{}", arg(&args, 1, ""));
        }
        other => {
            eprintln!("themis-run-probe: unknown mode `{}`", other);
            std::process::exit(2);
        }
    }
}

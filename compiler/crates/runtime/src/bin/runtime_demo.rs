//! Deterministic runtime-evolution fixture demo binary.

use std::env;
use std::process::exit;

use themis_runtime::load_fixtures::{run_all, run_fixture, FIXTURE_IDS};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let outcomes = match args.as_slice() {
        [] => run_all(),
        [flag, ..] if flag == "--all" && args.len() == 1 => run_all(),
        [flag, ..] if flag == "--list" && args.len() == 1 => {
            for id in FIXTURE_IDS {
                println!("{}", id);
            }
            exit(0);
        }
        [flag, id] if flag == "--fixture" => match run_fixture(id) {
            Ok(outcome) => vec![outcome],
            Err(error) => {
                eprintln!("{}", error);
                exit(2);
            }
        },
        _ => {
            eprintln!(
                "usage: themis-runtime-demo [--all | --list | --fixture <ID>] (IDs: {})",
                FIXTURE_IDS.join(", ")
            );
            exit(2);
        }
    };
    let all_passed = outcomes.iter().all(|outcome| outcome.passed);
    for outcome in &outcomes {
        println!("{}", outcome.to_json());
    }
    exit(if all_passed { 0 } else { 1 });
}

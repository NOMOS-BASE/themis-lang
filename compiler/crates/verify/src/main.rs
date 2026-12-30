#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::Path;

use themis_verify::{compare_bytes, DifferentialRecord};

const POSITIVE: [&str; 44] = [
    "TIR-01.json",
    "TIR-02.json",
    "TIR-03.json",
    "TIR-04.json",
    "TIR-05.json",
    "TIR-06.json",
    "TIR-07.json",
    "TIR-08.json",
    "TIR-09.json",
    "TIR-10.json",
    "TIR-11.json",
    "TIR-12.json",
    "TIR-13.json",
    "TIR-14.json",
    "TIR-15.json",
    "TIR-16.json",
    "TIR-17.json",
    "TIR-18.json",
    "TIR-19.json",
    "TIR-20.json",
    "TIR-21.json",
    "TIR-22.json",
    "TIR-23.json",
    "TIR-24.json",
    "TIR-25.json",
    "TIR-26.json",
    "TIR-27.json",
    "TIR-28.json",
    "TIR-29.json",
    "TIR-30.json",
    "TIR-31.json",
    "TIR-32.json",
    "TIR-33.json",
    "TIR-34.json",
    "TIR-35.json",
    "TIR-36.json",
    "TIR-37.json",
    "TIR-38.json",
    "TIR-39.json",
    "TIR-40.json",
    "TIR-41.json",
    "TIR-42.json",
    "TIR-43.json",
    "TIR-44.json",
];

const NEGATIVE: [(&str, &str); 28] = [
    ("TIR-N01.json", "TIR-21"),
    ("TIR-N02.json", "TIR-18"),
    ("TIR-N03.json", "TIR-20"),
    ("TIR-N04.json", "TIR-21"),
    ("TIR-N05.json", "TIR-21"),
    ("TIR-N06.json", "TIR-22"),
    ("TIR-N07.json", "TIR-21"),
    ("TIR-N08.json", "TIR-21"),
    ("TIR-N09.json", "TIR-21"),
    ("TIR-N10.json", "TIR-22"),
    ("TIR-N11.json", "TIR-18"),
    ("TIR-N12.json", "TIR-22"),
    ("TIR-N13.json", "TIR-22"),
    ("TIR-N14.json", "TIR-22"),
    ("TIR-N15.json", "TIR-22"),
    ("TIR-N16.json", "TIR-21"),
    ("TIR-N17.json", "TIR-21"),
    ("TIR-N18.json", "TIR-22"),
    ("TIR-N19.json", "TIR-22"),
    ("TIR-N20.json", "TIR-22"),
    ("TIR-N21.json", "TIR-21"),
    ("TIR-N22.json", "TIR-21"),
    ("TIR-N23.json", "TIR-21"),
    ("TIR-N24.json", "TIR-21"),
    ("TIR-N25.json", "TIR-21"),
    ("TIR-N26.json", "TIR-21"),
    ("TIR-N27.json", "TIR-21"),
    ("TIR-N28.json", "TIR-21"),
];

fn main() {
    std::process::exit(run());
}

fn check_record<'a>(records: &'a [(String, DifferentialRecord)], failures: &mut Vec<String>) {
    for (name, record) in records {
        for (id, status) in &record.obligations {
            if status == "absent" {
                failures.push(format!("{}: obligation {} reported absent", name, id));
            }
        }
    }
    for expected in POSITIVE {
        match records.iter().find(|(name, _)| name == expected) {
            None => failures.push(format!("missing required fixture {}", expected)),
            Some((_, record)) => {
                if record.compiler != "pass" {
                    failures.push(format!(
                        "{}: compiler {} expected pass",
                        expected, record.compiler
                    ));
                }
                if record.verifier != "pass" {
                    failures.push(format!(
                        "{}: verifier {} expected pass",
                        expected, record.verifier
                    ));
                }
                if !record.agree {
                    failures.push(format!("{}: compiler and verifier disagree", expected));
                }
            }
        }
    }
    for (name, code) in NEGATIVE {
        let expected = format!("fail({})", code);
        match records.iter().find(|(candidate, _)| candidate == name) {
            None => failures.push(format!("missing required fixture {}", name)),
            Some((_, record)) => {
                if record.compiler != expected {
                    failures.push(format!(
                        "{}: compiler {} expected {}",
                        name, record.compiler, expected
                    ));
                }
                if record.verifier != expected {
                    failures.push(format!(
                        "{}: verifier {} expected {}",
                        name, record.verifier, expected
                    ));
                }
                if !record.agree {
                    failures.push(format!("{}: compiler and verifier disagree", name));
                }
            }
        }
    }
}

fn run() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 1 {
        eprintln!("usage: tir-verify <fixtures-dir>");
        return 2;
    }
    let dir = Path::new(&args[0]);
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            eprintln!("tir-verify: cannot read fixtures directory: {}", error);
            return 1;
        }
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => {
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with("TIR-") && name.ends_with(".json") {
                        names.push(name.to_string());
                    }
                }
            }
            Err(error) => {
                eprintln!("tir-verify: cannot read directory entry: {}", error);
                return 1;
            }
        }
    }
    names.sort();

    let mut records: Vec<(String, DifferentialRecord)> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    for name in &names {
        match fs::read(dir.join(name)) {
            Ok(bytes) => {
                let record = compare_bytes(name, &bytes);
                println!("{}", record.to_json_line());
                records.push((name.clone(), record));
            }
            Err(error) => failures.push(format!("{}: cannot read fixture: {}", name, error)),
        }
    }
    check_record(&records, &mut failures);
    if failures.is_empty() {
        0
    } else {
        for failure in failures {
            eprintln!("tir-verify: {}", failure);
        }
        1
    }
}

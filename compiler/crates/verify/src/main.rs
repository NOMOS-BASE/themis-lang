#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

use themis_tir::{canonical_json, Value};
use themis_verify::{
    change_class_report_to_json, classify_change_pair, compare_bytes, report_to_json, verify_bytes,
    DifferentialRecord, FuzzReport, Verdict,
};

const POSITIVE: [&str; 49] = [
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
    "TIR-45.json",
    "TIR-46.json",
    "TIR-47.json",
    "TIR-48.json",
    "TIR-49.json",
];

const NEGATIVE: [(&str, &str); 32] = [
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
    ("TIR-N29.json", "TIR-22"),
    ("TIR-N30.json", "TIR-22"),
    ("TIR-N31.json", "TIR-22"),
    ("TIR-N32.json", "TIR-20"),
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

fn run_directory(dir: &Path) -> i32 {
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

fn run_report_file(path: &str) -> i32 {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("tir-verify: cannot read {}: {}", path, error);
            return 1;
        }
    };
    let report = verify_bytes(&bytes);
    println!("{}", report_to_json(&report, &bytes));
    if matches!(report.verdict, Verdict::Pass) {
        0
    } else {
        1
    }
}

fn fuzz_report_json(report: &FuzzReport) -> String {
    let mut map = BTreeMap::new();
    map.insert("cases".to_string(), Value::Int(report.cases as i64));
    map.insert(
        "corpus_fixtures".to_string(),
        Value::Int(report.corpus_fixtures as i64),
    );
    map.insert("crashes".to_string(), Value::Int(report.crashes as i64));
    map.insert(
        "duration_ms".to_string(),
        Value::Int(report.duration_ms as i64),
    );
    map.insert("hangs".to_string(), Value::Int(report.hangs as i64));
    map.insert("mutations".to_string(), Value::Int(report.mutations as i64));
    map.insert("random".to_string(), Value::Int(report.random as i64));
    map.insert("seed".to_string(), Value::Int(report.seed as i64));
    let bytes = canonical_json(&Value::Object(map)).expect("fuzz report is canonical JSON");
    String::from_utf8(bytes).expect("fuzz report is UTF-8")
}

fn run_fuzz_args(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("usage: tir-verify --fuzz N --seed S [--fixtures DIR]");
        return 2;
    }
    let cases = match args[0].parse::<usize>() {
        Ok(cases) => cases,
        Err(_) => {
            eprintln!("tir-verify: --fuzz requires a non-negative integer case count");
            return 2;
        }
    };
    let mut seed: Option<u64> = None;
    let mut fixtures: Option<String> = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--seed" => {
                if index + 1 >= args.len() {
                    eprintln!("tir-verify: --seed requires a value");
                    return 2;
                }
                seed = match args[index + 1].parse::<u64>() {
                    Ok(seed) => Some(seed),
                    Err(_) => {
                        eprintln!("tir-verify: --seed requires a non-negative integer");
                        return 2;
                    }
                };
                index += 2;
            }
            "--fixtures" => {
                if index + 1 >= args.len() {
                    eprintln!("tir-verify: --fixtures requires a directory");
                    return 2;
                }
                fixtures = Some(args[index + 1].clone());
                index += 2;
            }
            _ => {
                eprintln!("tir-verify: unknown fuzz option {}", args[index]);
                return 2;
            }
        }
    }
    let Some(seed) = seed else {
        eprintln!("tir-verify: --fuzz requires --seed S");
        return 2;
    };
    let requested = fixtures.as_deref().unwrap_or("spec/tir/fixtures");
    let mut dir = Path::new(requested).to_path_buf();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if fixtures.is_none() => {
            let fallback = Path::new("../spec/tir/fixtures").to_path_buf();
            match fs::read_dir(&fallback) {
                Ok(entries) => {
                    dir = fallback;
                    entries
                }
                Err(_) => {
                    eprintln!("tir-verify: cannot read fixtures directory: {}", error);
                    return 1;
                }
            }
        }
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
    let mut corpus: Vec<Vec<u8>> = Vec::new();
    for name in &names {
        match fs::read(dir.join(name)) {
            Ok(bytes) => corpus.push(bytes),
            Err(error) => {
                eprintln!("tir-verify: cannot read fixture {}: {}", name, error);
                return 1;
            }
        }
    }
    let report = themis_verify::fuzz::run(cases, seed, &corpus);
    println!("{}", fuzz_report_json(&report));
    if report.crashes == 0 {
        0
    } else {
        1
    }
}

fn run_pair(path_a: &str, path_b: &str) -> i32 {
    let a = match fs::read(path_a) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("tir-verify: cannot read {}: {}", path_a, error);
            return 1;
        }
    };
    let b = match fs::read(path_b) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("tir-verify: cannot read {}: {}", path_b, error);
            return 1;
        }
    };
    let report = classify_change_pair(&a, path_a, &b, path_b);
    println!("{}", change_class_report_to_json(&report));
    if report.verdict == "allowed" {
        0
    } else {
        1
    }
}

fn run() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: tir-verify <fixtures-dir>");
        return 2;
    }
    match args[0].as_str() {
        "--json" | "--claims" => {
            if args.len() != 2 {
                eprintln!("usage: tir-verify --json FILE");
                return 2;
            }
            run_report_file(&args[1])
        }
        "--fuzz" => run_fuzz_args(&args[1..]),
        "--pair" => {
            if args.len() != 3 {
                eprintln!("usage: tir-verify --pair FILE_A FILE_B");
                return 2;
            }
            run_pair(&args[1], &args[2])
        }
        flag if flag.starts_with("--") => {
            eprintln!("tir-verify: unknown option {}", flag);
            2
        }
        dir => {
            if args.len() != 1 {
                eprintln!("usage: tir-verify <fixtures-dir>");
                return 2;
            }
            run_directory(Path::new(dir))
        }
    }
}

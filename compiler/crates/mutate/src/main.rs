//! `themis-mutate` — E14 V1 mutation campaign runner (D-15).
//!
//! Usage:
//!   themis-mutate [--repo <path>] [--out <report path>] [--seed <seed text>]

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use themis_mutate::catalog::SEED;
use themis_mutate::engine::{run_v1_campaign, serialize_report, CampaignReport};

fn main() -> ExitCode {
    let mut repo = PathBuf::from(".");
    let mut out: Option<PathBuf> = None;
    let mut seed = SEED.to_string();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--repo" => {
                index += 1;
                match args.get(index) {
                    Some(path) => repo = PathBuf::from(path),
                    None => {
                        eprintln!("--repo requires a path");
                        return ExitCode::from(2);
                    }
                }
            }
            "--out" => {
                index += 1;
                match args.get(index) {
                    Some(path) => out = Some(PathBuf::from(path)),
                    None => {
                        eprintln!("--out requires a path");
                        return ExitCode::from(2);
                    }
                }
            }
            "--seed" => {
                index += 1;
                match args.get(index) {
                    Some(text) => seed = text.clone(),
                    None => {
                        eprintln!("--seed requires a value");
                        return ExitCode::from(2);
                    }
                }
            }
            "--help" | "-h" => {
                println!("themis-mutate [--repo <path>] [--out <path>] [--seed <text>]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {}", other);
                return ExitCode::from(2);
            }
        }
        index += 1;
    }
    let repo_root = match repo.canonicalize() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("cannot resolve repo {}: {}", repo.display(), error);
            return ExitCode::from(2);
        }
    };
    let report = match run_v1_campaign(&repo_root, &seed) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("campaign failed: {}", error);
            return ExitCode::from(1);
        }
    };
    let value = match report.to_value() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("report build failed: {}", error);
            return ExitCode::from(1);
        }
    };
    let errors = CampaignReport::validate_json_value(&value);
    if !errors.is_empty() {
        eprintln!("report validation failed:");
        for error in errors {
            eprintln!("  {}", error);
        }
        return ExitCode::from(1);
    }
    let bytes = serialize_report(&value);
    let out_path =
        out.unwrap_or_else(|| repo_root.join("docs/design/mutation-campaign-report.json"));
    if let Err(error) = fs::write(&out_path, &bytes) {
        eprintln!("cannot write report {}: {}", out_path.display(), error);
        return ExitCode::from(1);
    }
    print_summary(&report);
    println!("report written to {}", out_path.display());
    ExitCode::SUCCESS
}

fn print_summary(report: &CampaignReport) {
    println!("campaign {}", report.campaign_id);
    println!(
        "operator set {} v{}",
        report.operator_set.operator_set_id, report.operator_set.version
    );
    for class in &report.classes {
        let (n, d) = class.score().unwrap_or((0, 1));
        println!(
            "  {}: generated={} killed={} survived={} equivalent={} score={}/{} duration_ms={}",
            class.target_class,
            class.generated,
            class.killed,
            class.survived,
            class.equivalent,
            n,
            d,
            class.duration_ms
        );
        for mutant in &class.mutants {
            if mutant.outcome != "killed" {
                println!(
                    "    {} {} ({}:{}) {} {}",
                    mutant.id,
                    mutant.outcome,
                    mutant.file,
                    mutant.line,
                    mutant.operator,
                    mutant.description
                );
            }
        }
    }
    if let Ok((g, k, s, e)) = report.totals() {
        println!(
            "totals: generated={} killed={} survived={} equivalent={}",
            g, k, s, e
        );
    }
}

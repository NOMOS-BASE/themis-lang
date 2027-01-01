//! `themis-mutate` — E14 V1 mutation campaign runner (D-15).
//!
//! Usage:
//!   themis-mutate [--repo <path>] [--out <report path>] [--seed <seed text>]
//!                 [--class <target_class>]...
//!
//! `--class` is a development aid: it restricts the run to the named target
//! class(es) and does not publish a campaign report (the V1 campaign report
//! is the full three-class run and is only written after validation).

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use themis_mutate::catalog::{v1_classes, v1_operator_set, SEED, TRIAGE_RULE};
use themis_mutate::engine::{measure_revision, run_classes, serialize_report, CampaignReport};

fn main() -> ExitCode {
    let mut repo = PathBuf::from(".");
    let mut out: Option<PathBuf> = None;
    let mut seed = SEED.to_string();
    let mut class_filter: Vec<String> = Vec::new();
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
            "--class" => {
                index += 1;
                match args.get(index) {
                    Some(name) => class_filter.push(name.clone()),
                    None => {
                        eprintln!("--class requires a target class name");
                        return ExitCode::from(2);
                    }
                }
            }
            "--help" | "-h" => {
                println!("themis-mutate [--repo <path>] [--out <path>] [--seed <text>] [--class <target_class>]...");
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
    let full_campaign = class_filter.is_empty();
    let mut classes = v1_classes();
    if !full_campaign {
        for name in &class_filter {
            if !classes.iter().any(|class| &class.target_class == name) {
                eprintln!("unknown target class: {}", name);
                return ExitCode::from(2);
            }
        }
        classes.retain(|class| class_filter.contains(&class.target_class));
    }
    let report = match run_classes(&repo_root, &classes, &v1_operator_set(), TRIAGE_RULE, &seed) {
        Ok(mut report) => {
            report.measured_revision = measure_revision(&repo_root);
            report
        }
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
    if full_campaign {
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
    } else {
        // Development run: restricted classes are not a V1 campaign report.
        if let Some(out_path) = out {
            let bytes = serialize_report(&value);
            if let Err(error) = fs::write(&out_path, &bytes) {
                eprintln!("cannot write report {}: {}", out_path.display(), error);
                return ExitCode::from(1);
            }
        }
        print_summary(&report);
        println!("partial run: not a campaign report; use the full three-class run to publish");
    }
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

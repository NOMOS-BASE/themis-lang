#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use themis_bench::arms::{COLD_START_ARM, SYNTAX_REFERENCE_ARM};
use themis_bench::corpus::load_corpus;
use themis_bench::json;
use themis_bench::model_run::run_model_corpus;
use themis_bench::report::deterministic_report;
use themis_bench::report_v2::build_report_v2;
use themis_bench::runner::{run_corpus, summarize_report};

const USAGE: &str = "themis-bench 0.0.1
Usage:
  themis-bench run [--corpus DIR] [--seed N] [--arm NAME|--both] [--out FILE] [--deterministic-out FILE]
  themis-bench run [--corpus DIR] [--seed N] --model-runner <cmd> [--out FILE] [--deterministic-out FILE]
  themis-bench verify [--corpus DIR]
  themis-bench --help

Arms:
  syntax_reference_arm, cold_start_arm, both (default), model_runner_arm

Model runner (report schema 2.0):
  --model-runner <cmd> starts the external runner command once per run and
  speaks themis-bench-runner-v1 (one JSON request line on stdin, one JSON
  response line on stdout per candidate attempt). --model-runner stub uses the
  built-in deterministic stub; it is a protocol baseline, not a language model.
  A schema 2.0 report contains syntax_reference_arm, cold_start_arm and
  model_runner_arm; thresholds are evaluated on the candidate arm
  model_runner_arm. --arm and --both cannot be combined with --model-runner.
";

fn default_corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("corpus")
}

fn invalid_usage(message: &str) -> ! {
    eprintln!("themis-bench: {}", message);
    eprint!("{}", USAGE);
    std::process::exit(2);
}

fn runtime_error(message: &str) -> ! {
    eprintln!("themis-bench: {}", message);
    std::process::exit(1);
}

fn require_value(args: &[String], index: usize, flag: &str) -> String {
    match args.get(index + 1) {
        Some(value) => value.clone(),
        None => invalid_usage(&format!("missing value for {}", flag)),
    }
}

fn parse_arms_flag(value: &str) -> Vec<String> {
    match value {
        "both" => vec![SYNTAX_REFERENCE_ARM.to_string(), COLD_START_ARM.to_string()],
        SYNTAX_REFERENCE_ARM | COLD_START_ARM => vec![value.to_string()],
        other => invalid_usage(&format!("unknown arm '{}'", other)),
    }
}

fn cmd_run(args: &[String]) {
    let mut corpus_dir = default_corpus();
    let mut seed: u32 = 1;
    let mut arms = vec![SYNTAX_REFERENCE_ARM.to_string(), COLD_START_ARM.to_string()];
    let mut out_path: Option<PathBuf> = None;
    let mut deterministic_path: Option<PathBuf> = None;
    let mut model_runner: Option<String> = None;
    let mut arm_selector_seen = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--corpus" => {
                corpus_dir = PathBuf::from(require_value(args, index, "--corpus"));
                index += 2;
            }
            "--seed" => {
                let raw = require_value(args, index, "--seed");
                seed = match raw.parse::<u32>() {
                    Ok(value) => value,
                    Err(_) => invalid_usage(&format!("invalid seed '{}'", raw)),
                };
                index += 2;
            }
            "--arm" => {
                let raw = require_value(args, index, "--arm");
                arms = parse_arms_flag(&raw);
                arm_selector_seen = true;
                index += 2;
            }
            "--both" => {
                arms = vec![SYNTAX_REFERENCE_ARM.to_string(), COLD_START_ARM.to_string()];
                arm_selector_seen = true;
                index += 1;
            }
            "--model-runner" => {
                let raw = require_value(args, index, "--model-runner");
                if raw.trim().is_empty() {
                    invalid_usage("empty value for --model-runner");
                }
                model_runner = Some(raw);
                index += 2;
            }
            "--out" => {
                out_path = Some(PathBuf::from(require_value(args, index, "--out")));
                index += 2;
            }
            "--deterministic-out" => {
                deterministic_path = Some(PathBuf::from(require_value(
                    args,
                    index,
                    "--deterministic-out",
                )));
                index += 2;
            }
            other => invalid_usage(&format!("unknown argument '{}'", other)),
        }
    }

    if model_runner.is_some() && arm_selector_seen {
        invalid_usage("--arm and --both cannot be combined with --model-runner");
    }

    let corpus = match load_corpus(&corpus_dir) {
        Ok(corpus) => corpus,
        Err(err) => runtime_error(&err),
    };
    let mut model_summary: Option<(String, String, String)> = None;
    let report = if let Some(runner_command) = model_runner.as_deref() {
        let deterministic = vec![SYNTAX_REFERENCE_ARM.to_string(), COLD_START_ARM.to_string()];
        let (_v1_report, arm_runs) = match run_corpus(&corpus, seed, &deterministic) {
            Ok(result) => result,
            Err(err) => runtime_error(&err),
        };
        let model = match run_model_corpus(&corpus, seed, runner_command) {
            Ok(model) => model,
            Err(err) => runtime_error(&err),
        };
        let mut arm_rows: Vec<(String, Vec<themis_bench::report::TaskRow>)> = Vec::new();
        for arm_id in [SYNTAX_REFERENCE_ARM, COLD_START_ARM] {
            let run = arm_runs
                .iter()
                .find(|run| run.arm_id == arm_id)
                .unwrap_or_else(|| runtime_error("deterministic arm missing from run"));
            arm_rows.push((arm_id.to_string(), run.rows.clone()));
        }
        arm_rows.push((model.arm_id.clone(), model.rows.clone()));
        model_summary = Some((
            model.runner.clone(),
            model.identity.model_id.clone(),
            model.transcript_sha256.clone(),
        ));
        build_report_v2(&corpus, seed, &arm_rows, &model)
    } else {
        let (report, _arm_runs) = match run_corpus(&corpus, seed, &arms) {
            Ok(result) => result,
            Err(err) => runtime_error(&err),
        };
        report
    };

    if let Some(path) = out_path {
        let mut text = json::to_jcs(&report);
        text.push('\n');
        if let Err(err) = fs::write(&path, text) {
            runtime_error(&format!("cannot write {}: {}", path.display(), err));
        }
    }
    if let Some(path) = deterministic_path {
        let deterministic = deterministic_report(&report);
        let mut text = json::to_jcs(&deterministic);
        text.push('\n');
        if let Err(err) = fs::write(&path, text) {
            runtime_error(&format!("cannot write {}: {}", path.display(), err));
        }
    }

    let summary = match summarize_report(&report) {
        Ok(summary) => summary,
        Err(err) => runtime_error(&err),
    };
    println!("corpus_version: {}", summary.corpus_version);
    println!("corpus_sha256: {}", summary.corpus_sha256);
    println!("seed_manifest_version: {}", summary.seed_manifest_version);
    println!("seed_manifest_sha256: {}", summary.seed_manifest_sha256);
    let seed_list = summary
        .seeds
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(",");
    println!("seeds: {}", seed_list);
    println!("report_id: {}", summary.report_id);
    println!("report_content_hash: {}", summary.report_content_hash);
    println!("threshold_state: {}", summary.threshold_state);
    if let Some((runner, model_id, transcript_sha256)) = &model_summary {
        println!("runner: {}", runner);
        println!("model_id: {}", model_id);
        println!("transcript_sha256: {}", transcript_sha256);
    }
    let solved_list = summary
        .solved_counts
        .iter()
        .map(|(arm, count)| format!("{}={}", arm, count))
        .collect::<Vec<_>>()
        .join(" ");
    println!("solved_counts: {}", solved_list);

    let mut widths: Vec<usize> = Vec::with_capacity(summary.arms.len() + 1);
    widths.push("metric".len());
    for arm in &summary.arms {
        widths.push(arm.len());
    }
    for (metric, values) in &summary.metric_rows {
        widths[0] = widths[0].max(metric.len());
        for (offset, value) in values.iter().enumerate() {
            widths[offset + 1] = widths[offset + 1].max(value.len());
        }
    }
    let print_row = |cells: &[String]| {
        let mut line = String::new();
        for (offset, cell) in cells.iter().enumerate() {
            if offset > 0 {
                line.push_str("  ");
            }
            if offset + 1 == cells.len() {
                line.push_str(cell);
            } else {
                line.push_str(&format!("{:<width$}", cell, width = widths[offset]));
            }
        }
        println!("{}", line);
    };
    let mut header = vec!["metric".to_string()];
    header.extend(summary.arms.iter().cloned());
    print_row(&header);
    for (metric, values) in &summary.metric_rows {
        let mut cells = vec![metric.clone()];
        cells.extend(values.iter().cloned());
        print_row(&cells);
    }
}

fn cmd_verify(args: &[String]) {
    let mut corpus_dir = default_corpus();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--corpus" => {
                corpus_dir = PathBuf::from(require_value(args, index, "--corpus"));
                index += 2;
            }
            other => invalid_usage(&format!("unknown argument '{}'", other)),
        }
    }
    let corpus = match load_corpus(&corpus_dir) {
        Ok(corpus) => corpus,
        Err(err) => runtime_error(&err),
    };
    println!("task_count: {}", corpus.tasks.len());
    let mut strata = std::collections::BTreeMap::new();
    for stratum in themis_bench::corpus::STRATA {
        strata.insert(stratum.to_string(), 0i64);
    }
    for task in &corpus.tasks {
        *strata.entry(task.stratum.clone()).or_insert(0) += 1;
    }
    let strata_text = themis_bench::corpus::STRATA
        .iter()
        .map(|key| format!("{}={}", key, strata.get(*key).copied().unwrap_or(0)))
        .collect::<Vec<_>>()
        .join(" ");
    println!("strata_counts: {}", strata_text);
    println!("corpus_sha256: {}", corpus.corpus_sha256);
    println!("seed_manifest_sha256: {}", corpus.seed_manifest_sha256);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        invalid_usage("missing command");
    }
    match args[0].as_str() {
        "--help" | "-h" | "help" => {
            print!("{}", USAGE);
        }
        "run" => cmd_run(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        other => invalid_usage(&format!("unknown command '{}'", other)),
    }
}

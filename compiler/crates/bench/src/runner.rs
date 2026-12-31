use std::collections::BTreeMap;

use crate::arms::{run_task, TaskRun, COLD_START_ARM, SYNTAX_REFERENCE_ARM};
use crate::corpus::Corpus;
use crate::json::Json;
use crate::oracle::{all_checks_pass, evaluate, seed_candidate};
use crate::report::{build_report, TaskRow};

pub const METRIC_NAMES: [&str; 8] = [
    "first_pass_parse_rate",
    "first_pass_verification_success",
    "generation_tokens",
    "context_size",
    "repair_iterations",
    "regression_rate",
    "build_time",
    "verification_cost",
];

#[derive(Debug, Clone)]
pub struct ArmRun {
    pub arm_id: String,
    pub rows: Vec<TaskRow>,
    pub task_runs: Vec<TaskRun>,
}

#[derive(Debug, Clone)]
pub struct RunSummary {
    pub corpus_version: String,
    pub corpus_sha256: String,
    pub seed_manifest_version: String,
    pub seed_manifest_sha256: String,
    pub seeds: Vec<i64>,
    pub report_id: String,
    pub report_content_hash: String,
    pub threshold_state: String,
    pub arms: Vec<String>,
    pub solved_counts: Vec<(String, i64)>,
    pub metric_rows: Vec<(String, Vec<String>)>,
}

fn normalize_arms(arms: &[String]) -> Result<Vec<String>, String> {
    let mut selected = Vec::new();
    for arm in arms {
        match arm.as_str() {
            SYNTAX_REFERENCE_ARM | COLD_START_ARM => {
                if !selected.contains(arm) {
                    selected.push(arm.clone());
                }
            }
            other => return Err(format!("unknown arm '{}'", other)),
        }
    }
    if selected.is_empty() {
        return Err("no arm selected".to_string());
    }
    let mut ordered = Vec::new();
    if selected.iter().any(|arm| arm == SYNTAX_REFERENCE_ARM) {
        ordered.push(SYNTAX_REFERENCE_ARM.to_string());
    }
    if selected.iter().any(|arm| arm == COLD_START_ARM) {
        ordered.push(COLD_START_ARM.to_string());
    }
    Ok(ordered)
}

pub fn run_corpus(
    corpus: &Corpus,
    seed: u32,
    arms: &[String],
) -> Result<(Json, Vec<ArmRun>), String> {
    if !(1..=65535).contains(&seed) {
        return Err(format!("seed {} out of range 1..=65535", seed));
    }
    let selected = normalize_arms(arms)?;

    let mut baselines: Vec<(i64, Vec<String>)> = Vec::with_capacity(corpus.tasks.len());
    for task in &corpus.tasks {
        let seed_eval = evaluate(task, &seed_candidate(task));
        let mut baseline_ids = Vec::new();
        for check in &task.checks {
            if check.expect_pass {
                let passed = seed_eval
                    .check_results
                    .iter()
                    .find(|(check_id, _)| check_id == &check.check_id)
                    .map(|(_, passed)| *passed)
                    .unwrap_or(false);
                if passed {
                    baseline_ids.push(check.check_id.clone());
                }
            }
        }
        baselines.push((baseline_ids.len() as i64, baseline_ids));
    }

    let mut arm_runs = Vec::with_capacity(selected.len());
    let mut report_arm_rows: Vec<(String, Vec<TaskRow>)> = Vec::with_capacity(selected.len());
    for arm in &selected {
        let mut rows = Vec::with_capacity(corpus.tasks.len());
        let mut task_runs = Vec::with_capacity(corpus.tasks.len());
        for (index, task) in corpus.tasks.iter().enumerate() {
            let task_run = run_task(arm, task, index, seed, &corpus.grammar_reference)?;
            let (baseline_checks, baseline_ids) = &baselines[index];
            let final_results: BTreeMap<&str, bool> = task_run
                .final_eval
                .check_results
                .iter()
                .map(|(check_id, passed)| (check_id.as_str(), *passed))
                .collect();
            let regressed_checks = if task_run.solved {
                0
            } else {
                baseline_ids
                    .iter()
                    .filter(|check_id| {
                        !final_results
                            .get(check_id.as_str())
                            .copied()
                            .unwrap_or(false)
                    })
                    .count() as i64
            };
            let row = TaskRow {
                task_id: task.id.clone(),
                stratum: task.stratum.clone(),
                attempt1_parsed: task_run.attempt1.parse_ok,
                attempt1_verified: all_checks_pass(&task_run.attempt1, task),
                attempt1_diagnostic_codes: task_run.attempt1.diag_codes.clone(),
                repair_iterations: task_run.repair_iterations,
                solved: task_run.solved,
                generation_tokens: task_run.generation_tokens,
                context_size: task_run.context_size,
                baseline_checks: *baseline_checks,
                regressed_checks,
                build_time_ms: task_run.build_time_ms,
                verifier_calls: task_run.verifier_calls,
                verifier_cpu_ms: task_run.verifier_cpu_ms,
                verifier_peak_rss_bytes: 0,
            };
            rows.push(row);
            task_runs.push(task_run);
        }
        report_arm_rows.push((arm.clone(), rows.clone()));
        arm_runs.push(ArmRun {
            arm_id: arm.clone(),
            rows,
            task_runs,
        });
    }

    let report = build_report(corpus, seed, &report_arm_rows);
    Ok((report, arm_runs))
}

fn metric_value_string(json: &Json) -> Result<String, String> {
    match json {
        Json::Num(number) => Ok(format!("{:?}", number)),
        Json::Int(number) => Ok(number.to_string()),
        _ => Err("metric value must be numeric".to_string()),
    }
}

pub fn summarize_report(report: &Json) -> Result<RunSummary, String> {
    let corpus_version = report
        .get("corpus_version")
        .and_then(Json::as_str)
        .ok_or_else(|| "report missing corpus_version".to_string())?
        .to_string();
    let corpus_sha256 = report
        .get("corpus_sha256")
        .and_then(Json::as_str)
        .ok_or_else(|| "report missing corpus_sha256".to_string())?
        .to_string();
    let seed_manifest_version = report
        .get("seed_manifest_version")
        .and_then(Json::as_str)
        .ok_or_else(|| "report missing seed_manifest_version".to_string())?
        .to_string();
    let seed_manifest_sha256 = report
        .get("seed_manifest_sha256")
        .and_then(Json::as_str)
        .ok_or_else(|| "report missing seed_manifest_sha256".to_string())?
        .to_string();
    let seeds: Vec<i64> = report
        .get("seeds")
        .and_then(Json::as_array)
        .ok_or_else(|| "report missing seeds".to_string())?
        .iter()
        .map(|item| {
            item.as_i64()
                .ok_or_else(|| "report seed must be integer".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let report_id = report
        .get("report_id")
        .and_then(Json::as_str)
        .ok_or_else(|| "report missing report_id".to_string())?
        .to_string();
    let report_content_hash = report
        .get("report_content_hash")
        .and_then(|value| value.get("digest"))
        .and_then(Json::as_str)
        .ok_or_else(|| "report missing report_content_hash.digest".to_string())?
        .to_string();
    let threshold_state = report
        .get("thresholds")
        .and_then(|value| value.get("threshold_state"))
        .and_then(Json::as_str)
        .ok_or_else(|| "report missing thresholds.threshold_state".to_string())?
        .to_string();
    let arm_values = report
        .get("arms")
        .and_then(Json::as_array)
        .ok_or_else(|| "report missing arms".to_string())?;
    let mut arms = Vec::new();
    for arm in arm_values {
        arms.push(
            arm.get("arm_id")
                .and_then(Json::as_str)
                .ok_or_else(|| "report arm missing arm_id".to_string())?
                .to_string(),
        );
    }
    let solved_map = report
        .get("summary")
        .and_then(|value| value.get("solved_counts"))
        .and_then(Json::as_object)
        .ok_or_else(|| "report missing summary.solved_counts".to_string())?;
    let mut solved_counts = Vec::new();
    for arm in &arms {
        let count = solved_map
            .get(arm)
            .and_then(Json::as_i64)
            .ok_or_else(|| format!("report missing solved count for {}", arm))?;
        solved_counts.push((arm.clone(), count));
    }
    let mut metric_rows = Vec::new();
    for metric in METRIC_NAMES {
        let mut row_values = Vec::new();
        for arm in arm_values {
            let value = if metric == "build_time" || metric == "verification_cost" {
                arm.get("measured")
                    .and_then(|value| value.get("metrics"))
                    .and_then(|value| value.get(metric))
                    .and_then(|value| value.get("value"))
                    .ok_or_else(|| format!("arm missing measured metric {}", metric))?
            } else {
                arm.get("metrics")
                    .and_then(|value| value.get(metric))
                    .and_then(|value| value.get("aggregate"))
                    .and_then(|value| value.get("value"))
                    .ok_or_else(|| format!("arm missing metric {}", metric))?
            };
            row_values.push(metric_value_string(value)?);
        }
        metric_rows.push((metric.to_string(), row_values));
    }
    Ok(RunSummary {
        corpus_version,
        corpus_sha256,
        seed_manifest_version,
        seed_manifest_sha256,
        seeds,
        report_id,
        report_content_hash,
        threshold_state,
        arms,
        solved_counts,
        metric_rows,
    })
}

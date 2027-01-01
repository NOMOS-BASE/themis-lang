//! Model-backed benchmark arm: drives an external model runner through the
//! `themis-bench-runner-v1` protocol and measures the returned candidates
//! with the same oracle, token rules and per-task row shape as the two
//! deterministic arms.

use std::collections::BTreeMap;

use crate::corpus::{Corpus, Task};
use crate::json::{self, Json};
use crate::metrics::ws_token_count;
use crate::model::{build_request, transcript_sha256, ModelIdentity, Runner, MODEL_ARM_ID};
use crate::oracle::{all_checks_pass, evaluate, seed_candidate, Candidate};
use crate::report::TaskRow;

#[derive(Debug, Clone)]
pub struct ModelRun {
    pub arm_id: String,
    pub rows: Vec<TaskRow>,
    pub identity: ModelIdentity,
    pub runner: String,
    pub transcript: Vec<Json>,
    pub transcript_sha256: String,
}

fn file_mismatch(task: &Task, candidate: &Candidate) -> Option<String> {
    if candidate.files.len() != task.seed_files.len() {
        return Some(format!(
            "candidate returned {} file(s) but task {} has {} seed file(s)",
            candidate.files.len(),
            task.id,
            task.seed_files.len()
        ));
    }
    for (index, ((want_path, _), (got_path, _))) in task
        .seed_files
        .iter()
        .zip(candidate.files.iter())
        .enumerate()
    {
        if want_path != got_path {
            return Some(format!(
                "candidate file {} is '{}' but task {} seed file {} is '{}'",
                index, got_path, task.id, index, want_path
            ));
        }
    }
    None
}

pub fn run_model_corpus(
    corpus: &Corpus,
    seed: u32,
    runner_command: &str,
) -> Result<ModelRun, String> {
    if !(1..=65535).contains(&seed) {
        return Err(format!("seed {} out of range 1..=65535", seed));
    }

    let mut baselines: Vec<Vec<String>> = Vec::with_capacity(corpus.tasks.len());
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
        baselines.push(baseline_ids);
    }

    let mut runner = Runner::spawn(runner_command)?;
    let runner_label = runner.label().to_string();
    let mut rows = Vec::with_capacity(corpus.tasks.len());
    let mut transcript: Vec<Json> = Vec::new();
    let mut identity: Option<ModelIdentity> = None;

    for (index, task) in corpus.tasks.iter().enumerate() {
        let seed_text = seed_candidate(task).text();
        let context = format!(
            "{}\n{}\n{}",
            task.prompt, corpus.grammar_reference, seed_text
        );
        let context_size = ws_token_count(&context);
        let max = task.max_repair_iterations;
        let mut previous_candidate: Option<Candidate> = None;
        let mut previous_diag_codes: Vec<String> = Vec::new();
        let mut attempt1_parsed = false;
        let mut attempt1_verified = false;
        let mut attempt1_diag_codes: Vec<String> = Vec::new();
        let mut repair_iterations = max;
        let mut solved = false;
        let mut final_eval = None;
        let mut final_candidate: Option<Candidate> = None;
        let mut task_tokens = 0i64;
        let mut task_build_ms = 0i64;
        let mut task_verifier_calls = 0i64;
        let mut task_verifier_ms = 0i64;

        for attempt in 0..=max {
            let request = build_request(
                &task.id,
                attempt,
                max,
                &task.prompt,
                &task.seed_program,
                &task.seed_files,
                &context,
                &previous_diag_codes,
                previous_candidate.as_ref(),
            );
            let exchange = runner.exchange(&request)?;
            if let Some(mismatch) = file_mismatch(task, &exchange.candidate) {
                return Err(format!(
                    "model runner '{}' on task {} attempt {}: {}",
                    runner_label, task.id, attempt, mismatch
                ));
            }
            if identity.is_none() {
                identity = Some(exchange.identity.clone());
            }
            transcript.push(json::obj(vec![
                ("task_id", json::str_(&task.id)),
                ("attempt", Json::Int(attempt as i64)),
                ("request_sha256", json::str_(&exchange.request_sha256)),
                ("response_sha256", json::str_(&exchange.response_sha256)),
            ]));

            let candidate = exchange.candidate;
            let tokens = ws_token_count(&candidate.text());
            task_tokens += tokens;
            let eval = evaluate(task, &candidate);
            task_build_ms += eval.build_ms;
            task_verifier_calls += eval.verifier_calls;
            task_verifier_ms += eval.verifier_ms;
            if attempt == 0 {
                attempt1_parsed = eval.parse_ok;
                attempt1_verified = all_checks_pass(&eval, task);
                attempt1_diag_codes = eval.diag_codes.clone();
                attempt1_diag_codes.sort();
            }
            if all_checks_pass(&eval, task) {
                solved = true;
                repair_iterations = attempt;
                final_eval = Some(eval);
                final_candidate = Some(candidate);
                break;
            }
            if attempt == max {
                solved = false;
                repair_iterations = max;
                final_eval = Some(eval);
                final_candidate = Some(candidate);
                break;
            }
            previous_diag_codes = eval.diag_codes.clone();
            previous_candidate = Some(candidate);
        }

        let final_eval =
            final_eval.ok_or_else(|| format!("task {} produced no final evaluation", task.id))?;
        final_candidate.ok_or_else(|| format!("task {} produced no final candidate", task.id))?;
        let final_results: BTreeMap<&str, bool> = final_eval
            .check_results
            .iter()
            .map(|(check_id, passed)| (check_id.as_str(), *passed))
            .collect();
        let baseline_ids = &baselines[index];
        let regressed_checks = if solved {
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
        rows.push(TaskRow {
            task_id: task.id.clone(),
            stratum: task.stratum.clone(),
            attempt1_parsed,
            attempt1_verified,
            attempt1_diagnostic_codes: attempt1_diag_codes,
            repair_iterations,
            solved,
            generation_tokens: task_tokens,
            context_size,
            baseline_checks: baseline_ids.len() as i64,
            regressed_checks,
            build_time_ms: task_build_ms,
            verifier_calls: task_verifier_calls,
            verifier_cpu_ms: task_verifier_ms,
            verifier_peak_rss_bytes: 0,
        });
    }

    runner.finish()?;
    let identity =
        identity.ok_or_else(|| "model runner produced no exchange (empty corpus?)".to_string())?;
    let transcript_digest = transcript_sha256(&transcript);

    Ok(ModelRun {
        arm_id: MODEL_ARM_ID.to_string(),
        rows,
        identity,
        runner: runner_label,
        transcript,
        transcript_sha256: transcript_digest,
    })
}

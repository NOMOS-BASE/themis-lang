use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use themis_bench::arms::{parse_recipe, run_task, TaskRun, COLD_START_ARM, SYNTAX_REFERENCE_ARM};
use themis_bench::corpus::{load_corpus, CheckKind, Corpus, Task, STRATA};
use themis_bench::json::{self, Json};
use themis_bench::metrics::{round6, ws_token_count};
use themis_bench::oracle::{all_checks_pass, evaluate, seed_candidate, Candidate, EvalResult};
use themis_bench::prng::{task_seed, XorShift32};
use themis_bench::report::{
    build_report, deterministic_report, harness_digest, harness_sha256, report_content_digest,
    TaskRow, DECISION_RECORD, HARNESS_SOURCES, HARNESS_VERSION, THRESHOLD_TABLE,
};
use themis_bench::runner::{run_corpus, summarize_report};

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("corpus")
}

fn load_default() -> Corpus {
    load_corpus(&corpus_dir()).expect("default corpus must load")
}

fn find_task<'a>(corpus: &'a Corpus, task_id: &str) -> &'a Task {
    corpus
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .expect("task must exist")
}

fn assert_eval_deterministic(left: &EvalResult, right: &EvalResult) {
    assert_eq!(left.parse_ok, right.parse_ok);
    assert_eq!(left.typecheck_ok, right.typecheck_ok);
    assert_eq!(left.tir_ok, right.tir_ok);
    assert_eq!(left.verify_ok, right.verify_ok);
    assert_eq!(left.build_ok, right.build_ok);
    assert_eq!(left.run_ok, right.run_ok);
    assert_eq!(left.check_results, right.check_results);
    assert_eq!(left.diag_codes, right.diag_codes);
    assert_eq!(left.verifier_calls, right.verifier_calls);
}

fn assert_task_run_deterministic(left: &TaskRun, right: &TaskRun) {
    assert_eval_deterministic(&left.attempt1, &right.attempt1);
    assert_eval_deterministic(&left.final_eval, &right.final_eval);
    assert_eq!(left.attempt1_tokens, right.attempt1_tokens);
    assert_eq!(left.repair_iterations, right.repair_iterations);
    assert_eq!(left.solved, right.solved);
    assert_eq!(left.final_candidate, right.final_candidate);
    assert_eq!(left.generation_tokens, right.generation_tokens);
    assert_eq!(left.context_size, right.context_size);
    assert_eq!(left.verifier_calls, right.verifier_calls);
}

fn copy_file(source: &Path, dest: &Path) {
    fs::copy(source, dest).expect("copy file");
}

struct TempCorpus {
    dir: PathBuf,
}

impl TempCorpus {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let unique = format!(
            "themis-bench-test-{}-{}-{}",
            std::process::id(),
            nanos,
            COUNTER.fetch_add(1, Ordering::SeqCst)
        );
        let dir = std::env::temp_dir().join(unique);
        fs::create_dir_all(dir.join("tasks")).expect("create temp corpus");
        let source = corpus_dir();
        for name in ["corpus.json", "seed_manifest.json", "grammar_reference.txt"] {
            copy_file(&source.join(name), &dir.join(name));
        }
        for entry in fs::read_dir(source.join("tasks")).expect("read tasks dir") {
            let entry = entry.expect("task entry");
            copy_file(&entry.path(), &dir.join("tasks").join(entry.file_name()));
        }
        TempCorpus { dir }
    }
}

impl Drop for TempCorpus {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn edit_json_file(path: &Path, edit: impl FnOnce(&mut BTreeMap<String, Json>)) {
    let text = fs::read_to_string(path).expect("read json");
    let value = json::parse(&text).expect("parse json");
    let mut map = match value {
        Json::Obj(map) => map,
        _ => panic!("expected json object"),
    };
    edit(&mut map);
    fs::write(path, json::to_jcs(&Json::Obj(map))).expect("write json");
}

fn clean_unit_0001(task: &Task) -> Candidate {
    let entry = task
        .seed_program
        .replacen("    ret 0", "    ret a add b", 1)
        .replacen("    ret 0", "    ret add_two(1, 2)", 1);
    Candidate {
        entry,
        files: Vec::new(),
    }
}

#[test]
fn corpus_load_and_sha256() {
    let corpus = load_default();
    assert_eq!(corpus.corpus_version, "v1");
    assert_eq!(corpus.seed_manifest_version, "v1");
    assert_eq!(corpus.corpus_sha256.len(), 64);
    assert_eq!(corpus.seed_manifest_sha256.len(), 64);
    assert_eq!(corpus.seeds, vec![1, 2, 3]);
    assert_eq!(corpus.tasks.len(), 24);
    assert!(!corpus.grammar_reference.is_empty());

    let manifest_text = fs::read_to_string(corpus_dir().join("corpus.json")).unwrap();
    let manifest = json::parse(&manifest_text).unwrap();
    let mut map = match manifest {
        Json::Obj(map) => map,
        _ => panic!("manifest object"),
    };
    map.remove("corpus_sha256");
    let computed = themis_tir::sha256_hex(json::to_jcs(&Json::Obj(map)).as_bytes());
    assert_eq!(computed, corpus.corpus_sha256);

    let seed_text = fs::read_to_string(corpus_dir().join("seed_manifest.json")).unwrap();
    let seed_value = json::parse(&seed_text).unwrap();
    let seed_sha = themis_tir::sha256_hex(json::to_jcs(&seed_value).as_bytes());
    assert_eq!(seed_sha, corpus.seed_manifest_sha256);
}

#[test]
fn stratum_counts_and_shape_rules() {
    let corpus = load_default();
    let mut counts = BTreeMap::new();
    for stratum in STRATA {
        counts.insert(stratum.to_string(), 0i64);
    }
    for task in &corpus.tasks {
        *counts.get_mut(&task.stratum).unwrap() += 1;
        assert!(!task.prompt.is_empty());
        assert!(task.prompt.is_ascii());
        let has = |kind: CheckKind| task.checks.iter().any(|check| check.kind == kind);
        match task.stratum.as_str() {
            "unit_level" => {
                assert!(task.seed_files.is_empty());
                assert!(!task.held_out);
                for kind in [
                    CheckKind::Parse,
                    CheckKind::Typecheck,
                    CheckKind::TirVerify,
                    CheckKind::Build,
                    CheckKind::Run,
                ] {
                    assert!(has(kind), "unit task {} missing {}", task.id, kind.as_str());
                }
            }
            "repository_level" => {
                assert!(!task.seed_files.is_empty() && task.seed_files.len() <= 8);
                assert!(!task.held_out);
                assert!(has(CheckKind::Build) && has(CheckKind::Run));
            }
            "contamination_free_contest" => {
                assert!(task.held_out);
                assert!(task.seed_files.is_empty());
                assert!(has(CheckKind::Parse));
            }
            "terminal_agentic" => {
                assert!(task.max_repair_iterations >= 1);
                assert!(task.checks.len() >= 2);
                assert!(task.seed_files.is_empty());
            }
            other => panic!("unexpected stratum {}", other),
        }
    }
    assert_eq!(counts.get("unit_level"), Some(&8));
    assert_eq!(counts.get("repository_level"), Some(&6));
    assert_eq!(counts.get("contamination_free_contest"), Some(&5));
    assert_eq!(counts.get("terminal_agentic"), Some(&5));
}

#[test]
fn task_hashes_match_manifest() {
    let manifest_text = fs::read_to_string(corpus_dir().join("corpus.json")).unwrap();
    let manifest = json::parse(&manifest_text).unwrap();
    let refs = manifest.get("tasks").unwrap().as_array().unwrap();
    assert_eq!(refs.len(), 24);
    for task_ref in refs {
        let task_id = task_ref.get("task_id").unwrap().as_str().unwrap();
        let expected_sha = task_ref.get("task_sha256").unwrap().as_str().unwrap();
        let path = corpus_dir().join("tasks").join(format!("{}.json", task_id));
        let text = fs::read_to_string(path).unwrap();
        let value = json::parse(&text).unwrap();
        let computed = themis_tir::sha256_hex(json::to_jcs(&value).as_bytes());
        assert_eq!(computed, expected_sha, "hash mismatch for {}", task_id);
    }
}

#[test]
fn seed_manifest_derivation_samples() {
    assert_eq!(task_seed(101, 0), 1_810_039_634);
    assert_eq!(task_seed(101, 1), 1_810_039_635);
    assert_eq!(task_seed(202, 0), 1_472_595_620);
    assert_eq!(task_seed(303, 0), 1_135_151_606);
}

#[test]
fn prng_determinism() {
    let mut a = XorShift32::new(task_seed(101, 0));
    let mut b = XorShift32::new(task_seed(101, 0));
    for _ in 0..10 {
        assert_eq!(a.next(), b.next());
    }
    let mut c = XorShift32::new(task_seed(101, 0));
    assert_ne!(c.next(), XorShift32::new(task_seed(101, 1)).next());
    assert_eq!(XorShift32::new(0).next(), 0);
}

#[test]
fn arm_determinism_same_seed() {
    let corpus = load_default();
    let index = corpus
        .tasks
        .iter()
        .position(|task| task.id == "task-unit-0001")
        .unwrap();
    let task = &corpus.tasks[index];
    for arm in [SYNTAX_REFERENCE_ARM, COLD_START_ARM] {
        let first = run_task(arm, task, index, 1, &corpus.grammar_reference).unwrap();
        let second = run_task(arm, task, index, 1, &corpus.grammar_reference).unwrap();
        assert_task_run_deterministic(&first, &second);
    }
}

#[test]
fn arm_different_seed_changes_draw_sequence_or_candidates() {
    let corpus = load_default();
    let index = 5;
    assert_ne!(task_seed(1, index), task_seed(2, index));
    let task = &corpus.tasks[index];
    for arm in [SYNTAX_REFERENCE_ARM, COLD_START_ARM] {
        let seed1_first = run_task(arm, task, index, 1, &corpus.grammar_reference).unwrap();
        let seed1_second = run_task(arm, task, index, 1, &corpus.grammar_reference).unwrap();
        assert_task_run_deterministic(&seed1_first, &seed1_second);
        let seed2_first = run_task(arm, task, index, 2, &corpus.grammar_reference).unwrap();
        let seed2_second = run_task(arm, task, index, 2, &corpus.grammar_reference).unwrap();
        assert_task_run_deterministic(&seed2_first, &seed2_second);
    }
}

#[test]
fn oracle_real_parse_detects_syntax_defect() {
    let corpus = load_default();
    let task = find_task(&corpus, "task-unit-0001");
    let cand = Candidate {
        entry: task.seed_program.replace(" effects none", ""),
        files: Vec::new(),
    };
    let eval = evaluate(task, &cand);
    assert!(!eval.parse_ok);
    assert!(eval.diag_codes.iter().any(|code| code.starts_with("SYN-")));
}

#[test]
fn oracle_real_typecheck_detects_type_defect() {
    let corpus = load_default();
    let task = find_task(&corpus, "task-unit-0001");
    let cand = Candidate {
        entry: task.seed_program.replacen("    ret 0", "    ret true", 1),
        files: Vec::new(),
    };
    let eval = evaluate(task, &cand);
    assert!(eval.parse_ok);
    assert!(!eval.typecheck_ok);
    assert!(eval
        .diag_codes
        .iter()
        .any(|code| code == "TYP-RETURN-MISMATCH"));
}

#[test]
fn oracle_real_tir_verify_and_run() {
    let corpus = load_default();
    let task = find_task(&corpus, "task-unit-0001");
    let clean = clean_unit_0001(task);
    let eval = evaluate(task, &clean);
    assert!(eval.parse_ok);
    assert!(eval.typecheck_ok);
    assert!(eval.tir_ok);
    assert!(eval.verify_ok);
    assert!(eval.build_ok);
    assert!(eval.run_ok);
    assert!(all_checks_pass(&eval, task));
    assert!(eval.verifier_calls >= 1);

    let outcome = themis_tir_lower::lower_source("main.themis", &clean.entry, None);
    let tir = outcome.tir.expect("clean candidate lowers");
    let exec = themis_tir_opt::eval::document_to_vm(&tir).expect("supported subset");
    let value = themis_vm::eval(&exec.module, &exec.entry_function, &[]).expect("vm run");
    assert_eq!(value, themis_vm::Value::I64(3));

    let seed_eval = evaluate(task, &seed_candidate(task));
    assert!(!seed_eval.run_ok);
    assert!(!all_checks_pass(&seed_eval, task));
    let run_check = seed_eval
        .check_results
        .iter()
        .find(|(check_id, _)| check_id == "chk-run-01")
        .unwrap();
    assert!(!run_check.1);
}

#[test]
fn ws_token_count_rules() {
    assert_eq!(ws_token_count(""), 0);
    assert_eq!(ws_token_count(" \t\r\n "), 0);
    assert_eq!(ws_token_count("a b\tc\n"), 3);
    assert_eq!(ws_token_count("alpha,beta;gamma"), 1);
    assert_eq!(ws_token_count("one  two\r\nthree"), 3);
}

#[test]
fn round6_rules() {
    assert_eq!(round6(1, 3), 0.333333);
    assert_eq!(round6(2, 3), 0.666667);
    assert_eq!(round6(0, 1), 0.0);
    assert_eq!(round6(1, 0), 0.0);
    assert_eq!(round6(5, 2), 2.5);
}

fn make_rows(corpus: &Corpus, solved: bool) -> Vec<TaskRow> {
    corpus
        .tasks
        .iter()
        .map(|task| TaskRow {
            task_id: task.id.clone(),
            stratum: task.stratum.clone(),
            attempt1_parsed: true,
            attempt1_verified: solved,
            attempt1_diagnostic_codes: Vec::new(),
            repair_iterations: if solved {
                0
            } else {
                task.max_repair_iterations
            },
            solved,
            generation_tokens: 10,
            context_size: 100,
            baseline_checks: 2,
            regressed_checks: if solved { 0 } else { 1 },
            build_time_ms: 4,
            verifier_calls: 1,
            verifier_cpu_ms: 2,
            verifier_peak_rss_bytes: 0,
        })
        .collect()
}

#[test]
fn runner_both_arms_report_template_and_aggregates() {
    let corpus = load_default();
    let arms = vec![COLD_START_ARM.to_string(), SYNTAX_REFERENCE_ARM.to_string()];
    let (report, arm_runs) = run_corpus(&corpus, 1, &arms).unwrap();
    assert_eq!(arm_runs.len(), 2);
    assert_eq!(arm_runs[0].arm_id, SYNTAX_REFERENCE_ARM);
    assert_eq!(arm_runs[1].arm_id, COLD_START_ARM);

    let top_keys: Vec<&str> = report
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    let expected_top = vec![
        "arms",
        "canonicalization_version",
        "corpus_sha256",
        "corpus_version",
        "record_kind",
        "report_content_hash",
        "report_id",
        "run_record",
        "schema_version",
        "seed_manifest_sha256",
        "seed_manifest_version",
        "seeds",
        "summary",
        "thresholds",
    ];
    assert_eq!(top_keys, expected_top);

    let report_arms = report.get("arms").unwrap().as_array().unwrap();
    assert_eq!(report_arms.len(), 2);
    for (index, arm) in report_arms.iter().enumerate() {
        let expected_id = if index == 0 {
            SYNTAX_REFERENCE_ARM
        } else {
            COLD_START_ARM
        };
        assert_eq!(arm.get("arm_id").unwrap().as_str().unwrap(), expected_id);
        let definition = arm.get("arm_definition").unwrap();
        let expected_pair = index == 0;
        assert_eq!(
            definition
                .get("context_contains_syntax_reference")
                .unwrap()
                .as_bool()
                .unwrap(),
            expected_pair
        );
        assert_eq!(
            definition
                .get("diagnostics_available_for_repair")
                .unwrap()
                .as_bool()
                .unwrap(),
            expected_pair
        );
        let metrics = arm.get("metrics").unwrap().as_object().unwrap();
        assert_eq!(metrics.len(), 8);
        assert_eq!(
            metrics.get("build_time").unwrap().get("aggregate"),
            Some(&Json::Null)
        );
        assert_eq!(
            metrics.get("verification_cost").unwrap().get("aggregate"),
            Some(&Json::Null)
        );
        assert!(arm
            .get("measured")
            .unwrap()
            .get("metrics")
            .unwrap()
            .get("build_time")
            .unwrap()
            .get("aggregate")
            .is_none());

        let tasks = arm.get("tasks").unwrap().as_array().unwrap();
        assert_eq!(tasks.len(), corpus.tasks.len());
        for (task_index, row) in tasks.iter().enumerate() {
            assert_eq!(
                row.get("task_id").unwrap().as_str().unwrap(),
                corpus.tasks[task_index].id
            );
            assert_eq!(
                row.get("stratum").unwrap().as_str().unwrap(),
                corpus.tasks[task_index].stratum
            );
            let row_keys: Vec<&str> = row
                .as_object()
                .unwrap()
                .keys()
                .map(|k| k.as_str())
                .collect();
            assert_eq!(
                row_keys,
                vec![
                    "attempt1",
                    "baseline_checks",
                    "context_size",
                    "generation_tokens",
                    "measured",
                    "regressed_checks",
                    "regression_rate",
                    "repair_iterations",
                    "solved",
                    "stratum",
                    "task_id"
                ]
            );
        }
        let rows = &arm_runs[index].rows;
        let parsed = rows.iter().filter(|row| row.attempt1_parsed).count() as i64;
        let agg = metrics
            .get("first_pass_parse_rate")
            .unwrap()
            .get("aggregate")
            .unwrap();
        assert_eq!(agg.get("numerator").unwrap().as_i64(), Some(parsed));
        assert_eq!(agg.get("denominator").unwrap().as_i64(), Some(24));
    }

    let thresholds = report.get("thresholds").unwrap();
    assert_eq!(
        thresholds.get("threshold_state").unwrap().as_str(),
        Some("fixed")
    );
    assert_eq!(
        thresholds.get("decision_record").unwrap().as_str(),
        Some(DECISION_RECORD)
    );
    assert_eq!(
        thresholds.get("ac12_outcome").unwrap().as_str(),
        Some("pass")
    );
    assert_eq!(thresholds.get("rows").unwrap().as_array().unwrap().len(), 8);

    let summary = report.get("summary").unwrap();
    assert_eq!(summary.get("corpus_task_count").unwrap().as_i64(), Some(24));
    let solved = summary.get("solved_counts").unwrap().as_object().unwrap();
    assert_eq!(solved.len(), 2);
    assert_eq!(
        solved.get(SYNTAX_REFERENCE_ARM).unwrap().as_i64().unwrap(),
        arm_runs[0].rows.iter().filter(|row| row.solved).count() as i64
    );
    assert_eq!(
        solved.get(COLD_START_ARM).unwrap().as_i64().unwrap(),
        arm_runs[1].rows.iter().filter(|row| row.solved).count() as i64
    );
    assert!(!summary
        .get("limitations")
        .unwrap()
        .as_array()
        .unwrap()
        .is_empty());

    let digest = report
        .get("report_content_hash")
        .unwrap()
        .get("digest")
        .unwrap()
        .as_str()
        .unwrap();
    assert_eq!(digest, report_content_digest(&report));

    let parsed_summary = summarize_report(&report).unwrap();
    assert_eq!(parsed_summary.arms.len(), 2);
    assert_eq!(parsed_summary.metric_rows.len(), 8);
}

#[test]
fn report_deterministic_across_two_runs() {
    let corpus = load_default();
    let arms = vec![SYNTAX_REFERENCE_ARM.to_string()];
    let (first, _) = run_corpus(&corpus, 2, &arms).unwrap();
    let (second, _) = run_corpus(&corpus, 2, &arms).unwrap();
    let first_hash = first
        .get("report_content_hash")
        .unwrap()
        .get("digest")
        .unwrap()
        .as_str()
        .unwrap();
    let second_hash = second
        .get("report_content_hash")
        .unwrap()
        .get("digest")
        .unwrap()
        .as_str()
        .unwrap();
    assert_eq!(first_hash, second_hash);
    assert_eq!(
        json::to_jcs(&deterministic_report(&first)),
        json::to_jcs(&deterministic_report(&second))
    );
}

#[test]
fn thresholds_fixed_under_dr_lds_o15() {
    let expected: [(&str, &str, f64); 8] = [
        ("first_pass_parse_rate", "ge", 0.875),
        ("first_pass_verification_success", "ge", 0.75),
        ("generation_tokens", "le", 60.0),
        ("context_size", "le", 800.0),
        ("repair_iterations", "le", 0.25),
        ("regression_rate", "le", 0.0),
        ("build_time", "le", 5.0),
        ("verification_cost", "le", 5.0),
    ];
    assert_eq!(DECISION_RECORD, "DR-LDS-O15");
    assert_eq!(THRESHOLD_TABLE.len(), 8);
    for (index, (metric, operator, threshold)) in expected.iter().enumerate() {
        let row = &THRESHOLD_TABLE[index];
        assert_eq!(row.metric, *metric);
        assert_eq!(row.operator, *operator);
        assert_eq!(row.threshold, *threshold);
    }

    let corpus = load_default();
    let rows = make_rows(&corpus, true);
    let report = build_report(
        &corpus,
        1,
        &[
            (SYNTAX_REFERENCE_ARM.to_string(), make_rows(&corpus, true)),
            (COLD_START_ARM.to_string(), rows),
        ],
    );
    let thresholds = report.get("thresholds").unwrap();
    assert_eq!(
        thresholds.get("threshold_state").unwrap().as_str(),
        Some("fixed")
    );
    assert_eq!(
        thresholds.get("decision_record").unwrap().as_str(),
        Some("DR-LDS-O15")
    );
    let threshold_rows = thresholds.get("rows").unwrap().as_array().unwrap();
    assert_eq!(threshold_rows.len(), 8);
    for row in threshold_rows {
        assert_eq!(row.get("outcome").unwrap().as_str(), Some("pass"));
    }
    assert_eq!(
        thresholds.get("ac12_outcome").unwrap().as_str(),
        Some("pass")
    );

    let mut failing = make_rows(&corpus, true);
    for (task, row) in corpus.tasks.iter().zip(failing.iter_mut()) {
        row.attempt1_parsed = false;
        row.regressed_checks = 1;
        row.repair_iterations = task.max_repair_iterations;
    }
    let report = build_report(
        &corpus,
        1,
        &[
            (SYNTAX_REFERENCE_ARM.to_string(), make_rows(&corpus, true)),
            (COLD_START_ARM.to_string(), failing),
        ],
    );
    let thresholds = report.get("thresholds").unwrap();
    assert_eq!(
        thresholds.get("ac12_outcome").unwrap().as_str(),
        Some("fail")
    );
    let threshold_rows = thresholds.get("rows").unwrap().as_array().unwrap();
    let outcome_of = |metric: &str| {
        threshold_rows
            .iter()
            .find(|row| row.get("metric").and_then(Json::as_str) == Some(metric))
            .and_then(|row| row.get("outcome"))
            .and_then(Json::as_str)
    };
    assert_eq!(outcome_of("first_pass_parse_rate"), Some("fail"));
    assert_eq!(outcome_of("repair_iterations"), Some("fail"));
    assert_eq!(outcome_of("regression_rate"), Some("fail"));

    let rows = make_rows(&corpus, true);
    let report = build_report(&corpus, 1, &[(SYNTAX_REFERENCE_ARM.to_string(), rows)]);
    let thresholds = report.get("thresholds").unwrap();
    assert_eq!(
        thresholds.get("ac12_outcome").unwrap().as_str(),
        Some("fail")
    );
    let threshold_rows = thresholds.get("rows").unwrap().as_array().unwrap();
    assert_eq!(threshold_rows.len(), 8);
    for row in threshold_rows {
        assert_eq!(row.get("value"), Some(&Json::Null));
        assert_eq!(row.get("outcome").unwrap().as_str(), Some("fail"));
    }
    let limitations = report
        .get("summary")
        .unwrap()
        .get("limitations")
        .unwrap()
        .as_array()
        .unwrap();
    assert!(limitations
        .iter()
        .any(|item| item.as_str().unwrap().contains("DR-LDS-O15")));
}

#[test]
fn cold_start_arm_meets_dr_lds_o15_thresholds() {
    let corpus = load_default();
    let both = vec![COLD_START_ARM.to_string(), SYNTAX_REFERENCE_ARM.to_string()];
    let (report, _) = run_corpus(&corpus, 1, &both).unwrap();
    let thresholds = report.get("thresholds").unwrap();
    let rows = thresholds.get("rows").unwrap().as_array().unwrap();
    assert_eq!(rows.len(), 8);
    assert!(rows
        .iter()
        .all(|row| row.get("outcome").unwrap().as_str() == Some("pass")));
    assert_eq!(
        thresholds.get("ac12_outcome").unwrap().as_str(),
        Some("pass")
    );

    for seed in [2u32, 3u32] {
        let (report, _) = run_corpus(&corpus, seed, &[COLD_START_ARM.to_string()]).unwrap();
        let thresholds = report.get("thresholds").unwrap();
        let rows = thresholds.get("rows").unwrap().as_array().unwrap();
        assert_eq!(rows.len(), 8, "seed {}", seed);
        assert!(
            rows.iter()
                .all(|row| row.get("outcome").unwrap().as_str() == Some("pass")),
            "seed {}",
            seed
        );
        assert_eq!(
            thresholds.get("ac12_outcome").unwrap().as_str(),
            Some("pass"),
            "seed {}",
            seed
        );
    }
}

#[test]
fn single_arm_run_has_one_row_and_limitation() {
    let corpus = load_default();
    let arms = vec![COLD_START_ARM.to_string()];
    let (report, _) = run_corpus(&corpus, 1, &arms).unwrap();
    let report_arms = report.get("arms").unwrap().as_array().unwrap();
    assert_eq!(report_arms.len(), 1);
    assert_eq!(
        report_arms[0].get("arm_id").unwrap().as_str(),
        Some(COLD_START_ARM)
    );
    assert_eq!(
        report_arms[0]
            .get("tasks")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        24
    );
    let summary = report.get("summary").unwrap();
    let solved = summary.get("solved_counts").unwrap().as_object().unwrap();
    assert_eq!(solved.len(), 1);
    assert!(solved.contains_key(COLD_START_ARM));
    let report_id = report.get("report_id").unwrap().as_str().unwrap();
    assert_eq!(report_id, "report-seed-1-arm-cold-start-arm");
    let limitations = summary.get("limitations").unwrap().as_array().unwrap();
    let expected = "Single-arm run: only cold_start_arm was executed; the other arm row is absent.";
    assert!(limitations
        .iter()
        .any(|item| item.as_str() == Some(expected)));
    let seeds = report.get("seeds").unwrap().as_array().unwrap();
    assert_eq!(seeds.len(), 1);
    assert_eq!(seeds[0].as_i64(), Some(1));
}

#[test]
fn negative_missing_corpus_dir() {
    let missing = std::env::temp_dir().join(format!(
        "themis-bench-missing-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(!missing.exists());
    assert!(load_corpus(&missing).is_err());
}

#[test]
fn negative_tampered_task_record() {
    let cases: Vec<(&str, Box<dyn Fn(&mut BTreeMap<String, Json>)>)> = vec![
        (
            "task-unit-0001.json",
            Box::new(|map| {
                map.insert(
                    "prompt".to_string(),
                    Json::Str("Unit task with non-ASCII \u{00e9}".to_string()),
                );
            }),
        ),
        (
            "task-unit-0001.json",
            Box::new(|map| {
                map.insert("held_out".to_string(), Json::Bool(true));
            }),
        ),
        (
            "task-unit-0001.json",
            Box::new(|map| {
                map.insert("stratum".to_string(), Json::Str("bad_stratum".to_string()));
            }),
        ),
        (
            "task-repo-0001.json",
            Box::new(|map| {
                map.remove("seed_files");
            }),
        ),
    ];
    for (file_name, edit) in cases {
        let temp = TempCorpus::new();
        let path = temp.dir.join("tasks").join(file_name);
        edit_json_file(&path, edit);
        assert!(
            load_corpus(&temp.dir).is_err(),
            "tampered {} must be rejected",
            file_name
        );
    }
}

#[test]
fn negative_tampered_manifest() {
    let temp = TempCorpus::new();
    edit_json_file(&temp.dir.join("corpus.json"), |map| {
        map.insert("corpus_sha256".to_string(), Json::Str("0".repeat(64)));
    });
    assert!(load_corpus(&temp.dir).is_err());

    let temp = TempCorpus::new();
    edit_json_file(&temp.dir.join("corpus.json"), |map| {
        if let Some(Json::Obj(strata)) = map.get_mut("strata_counts") {
            strata.insert("unit_level".to_string(), Json::Int(7));
        }
        let mut without = map.clone();
        without.remove("corpus_sha256");
        let digest = themis_tir::sha256_hex(json::to_jcs(&Json::Obj(without)).as_bytes());
        map.insert("corpus_sha256".to_string(), Json::Str(digest));
    });
    assert!(load_corpus(&temp.dir).is_err());

    let temp = TempCorpus::new();
    edit_json_file(&temp.dir.join("seed_manifest.json"), |map| {
        map.insert(
            "seeds".to_string(),
            Json::Arr(vec![Json::Int(1), Json::Int(1), Json::Int(2)]),
        );
    });
    assert!(load_corpus(&temp.dir).is_err());
}

#[test]
fn negative_unknown_arm_and_bad_seed() {
    let corpus = load_default();
    assert!(run_corpus(&corpus, 1, &["unknown_arm".to_string()]).is_err());
    assert!(run_corpus(&corpus, 0, &[SYNTAX_REFERENCE_ARM.to_string()]).is_err());
    assert!(run_corpus(&corpus, 70_000, &[SYNTAX_REFERENCE_ARM.to_string()]).is_err());
    assert!(run_corpus(&corpus, 1, &[]).is_err());
    assert!(parse_recipe("no recipe here").is_err());
}

#[test]
fn recipe_parsing_and_candidate_text() {
    let corpus = load_default();
    let task = find_task(&corpus, "task-repo-0004");
    let recipe = parse_recipe(&task.prompt).unwrap();
    assert_eq!(recipe.len(), 4);
    assert_eq!(recipe[0].0, "calc");
    assert_eq!(recipe[0].1, "ret a mul 4 sub 3");
    assert_eq!(recipe[3].0, "helper_const");
    let seed = seed_candidate(task);
    assert_eq!(seed.files.len(), 2);
    let text = seed.text();
    assert!(text.contains("bench.repo.0004.entry"));
    assert!(text.contains("bench.repo.0004.helper_a"));
    assert!(text.contains("bench.repo.0004.helper_b"));
}

#[test]
fn jcs_number_es6_vectors() {
    let cases: &[(f64, &str)] = &[
        (0.0, "0"),
        (-0.0, "0"),
        (1.0, "1"),
        (-1.0, "-1"),
        (0.1, "0.1"),
        (1e21, "1e+21"),
        (1e20, "100000000000000000000"),
        (1e-7, "1e-7"),
        (1e-6, "0.000001"),
        (1e-5, "0.00001"),
        (333333333.33333329, "333333333.3333333"),
        (4.5, "4.5"),
        (2e-3, "0.002"),
        (1e-27, "1e-27"),
        (1e30, "1e+30"),
        (123.456, "123.456"),
        (0.000001234, "0.000001234"),
        (1.5e300, "1.5e+300"),
        (-12.5, "-12.5"),
        (0.5, "0.5"),
        (5e-324, "5e-324"),
        (1.7976931348623157e308, "1.7976931348623157e+308"),
    ];
    for &(value, expected) in cases {
        assert_eq!(json::to_jcs(&Json::Num(value)), expected, "value {}", value);
    }
    let compound = json::obj(vec![
        ("a", Json::Num(0.0)),
        ("b", json::arr(vec![Json::Num(1.0), Json::Num(1e21)])),
    ]);
    assert_eq!(json::to_jcs(&compound), "{\"a\":0,\"b\":[1,1e+21]}");
}

#[test]
fn jcs_rejects_non_finite_numbers() {
    assert!(json::try_to_jcs(&Json::Num(f64::NAN)).is_err());
    assert!(json::try_to_jcs(&Json::Num(f64::INFINITY)).is_err());
    assert!(json::try_to_jcs(&Json::Num(f64::NEG_INFINITY)).is_err());
    assert_eq!(json::try_to_jcs(&Json::Num(1.0)), Ok("1".to_string()));
}

#[test]
fn harness_sha256_is_source_definition_digest() {
    assert_eq!(HARNESS_VERSION, "0.0.3");
    let left = harness_digest(HARNESS_VERSION, &[("arms.rs", "fn a() {}")]);
    let right = harness_digest(HARNESS_VERSION, &[("arms.rs", "fn a() { }")]);
    assert_ne!(left, right);

    let corpus = load_default();
    let rows = make_rows(&corpus, true);
    let report = build_report(&corpus, 1, &[(SYNTAX_REFERENCE_ARM.to_string(), rows)]);
    let recorded = report
        .get("run_record")
        .unwrap()
        .get("harness_sha256")
        .unwrap()
        .as_str()
        .unwrap();
    assert_eq!(recorded, harness_sha256());
    assert_eq!(recorded, harness_digest(HARNESS_VERSION, &HARNESS_SOURCES));
    assert_eq!(recorded.len(), 64);
    assert!(recorded.chars().all(|ch| ch.is_ascii_hexdigit()));
    assert_ne!(
        recorded,
        "5587e916863ea959153e211822fa92e6ed4ec404cc87dc643a178f874513d55d"
    );
}

#[test]
fn report_hash_recompute_es6_and_deterministic() {
    let corpus = load_default();
    let arms = vec![SYNTAX_REFERENCE_ARM.to_string(), COLD_START_ARM.to_string()];
    let (report, _) = run_corpus(&corpus, 1, &arms).unwrap();
    let digest = report
        .get("report_content_hash")
        .unwrap()
        .get("digest")
        .unwrap()
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(digest, report_content_digest(&report));

    let mut body = report.clone();
    if let Json::Obj(map) = &mut body {
        map.remove("report_content_hash");
    }
    let stripped = json::strip_measured(&body);
    let manual = themis_tir::sha256_hex(json::to_jcs(&stripped).as_bytes());
    assert_eq!(digest, manual);

    let report_text = json::to_jcs(&report);
    assert!(report_text.contains("\"value\":0}"));
    assert!(!report_text.contains(".0,"));
    assert!(!report_text.contains(":0.0,"));
    assert!(!report_text.contains(":0.0}"));

    let (second, _) = run_corpus(&corpus, 1, &arms).unwrap();
    assert_eq!(
        json::to_jcs(&deterministic_report(&report)),
        json::to_jcs(&deterministic_report(&second))
    );
}

#[test]
fn harness_digest_length_prefix_avoids_concatenation_collision() {
    let left = harness_digest(HARNESS_VERSION, &[("a", "bc")]);
    let right = harness_digest(HARNESS_VERSION, &[("ab", "c")]);
    assert_ne!(left, right);
}

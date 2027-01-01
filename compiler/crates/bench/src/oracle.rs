use std::collections::BTreeSet;
use std::time::Instant;

use themis_parser::parse_module;
use themis_tir::canonical_json;
use themis_tir_lower::lower_source;
use themis_verify::{verify_bytes, Verdict};
use themis_vm::Value as VmValue;

use crate::corpus::{CheckKind, Task};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub entry: String,
    pub files: Vec<(String, String)>,
}

impl Candidate {
    pub fn text(&self) -> String {
        let mut parts: Vec<&str> = Vec::with_capacity(self.files.len() + 1);
        parts.push(self.entry.as_str());
        for (_, source) in &self.files {
            parts.push(source.as_str());
        }
        parts.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvalResult {
    pub parse_ok: bool,
    pub typecheck_ok: bool,
    pub tir_ok: bool,
    pub verify_ok: bool,
    pub build_ok: bool,
    pub run_ok: bool,
    pub check_results: Vec<(String, bool)>,
    pub diag_codes: Vec<String>,
    pub build_ms: i64,
    pub verifier_calls: i64,
    pub verifier_ms: i64,
}

pub fn seed_candidate(task: &Task) -> Candidate {
    Candidate {
        entry: task.seed_program.clone(),
        files: task.seed_files.clone(),
    }
}

fn record_diagnostics(
    diag_codes: &mut BTreeSet<String>,
    diagnostics: &[themis_parser::Diagnostic],
) {
    for diagnostic in diagnostics {
        diag_codes.insert(diagnostic.code.clone());
    }
}

struct RunOutcome {
    exit_code: i64,
    stdout: String,
}

fn run_tir(tir: &themis_tir::Value) -> Option<RunOutcome> {
    let exec = match themis_tir_opt::eval::document_to_vm(tir) {
        Ok(exec) => exec,
        Err(_) => {
            return Some(RunOutcome {
                exit_code: 1,
                stdout: String::new(),
            })
        }
    };
    let result = themis_vm::eval(&exec.module, &exec.entry_function, &[]);
    match result {
        Ok(VmValue::I64(number)) => Some(RunOutcome {
            exit_code: 0,
            stdout: number.to_string(),
        }),
        Ok(VmValue::Unit) => Some(RunOutcome {
            exit_code: 0,
            stdout: String::new(),
        }),
        Ok(VmValue::Bool(value)) => Some(RunOutcome {
            exit_code: 0,
            stdout: if value { "true" } else { "false" }.to_string(),
        }),
        // A text result is printed as its bytes (lossy UTF-8 for the string
        // stdout of the run oracle). Bytes and function values have no
        // printable main result, so they fail the run check.
        Ok(VmValue::Text(bytes)) => Some(RunOutcome {
            exit_code: 0,
            stdout: String::from_utf8_lossy(&bytes).to_string(),
        }),
        Ok(VmValue::Bytes(_)) | Ok(VmValue::Fn(_)) => Some(RunOutcome {
            exit_code: 1,
            stdout: String::new(),
        }),
        Err(_) => Some(RunOutcome {
            exit_code: 1,
            stdout: String::new(),
        }),
    }
}

pub fn evaluate(task: &Task, cand: &Candidate) -> EvalResult {
    let mut diag_codes: BTreeSet<String> = BTreeSet::new();

    let mut sources: Vec<(String, String)> = Vec::with_capacity(cand.files.len() + 1);
    sources.push(("main.themis".to_string(), cand.entry.clone()));
    for (path, source) in &cand.files {
        sources.push((path.clone(), source.clone()));
    }

    let mut parse_ok = true;
    for (path, source) in &sources {
        let parsed = parse_module(source.as_bytes(), path);
        if !(parsed.ok && parsed.diagnostics.is_empty()) {
            parse_ok = false;
        }
        record_diagnostics(&mut diag_codes, &parsed.diagnostics);
    }

    let typecheck_ok = if parse_ok {
        let checked = themis_typeck::check_sources(&sources);
        record_diagnostics(&mut diag_codes, &checked.diagnostics);
        checked.ok
            && checked
                .diagnostics
                .iter()
                .all(|diag| diag.severity != "error")
    } else {
        false
    };

    let outcome = lower_source("main.themis", &cand.entry, None);
    record_diagnostics(&mut diag_codes, &outcome.diagnostics);
    let tir_ok = outcome.ok && outcome.tir.is_some();

    let mut verify_ok = false;
    let mut verifier_calls = 0i64;
    let mut verifier_ms = 0i64;
    if tir_ok {
        if let Some(tir) = outcome.tir.as_ref() {
            if let Ok(bytes) = canonical_json(tir) {
                let started = Instant::now();
                let report = verify_bytes(&bytes);
                verifier_ms += started.elapsed().as_millis() as i64;
                verifier_calls += 1;
                verify_ok = report.verdict == Verdict::Pass;
                for diagnostic in &report.diagnostics {
                    diag_codes.insert(diagnostic.code.as_str().to_string());
                }
            }
        }
    }

    let has_build_check = task
        .checks
        .iter()
        .any(|check| check.kind == CheckKind::Build);
    let mut build_ok = tir_ok;
    let mut build_ms = 0i64;
    if tir_ok && has_build_check {
        if let Some(tir) = outcome.tir.as_ref() {
            let started = Instant::now();
            let lowered = themis_llvm::lower_document(tir);
            build_ms += started.elapsed().as_millis() as i64;
            match lowered {
                Ok(lowered) => {
                    let artifact_hash = themis_tir::sha256_hex(lowered.ir.as_bytes());
                    build_ok = !lowered.ir.is_empty() && !artifact_hash.is_empty();
                }
                Err(error) => {
                    build_ok = false;
                    diag_codes.insert(error.code);
                }
            }
        } else {
            build_ok = false;
        }
    }

    let has_run_check = task.checks.iter().any(|check| check.kind == CheckKind::Run);
    let mut run_ok = tir_ok;
    if has_run_check {
        run_ok = false;
        if tir_ok {
            if let Some(tir) = outcome.tir.as_ref() {
                if let Some(outcome) = run_tir(tir) {
                    let run_checks: Vec<_> = task
                        .checks
                        .iter()
                        .filter(|check| check.kind == CheckKind::Run)
                        .collect();
                    let mut all_ok = true;
                    for check in &run_checks {
                        let code_ok = Some(outcome.exit_code) == check.expected_exit_code;
                        let stdout_ok = match &check.expected_stdout {
                            Some(expected) => outcome.stdout == *expected,
                            None => true,
                        };
                        if !(code_ok && stdout_ok) {
                            all_ok = false;
                        }
                    }
                    run_ok = all_ok;
                }
            }
        }
    }

    let mut check_results = Vec::with_capacity(task.checks.len());
    for check in &task.checks {
        let actual = match check.kind {
            CheckKind::Parse => parse_ok,
            CheckKind::Typecheck => typecheck_ok,
            CheckKind::TirVerify => verify_ok,
            CheckKind::Build => build_ok,
            CheckKind::Run => run_ok,
        };
        check_results.push((check.check_id.clone(), actual == check.expect_pass));
    }

    EvalResult {
        parse_ok,
        typecheck_ok,
        tir_ok,
        verify_ok,
        build_ok,
        run_ok,
        check_results,
        diag_codes: diag_codes.into_iter().collect(),
        build_ms,
        verifier_calls,
        verifier_ms,
    }
}

pub fn all_checks_pass(eval: &EvalResult, task: &Task) -> bool {
    eval.check_results.len() == task.checks.len()
        && eval.check_results.iter().all(|(_, passed)| *passed)
}

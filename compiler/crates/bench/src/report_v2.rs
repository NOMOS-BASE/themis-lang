//! Benchmark report schema version 2.0 (`themis.benchmark_report.v2`): the
//! closed two deterministic arms plus the external model-backed arm, with the
//! model identity and transcript hash recorded in `model_run`.
//!
//! Report schema version 1.0 (`themis.benchmark_report.v1`) stays the record
//! of the two deterministic arms and is built by `report.rs` unchanged. The
//! eight fixed threshold rows and their operators are the same in both schema
//! versions; schema version 2.0 evaluates them against the candidate arm
//! `model_runner_arm`.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use themis_tir::sha256_hex;

use crate::arms::{COLD_START_ARM, SYNTAX_REFERENCE_ARM};
use crate::corpus::{Corpus, STRATA};
use crate::json::{self, Json};
use crate::model::{MODEL_ARM_ID, PROTOCOL_VERSION, STUB_RUNNER};
use crate::model_run::ModelRun;
use crate::report::{
    build_arm_row, harness_digest, TaskRow, AGENT_API_SCHEMA_VERSION, COMPILER_REVISION,
    DECISION_RECORD, THRESHOLD_TABLE, VERIFIER_RULESET,
};

/// Harness version of a report schema 2.0 run. The two-arm schema 1.0 report
/// keeps harness version `0.0.3` and its definition digest over the six
/// schema 1.0 definition sources; schema 2.0 adds the model-runner definition
/// sources and bumps the harness version.
pub const HARNESS_VERSION_V2: &str = "0.1.0";

pub const HARNESS_SOURCES_V2: [(&str, &str); 9] = [
    ("arms.rs", include_str!("arms.rs")),
    ("metrics.rs", include_str!("metrics.rs")),
    ("oracle.rs", include_str!("oracle.rs")),
    ("prng.rs", include_str!("prng.rs")),
    ("corpus.rs", include_str!("corpus.rs")),
    ("runner.rs", include_str!("runner.rs")),
    ("model.rs", include_str!("model.rs")),
    ("model_run.rs", include_str!("model_run.rs")),
    ("report_v2.rs", include_str!("report_v2.rs")),
];

pub fn harness_sha256_v2() -> String {
    harness_digest(HARNESS_VERSION_V2, &HARNESS_SOURCES_V2)
}

fn arm_definition_v2(arm: &str) -> Json {
    match arm {
        SYNTAX_REFERENCE_ARM | MODEL_ARM_ID => json::obj(vec![
            ("context_contains_syntax_reference", Json::Bool(true)),
            ("diagnostics_available_for_repair", Json::Bool(true)),
        ]),
        _ => json::obj(vec![
            ("context_contains_syntax_reference", Json::Bool(false)),
            ("diagnostics_available_for_repair", Json::Bool(false)),
        ]),
    }
}

fn build_arm_row_v2(corpus: &Corpus, arm: &str, rows: &[TaskRow]) -> Json {
    let mut row = build_arm_row(corpus, arm, rows);
    if arm == MODEL_ARM_ID || arm == SYNTAX_REFERENCE_ARM || arm == COLD_START_ARM {
        if let Json::Obj(map) = &mut row {
            map.insert("arm_definition".to_string(), arm_definition_v2(arm));
        }
    }
    row
}

fn candidate_metric_value(arm: &Json, def: &crate::report::ThresholdRowDef) -> Option<f64> {
    let value = if def.measured {
        arm.get("measured")
            .and_then(|measured| measured.get("metrics"))
            .and_then(|metrics| metrics.get(def.metric))
            .and_then(|metric| metric.get("value"))
    } else {
        arm.get("metrics")
            .and_then(|metrics| metrics.get(def.metric))
            .and_then(|metric| metric.get("aggregate"))
            .and_then(|aggregate| aggregate.get("value"))
    };
    match value {
        Some(Json::Num(number)) => Some(*number),
        _ => None,
    }
}

/// The eight DR-LDS-O15 rows evaluated on the candidate arm of a schema 2.0
/// report, `model_runner_arm`. Table, operators and thresholds are unchanged
/// from schema 1.0.
pub fn build_thresholds_v2(arms: &[Json]) -> Json {
    let candidate = arms
        .iter()
        .find(|arm| arm.get("arm_id").and_then(Json::as_str) == Some(MODEL_ARM_ID));
    let mut rows = Vec::with_capacity(THRESHOLD_TABLE.len());
    let mut all_pass = true;
    for def in &THRESHOLD_TABLE {
        let value = candidate.and_then(|arm| candidate_metric_value(arm, def));
        let passed = match (value, def.operator) {
            (Some(value), "ge") => value >= def.threshold,
            (Some(value), "le") => value <= def.threshold,
            _ => false,
        };
        if !passed {
            all_pass = false;
        }
        rows.push(json::obj(vec![
            ("metric", json::str_(def.metric)),
            ("operator", json::str_(def.operator)),
            ("threshold", Json::Num(def.threshold)),
            ("value", value.map(Json::Num).unwrap_or(Json::Null)),
            ("outcome", json::str_(if passed { "pass" } else { "fail" })),
        ]));
    }
    json::obj(vec![
        ("threshold_state", json::str_("fixed")),
        ("decision_record", json::str_(DECISION_RECORD)),
        ("rows", Json::Arr(rows)),
        (
            "ac12_outcome",
            json::str_(if all_pass { "pass" } else { "fail" }),
        ),
    ])
}

fn utc_timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let day_seconds = seconds % 86_400;
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hour, minute, second
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

fn host_name() -> String {
    match std::env::var("HOSTNAME") {
        Ok(value) if !value.is_empty() => {
            if value
                .chars()
                .all(|ch| ch == ' ' || ('\x21'..='\x7e').contains(&ch))
            {
                value
            } else {
                "unknown".to_string()
            }
        }
        _ => "unknown".to_string(),
    }
}

fn v2_limitations(model: &ModelRun) -> Vec<String> {
    let mut limitations = vec![
        "The model arm is generated by an external runner process through the themis-bench-runner-v1 protocol; generation_tokens are ws-token counts of the candidate text the runner returned, not provider usage records.".to_string(),
        "build check oracle is in-process themis-llvm lowering of canonical TIR (artifact_hash is the SHA-256 of the LLVM IR) rather than an out-of-process native-arm64 clang link; run check oracle is the deterministic themis-tir-opt reference evaluator over themis-vm rather than a native executable.".to_string(),
        "verification_cost is wall-clock milliseconds around verify_bytes and may be 0 at millisecond resolution; verifier_peak_rss_bytes is recorded as 0 because std has no RSS query.".to_string(),
        "Thresholds are fixed by decision record DR-LDS-O15 and evaluated against the candidate arm (model_runner_arm in report schema version 2.0); syntax_reference_arm and cold_start_arm are reference baselines only.".to_string(),
        "A schema 2.0 report records one run of one model runner at one run seed; a nondeterministic model produces a different transcript_sha256 and report_content_hash on each run, and no seed-2 or seed-3 model replication is implied.".to_string(),
    ];
    if model.runner == STUB_RUNNER {
        limitations.push(
            "The model arm used the built-in deterministic stub runner (runner stub): this report is a protocol, schema and threshold baseline, not a real language-model baseline.".to_string(),
        );
    }
    limitations
}

pub fn build_report_v2(
    corpus: &Corpus,
    seed: u32,
    arm_rows: &[(String, Vec<TaskRow>)],
    model: &ModelRun,
) -> Json {
    let report_id = format!("report-seed-{}-arm-model", seed);
    let harness_sha256 = harness_sha256_v2();

    let oracle = json::obj(vec![
        ("compiler_revision", json::str_(COMPILER_REVISION)),
        (
            "tir_schema_version",
            json::str_(themis_tir::TIR_SCHEMA_VERSION),
        ),
        ("verifier_ruleset", json::str_(VERIFIER_RULESET)),
        (
            "diagnostics_schema_version",
            json::str_(themis_parser::DIAGNOSTIC_SCHEMA_VERSION),
        ),
        (
            "agent_api_schema_version",
            json::str_(AGENT_API_SCHEMA_VERSION),
        ),
    ]);
    let run_record = json::obj(vec![
        ("harness_version", json::str_(HARNESS_VERSION_V2)),
        ("harness_sha256", json::str_(&harness_sha256)),
        ("oracle", oracle),
        (
            "measured",
            json::obj(vec![
                ("recorded_at_utc", json::str_(&utc_timestamp())),
                ("host", json::str_(&host_name())),
            ]),
        ),
    ]);

    let model_run = json::obj(vec![
        ("protocol_version", json::str_(PROTOCOL_VERSION)),
        ("runner", json::str_(&model.runner)),
        ("model_identity", model.identity.to_json()),
        ("transcript", Json::Arr(model.transcript.clone())),
        ("transcript_sha256", json::str_(&model.transcript_sha256)),
    ]);

    let arms: Vec<Json> = arm_rows
        .iter()
        .map(|(arm, rows)| build_arm_row_v2(corpus, arm, rows))
        .collect();
    let thresholds = build_thresholds_v2(&arms);

    let mut strata_counts = BTreeMap::new();
    for stratum in STRATA {
        strata_counts.insert(stratum.to_string(), 0i64);
    }
    for task in &corpus.tasks {
        *strata_counts.entry(task.stratum.clone()).or_insert(0) += 1;
    }
    let strata_json = json::obj(
        STRATA
            .iter()
            .map(|key| {
                (
                    *key,
                    Json::Int(strata_counts.get(*key).copied().unwrap_or(0)),
                )
            })
            .collect(),
    );
    let solved_counts = json::obj(
        arm_rows
            .iter()
            .map(|(arm, rows)| {
                let solved = rows.iter().filter(|row| row.solved).count() as i64;
                (arm.as_str(), Json::Int(solved))
            })
            .collect(),
    );
    let summary = json::obj(vec![
        ("corpus_task_count", Json::Int(corpus.tasks.len() as i64)),
        ("strata_task_counts", strata_json),
        ("solved_counts", solved_counts),
        (
            "limitations",
            json::arr(
                v2_limitations(model)
                    .into_iter()
                    .map(|text| json::str_(&text))
                    .collect(),
            ),
        ),
    ]);

    let mut report = json::obj(vec![
        ("record_kind", json::str_("themis.benchmark_report.v2")),
        ("schema_version", json::str_("2.0")),
        ("canonicalization_version", json::str_("jcs-rfc8785-1")),
        ("report_id", json::str_(&report_id)),
        ("corpus_version", json::str_(&corpus.corpus_version)),
        ("corpus_sha256", json::str_(&corpus.corpus_sha256)),
        (
            "seed_manifest_version",
            json::str_(&corpus.seed_manifest_version),
        ),
        (
            "seed_manifest_sha256",
            json::str_(&corpus.seed_manifest_sha256),
        ),
        ("seeds", json::arr(vec![Json::Int(seed as i64)])),
        ("run_record", run_record),
        ("model_run", model_run),
        ("thresholds", thresholds),
        ("arms", Json::Arr(arms)),
        ("summary", summary),
    ]);

    let digest = crate::report::report_content_digest(&report);
    let content_hash = json::obj(vec![
        ("canonicalization_version", json::str_("jcs-rfc8785-1")),
        ("hash_algorithm", json::str_("sha-256")),
        ("digest", json::str_(&digest)),
    ]);
    if let Json::Obj(map) = &mut report {
        map.insert("report_content_hash".to_string(), content_hash);
    }
    report
}

/// Deterministic projection of a schema 2.0 report: every `measured` member
/// and the measured-class threshold row `value` are removed. The model
/// transcript hashes are deterministic members and stay in the hash body.
pub fn deterministic_report_v2(report: &Json) -> Json {
    json::strip_measured(report)
}

/// Digest of a transcript entry list, exposed for tests and consumers.
pub fn transcript_digest(entries: &[Json]) -> String {
    sha256_hex(json::to_jcs(&Json::Arr(entries.to_vec())).as_bytes())
}

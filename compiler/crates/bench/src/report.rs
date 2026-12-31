use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use themis_tir::sha256_hex;

use crate::arms::{COLD_START_ARM, SYNTAX_REFERENCE_ARM};
use crate::corpus::{Corpus, STRATA};
use crate::json::{self, Json};
use crate::metrics::{aggregate, Aggregate};

pub const HARNESS_VERSION: &str = "0.0.2";

// Arms/oracle definition sources; json.rs and report.rs are excluded to avoid
// self-reference in the digest.
pub const HARNESS_SOURCES: [(&str, &str); 6] = [
    ("arms.rs", include_str!("arms.rs")),
    ("metrics.rs", include_str!("metrics.rs")),
    ("oracle.rs", include_str!("oracle.rs")),
    ("prng.rs", include_str!("prng.rs")),
    ("corpus.rs", include_str!("corpus.rs")),
    ("runner.rs", include_str!("runner.rs")),
];

pub fn harness_digest(harness_version: &str, sources: &[(&str, &str)]) -> String {
    let mut bytes = String::new();
    bytes.push_str("themis-bench-harness\nversion=");
    bytes.push_str(harness_version);
    bytes.push('\n');
    for (name, contents) in sources {
        bytes.push_str("file=");
        bytes.push_str(name);
        bytes.push_str("\nlen=");
        bytes.push_str(&contents.len().to_string());
        bytes.push_str("\n");
        bytes.push_str(contents);
        bytes.push_str("\n");
    }
    sha256_hex(bytes.as_bytes())
}

pub fn harness_sha256() -> String {
    harness_digest(HARNESS_VERSION, &HARNESS_SOURCES)
}
pub const COMPILER_REVISION: &str = "themis-compiler 0.0.1";
pub const VERIFIER_RULESET: &str = "themis-verify.obligations.v2 0.1.0";
pub const AGENT_API_SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, PartialEq)]
pub struct TaskRow {
    pub task_id: String,
    pub stratum: String,
    pub attempt1_parsed: bool,
    pub attempt1_verified: bool,
    pub attempt1_diagnostic_codes: Vec<String>,
    pub repair_iterations: u32,
    pub solved: bool,
    pub generation_tokens: i64,
    pub context_size: i64,
    pub baseline_checks: i64,
    pub regressed_checks: i64,
    pub build_time_ms: i64,
    pub verifier_calls: i64,
    pub verifier_cpu_ms: i64,
    pub verifier_peak_rss_bytes: i64,
}

fn json_aggregate(agg: &Aggregate) -> Json {
    json::obj(vec![
        ("numerator", Json::Int(agg.numerator)),
        ("denominator", Json::Int(agg.denominator)),
        ("value", Json::Num(agg.value)),
    ])
}

fn deterministic_metric(unit: &str, agg: Aggregate) -> Json {
    json::obj(vec![
        ("unit", json::str_(unit)),
        ("class", json::str_("deterministic")),
        ("aggregate", json_aggregate(&agg)),
    ])
}

fn measured_metric(unit: &str) -> Json {
    json::obj(vec![
        ("unit", json::str_(unit)),
        ("class", json::str_("measured")),
        ("aggregate", Json::Null),
    ])
}

fn arm_definition(arm: &str) -> Json {
    match arm {
        SYNTAX_REFERENCE_ARM => json::obj(vec![
            ("context_contains_syntax_reference", Json::Bool(true)),
            ("diagnostics_available_for_repair", Json::Bool(true)),
        ]),
        COLD_START_ARM => json::obj(vec![
            ("context_contains_syntax_reference", Json::Bool(false)),
            ("diagnostics_available_for_repair", Json::Bool(false)),
        ]),
        _ => json::obj(vec![
            ("context_contains_syntax_reference", Json::Bool(false)),
            ("diagnostics_available_for_repair", Json::Bool(false)),
        ]),
    }
}

fn task_row_json(row: &TaskRow) -> Json {
    let attempt1 = json::obj(vec![
        ("parsed", Json::Bool(row.attempt1_parsed)),
        ("verified", Json::Bool(row.attempt1_verified)),
        (
            "diagnostic_codes",
            json::arr(
                row.attempt1_diagnostic_codes
                    .iter()
                    .map(|code| json::str_(code))
                    .collect(),
            ),
        ),
    ]);
    let regression = aggregate(row.regressed_checks, row.baseline_checks);
    json::obj(vec![
        ("task_id", json::str_(&row.task_id)),
        ("stratum", json::str_(&row.stratum)),
        ("attempt1", attempt1),
        ("repair_iterations", Json::Int(row.repair_iterations as i64)),
        ("solved", Json::Bool(row.solved)),
        ("generation_tokens", Json::Int(row.generation_tokens)),
        ("context_size", Json::Int(row.context_size)),
        ("baseline_checks", Json::Int(row.baseline_checks)),
        ("regressed_checks", Json::Int(row.regressed_checks)),
        ("regression_rate", json_aggregate(&regression)),
        (
            "measured",
            json::obj(vec![
                ("build_time_ms", Json::Int(row.build_time_ms)),
                ("verifier_calls", Json::Int(row.verifier_calls)),
                ("verifier_cpu_ms", Json::Int(row.verifier_cpu_ms)),
                (
                    "verifier_peak_rss_bytes",
                    Json::Int(row.verifier_peak_rss_bytes),
                ),
            ]),
        ),
    ])
}

pub fn build_arm_row(corpus: &Corpus, arm: &str, rows: &[TaskRow]) -> Json {
    let _ = corpus;
    let n = rows.len() as i64;
    let parsed = rows.iter().filter(|row| row.attempt1_parsed).count() as i64;
    let verified = rows.iter().filter(|row| row.attempt1_verified).count() as i64;
    let generation_tokens: i64 = rows.iter().map(|row| row.generation_tokens).sum();
    let context_size: i64 = rows.iter().map(|row| row.context_size).sum();
    let repair_iterations: i64 = rows.iter().map(|row| row.repair_iterations as i64).sum();
    let regressed_checks: i64 = rows.iter().map(|row| row.regressed_checks).sum();
    let baseline_checks: i64 = rows.iter().map(|row| row.baseline_checks).sum();
    let build_time_ms: i64 = rows.iter().map(|row| row.build_time_ms).sum();
    let verifier_cpu_ms: i64 = rows.iter().map(|row| row.verifier_cpu_ms).sum();

    let metrics = json::obj(vec![
        (
            "first_pass_parse_rate",
            deterministic_metric("fraction", aggregate(parsed, n)),
        ),
        (
            "first_pass_verification_success",
            deterministic_metric("fraction", aggregate(verified, n)),
        ),
        (
            "generation_tokens",
            deterministic_metric("tokens", aggregate(generation_tokens, n)),
        ),
        (
            "context_size",
            deterministic_metric("tokens", aggregate(context_size, n)),
        ),
        (
            "repair_iterations",
            deterministic_metric("count", aggregate(repair_iterations, n)),
        ),
        (
            "regression_rate",
            deterministic_metric("fraction", aggregate(regressed_checks, baseline_checks)),
        ),
        ("build_time", measured_metric("milliseconds")),
        ("verification_cost", measured_metric("milliseconds")),
    ]);
    let measured = json::obj(vec![(
        "metrics",
        json::obj(vec![
            ("build_time", json_aggregate(&aggregate(build_time_ms, n))),
            (
                "verification_cost",
                json_aggregate(&aggregate(verifier_cpu_ms, n)),
            ),
        ]),
    )]);

    json::obj(vec![
        ("arm_id", json::str_(arm)),
        ("arm_definition", arm_definition(arm)),
        ("metrics", metrics),
        ("measured", measured),
        ("tasks", json::arr(rows.iter().map(task_row_json).collect())),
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
        Ok(value) if !value.is_empty() => value,
        _ => "unknown".to_string(),
    }
}

fn current_limitations(arm_rows: &[(String, Vec<TaskRow>)]) -> Vec<String> {
    let mut limitations = vec![
        "Both arms are deterministic transcript arms: template generators without any model call; they measure the arm strategies, not a language model.".to_string(),
        "build check oracle is in-process themis-llvm lowering of canonical TIR (artifact_hash is the SHA-256 of the LLVM IR) rather than an out-of-process native-arm64 clang link; run check oracle is the deterministic themis-tir-opt reference evaluator over themis-vm rather than a native executable.".to_string(),
        "verification_cost is wall-clock milliseconds around verify_bytes and may be 0 at millisecond resolution; verifier_peak_rss_bytes is recorded as 0 because std has no RSS query.".to_string(),
        "Thresholds are OPEN under O-15: this report is report-only and AC-12 cannot pass until the decision record closing O-15 is written.".to_string(),
    ];
    if arm_rows.len() == 1 {
        limitations.push(format!(
            "Single-arm run: only {} was executed; the other arm row is absent.",
            arm_rows[0].0
        ));
    }
    limitations
}

pub fn report_content_digest(report: &Json) -> String {
    let mut body = report.clone();
    if let Json::Obj(map) = &mut body {
        map.remove("report_content_hash");
    }
    let stripped = json::strip_measured(&body);
    sha256_hex(json::to_jcs(&stripped).as_bytes())
}

pub fn build_report(corpus: &Corpus, seed: u32, arm_rows: &[(String, Vec<TaskRow>)]) -> Json {
    let arm_suffix = if arm_rows.len() == 2 {
        "both".to_string()
    } else if let Some((arm, _)) = arm_rows.first() {
        arm.replace('_', "-")
    } else {
        "none".to_string()
    };
    let report_id = format!("report-seed-{}-arm-{}", seed, arm_suffix);

    let harness_sha256 = harness_sha256();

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
        ("harness_version", json::str_(HARNESS_VERSION)),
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

    let thresholds = json::obj(vec![
        ("threshold_state", json::str_("open_report_only")),
        ("decision_record", Json::Null),
        ("ac12_outcome", json::str_("report_only")),
        ("rows", Json::Arr(Vec::new())),
    ]);

    let arms: Vec<Json> = arm_rows
        .iter()
        .map(|(arm, rows)| build_arm_row(corpus, arm, rows))
        .collect();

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
                current_limitations(arm_rows)
                    .into_iter()
                    .map(|text| json::str_(&text))
                    .collect(),
            ),
        ),
    ]);

    let mut report = json::obj(vec![
        ("record_kind", json::str_("themis.benchmark_report.v1")),
        ("schema_version", json::str_("1.0")),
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
        ("thresholds", thresholds),
        ("arms", Json::Arr(arms)),
        ("summary", summary),
    ]);

    let digest = report_content_digest(&report);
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

pub fn deterministic_report(report: &Json) -> Json {
    json::strip_measured(report)
}

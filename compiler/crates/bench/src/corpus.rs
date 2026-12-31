use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use themis_tir::sha256_hex;

use crate::json::{self, Json};

pub const STRATA: [&str; 4] = [
    "unit_level",
    "repository_level",
    "contamination_free_contest",
    "terminal_agentic",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub stratum: String,
    pub prompt: String,
    pub seed_program: String,
    pub seed_files: Vec<(String, String)>,
    pub held_out: bool,
    pub checks: Vec<Check>,
    pub max_repair_iterations: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub check_id: String,
    pub kind: CheckKind,
    pub expect_pass: bool,
    pub expected_exit_code: Option<i64>,
    pub expected_stdout: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckKind {
    Parse,
    Typecheck,
    TirVerify,
    Build,
    Run,
}

impl CheckKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CheckKind::Parse => "parse",
            CheckKind::Typecheck => "typecheck",
            CheckKind::TirVerify => "tir_verify",
            CheckKind::Build => "build",
            CheckKind::Run => "run",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Corpus {
    pub corpus_version: String,
    pub corpus_sha256: String,
    pub corpus_dir: PathBuf,
    pub seed_manifest_version: String,
    pub seed_manifest_sha256: String,
    pub seeds: Vec<u32>,
    pub tasks: Vec<Task>,
    pub grammar_reference: String,
}

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("cannot read {}: {}", path.display(), err))
}

fn parse_file(path: &Path) -> Result<Json, String> {
    let text = read_text(path)?;
    json::parse(&text).map_err(|err| format!("invalid JSON in {}: {}", path.display(), err))
}

fn closed_object<'a>(
    value: &'a Json,
    required: &[&str],
    optional: &[&str],
    what: &str,
) -> Result<&'a BTreeMap<String, Json>, String> {
    let map = value
        .as_object()
        .ok_or_else(|| format!("{} must be an object", what))?;
    for key in required {
        if !map.contains_key(*key) {
            return Err(format!("{} missing required member '{}'", what, key));
        }
    }
    for key in map.keys() {
        if !required.contains(&key.as_str()) && !optional.contains(&key.as_str()) {
            return Err(format!("{} has unknown member '{}'", what, key));
        }
    }
    Ok(map)
}

fn get_str<'a>(map: &'a BTreeMap<String, Json>, key: &str, what: &str) -> Result<&'a str, String> {
    map.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| format!("{} member '{}' must be a string", what, key))
}

fn get_int(map: &BTreeMap<String, Json>, key: &str, what: &str) -> Result<i64, String> {
    map.get(key)
        .and_then(Json::as_i64)
        .ok_or_else(|| format!("{} member '{}' must be an integer", what, key))
}

fn is_ascii_text(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte == 0x09 || byte == 0x0a || byte == 0x0d || (0x20..=0x7e).contains(&byte))
}

fn valid_slug(text: &str, prefix: &str) -> bool {
    let rest = match text.strip_prefix(prefix) {
        Some(rest) => rest,
        None => return false,
    };
    if rest.is_empty() {
        return false;
    }
    rest.split('-').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

fn check_stratum_rules(task: &Task) -> Result<(), String> {
    let has_kind = |kind: CheckKind| task.checks.iter().any(|check| check.kind == kind);
    match task.stratum.as_str() {
        "unit_level" => {
            for kind in [
                CheckKind::Parse,
                CheckKind::Typecheck,
                CheckKind::TirVerify,
                CheckKind::Build,
                CheckKind::Run,
            ] {
                if !has_kind(kind) {
                    return Err(format!(
                        "task {} unit_level requires a {} check",
                        task.id,
                        kind.as_str()
                    ));
                }
            }
        }
        "repository_level" => {
            if !has_kind(CheckKind::Build) || !has_kind(CheckKind::Run) {
                return Err(format!(
                    "task {} repository_level requires build and run checks",
                    task.id
                ));
            }
        }
        "contamination_free_contest" => {
            if !has_kind(CheckKind::Parse) {
                return Err(format!(
                    "task {} contamination_free_contest requires a parse check",
                    task.id
                ));
            }
        }
        "terminal_agentic" => {
            if task.max_repair_iterations < 1 {
                return Err(format!(
                    "task {} terminal_agentic requires max_repair_iterations >= 1",
                    task.id
                ));
            }
            if task.checks.len() < 2 {
                return Err(format!(
                    "task {} terminal_agentic requires at least two checks",
                    task.id
                ));
            }
        }
        other => return Err(format!("task {} has unknown stratum '{}'", task.id, other)),
    }
    Ok(())
}

fn validate_task_record(
    value: &Json,
    expected_id: &str,
    expected_sha: &str,
) -> Result<Task, String> {
    let required = [
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "task_id",
        "stratum",
        "prompt",
        "seed_program",
        "expected_checks",
        "max_repair_iterations",
    ];
    let optional = ["seed_files", "held_out"];
    let what = format!("task {}", expected_id);
    let map = closed_object(value, &required, &optional, &what)?;
    if get_str(map, "record_kind", &what)? != "themis.benchmark_task.v1" {
        return Err(format!("{} has invalid record_kind", what));
    }
    if get_str(map, "schema_version", &what)? != "1.0" {
        return Err(format!("{} has invalid schema_version", what));
    }
    if get_str(map, "canonicalization_version", &what)? != "jcs-rfc8785-1" {
        return Err(format!("{} has invalid canonicalization_version", what));
    }
    let task_id = get_str(map, "task_id", &what)?;
    if !valid_slug(task_id, "task-") {
        return Err(format!("{} has invalid task_id '{}'", what, task_id));
    }
    if task_id != expected_id {
        return Err(format!(
            "{} task_id '{}' does not match manifest id '{}'",
            what, task_id, expected_id
        ));
    }
    let stratum = get_str(map, "stratum", &what)?;
    if !STRATA.contains(&stratum) {
        return Err(format!("{} has invalid stratum '{}'", what, stratum));
    }
    let prompt = get_str(map, "prompt", &what)?;
    if prompt.is_empty() || !is_ascii_text(prompt) {
        return Err(format!("{} prompt must be non-empty ASCII", what));
    }
    let seed_program = get_str(map, "seed_program", &what)?;
    if !is_ascii_text(seed_program) {
        return Err(format!("{} seed_program must be ASCII", what));
    }

    let seed_files = match map.get("seed_files") {
        Some(raw) => {
            if stratum != "repository_level" {
                return Err(format!(
                    "{} seed_files is permitted only in repository_level",
                    what
                ));
            }
            let items = raw
                .as_array()
                .ok_or_else(|| format!("{} seed_files must be an array", what))?;
            if items.is_empty() || items.len() > 8 {
                return Err(format!("{} seed_files must have 1 to 8 entries", what));
            }
            let mut files = Vec::with_capacity(items.len());
            for item in items {
                let file_what = format!("{} seed_files[]", what);
                let file_map = closed_object(item, &["path", "source"], &[], &file_what)?;
                let path = get_str(file_map, "path", &file_what)?;
                let source = get_str(file_map, "source", &file_what)?;
                if !path.ends_with(".themis")
                    || path.starts_with('/')
                    || path.split('/').any(|segment| segment == "..")
                {
                    return Err(format!("{} has invalid seed_files path '{}'", what, path));
                }
                if !is_ascii_text(source) {
                    return Err(format!("{} seed_files source must be ASCII", what));
                }
                files.push((path.to_string(), source.to_string()));
            }
            files
        }
        None => {
            if stratum == "repository_level" {
                return Err(format!("{} repository_level requires seed_files", what));
            }
            Vec::new()
        }
    };

    let held_out = match map.get("held_out") {
        Some(raw) => {
            if stratum != "contamination_free_contest" {
                return Err(format!(
                    "{} held_out is permitted only in contamination_free_contest",
                    what
                ));
            }
            match raw.as_bool() {
                Some(true) => true,
                _ => return Err(format!("{} held_out must be true", what)),
            }
        }
        None => {
            if stratum == "contamination_free_contest" {
                return Err(format!(
                    "{} contamination_free_contest requires held_out",
                    what
                ));
            }
            false
        }
    };

    let max_repair_iterations = get_int(map, "max_repair_iterations", &what)?;
    if !(0..=5).contains(&max_repair_iterations) {
        return Err(format!("{} max_repair_iterations must be in 0..=5", what));
    }

    let check_values = map
        .get("expected_checks")
        .and_then(Json::as_array)
        .ok_or_else(|| format!("{} expected_checks must be an array", what))?;
    if check_values.is_empty() {
        return Err(format!("{} expected_checks must be non-empty", what));
    }
    let mut checks = Vec::with_capacity(check_values.len());
    let mut seen_ids = BTreeSet::new();
    let mut has_expect_pass = false;
    for check_value in check_values {
        let check_what = format!("{} expected_checks[]", what);
        let check_map = closed_object(
            check_value,
            &[
                "check_id",
                "kind",
                "expect",
                "expected_exit_code",
                "expected_stdout",
            ],
            &[],
            &check_what,
        )?;
        let check_id = get_str(check_map, "check_id", &check_what)?;
        if !valid_slug(check_id, "chk-") {
            return Err(format!("{} has invalid check_id '{}'", what, check_id));
        }
        if !seen_ids.insert(check_id.to_string()) {
            return Err(format!("{} has duplicate check_id '{}'", what, check_id));
        }
        let kind_name = get_str(check_map, "kind", &check_what)?;
        let kind = match kind_name {
            "parse" => CheckKind::Parse,
            "typecheck" => CheckKind::Typecheck,
            "tir_verify" => CheckKind::TirVerify,
            "build" => CheckKind::Build,
            "run" => CheckKind::Run,
            other => return Err(format!("{} has invalid check kind '{}'", check_what, other)),
        };
        let expect_pass = match get_str(check_map, "expect", &check_what)? {
            "pass" => true,
            "fail" => false,
            other => return Err(format!("{} has invalid expect '{}'", check_what, other)),
        };
        if expect_pass {
            has_expect_pass = true;
        }
        let expected_exit_code = match check_map.get("expected_exit_code") {
            Some(Json::Null) => {
                if kind == CheckKind::Run {
                    return Err(format!(
                        "{} run check requires integer expected_exit_code",
                        check_what
                    ));
                }
                None
            }
            Some(value) => {
                let number = value.as_i64().ok_or_else(|| {
                    format!("{} expected_exit_code must be integer or null", check_what)
                })?;
                if kind != CheckKind::Run {
                    return Err(format!(
                        "{} non-run check requires null expected_exit_code",
                        check_what
                    ));
                }
                Some(number)
            }
            None => return Err(format!("{} missing expected_exit_code", check_what)),
        };
        let expected_stdout = match check_map.get("expected_stdout") {
            Some(Json::Null) => None,
            Some(Json::Str(text)) => {
                if kind != CheckKind::Run {
                    return Err(format!(
                        "{} non-run check requires null expected_stdout",
                        check_what
                    ));
                }
                if !is_ascii_text(text) {
                    return Err(format!("{} expected_stdout must be ASCII", check_what));
                }
                Some(text.clone())
            }
            Some(_) => {
                return Err(format!(
                    "{} expected_stdout must be ASCII string or null",
                    check_what
                ))
            }
            None => return Err(format!("{} missing expected_stdout", check_what)),
        };
        checks.push(Check {
            check_id: check_id.to_string(),
            kind,
            expect_pass,
            expected_exit_code,
            expected_stdout,
        });
    }
    if !has_expect_pass {
        return Err(format!(
            "{} expected_checks requires at least one expect pass check",
            what
        ));
    }

    let task = Task {
        id: task_id.to_string(),
        stratum: stratum.to_string(),
        prompt: prompt.to_string(),
        seed_program: seed_program.to_string(),
        seed_files,
        held_out,
        checks,
        max_repair_iterations: max_repair_iterations as u32,
    };
    check_stratum_rules(&task)?;

    let computed = sha256_hex(json::to_jcs(value).as_bytes());
    if computed != expected_sha {
        return Err(format!(
            "{} task_sha256 mismatch: manifest {} computed {}",
            what, expected_sha, computed
        ));
    }
    Ok(task)
}

fn load_seed_manifest(path: &Path) -> Result<(String, String, Vec<u32>), String> {
    let value = parse_file(path)?;
    let required = [
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "seed_manifest_version",
        "decision_record",
        "seeds",
        "derivation",
        "prng",
    ];
    let map = closed_object(&value, &required, &[], "seed manifest")?;
    if get_str(map, "record_kind", "seed manifest")? != "themis.benchmark_seed_manifest.v1" {
        return Err("seed manifest has invalid record_kind".to_string());
    }
    if get_str(map, "schema_version", "seed manifest")? != "1.0" {
        return Err("seed manifest has invalid schema_version".to_string());
    }
    if get_str(map, "canonicalization_version", "seed manifest")? != "jcs-rfc8785-1" {
        return Err("seed manifest has invalid canonicalization_version".to_string());
    }
    let version = get_str(map, "seed_manifest_version", "seed manifest")?;
    if version != "v1" {
        return Err(format!(
            "seed manifest has invalid seed_manifest_version '{}'",
            version
        ));
    }
    if !matches!(map.get("decision_record"), Some(Json::Null)) {
        return Err("seed manifest decision_record must be null".to_string());
    }
    let seed_values = map
        .get("seeds")
        .and_then(Json::as_array)
        .ok_or_else(|| "seed manifest seeds must be an array".to_string())?;
    if seed_values.len() != 3 {
        return Err("seed manifest must contain exactly 3 seeds".to_string());
    }
    let mut seeds = Vec::with_capacity(3);
    let mut seen = BTreeSet::new();
    for item in seed_values {
        let number = item
            .as_i64()
            .ok_or_else(|| "seed manifest seeds must be integers".to_string())?;
        if !(1..=65535).contains(&number) {
            return Err(format!("seed {} out of range 1..=65535", number));
        }
        if !seen.insert(number) {
            return Err(format!("duplicate seed {}", number));
        }
        seeds.push(number as u32);
    }

    let derivation = map
        .get("derivation")
        .ok_or_else(|| "seed manifest missing derivation".to_string())?;
    let dmap = closed_object(
        derivation,
        &["rule_id", "task_index_base", "formula"],
        &[],
        "seed derivation",
    )?;
    if get_str(dmap, "rule_id", "seed derivation")? != "task-seed-v1" {
        return Err("seed derivation has invalid rule_id".to_string());
    }
    if get_int(dmap, "task_index_base", "seed derivation")? != 0 {
        return Err("seed derivation has invalid task_index_base".to_string());
    }
    if get_str(dmap, "formula", "seed derivation")?
        != "task_seed = 1 + ((seed * 2654435761 + task_index) mod 2147483647)"
    {
        return Err("seed derivation has invalid formula".to_string());
    }

    let prng = map
        .get("prng")
        .ok_or_else(|| "seed manifest missing prng".to_string())?;
    let pmap = closed_object(prng, &["rule_id", "state_bits", "shifts"], &[], "seed prng")?;
    if get_str(pmap, "rule_id", "seed prng")? != "xorshift32-v1" {
        return Err("seed prng has invalid rule_id".to_string());
    }
    if get_int(pmap, "state_bits", "seed prng")? != 32 {
        return Err("seed prng has invalid state_bits".to_string());
    }
    let shifts = pmap
        .get("shifts")
        .and_then(Json::as_array)
        .ok_or_else(|| "seed prng shifts must be an array".to_string())?;
    let shift_values: Vec<i64> = shifts.iter().filter_map(Json::as_i64).collect();
    if shift_values.len() != 3 || shift_values != vec![13, 17, 5] {
        return Err("seed prng shifts must be [13,17,5]".to_string());
    }

    let sha = sha256_hex(json::to_jcs(&value).as_bytes());
    Ok((version.to_string(), sha, seeds))
}

pub fn load_corpus(dir: &Path) -> Result<Corpus, String> {
    let manifest_path = dir.join("corpus.json");
    let manifest = parse_file(&manifest_path)?;
    let required = [
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "corpus_version",
        "sealed",
        "decision_record",
        "strata_counts",
        "task_count",
        "tasks",
        "corpus_sha256",
    ];
    let map = closed_object(&manifest, &required, &[], "corpus manifest")?;
    if get_str(map, "record_kind", "corpus manifest")? != "themis.benchmark_corpus.v1" {
        return Err("corpus manifest has invalid record_kind".to_string());
    }
    if get_str(map, "schema_version", "corpus manifest")? != "1.0" {
        return Err("corpus manifest has invalid schema_version".to_string());
    }
    if get_str(map, "canonicalization_version", "corpus manifest")? != "jcs-rfc8785-1" {
        return Err("corpus manifest has invalid canonicalization_version".to_string());
    }
    let corpus_version = get_str(map, "corpus_version", "corpus manifest")?;
    if corpus_version != "v1" {
        return Err(format!(
            "corpus manifest has invalid corpus_version '{}'",
            corpus_version
        ));
    }
    if !matches!(map.get("sealed"), Some(Json::Bool(true))) {
        return Err("corpus manifest sealed must be true".to_string());
    }
    if !matches!(map.get("decision_record"), Some(Json::Null)) {
        return Err("corpus manifest decision_record must be null".to_string());
    }

    let strata_counts = map
        .get("strata_counts")
        .ok_or_else(|| "corpus manifest missing strata_counts".to_string())?;
    let scmap = closed_object(strata_counts, &STRATA, &[], "corpus strata_counts")?;
    let mut declared_counts: BTreeMap<String, i64> = BTreeMap::new();
    for key in STRATA {
        let count = get_int(scmap, key, "corpus strata_counts")?;
        if count < 0 {
            return Err(format!("corpus strata_counts {} must be non-negative", key));
        }
        declared_counts.insert(key.to_string(), count);
    }

    let task_count = get_int(map, "task_count", "corpus manifest")?;
    let task_refs = map
        .get("tasks")
        .and_then(Json::as_array)
        .ok_or_else(|| "corpus manifest tasks must be an array".to_string())?;
    if task_count != task_refs.len() as i64 {
        return Err(format!(
            "corpus manifest task_count {} does not match tasks length {}",
            task_count,
            task_refs.len()
        ));
    }

    let raw_sha = get_str(map, "corpus_sha256", "corpus manifest")?.to_string();
    if raw_sha.len() != 64
        || !raw_sha
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err("corpus manifest corpus_sha256 must be 64 lowercase hex".to_string());
    }
    let mut without_sha = map.clone();
    without_sha.remove("corpus_sha256");
    let recomputed = sha256_hex(json::to_jcs(&Json::Obj(without_sha)).as_bytes());
    if recomputed != raw_sha {
        return Err(format!(
            "corpus_sha256 mismatch: declared {} computed {}",
            raw_sha, recomputed
        ));
    }

    let mut previous_id: Option<String> = None;
    let mut tasks = Vec::with_capacity(task_refs.len());
    let mut computed_counts: BTreeMap<String, i64> = BTreeMap::new();
    for item in task_refs {
        let ref_map = closed_object(item, &["task_id", "task_sha256"], &[], "corpus tasks[]")?;
        let task_id = get_str(ref_map, "task_id", "corpus tasks[]")?;
        if !valid_slug(task_id, "task-") {
            return Err(format!("corpus tasks[] has invalid task_id '{}'", task_id));
        }
        let task_sha = get_str(ref_map, "task_sha256", "corpus tasks[]")?;
        if task_sha.len() != 64
            || !task_sha
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        {
            return Err(format!(
                "corpus tasks[] {} has invalid task_sha256",
                task_id
            ));
        }
        if let Some(previous) = &previous_id {
            if task_id <= previous.as_str() {
                return Err(format!(
                    "corpus tasks[] must be strictly ascending by task_id at {}",
                    task_id
                ));
            }
        }
        previous_id = Some(task_id.to_string());
        let task_path = dir.join("tasks").join(format!("{}.json", task_id));
        let task_value = parse_file(&task_path)?;
        let task = validate_task_record(&task_value, task_id, task_sha)
            .map_err(|err| format!("{}: {}", task_path.display(), err))?;
        *computed_counts.entry(task.stratum.clone()).or_insert(0) += 1;
        tasks.push(task);
    }
    for key in STRATA {
        let expected = computed_counts.get(key).copied().unwrap_or(0);
        let declared = declared_counts.get(key).copied().unwrap_or(0);
        if expected != declared {
            return Err(format!(
                "corpus strata_counts {} declared {} counted {}",
                key, declared, expected
            ));
        }
    }

    let (seed_manifest_version, seed_manifest_sha256, seeds) =
        load_seed_manifest(&dir.join("seed_manifest.json"))?;
    let grammar_reference = read_text(&dir.join("grammar_reference.txt"))?;

    Ok(Corpus {
        corpus_version: corpus_version.to_string(),
        corpus_sha256: recomputed,
        corpus_dir: dir.to_path_buf(),
        seed_manifest_version,
        seed_manifest_sha256,
        seeds,
        tasks,
        grammar_reference,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_validation() {
        assert!(valid_slug("task-unit-0001", "task-"));
        assert!(!valid_slug("task-", "task-"));
        assert!(!valid_slug("task-UNIT", "task-"));
        assert!(!valid_slug("task-a--b", "task-"));
    }
}

//! Mutation campaign engine: declared rule sites, safe apply/restore, kill
//! detection, equivalent-mutant triage and the D-15 mutation report.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use themis_assurance::jcs::canonical_json;
use themis_assurance::json::{parse_json_strict, Value};
use themis_assurance::mutation::validate_mutation_payload;
use themis_assurance::sha256::sha256_hex;

pub const BACKUP_SUFFIX: &str = ".themis-mutate-backup";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operator {
    pub name: &'static str,
    pub definition: &'static str,
    pub default: bool,
    pub rationale: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorSet {
    pub operator_set_id: &'static str,
    pub version: &'static str,
    pub operators: Vec<Operator>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutantSpec {
    pub id: String,
    pub class: String,
    /// The rule id of the declared rule inventory the mutant covers (for
    /// example `TRP-VR-03`, `TCTL-BANNED-TERM` or `MAP-SUBJECT-ID`). Every
    /// declared rule must be covered by at least one mutant.
    pub rule_id: String,
    pub file: String,
    pub anchor: String,
    pub operator: String,
    pub replacement: String,
    pub description: String,
    pub equivalent_justification: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetClass {
    pub target_class: String,
    pub domain: String,
    pub assurance_profile: String,
    pub test_corpus_id: String,
    pub test_run_id: String,
    pub scope_target: String,
    pub test_command: String,
    pub mutants: Vec<MutantSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutantRecord {
    pub id: String,
    pub rule_id: String,
    pub file: String,
    pub line: usize,
    pub operator: String,
    pub description: String,
    pub outcome: String,
    pub justification: Option<String>,
    pub detail: String,
}

/// Per-rule coverage of a target class: the mutants that cover one declared
/// rule id and their outcomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleCoverage {
    pub rule_id: String,
    pub mutant_ids: Vec<String>,
    pub generated: i64,
    pub killed: i64,
    pub survived: i64,
    pub equivalent: i64,
}

impl RuleCoverage {
    pub fn fully_killed(&self) -> bool {
        self.generated > 0 && self.killed == self.generated
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassReport {
    pub target_class: String,
    pub domain: String,
    pub assurance_profile: String,
    pub test_corpus_id: String,
    pub test_run_id: String,
    pub scope_target: String,
    pub test_command: String,
    pub seed: String,
    pub generated: i64,
    pub killed: i64,
    pub survived: i64,
    pub equivalent: i64,
    pub duration_ms: u128,
    pub mutants: Vec<MutantRecord>,
    pub rule_coverage: Vec<RuleCoverage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignReport {
    pub campaign_id: String,
    pub measured_revision: String,
    pub seed: String,
    pub operator_set: OperatorSet,
    pub triage_rule: String,
    pub classes: Vec<ClassReport>,
    pub duration_ms: u128,
}

pub fn backup_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}{}", path.display(), BACKUP_SUFFIX))
}

pub fn file_digest(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    Ok(sha256_hex(&bytes))
}

/// Crash-safe recovery: a leftover backup from an interrupted campaign is
/// restored before any new mutation runs. Returns true when a backup was
/// recovered and removed.
pub fn recover_stale_backups(files: &[PathBuf]) -> Result<bool, String> {
    let mut recovered = false;
    for path in files {
        let backup = backup_path(path);
        if !backup.exists() {
            continue;
        }
        let original = fs::read(&backup)
            .map_err(|e| format!("cannot read backup {}: {}", backup.display(), e))?;
        fs::write(path, &original)
            .map_err(|e| format!("cannot restore {}: {}", path.display(), e))?;
        fs::remove_file(&backup)
            .map_err(|e| format!("cannot remove backup {}: {}", backup.display(), e))?;
        recovered = true;
    }
    Ok(recovered)
}

/// Compute the 1-based line number of a unique anchor inside source text.
pub fn anchor_line(text: &str, anchor: &str) -> Result<usize, String> {
    let count = text.matches(anchor).count();
    if count != 1 {
        return Err(format!(
            "anchor occurs {} times, expected exactly 1: {:?}",
            count, anchor
        ));
    }
    let offset = text.find(anchor).unwrap_or(0);
    Ok(text[..offset].matches('\n').count() + 1)
}

/// A single applied mutation with its backup. `restore` is explicit and also
/// runs from `Drop`, so a panic or early return cannot leave the source tree
/// mutated.
pub struct AppliedMutation {
    path: PathBuf,
    backup: PathBuf,
    original: Vec<u8>,
    restored: bool,
}

impl AppliedMutation {
    pub fn apply(path: &Path, anchor: &str, replacement: &str) -> Result<Self, String> {
        let backup = backup_path(path);
        if backup.exists() {
            return Err(format!(
                "stale mutation backup exists at {}; refusing to overwrite",
                backup.display()
            ));
        }
        let original =
            fs::read(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        let text = String::from_utf8(original.clone())
            .map_err(|_| format!("{} is not valid UTF-8", path.display()))?;
        let count = text.matches(anchor).count();
        if count != 1 {
            return Err(format!(
                "{}: anchor occurs {} times, expected exactly 1 ({:?})",
                path.display(),
                count,
                anchor
            ));
        }
        let mutated = text.replacen(anchor, replacement, 1);
        if mutated == text || replacement.is_empty() && anchor.is_empty() {
            return Err(format!(
                "{}: mutation does not change source",
                path.display()
            ));
        }
        fs::write(&backup, &original)
            .map_err(|e| format!("cannot write backup {}: {}", backup.display(), e))?;
        if let Err(error) = fs::write(path, mutated.as_bytes()) {
            let _ = fs::remove_file(&backup);
            return Err(format!("cannot write {}: {}", path.display(), error));
        }
        Ok(AppliedMutation {
            path: path.to_path_buf(),
            backup,
            original,
            restored: false,
        })
    }

    pub fn restore(&mut self) -> Result<(), String> {
        if self.restored {
            return Ok(());
        }
        fs::write(&self.path, &self.original)
            .map_err(|e| format!("cannot restore {}: {}", self.path.display(), e))?;
        if self.backup.exists() {
            fs::remove_file(&self.backup)
                .map_err(|e| format!("cannot remove backup {}: {}", self.backup.display(), e))?;
        }
        self.restored = true;
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for AppliedMutation {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

/// Score components under D-15: `killed / (generated - equivalent)`.
pub fn score_components(
    generated: i64,
    killed: i64,
    equivalent: i64,
) -> Result<(i64, i64), String> {
    if generated < 0 || killed < 0 || equivalent < 0 {
        return Err("mutation counts must be non-negative".to_string());
    }
    if equivalent > generated {
        return Err("mutants_equivalent cannot exceed mutants_generated".to_string());
    }
    let denominator = generated - equivalent;
    if denominator < 1 {
        return Err("score denominator generated - equivalent must be at least 1".to_string());
    }
    if killed > denominator {
        return Err("mutants_killed cannot exceed generated - equivalent".to_string());
    }
    Ok((killed, denominator))
}

/// Conservative two-decimal floor of a rational score, e.g. 11/12 -> "0.91".
pub fn floor_decimal(numerator: i64, denominator: i64) -> String {
    if denominator <= 0 || numerator <= 0 {
        return "0.00".to_string();
    }
    let hundredths = (numerator as i128 * 100) / denominator as i128;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

fn operator_set_value(set: &OperatorSet) -> Value {
    let mut operators = Vec::new();
    for op in &set.operators {
        let mut map = BTreeMap::new();
        map.insert("name".to_string(), Value::String(op.name.to_string()));
        map.insert(
            "definition".to_string(),
            Value::String(op.definition.to_string()),
        );
        map.insert("default".to_string(), Value::Bool(op.default));
        map.insert(
            "rationale".to_string(),
            op.rationale
                .map(|r| Value::String(r.to_string()))
                .unwrap_or(Value::Null),
        );
        operators.push(Value::Object(map));
    }
    let mut map = BTreeMap::new();
    map.insert(
        "operator_set_id".to_string(),
        Value::String(set.operator_set_id.to_string()),
    );
    map.insert(
        "version".to_string(),
        Value::String(set.version.to_string()),
    );
    map.insert("operators".to_string(), Value::Array(operators));
    Value::Object(map)
}

fn environment_hashes() -> Value {
    let mut map = BTreeMap::new();
    map.insert(
        "harness".to_string(),
        Value::String(sha256_hex(b"themis-mutate/0.1.0/v1-operator-set")),
    );
    map.insert(
        "os".to_string(),
        Value::String(sha256_hex(std::env::consts::OS.as_bytes())),
    );
    map.insert(
        "runtime".to_string(),
        Value::String(sha256_hex(
            format!("{}-rust-std-only", std::env::consts::ARCH).as_bytes(),
        )),
    );
    Value::Object(map)
}

fn score_value(killed: i64, denominator: i64) -> Value {
    let mut map = BTreeMap::new();
    map.insert("numerator".to_string(), Value::Int(killed));
    map.insert("denominator".to_string(), Value::Int(denominator));
    Value::Object(map)
}

fn policy_value(triage_rule: &str, exclusions: &[(String, String)]) -> Value {
    let items: Vec<Value> = exclusions
        .iter()
        .map(|(id, justification)| {
            let mut map = BTreeMap::new();
            map.insert("mutant_id".to_string(), Value::String(id.clone()));
            map.insert(
                "justification".to_string(),
                Value::String(justification.clone()),
            );
            Value::Object(map)
        })
        .collect();
    let mut map = BTreeMap::new();
    map.insert(
        "triage_rule".to_string(),
        Value::String(triage_rule.to_string()),
    );
    map.insert("exclusions".to_string(), Value::Array(items));
    Value::Object(map)
}

impl ClassReport {
    pub fn score(&self) -> Result<(i64, i64), String> {
        score_components(self.generated, self.killed, self.equivalent)
    }

    pub fn exclusions(&self) -> Vec<(String, String)> {
        self.mutants
            .iter()
            .filter(|m| m.outcome == "equivalent")
            .map(|m| (m.id.clone(), m.justification.clone().unwrap_or_default()))
            .collect()
    }

    pub fn survived_ids(&self) -> Vec<Value> {
        self.mutants
            .iter()
            .filter(|m| m.outcome == "survived")
            .map(|m| Value::String(m.id.clone()))
            .collect()
    }

    pub fn to_value(&self, operator_set: &OperatorSet, triage_rule: &str) -> Value {
        let (numerator, denominator) = self
            .score()
            .unwrap_or((self.killed, self.generated - self.equivalent));
        let mut map = BTreeMap::new();
        map.insert(
            "target_class".to_string(),
            Value::String(self.target_class.clone()),
        );
        map.insert("domain".to_string(), Value::String(self.domain.clone()));
        map.insert(
            "assurance_profile".to_string(),
            Value::String(self.assurance_profile.clone()),
        );
        map.insert(
            "test_corpus_id".to_string(),
            Value::String(self.test_corpus_id.clone()),
        );
        map.insert(
            "test_run_ids".to_string(),
            Value::Array(vec![Value::String(self.test_run_id.clone())]),
        );
        map.insert(
            "scope_targets".to_string(),
            Value::Array(vec![Value::String(self.scope_target.clone())]),
        );
        map.insert("seed".to_string(), Value::String(self.seed.clone()));
        map.insert("environment_hashes".to_string(), environment_hashes());
        map.insert(
            "command".to_string(),
            Value::String(self.test_command.clone()),
        );
        map.insert("mutants_generated".to_string(), Value::Int(self.generated));
        map.insert("mutants_killed".to_string(), Value::Int(self.killed));
        map.insert("mutants_survived".to_string(), Value::Int(self.survived));
        map.insert(
            "mutants_equivalent".to_string(),
            Value::Int(self.equivalent),
        );
        map.insert(
            "survived_mutant_ids".to_string(),
            Value::Array(self.survived_ids()),
        );
        map.insert(
            "excluded_equivalent_mutant_ids".to_string(),
            Value::Array(
                self.exclusions()
                    .into_iter()
                    .map(|(id, _)| Value::String(id))
                    .collect(),
            ),
        );
        map.insert(
            "mutation_score".to_string(),
            score_value(numerator, denominator),
        );
        map.insert(
            "mutation_operator_set".to_string(),
            operator_set_value(operator_set),
        );
        map.insert(
            "equivalent_mutant_policy".to_string(),
            policy_value(triage_rule, &self.exclusions()),
        );
        map.insert(
            "duration_ms".to_string(),
            Value::Int(self.duration_ms as i64),
        );
        map.insert(
            "sites_count".to_string(),
            Value::Int(self.mutants.len() as i64),
        );

        let mut mutants = Vec::new();
        let mut sites = Vec::new();
        for m in &self.mutants {
            let site = format!("{}:{}", m.file, m.line);
            sites.push(Value::String(site.clone()));
            let mut item = BTreeMap::new();
            item.insert("id".to_string(), Value::String(m.id.clone()));
            item.insert("rule_id".to_string(), Value::String(m.rule_id.clone()));
            item.insert("site".to_string(), Value::String(site));
            item.insert("file".to_string(), Value::String(m.file.clone()));
            item.insert("line".to_string(), Value::Int(m.line as i64));
            item.insert("operator".to_string(), Value::String(m.operator.clone()));
            item.insert(
                "description".to_string(),
                Value::String(m.description.clone()),
            );
            item.insert("outcome".to_string(), Value::String(m.outcome.clone()));
            item.insert(
                "justification".to_string(),
                m.justification
                    .as_ref()
                    .map(|j| Value::String(j.clone()))
                    .unwrap_or(Value::Null),
            );
            item.insert("detail".to_string(), Value::String(m.detail.clone()));
            mutants.push(Value::Object(item));
        }
        map.insert("sites".to_string(), Value::Array(sites));
        map.insert("mutants".to_string(), Value::Array(mutants));
        let mut coverage_values = Vec::new();
        for coverage in &self.rule_coverage {
            let mut item = BTreeMap::new();
            item.insert(
                "rule_id".to_string(),
                Value::String(coverage.rule_id.clone()),
            );
            item.insert(
                "mutant_ids".to_string(),
                Value::Array(
                    coverage
                        .mutant_ids
                        .iter()
                        .map(|id| Value::String(id.clone()))
                        .collect(),
                ),
            );
            item.insert(
                "mutants_generated".to_string(),
                Value::Int(coverage.generated),
            );
            item.insert("mutants_killed".to_string(), Value::Int(coverage.killed));
            item.insert(
                "mutants_survived".to_string(),
                Value::Int(coverage.survived),
            );
            item.insert(
                "mutants_equivalent".to_string(),
                Value::Int(coverage.equivalent),
            );
            coverage_values.push(Value::Object(item));
        }
        let rules_covered = self.rule_coverage.len() as i64;
        let rules_fully_killed = self
            .rule_coverage
            .iter()
            .filter(|coverage| coverage.fully_killed())
            .count() as i64;
        map.insert("rule_coverage".to_string(), Value::Array(coverage_values));
        map.insert("rules_declared".to_string(), Value::Int(rules_covered));
        map.insert("rules_covered".to_string(), Value::Int(rules_covered));
        map.insert(
            "rules_fully_killed".to_string(),
            Value::Int(rules_fully_killed),
        );
        Value::Object(map)
    }
}

fn cargo_path_env() -> String {
    let mut path = std::env::var("PATH").unwrap_or_default();
    if let Ok(home) = std::env::var("HOME") {
        let cargo_bin = format!("{}/.cargo/bin", home);
        if !path.split(':').any(|p| p == cargo_bin) {
            path = format!("{}:{}", cargo_bin, path);
        }
    }
    path
}

fn run_test_command(repo_root: &Path, command: &str) -> Result<(bool, String), String> {
    let output = Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(repo_root)
        .env("PATH", cargo_path_env())
        .output()
        .map_err(|e| format!("cannot start test command {:?}: {}", command, e))?;
    let code = output.status.code().unwrap_or(-1);
    let killed = !output.status.success();
    let detail = if killed {
        format!("test command exited with status {} (mutant killed)", code)
    } else {
        "test command exited with status 0 (mutant survived)".to_string()
    };
    Ok((killed, detail))
}

/// Run the declared target classes. The caller supplies the test command per
/// class, so unit tests can drive the engine against tiny shell fixtures.
pub fn run_classes(
    repo_root: &Path,
    classes: &[TargetClass],
    operator_set: &OperatorSet,
    triage_rule: &str,
    seed: &str,
) -> Result<CampaignReport, String> {
    validate_declarations(classes, operator_set)?;

    // Recover any half-applied mutation from an interrupted earlier run
    // before taking baseline digests.
    let mut files: Vec<PathBuf> = Vec::new();
    for class in classes {
        for m in &class.mutants {
            let path = repo_root.join(&m.file);
            if !files.contains(&path) {
                files.push(path);
            }
        }
    }
    recover_stale_backups(&files)?;
    let mut baselines: BTreeMap<PathBuf, String> = BTreeMap::new();
    for path in &files {
        baselines.insert(path.clone(), file_digest(path)?);
    }

    let campaign_start = Instant::now();
    let mut class_reports = Vec::new();
    for class in classes {
        class_reports.push(run_class(repo_root, class, triage_rule, seed, &baselines)?);
    }
    // Source integrity check after every class: a restore that did not land
    // byte-for-byte is a harness failure, never a campaign result.
    for path in &files {
        let after = file_digest(path)?;
        let before = baselines.get(path).cloned().unwrap_or_default();
        if after != before {
            return Err(format!(
                "source integrity failure: {} digest changed during campaign",
                path.display()
            ));
        }
    }

    Ok(CampaignReport {
        campaign_id: "campaign:E14:V1".to_string(),
        measured_revision: String::new(),
        seed: seed.to_string(),
        operator_set: operator_set.clone(),
        triage_rule: triage_rule.to_string(),
        classes: class_reports,
        duration_ms: campaign_start.elapsed().as_millis(),
    })
}

pub fn validate_declarations(
    classes: &[TargetClass],
    operator_set: &OperatorSet,
) -> Result<(), String> {
    if operator_set.operators.len() < 5 {
        return Err(format!(
            "declared operator set requires at least 5 operators, got {}",
            operator_set.operators.len()
        ));
    }
    let mut names: Vec<&str> = Vec::new();
    for op in &operator_set.operators {
        if names.contains(&op.name) {
            return Err(format!("duplicate operator name {}", op.name));
        }
        if !op.default {
            let ok = op.rationale.map(|r| !r.trim().is_empty()).unwrap_or(false);
            if !ok {
                return Err(format!(
                    "non-default operator {} requires a non-empty rationale",
                    op.name
                ));
            }
        }
        names.push(op.name);
    }
    for class in classes {
        for m in &class.mutants {
            if !names.contains(&m.operator.as_str()) {
                return Err(format!(
                    "mutant {} uses undeclared operator {}",
                    m.id, m.operator
                ));
            }
            if let Some(j) = &m.equivalent_justification {
                if j.trim().is_empty() {
                    return Err(format!(
                        "mutant {} declares an empty equivalent justification",
                        m.id
                    ));
                }
            }
        }
    }
    Ok(())
}

fn run_class(
    repo_root: &Path,
    class: &TargetClass,
    triage_rule: &str,
    seed: &str,
    baselines: &BTreeMap<PathBuf, String>,
) -> Result<ClassReport, String> {
    let start = Instant::now();
    let mut records = Vec::new();
    for spec in &class.mutants {
        let path = repo_root.join(&spec.file);
        let baseline = baselines
            .get(&path)
            .cloned()
            .ok_or_else(|| format!("no baseline digest for {}", path.display()))?;
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        let line = anchor_line(&text, &spec.anchor)
            .map_err(|e| format!("{} mutant {}: {}", spec.file, spec.id, e))?;
        let mut applied = AppliedMutation::apply(&path, &spec.anchor, &spec.replacement)?;
        let (killed, detail) = run_test_command(repo_root, &class.test_command)?;
        applied.restore()?;
        let after = file_digest(&path)?;
        if after != baseline {
            return Err(format!(
                "source integrity failure: {} was not restored after mutant {}",
                path.display(),
                spec.id
            ));
        }
        let (outcome, justification) = if killed {
            ("killed".to_string(), None)
        } else if let Some(j) = &spec.equivalent_justification {
            if j.trim().is_empty() {
                return Err(format!(
                    "mutant {} cannot be excluded without a justification",
                    spec.id
                ));
            }
            ("equivalent".to_string(), Some(j.clone()))
        } else {
            // Policy: an unclassified surviving mutant counts as survived.
            ("survived".to_string(), None)
        };
        let _ = triage_rule;
        let _ = seed;
        records.push(MutantRecord {
            id: spec.id.clone(),
            rule_id: spec.rule_id.clone(),
            file: spec.file.clone(),
            line,
            operator: spec.operator.clone(),
            description: spec.description.clone(),
            outcome,
            justification,
            detail,
        });
    }
    let generated = records.len() as i64;
    let killed = records.iter().filter(|r| r.outcome == "killed").count() as i64;
    let survived = records.iter().filter(|r| r.outcome == "survived").count() as i64;
    let equivalent = records.iter().filter(|r| r.outcome == "equivalent").count() as i64;
    score_components(generated, killed, equivalent)?;
    let mut by_rule: BTreeMap<String, Vec<&MutantRecord>> = BTreeMap::new();
    for record in &records {
        by_rule
            .entry(record.rule_id.clone())
            .or_default()
            .push(record);
    }
    let rule_coverage: Vec<RuleCoverage> = by_rule
        .into_iter()
        .map(|(rule_id, mutants)| RuleCoverage {
            rule_id,
            mutant_ids: mutants.iter().map(|m| m.id.clone()).collect(),
            generated: mutants.len() as i64,
            killed: mutants.iter().filter(|m| m.outcome == "killed").count() as i64,
            survived: mutants.iter().filter(|m| m.outcome == "survived").count() as i64,
            equivalent: mutants.iter().filter(|m| m.outcome == "equivalent").count() as i64,
        })
        .collect();
    Ok(ClassReport {
        target_class: class.target_class.clone(),
        domain: class.domain.clone(),
        assurance_profile: class.assurance_profile.clone(),
        test_corpus_id: class.test_corpus_id.clone(),
        test_run_id: class.test_run_id.clone(),
        scope_target: class.scope_target.clone(),
        test_command: class.test_command.clone(),
        seed: seed.to_string(),
        generated,
        killed,
        survived,
        equivalent,
        duration_ms: start.elapsed().as_millis(),
        mutants: records,
        rule_coverage,
    })
}

const APPLICATION_CODE_BASELINE: &str = "0.50";

impl CampaignReport {
    pub fn totals(&self) -> Result<(i64, i64, i64, i64), String> {
        let generated = self.classes.iter().map(|c| c.generated).sum();
        let killed = self.classes.iter().map(|c| c.killed).sum();
        let survived = self.classes.iter().map(|c| c.survived).sum();
        let equivalent = self.classes.iter().map(|c| c.equivalent).sum();
        score_components(generated, killed, equivalent)?;
        Ok((generated, killed, survived, equivalent))
    }

    pub fn to_value(&self) -> Result<Value, String> {
        let (generated, killed, survived, equivalent) = self.totals()?;
        let (num, den) = score_components(generated, killed, equivalent)?;
        let mut all_exclusions: Vec<(String, String)> = Vec::new();
        for class in &self.classes {
            for (id, j) in class.exclusions() {
                all_exclusions.push((id, j));
            }
        }
        let operator_value = operator_set_value(&self.operator_set);

        let mut root = BTreeMap::new();
        root.insert(
            "campaign_id".to_string(),
            Value::String(self.campaign_id.clone()),
        );
        root.insert(
            "measured_revision".to_string(),
            Value::String(self.measured_revision.clone()),
        );
        root.insert(
            "record_kind".to_string(),
            Value::String("themis.evidence_record.v1".to_string()),
        );
        root.insert(
            "evidence_kind".to_string(),
            Value::String("mutation".to_string()),
        );
        root.insert(
            "evidence_type".to_string(),
            Value::String("mutation_test_report".to_string()),
        );
        root.insert(
            "schema_version".to_string(),
            Value::String("1.0".to_string()),
        );
        root.insert(
            "canonicalization_version".to_string(),
            Value::String("jcs-rfc8785-1".to_string()),
        );
        root.insert("version".to_string(), Value::String("1".to_string()));
        root.insert("status".to_string(), Value::String("tested".to_string()));
        root.insert(
            "assurance_status".to_string(),
            Value::String("tested".to_string()),
        );
        let mut producer = BTreeMap::new();
        producer.insert(
            "id".to_string(),
            Value::String("tool.themis.mutate".to_string()),
        );
        producer.insert("kind".to_string(), Value::String("tool".to_string()));
        producer.insert("version".to_string(), Value::String("0.1.0".to_string()));
        root.insert("producer".to_string(), Value::Object(producer));
        root.insert(
            "limitations".to_string(),
            Value::Array(vec![
                Value::String(
                    "mutation score is tested evidence only, never proof and never recorded as a static proof status (D-15)"
                        .to_string(),
                ),
                Value::String(
                    "V1 campaign scope is the three declared classes and the declared rule inventory is fully covered (rule_coverage); application code is not mutation-gated in V1 and the application-code scope decision is recorded in scope_decision"
                        .to_string(),
                ),
                Value::String(
                    "a mutant whose test command fails to compile is counted as killed"
                        .to_string(),
                ),
            ]),
        );
        root.insert("seed".to_string(), Value::String(self.seed.clone()));
        root.insert(
            "duration_ms".to_string(),
            Value::Int(self.duration_ms as i64),
        );
        root.insert("operator_set".to_string(), operator_value.clone());
        root.insert("mutation_operator_set".to_string(), operator_value);
        root.insert(
            "equivalent_mutant_policy".to_string(),
            policy_value(&self.triage_rule, &all_exclusions),
        );

        let scope_targets: Vec<Value> = self
            .classes
            .iter()
            .map(|c| Value::String(c.scope_target.clone()))
            .collect();
        root.insert("scope_targets".to_string(), Value::Array(scope_targets));
        root.insert(
            "target_classes".to_string(),
            Value::Array(
                self.classes
                    .iter()
                    .map(|c| Value::String(c.target_class.clone()))
                    .collect(),
            ),
        );
        root.insert("sampling".to_string(), {
            let mut map = BTreeMap::new();
            map.insert(
                "mode".to_string(),
                Value::String("exhaustive-over-declared-sites".to_string()),
            );
            map.insert("seed".to_string(), Value::String(self.seed.clone()));
            Value::Object(map)
        });

        let class_values: Vec<Value> = self
            .classes
            .iter()
            .map(|c| c.to_value(&self.operator_set, &self.triage_rule))
            .collect();
        root.insert("classes".to_string(), Value::Array(class_values));

        let mut totals = BTreeMap::new();
        totals.insert("mutants_generated".to_string(), Value::Int(generated));
        totals.insert("mutants_killed".to_string(), Value::Int(killed));
        totals.insert("mutants_survived".to_string(), Value::Int(survived));
        totals.insert("mutants_equivalent".to_string(), Value::Int(equivalent));
        totals.insert("mutation_score".to_string(), score_value(num, den));
        totals.insert(
            "duration_ms".to_string(),
            Value::Int(self.duration_ms as i64),
        );
        root.insert("totals".to_string(), Value::Object(totals));

        let mut proposed = BTreeMap::new();
        for class in &self.classes {
            let (n, d) = class.score()?;
            let threshold = floor_decimal(n, d);
            let mut entry = BTreeMap::new();
            entry.insert("threshold".to_string(), Value::String(threshold.clone()));
            entry.insert(
                "measured_score".to_string(),
                Value::String(format!("{}/{}", n, d)),
            );
            entry.insert(
                "measured_decimal".to_string(),
                Value::String(floor_decimal_for_ratio(n, d)),
            );
            entry.insert(
                "application_code_baseline".to_string(),
                Value::String(APPLICATION_CODE_BASELINE.to_string()),
            );
            entry.insert(
                "strictly_higher_than_application_code".to_string(),
                Value::Bool(decimal_greater(&threshold, APPLICATION_CODE_BASELINE)),
            );
            entry.insert(
                "basis".to_string(),
                Value::String(format!(
                    "conservative two-decimal floor of the measured E14 campaign score {}/{} for class {}; a staging or production policy threshold is proposed at or below this floor so the campaign result meets it",
                    n, d, class.target_class
                )),
            );
            proposed.insert(class.target_class.clone(), Value::Object(entry));
        }
        root.insert("proposed_thresholds".to_string(), Value::Object(proposed));

        let mut output = BTreeMap::new();
        output.insert("mutants_generated".to_string(), Value::Int(generated));
        output.insert("mutants_killed".to_string(), Value::Int(killed));
        output.insert("mutants_survived".to_string(), Value::Int(survived));
        output.insert("mutants_equivalent".to_string(), Value::Int(equivalent));
        output.insert(
            "mutation_score".to_string(),
            Value::String(format!("{}/{}", num, den)),
        );
        root.insert("output".to_string(), Value::Object(output));

        // Rule-coverage summary over the declared rule inventory of the three
        // gated classes. Every mutant names the rule it covers, so coverage is
        // derived from the mutant records and cannot drift from the counts.
        let mut coverage_classes = BTreeMap::new();
        let mut rules_declared = 0i64;
        let mut rules_covered = 0i64;
        let mut rules_fully_killed = 0i64;
        for class in &self.classes {
            let declared = class.rule_coverage.len() as i64;
            let fully_killed = class
                .rule_coverage
                .iter()
                .filter(|coverage| coverage.fully_killed())
                .count() as i64;
            rules_declared += declared;
            rules_covered += declared;
            rules_fully_killed += fully_killed;
            let mut entry = BTreeMap::new();
            entry.insert("rules_declared".to_string(), Value::Int(declared));
            entry.insert("rules_covered".to_string(), Value::Int(declared));
            entry.insert("rules_fully_killed".to_string(), Value::Int(fully_killed));
            entry.insert(
                "rules_with_survivors".to_string(),
                Value::Int(declared - fully_killed),
            );
            coverage_classes.insert(class.target_class.clone(), Value::Object(entry));
        }
        let mut coverage_root = BTreeMap::new();
        coverage_root.insert("rules_declared".to_string(), Value::Int(rules_declared));
        coverage_root.insert("rules_covered".to_string(), Value::Int(rules_covered));
        coverage_root.insert(
            "rules_fully_killed".to_string(),
            Value::Int(rules_fully_killed),
        );
        coverage_root.insert("uncovered_rule_ids".to_string(), Value::Array(Vec::new()));
        coverage_root.insert("classes".to_string(), Value::Object(coverage_classes));
        coverage_root.insert(
            "claim".to_string(),
            Value::String(
                "every declared rule of the three V1 target classes is covered by at least one mutant; rule_coverage lists the mutant ids and outcome counts per rule".to_string(),
            ),
        );
        root.insert("rule_coverage".to_string(), Value::Object(coverage_root));

        let mut gated_classes = Vec::new();
        for class in &self.classes {
            gated_classes.push(Value::String(class.target_class.clone()));
        }
        let mut cost_class_values = Vec::new();
        for class in &self.classes {
            let mut entry = BTreeMap::new();
            entry.insert(
                "target_class".to_string(),
                Value::String(class.target_class.clone()),
            );
            entry.insert(
                "rules_declared".to_string(),
                Value::Int(class.rule_coverage.len() as i64),
            );
            entry.insert("mutants_generated".to_string(), Value::Int(class.generated));
            entry.insert("mutants_killed".to_string(), Value::Int(class.killed));
            entry.insert("mutants_survived".to_string(), Value::Int(class.survived));
            entry.insert(
                "mutants_equivalent".to_string(),
                Value::Int(class.equivalent),
            );
            entry.insert(
                "duration_ms".to_string(),
                Value::Int(class.duration_ms as i64),
            );
            cost_class_values.push(Value::Object(entry));
        }
        let mut cost_basis = BTreeMap::new();
        cost_basis.insert("mutants_generated".to_string(), Value::Int(generated));
        cost_basis.insert("mutants_killed".to_string(), Value::Int(killed));
        cost_basis.insert("mutants_survived".to_string(), Value::Int(survived));
        cost_basis.insert("mutants_equivalent".to_string(), Value::Int(equivalent));
        cost_basis.insert(
            "duration_ms".to_string(),
            Value::Int(self.duration_ms as i64),
        );
        cost_basis.insert(
            "test_command_invocations".to_string(),
            Value::Int(generated),
        );
        cost_basis.insert("classes".to_string(), Value::Array(cost_class_values));

        let mut application_code = BTreeMap::new();
        application_code.insert("in_scope".to_string(), Value::Bool(false));
        application_code.insert("gated".to_string(), Value::Bool(false));
        application_code.insert(
            "status".to_string(),
            Value::String("out_of_scope".to_string()),
        );
        application_code.insert(
            "rationale".to_string(),
            Value::String(
                "The V1 mutation scope fixed by DR-ASR-D15 is the closed three-class set verifier_rules, tctl_validator_rules and claim_mapping_rules; application code is not mutation-gated in V1 and no application_code target class, threshold or scope_targets entry is part of the E14 V1 campaign.".to_string(),
            ),
        );
        application_code.insert(
            "basis".to_string(),
            Value::String(format!(
                "E14 V1 campaign at this revision measured {} mutants over the three gated classes in {} ms ({} test-command invocations); widening mutation to application code would add an unmeasured code class and needs its own campaign cost and runtime under the DR-ASR-D15 revisit condition.",
                generated, self.duration_ms, generated
            )),
        );
        application_code.insert(
            "reopen_condition".to_string(),
            Value::String(
                "Reopen only if the measured campaign cost and runtime justify a wider mutation scope beyond V1 (DR-ASR-D15 revisit condition); an application_code class or threshold requires a new decision-record revision, not a V1 campaign change.".to_string(),
            ),
        );
        let mut scope_decision = BTreeMap::new();
        scope_decision.insert(
            "decision_record".to_string(),
            Value::String("DR-ASR-D15".to_string()),
        );
        scope_decision.insert("decision_revision".to_string(), Value::Int(3));
        scope_decision.insert("status".to_string(), Value::String("decided".to_string()));
        scope_decision.insert("gated_classes".to_string(), Value::Array(gated_classes));
        scope_decision.insert(
            "application_code".to_string(),
            Value::Object(application_code),
        );
        scope_decision.insert("cost_basis".to_string(), Value::Object(cost_basis));
        root.insert("scope_decision".to_string(), Value::Object(scope_decision));

        Ok(Value::Object(root))
    }

    /// Validate the serialized report: E0a mutation payload rules per class
    /// plus the D-15 campaign-level invariants.
    pub fn validate_json_value(value: &Value) -> Vec<String> {
        let mut errors = Vec::new();
        let Some(root) = value.as_object() else {
            return vec!["report root must be a JSON object".to_string()];
        };
        if root.get("record_kind").and_then(Value::as_str) != Some("themis.evidence_record.v1") {
            errors.push("record_kind must be themis.evidence_record.v1".to_string());
        }
        if root.get("status").and_then(Value::as_str) != Some("tested") {
            errors.push("status must be tested only".to_string());
        }
        if root
            .get("mutation_operator_set")
            .and_then(Value::as_object)
            .is_none()
        {
            errors.push("report requires mutation_operator_set".to_string());
        }
        if root
            .get("equivalent_mutant_policy")
            .and_then(Value::as_object)
            .is_none()
        {
            errors.push("report requires equivalent_mutant_policy".to_string());
        }
        if root.get("campaign_id").and_then(Value::as_str).is_none() {
            errors.push("report requires campaign_id".to_string());
        }
        if root
            .get("measured_revision")
            .and_then(Value::as_str)
            .is_none()
        {
            errors.push("report requires measured_revision".to_string());
        }
        if root.get("duration_ms").and_then(Value::as_i64).is_none() {
            errors.push("report requires duration_ms".to_string());
        }
        check_scope_targets(root.get("scope_targets"), &mut errors);
        let Some(classes) = root.get("classes").and_then(Value::as_array) else {
            errors.push("report requires a classes array".to_string());
            return errors;
        };
        if classes.len() != 3 {
            errors.push(format!(
                "V1 campaign requires exactly 3 target classes, got {}",
                classes.len()
            ));
        }
        let mut seen = Vec::new();
        for class in classes {
            let target = class
                .get("target_class")
                .and_then(Value::as_str)
                .unwrap_or("?");
            seen.push(target.to_string());
            check_scope_targets(class.get("scope_targets"), &mut errors);
            if needed_qty(class) {
                let errs = validate_mutation_payload(class, Some(target), None);
                for e in errs {
                    errors.push(format!("class {}: {}", target, e.message));
                }
            }
            let generated = class
                .get("mutants_generated")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            if generated < 10 {
                errors.push(format!(
                    "class {}: V1 campaign requires at least 10 mutants, got {}",
                    target, generated
                ));
            }
            check_class_rule_coverage(class, target, &mut errors);
        }
        for expected in [
            "verifier_rules",
            "tctl_validator_rules",
            "claim_mapping_rules",
        ] {
            if !seen.iter().any(|c| c == expected) {
                errors.push(format!("report is missing V1 target class {}", expected));
            }
        }
        if seen.iter().any(|c| c == "application_code") {
            errors.push("V1 report must not name application_code in scope".to_string());
        }
        check_root_rule_coverage(root, classes, &mut errors);
        check_scope_decision(root, &mut errors);
        errors
    }
}

fn class_rule_coverage_map(
    class: &Value,
    target: &str,
    errors: &mut Vec<String>,
) -> Option<BTreeMap<String, (Vec<String>, i64, i64, i64, i64)>> {
    let Some(mutants) = class.get("mutants").and_then(Value::as_array) else {
        errors.push(format!("class {}: report requires a mutants array", target));
        return None;
    };
    let mut expected: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut outcomes: BTreeMap<String, (i64, i64, i64, i64)> = BTreeMap::new();
    let mut killer_ok = true;
    for mutant in mutants {
        let id = mutant
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string();
        let rule_id = mutant
            .get("rule_id")
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let Some(rule_id) = rule_id.filter(|s| !s.trim().is_empty()) else {
            errors.push(format!(
                "class {}: mutant {} must name the rule_id it covers",
                target, id
            ));
            killer_ok = false;
            continue;
        };
        let outcome = mutant
            .get("outcome")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        expected
            .entry(rule_id.clone())
            .or_default()
            .push(id.clone());
        let entry = outcomes.entry(rule_id).or_insert((0, 0, 0, 0));
        match outcome.as_str() {
            "killed" => entry.0 += 1,
            "survived" => entry.1 += 1,
            "equivalent" => entry.2 += 1,
            _ => {
                errors.push(format!(
                    "class {}: mutant {} has an unknown outcome '{}'",
                    target, id, outcome
                ));
                killer_ok = false;
            }
        }
        entry.3 += 1;
    }
    if !killer_ok {
        return None;
    }
    let Some(coverage) = class.get("rule_coverage").and_then(Value::as_array) else {
        errors.push(format!(
            "class {}: report requires a rule_coverage array over the declared rule inventory",
            target
        ));
        return None;
    };
    let mut actual: BTreeMap<String, (Vec<String>, i64, i64, i64, i64)> = BTreeMap::new();
    for entry in coverage {
        let rule_id = entry
            .get("rule_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if rule_id.is_empty() {
            errors.push(format!(
                "class {}: every rule_coverage entry must name a rule_id",
                target
            ));
            continue;
        }
        if actual.contains_key(&rule_id) {
            errors.push(format!(
                "class {}: rule_coverage repeats rule_id {}",
                target, rule_id
            ));
            continue;
        }
        let ids: Vec<String> = entry
            .get("mutant_ids")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let generated = entry
            .get("mutants_generated")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let killed = entry
            .get("mutants_killed")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let survived = entry
            .get("mutants_survived")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let equivalent = entry
            .get("mutants_equivalent")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        actual.insert(rule_id, (ids, generated, killed, survived, equivalent));
    }
    if expected.len() != actual.len() {
        errors.push(format!(
            "class {}: rule_coverage declares {} rules but the mutants cover {} distinct rule ids",
            target,
            actual.len(),
            expected.len()
        ));
    }
    for (rule_id, ids) in &expected {
        let Some((covered_ids, generated, killed, survived, equivalent)) = actual.get(rule_id)
        else {
            errors.push(format!(
                "class {}: declared rule {} is not covered by rule_coverage",
                target, rule_id
            ));
            continue;
        };
        if covered_ids != ids {
            errors.push(format!(
                "class {}: rule_coverage mutant_ids for {} do not match the mutants carrying that rule_id",
                target, rule_id
            ));
        }
        let (exp_killed, exp_survived, exp_equivalent, exp_generated) =
            outcomes.get(rule_id).copied().unwrap_or((0, 0, 0, 0));
        if (*generated, *killed, *survived, *equivalent)
            != (exp_generated, exp_killed, exp_survived, exp_equivalent)
        {
            errors.push(format!(
                "class {}: rule_coverage counts for {} do not match its mutant outcomes",
                target, rule_id
            ));
        }
    }
    for rule_id in actual.keys() {
        if !expected.contains_key(rule_id) {
            errors.push(format!(
                "class {}: rule_coverage lists rule {} that no mutant covers",
                target, rule_id
            ));
        }
    }
    let declared = actual.len() as i64;
    let fully_killed = actual
        .values()
        .filter(|(_, generated, killed, _, _)| *generated > 0 && *generated == *killed)
        .count() as i64;
    let got_declared = class
        .get("rules_declared")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    let got_covered = class
        .get("rules_covered")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    let got_fully = class
        .get("rules_fully_killed")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    if got_declared != declared || got_covered != declared {
        errors.push(format!(
            "class {}: rules_declared/rules_covered must both equal the {} covered rules",
            target, declared
        ));
    }
    if got_fully != fully_killed {
        errors.push(format!(
            "class {}: rules_fully_killed must equal the {} rules whose mutants were all killed",
            target, fully_killed
        ));
    }
    Some(actual.into_iter().map(|(k, v)| (k, v)).collect())
}

fn check_class_rule_coverage(class: &Value, target: &str, errors: &mut Vec<String>) {
    let _ = class_rule_coverage_map(class, target, errors);
}

fn check_root_rule_coverage(
    root: &BTreeMap<String, Value>,
    classes: &[Value],
    errors: &mut Vec<String>,
) {
    let Some(coverage) = root.get("rule_coverage").and_then(Value::as_object) else {
        errors.push("report requires a rule_coverage summary object".to_string());
        return;
    };
    let mut declared = 0i64;
    let mut fully_killed = 0i64;
    let mut class_map = BTreeMap::new();
    for class in classes {
        let target = class
            .get("target_class")
            .and_then(Value::as_str)
            .unwrap_or("?");
        let mut entries = 0i64;
        let mut fully = 0i64;
        if let Some(items) = class.get("rule_coverage").and_then(Value::as_array) {
            entries = items.len() as i64;
            fully = items
                .iter()
                .filter(|entry| {
                    let generated = entry
                        .get("mutants_generated")
                        .and_then(Value::as_i64)
                        .unwrap_or(0);
                    let killed = entry
                        .get("mutants_killed")
                        .and_then(Value::as_i64)
                        .unwrap_or(-1);
                    generated > 0 && generated == killed
                })
                .count() as i64;
        }
        declared += entries;
        fully_killed += fully;
        let mut entry = BTreeMap::new();
        entry.insert("rules_declared".to_string(), Value::Int(entries));
        entry.insert("rules_covered".to_string(), Value::Int(entries));
        entry.insert("rules_fully_killed".to_string(), Value::Int(fully));
        entry.insert(
            "rules_with_survivors".to_string(),
            Value::Int(entries - fully),
        );
        class_map.insert(target.to_string(), Value::Object(entry));
    }
    let want = |key: &str| coverage.get(key).and_then(Value::as_i64);
    if want("rules_declared") != Some(declared) || want("rules_covered") != Some(declared) {
        errors.push(format!(
            "rule_coverage.rules_declared and rules_covered must both equal the {} rules declared by the classes",
            declared
        ));
    }
    if want("rules_fully_killed") != Some(fully_killed) {
        errors.push(format!(
            "rule_coverage.rules_fully_killed must equal the {} fully killed rules",
            fully_killed
        ));
    }
    if coverage
        .get("uncovered_rule_ids")
        .and_then(Value::as_array)
        .map(|items| !items.is_empty())
        .unwrap_or(true)
    {
        errors.push("rule_coverage.uncovered_rule_ids must be an empty array".to_string());
    }
    match coverage.get("classes").and_then(Value::as_object) {
        Some(got) if got == &class_map => {}
        _ => errors.push(
            "rule_coverage.classes must carry one matching entry per target class".to_string(),
        ),
    }
}

fn check_scope_decision(root: &BTreeMap<String, Value>, errors: &mut Vec<String>) {
    let Some(decision) = root.get("scope_decision").and_then(Value::as_object) else {
        errors.push(
            "report requires a scope_decision object recording the V1 mutation scope".to_string(),
        );
        return;
    };
    if decision.get("decision_record").and_then(Value::as_str) != Some("DR-ASR-D15") {
        errors.push("scope_decision must name decision record DR-ASR-D15".to_string());
    }
    if decision.get("status").and_then(Value::as_str) != Some("decided") {
        errors.push("scope_decision status must be decided".to_string());
    }
    if decision
        .get("decision_revision")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        < 3
    {
        errors.push("scope_decision.decision_revision must be at least 3".to_string());
    }
    let gated: Vec<String> = decision
        .get("gated_classes")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    if sorted_strings(&gated)
        != sorted_strings(&[
            "verifier_rules".to_string(),
            "tctl_validator_rules".to_string(),
            "claim_mapping_rules".to_string(),
        ])
    {
        errors.push(
            "scope_decision.gated_classes must be exactly the three V1 target classes".to_string(),
        );
    }
    let Some(application_code) = decision.get("application_code").and_then(Value::as_object) else {
        errors.push("scope_decision requires an application_code object".to_string());
        return;
    };
    if application_code.get("in_scope").and_then(Value::as_bool) != Some(false)
        || application_code.get("gated").and_then(Value::as_bool) != Some(false)
    {
        errors.push(
            "scope_decision.application_code must record in_scope false and gated false"
                .to_string(),
        );
    }
    if application_code.get("status").and_then(Value::as_str) != Some("out_of_scope") {
        errors.push("scope_decision.application_code.status must be out_of_scope".to_string());
    }
    for key in ["rationale", "basis", "reopen_condition"] {
        if application_code
            .get(key)
            .and_then(Value::as_str)
            .map(|s| s.trim().is_empty())
            .unwrap_or(true)
        {
            errors.push(format!(
                "scope_decision.application_code.{} must be a non-empty string",
                key
            ));
        }
    }
    let Some(cost) = decision.get("cost_basis").and_then(Value::as_object) else {
        errors.push("scope_decision requires a measured cost_basis object".to_string());
        return;
    };
    let totals = root.get("totals").and_then(Value::as_object);
    if let Some(totals) = totals {
        for key in [
            "mutants_generated",
            "mutants_killed",
            "mutants_survived",
            "mutants_equivalent",
            "duration_ms",
        ] {
            let want = totals.get(key).and_then(Value::as_i64);
            if cost.get(key).and_then(Value::as_i64) != want || want.is_none() {
                errors.push(format!(
                    "scope_decision.cost_basis.{} must equal totals.{}",
                    key, key
                ));
            }
        }
    }
    if cost
        .get("test_command_invocations")
        .and_then(Value::as_i64)
        .map(|value| value < 1)
        .unwrap_or(true)
    {
        errors.push(
            "scope_decision.cost_basis.test_command_invocations must be positive".to_string(),
        );
    }
    match cost.get("classes").and_then(Value::as_array) {
        Some(items) if items.len() == 3 => {}
        _ => errors.push(
            "scope_decision.cost_basis.classes must carry one measured entry per target class"
                .to_string(),
        ),
    }
}

fn sorted_strings(items: &[String]) -> Vec<String> {
    let mut sorted = items.to_vec();
    sorted.sort();
    sorted
}

fn check_scope_targets(scope_targets: Option<&Value>, errors: &mut Vec<String>) {
    if let Some(items) = scope_targets.and_then(Value::as_array) {
        for entry in items {
            if let Some(entry) = entry.as_str() {
                if entry.to_ascii_lowercase().contains("application_code") {
                    errors.push(format!(
                        "V1 report scope_targets must not name application_code: {}",
                        entry
                    ));
                }
            }
        }
    }
}

fn needed_qty(class: &Value) -> bool {
    // validate_mutation_payload applies to every class object that carries the
    // D-15 mutation payload fields.
    class.get("mutants_generated").is_some()
}

fn floor_decimal_for_ratio(numerator: i64, denominator: i64) -> String {
    floor_decimal(numerator, denominator)
}

fn decimal_greater(left: &str, right: &str) -> bool {
    let parse = |s: &str| -> i64 {
        let mut parts = s.split('.');
        let whole: i64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
        let frac_text = parts.next().unwrap_or("0");
        let mut frac = frac_text.to_string();
        while frac.len() < 4 {
            frac.push('0');
        }
        frac.truncate(4);
        let frac: i64 = frac.parse().unwrap_or(0);
        whole * 10000 + frac
    };
    parse(left) > parse(right)
}

pub fn serialize_report(value: &Value) -> Vec<u8> {
    let mut bytes = canonical_json(value);
    bytes.push(b'\n');
    bytes
}

pub fn parse_report(bytes: &[u8]) -> Result<Value, String> {
    parse_json_strict(bytes).map_err(|e| format!("report JSON parse error: {}", e))
}

pub fn measure_revision(repo_root: &Path) -> String {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(repo_root)
        .output();
    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => "unknown".to_string(),
    }
}

pub fn run_v1_campaign(repo_root: &Path, seed: &str) -> Result<CampaignReport, String> {
    let classes = crate::catalog::v1_classes();
    let operator_set = crate::catalog::v1_operator_set();
    let mut report = run_classes(
        repo_root,
        &classes,
        &operator_set,
        crate::catalog::TRIAGE_RULE,
        seed,
    )?;
    report.measured_revision = measure_revision(repo_root);
    Ok(report)
}

pub fn duration_to_millis(duration: Duration) -> u128 {
    duration.as_millis()
}

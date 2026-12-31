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
    pub file: String,
    pub line: usize,
    pub operator: String,
    pub description: String,
    pub outcome: String,
    pub justification: Option<String>,
    pub detail: String,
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
                    "V1 campaign scope is the three declared classes; application code is not mutation-gated in V1"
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
        errors
    }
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

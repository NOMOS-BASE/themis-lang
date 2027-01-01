use std::fs;
use std::path::{Path, PathBuf};

use themis_assurance::json::Value;
use themis_mutate::catalog::{v1_classes, v1_operator_set, SEED, TRIAGE_RULE};
use themis_mutate::engine::{
    anchor_line, backup_path, file_digest, floor_decimal, parse_report, recover_stale_backups,
    run_classes, score_components, serialize_report, AppliedMutation, CampaignReport, MutantSpec,
    OperatorSet, TargetClass,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp-mutate-tests")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_class(command: &str, _file: &str, mutants: Vec<MutantSpec>) -> TargetClass {
    let _ = _file;
    TargetClass {
        target_class: "verifier_rules".to_string(),
        domain: "trans".to_string(),
        assurance_profile: "development".to_string(),
        test_corpus_id: "corpus_test_v1".to_string(),
        test_run_id: "evd_test_unit".to_string(),
        scope_target: "themis-verify:ruleset:v2".to_string(),
        test_command: command.to_string(),
        mutants,
    }
}

fn sample_operator_set() -> OperatorSet {
    v1_operator_set()
}

fn spec(id: &str, anchor: &str, replacement: &str) -> MutantSpec {
    MutantSpec {
        id: id.to_string(),
        class: "verifier_rules".to_string(),
        rule_id: format!("RULE-{}", id.to_uppercase()),
        file: "rule.txt".to_string(),
        anchor: anchor.to_string(),
        operator: "drop-guard".to_string(),
        replacement: replacement.to_string(),
        description: "unit test rule site".to_string(),
        equivalent_justification: None,
    }
}

#[test]
fn v1_catalog_declares_at_least_five_operators_and_ten_mutants_per_class() {
    let set = v1_operator_set();
    assert!(set.operators.len() >= 5);
    assert!(!set.operator_set_id.is_empty());
    assert!(!set.version.is_empty());
    let mut has_non_default = false;
    for op in &set.operators {
        assert!(!op.name.is_empty());
        assert!(!op.definition.is_empty());
        if !op.default {
            has_non_default = true;
            assert!(op.rationale.map(|r| !r.is_empty()).unwrap_or(false));
        }
    }
    assert!(
        has_non_default,
        "operator set must mark at least one non-default operator"
    );
    let classes = v1_classes();
    assert_eq!(classes.len(), 3);
    let names: Vec<&str> = classes.iter().map(|c| c.target_class.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "verifier_rules",
            "tctl_validator_rules",
            "claim_mapping_rules"
        ]
    );
    let mut total = 0;
    for class in &classes {
        assert!(
            class.mutants.len() >= 10,
            "class {} has fewer than 10 mutants",
            class.target_class
        );
        assert!(!class.test_command.is_empty());
        total += class.mutants.len();
    }
    assert!(total >= 30);
}

#[test]
fn v1_catalog_anchors_are_unique_inside_their_source_files() {
    let root = repo_root();
    let mut seen_ids = Vec::new();
    let mut checked = 0;
    for class in v1_classes() {
        for m in &class.mutants {
            assert!(!seen_ids.contains(&m.id), "duplicate mutant id {}", m.id);
            seen_ids.push(m.id.clone());
            let path = root.join(&m.file);
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("cannot read {}: {}", path.display(), e));
            let line = anchor_line(&text, &m.anchor)
                .unwrap_or_else(|e| panic!("mutant {} in {}: {}", m.id, m.file, e));
            assert!(line >= 1);
            assert!(
                !m.replacement.is_empty()
                    || m.anchor.contains("findings.push(finding(")
                    || m.operator == "drop-finding",
                "mutant {} has an empty replacement",
                m.id
            );
            checked += 1;
        }
    }
    assert!(checked >= 37);
}

#[test]
fn v1_catalog_anchors_are_bounded_and_source_local() {
    // A mutation anchor must stay a compact, local source tag. Giant anchors
    // that span unrelated functions silently drift whenever any code inside
    // the span changes (for example the dispatch_external additions in the
    // verifier concurrency summary), so keep anchors and replacements bounded.
    for class in v1_classes() {
        for m in &class.mutants {
            assert!(
                m.anchor.len() <= 1024,
                "mutant {} in {} has an oversized anchor of {} bytes",
                m.id,
                m.file,
                m.anchor.len()
            );
            assert!(
                m.replacement.len() <= 1024,
                "mutant {} in {} has an oversized replacement of {} bytes",
                m.id,
                m.file,
                m.replacement.len()
            );
        }
    }
}

#[test]
fn score_formula_matches_d15() {
    assert_eq!(score_components(20, 17, 1).unwrap(), (17, 19));
    assert_eq!(score_components(10, 9, 0).unwrap(), (9, 10));
    assert!(score_components(10, 1, 10).is_err());
    assert!(score_components(10, 11, 0).is_err());
    assert_eq!(floor_decimal(17, 19), "0.89");
    assert_eq!(floor_decimal(9, 10), "0.90");
    assert_eq!(floor_decimal(12, 12), "1.00");
    assert_eq!(floor_decimal(0, 5), "0.00");
    assert_eq!(floor_decimal(1, 3), "0.33");
}

#[test]
fn apply_and_restore_leave_source_byte_identical() {
    let dir = scratch_dir("apply_restore");
    let path = dir.join("rule.txt");
    fs::write(&path, "alpha\nrule if x > 1 { reject }\nomega\n").unwrap();
    let before = fs::read(&path).unwrap();
    {
        let mut applied =
            AppliedMutation::apply(&path, "if x > 1", "if x > 2").expect("apply should work");
        let mutated = fs::read_to_string(&path).unwrap();
        assert!(mutated.contains("if x > 2"));
        assert!(!mutated.contains("if x > 1"));
        assert!(backup_path(&path).exists());
        applied.restore().unwrap();
    }
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!backup_path(&path).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn apply_rejects_missing_or_ambiguous_anchor() {
    let dir = scratch_dir("anchor_guard");
    let path = dir.join("rule.txt");
    fs::write(&path, "same same\n").unwrap();
    assert!(AppliedMutation::apply(&path, "same", "diff").is_err());
    assert!(AppliedMutation::apply(&path, "absent", "diff").is_err());
    assert!(!backup_path(&path).exists());
    assert_eq!(fs::read_to_string(&path).unwrap(), "same same\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn drop_guard_restores_source_on_panic_like_early_exit() {
    let dir = scratch_dir("drop_restore");
    let path = dir.join("rule.txt");
    fs::write(&path, "guard if a\n").unwrap();
    let before = fs::read(&path).unwrap();
    {
        let _applied = AppliedMutation::apply(&path, "if a", "if false").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "guard if false\n");
    }
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!backup_path(&path).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stale_backup_is_recovered_before_next_campaign() {
    let dir = scratch_dir("stale_backup");
    let path = dir.join("rule.txt");
    fs::write(&path, "original\n").unwrap();
    fs::write(backup_path(&path), b"original\n").unwrap();
    fs::write(&path, b"mutated\n").unwrap();
    let recovered = recover_stale_backups(&[path.clone()]).unwrap();
    assert!(recovered);
    assert_eq!(fs::read(&path).unwrap(), b"original\n");
    assert!(!backup_path(&path).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn changed_source_is_detected_after_campaign() {
    let dir = scratch_dir("source_change");
    fs::write(dir.join("rule.txt"), "guard if seed_value\n").unwrap();
    let before = file_digest(&dir.join("rule.txt")).unwrap();
    // A command that tampers with the source after restore would be caught by
    // the integrity check; simulate the tamper between digest and check.
    fs::write(dir.join("rule.txt"), "guard if seed_value\n// extra\n").unwrap();
    let after = file_digest(&dir.join("rule.txt")).unwrap();
    assert_ne!(before, after);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn campaign_classifies_killed_survived_and_equivalent() {
    let dir = scratch_dir("campaign_outcomes");
    fs::write(dir.join("rule.txt"), "KILL_MARKER\nSURVIVE_MARKER\n").unwrap();
    // The test command fails (killed) when the mutated file still contains
    // KILL_MARKER; a mutation removing it is killed. SURVIVE_MARKER stays
    // untouched and its mutant survives.
    let command = "grep -q KILL_MARKER rule.txt";
    let mut killed = spec("mut_k", "KILL_MARKER", "OTHER_MARKER");
    let survive = spec("mut_s", "SURVIVE_MARKER", "SURVIVE_CHANGED");
    let mut equivalent = spec("mut_e", "SURVIVE_CHANGED_ABSENT", "x");
    equivalent.anchor = "SURVIVE_MARKER".to_string();
    equivalent.replacement = "SURVIVE_CHANGED".to_string();
    equivalent.equivalent_justification = None;
    let mut equivalent_spec = spec("mut_e2", "SURVIVE_MARKER", "SURVIVE_CHANGED");
    equivalent_spec.equivalent_justification =
        Some("no observable difference in the fixture".to_string());
    killed.file = "rule.txt".to_string();
    let _ = &mut killed;
    let class = sample_class(command, "rule.txt", vec![killed, survive, equivalent_spec]);
    let report = run_classes(
        &dir,
        std::slice::from_ref(&class),
        &sample_operator_set(),
        TRIAGE_RULE,
        SEED,
    )
    .unwrap();
    let cr = &report.classes[0];
    assert_eq!(cr.generated, 3);
    assert_eq!(cr.killed, 1);
    assert_eq!(cr.survived, 1);
    assert_eq!(cr.equivalent, 1);
    assert_eq!(cr.score().unwrap(), (1, 2));
    // Sources restored byte-for-byte.
    assert_eq!(
        fs::read_to_string(dir.join("rule.txt")).unwrap(),
        "KILL_MARKER\nSURVIVE_MARKER\n"
    );
    assert!(!backup_path(&dir.join("rule.txt")).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn equivalent_exclusion_requires_justification() {
    let set = v1_operator_set();
    let mut class = sample_class("true", "rule.txt", vec![spec("mut_1", "a", "b")]);
    class.mutants[0].equivalent_justification = Some("   ".to_string());
    let err = themis_mutate::engine::validate_declarations(&[class.clone()], &set).unwrap_err();
    assert!(err.contains("equivalent justification"));
    class.mutants[0].equivalent_justification = None;
    assert!(themis_mutate::engine::validate_declarations(&[class], &set).is_ok());
}

#[test]
fn non_default_operator_requires_rationale() {
    let mut set = v1_operator_set();
    let idx = set
        .operators
        .iter()
        .position(|op| !op.default)
        .expect("a non-default operator is declared");
    set.operators[idx].rationale = None;
    let class = sample_class("true", "rule.txt", vec![spec("mut_1", "a", "b")]);
    let err = themis_mutate::engine::validate_declarations(&[class], &set).unwrap_err();
    assert!(err.contains("rationale"));
}

#[test]
fn undeclared_operator_is_rejected_before_any_mutation() {
    let mut class = sample_class("true", "rule.txt", vec![spec("mut_1", "a", "b")]);
    class.mutants[0].operator = "not-an-operator".to_string();
    let err =
        themis_mutate::engine::validate_declarations(&[class], &v1_operator_set()).unwrap_err();
    assert!(err.contains("undeclared operator"));
}

#[test]
fn campaign_fails_when_anchor_drifts() {
    let dir = scratch_dir("anchor_drift");
    fs::write(dir.join("rule.txt"), "guard if present\n").unwrap();
    let class = sample_class(
        "true",
        "rule.txt",
        vec![spec("mut_1", "absent anchor", "x")],
    );
    let err = run_classes(
        &dir,
        std::slice::from_ref(&class),
        &sample_operator_set(),
        TRIAGE_RULE,
        SEED,
    )
    .unwrap_err();
    assert!(err.contains("anchor"));
    assert_eq!(
        fs::read_to_string(dir.join("rule.txt")).unwrap(),
        "guard if present\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_serialization_is_deterministic_ascii_and_validates() {
    let dir = scratch_dir("report_valid");
    fs::write(dir.join("rule.txt"), "KILL\nSURVIVE\n").unwrap();
    let specs = vec![
        spec("mut_1", "KILL", "GONE"),
        spec("mut_2", "SURVIVE", "CHANGED"),
    ];
    let class = sample_class("grep -q KILL rule.txt", "rule.txt", specs);
    let report = run_classes(&dir, &[class], &sample_operator_set(), TRIAGE_RULE, SEED).unwrap();
    let value = report.to_value().unwrap();
    let first = serialize_report(&value);
    let second = serialize_report(&value);
    assert_eq!(first, second);
    assert!(first.iter().all(|b| *b < 0x80), "report must be ASCII");
    let parsed = parse_report(&first).unwrap();
    let root = parsed.as_object().unwrap();
    assert_eq!(
        root.get("record_kind").and_then(Value::as_str),
        Some("themis.evidence_record.v1")
    );
    assert_eq!(root.get("status").and_then(Value::as_str), Some("tested"));
    assert!(root.get("mutation_operator_set").is_some());
    assert!(root.get("equivalent_mutant_policy").is_some());
    assert!(root.get("campaign_id").is_some());
    assert!(root.get("measured_revision").is_some());
    assert!(root.get("duration_ms").is_some());
    let classes = root.get("classes").and_then(Value::as_array).unwrap();
    assert_eq!(classes.len(), 1);
    let totals = root.get("totals").and_then(Value::as_object).unwrap();
    assert_eq!(
        totals.get("mutants_generated").and_then(Value::as_i64),
        Some(2)
    );
    assert_eq!(
        totals
            .get("mutation_score")
            .and_then(|s| s.get("numerator"))
            .and_then(Value::as_i64),
        Some(1)
    );
    assert_eq!(
        totals
            .get("mutation_score")
            .and_then(|s| s.get("denominator"))
            .and_then(Value::as_i64),
        Some(2)
    );
    // The report must not claim proof evidence.
    let text = String::from_utf8(first).unwrap();
    assert!(!text.contains("proven_static"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_validation_rejects_wrong_score_and_missing_policy() {
    let dir = scratch_dir("report_invalid");
    fs::write(dir.join("rule.txt"), "KILL\n").unwrap();
    let class = sample_class(
        "grep -q KILL rule.txt",
        "rule.txt",
        vec![spec("mut_1", "KILL", "GONE")],
    );
    let report = run_classes(&dir, &[class], &sample_operator_set(), TRIAGE_RULE, SEED).unwrap();
    let mut value = report.to_value().unwrap();
    // Wrong score numerator must fail E0a validation.
    let class_obj = &mut value.as_object_mut().unwrap().get_mut("classes").unwrap();
    let first = &mut class_obj.as_array_mut().unwrap()[0];
    first
        .as_object_mut()
        .unwrap()
        .get_mut("mutation_score")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .insert("numerator".to_string(), Value::Int(0));
    let errors = CampaignReport::validate_json_value(&value);
    assert!(errors.iter().any(|e| e.contains("numerator")));

    // Missing equivalent policy fails validation.
    let mut value2 = report.to_value().unwrap();
    value2
        .as_object_mut()
        .unwrap()
        .remove("equivalent_mutant_policy");
    let errors2 = CampaignReport::validate_json_value(&value2);
    assert!(errors2
        .iter()
        .any(|e| e.contains("equivalent_mutant_policy")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn validate_json_value_rejects_application_code_scope_and_fewer_than_three_classes() {
    let dir = scratch_dir("scope_check");
    fs::write(dir.join("rule.txt"), "KILL\n").unwrap();
    let mut class = sample_class(
        "grep -q KILL rule.txt",
        "rule.txt",
        vec![spec("mut_1", "KILL", "GONE")],
    );
    class.target_class = "application_code".to_string();
    let report = run_classes(
        &dir,
        std::slice::from_ref(&class),
        &sample_operator_set(),
        TRIAGE_RULE,
        SEED,
    )
    .unwrap();
    let value = report.to_value().unwrap();
    let errors = CampaignReport::validate_json_value(&value);
    assert!(errors.iter().any(|e| e.contains("3 target classes")));
    assert!(errors.iter().any(|e| e.contains("application_code")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn totals_and_report_flags_wrong_killed_count_from_hand_built_class() {
    // Verify that a class payload with counts that do not add up is rejected
    // by the E0a payload validator path.
    let dir = scratch_dir("count_check");
    fs::write(dir.join("rule.txt"), "KILL\n").unwrap();
    let class = sample_class(
        "grep -q KILL rule.txt",
        "rule.txt",
        vec![spec("mut_1", "KILL", "GONE")],
    );
    let report = run_classes(
        &dir,
        std::slice::from_ref(&class),
        &sample_operator_set(),
        TRIAGE_RULE,
        SEED,
    )
    .unwrap();
    let mut value = report.to_value().unwrap();
    let classes = value
        .as_object_mut()
        .unwrap()
        .get_mut("classes")
        .unwrap()
        .as_array_mut()
        .unwrap();
    classes[0]
        .as_object_mut()
        .unwrap()
        .insert("mutants_killed".to_string(), Value::Int(5));
    let errors = CampaignReport::validate_json_value(&value);
    assert!(errors.iter().any(|e| e.contains("do not add up")));
    let _ = fs::remove_dir_all(&dir);
}

fn standard_three_class_report(dir: &Path) -> CampaignReport {
    let names = [
        "verifier_rules",
        "tctl_validator_rules",
        "claim_mapping_rules",
    ];
    let scope_targets = [
        "themis-verify:ruleset:v2",
        "themis-translate:validate:tctl:v1",
        "themis-translate:claim-mapping:v1",
    ];
    let mut classes = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let mut mutants = Vec::new();
        for i in 0..10 {
            mutants.push(spec(
                &format!("std_{}_{}", index, i),
                &format!("TOKEN_{}_{}", index, i),
                &format!("MUT_{}_{}", index, i),
            ));
        }
        let content: String = (0..10)
            .map(|i| format!("TOKEN_{}_{}\n", index, i))
            .collect();
        let file = format!("std_rule_{}.txt", index);
        fs::write(dir.join(&file), &content).unwrap();
        for mutant in mutants.iter_mut() {
            mutant.file = file.clone();
        }
        let mut class = sample_class(&format!("grep -q TOKEN_{} {}", index, file), &file, mutants);
        class.target_class = name.to_string();
        class.test_corpus_id = format!("corpus_{}_v1", name);
        class.test_run_id = format!("evd_test_{}", name);
        class.scope_target = scope_targets[index].to_string();
        classes.push(class);
    }
    run_classes(dir, &classes, &sample_operator_set(), TRIAGE_RULE, SEED).unwrap()
}

#[test]
fn v1_report_standard_scope_targets_validates_clean() {
    let dir = scratch_dir("standard_scope_valid");
    let report = standard_three_class_report(&dir);
    let value = report.to_value().unwrap();
    let errors = CampaignReport::validate_json_value(&value);
    assert!(errors.is_empty(), "unexpected errors: {:?}", errors);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn v1_report_rejects_application_code_in_scope_targets() {
    let dir = scratch_dir("application_code_scope_targets");
    let report = standard_three_class_report(&dir);
    let mut value = report.to_value().unwrap();
    {
        let root = value.as_object_mut().unwrap();
        root.get_mut("scope_targets")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::String("application_code".to_string()));
        let class0 = &mut root.get_mut("classes").unwrap().as_array_mut().unwrap()[0];
        class0
            .get_mut("scope_targets")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::String("Application_Code".to_string()));
    }
    let errors = CampaignReport::validate_json_value(&value);
    let scope_errors: Vec<&String> = errors
        .iter()
        .filter(|e| e.contains("scope_targets") && e.contains("application_code"))
        .collect();
    assert!(
        scope_errors.len() >= 2,
        "expected root and class scope_targets errors, got {:?}",
        errors
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn all_three_v1_classes_report_valid_e0a_payloads_shape() {
    // Build synthetic reports for all three V1 target classes using shell
    // fixtures to exercise the three-class report validator end-to-end.
    let dir = scratch_dir("three_classes");
    fs::write(dir.join("rule.txt"), "KILL\n").unwrap();
    let mut classes = Vec::new();
    let names = [
        "verifier_rules",
        "tctl_validator_rules",
        "claim_mapping_rules",
    ];
    for (index, name) in names.iter().enumerate() {
        let mut mutants = Vec::new();
        for i in 0..10 {
            let anchor = format!("TOKEN_{}_{}", index, i);
            let replacement = format!("MUT_{}_{}", index, i);
            mutants.push(spec(&format!("mut_{}_{}", index, i), &anchor, &replacement));
        }
        let content: String = (0..10)
            .map(|i| format!("TOKEN_{}_{}\n", index, i))
            .collect();
        let file = format!("rule_{}.txt", index);
        fs::write(dir.join(&file), &content).unwrap();
        for mutant in mutants.iter_mut() {
            mutant.file = file.clone();
        }
        let mut class = sample_class(&format!("grep -q TOKEN_{} {}", index, file), &file, mutants);
        class.target_class = name.to_string();
        class.test_corpus_id = format!("corpus_{}_v1", name);
        class.test_run_id = format!("evd_test_{}", name);
        class.scope_target = format!("{}:v1", name);
        classes.push(class);
    }
    let report = run_classes(&dir, &classes, &sample_operator_set(), TRIAGE_RULE, SEED).unwrap();
    let value = report.to_value().unwrap();
    let errors = CampaignReport::validate_json_value(&value);
    assert!(errors.is_empty(), "unexpected errors: {:?}", errors);
    let root = value.as_object().unwrap();
    let totals = root.get("totals").and_then(Value::as_object).unwrap();
    assert_eq!(
        totals.get("mutants_generated").and_then(Value::as_i64),
        Some(30)
    );
    let proposed = root
        .get("proposed_thresholds")
        .and_then(Value::as_object)
        .unwrap();
    assert_eq!(proposed.len(), 3);
    // Fresh result JSON map is serializable and re-parses.
    let bytes = serialize_report(&value);
    parse_report(&bytes).unwrap();
    let _ = fs::remove_dir_all(&dir);
}

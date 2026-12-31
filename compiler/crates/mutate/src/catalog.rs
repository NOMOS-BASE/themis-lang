//! Declared V1 mutation operator set and rule-site catalogue.
//!
//! Every mutant is a (site, operator) pair: an exact anchor substring of one
//! target source file replaced by a declared replacement. The anchors must be
//! unique inside their file; the catalogue test in `tests/engine.rs` checks
//! that and the campaign fails closed if an anchor no longer matches exactly
//! once, so source drift cannot silently turn into an unmatched mutant.

use crate::engine::{MutantSpec, Operator, OperatorSet, TargetClass};

pub const OPERATOR_SET_ID: &str = "ops-assurance-v1";
pub const OPERATOR_SET_VERSION: &str = "1.0";

/// Declared operator set (D-15 `mutation_operator_set`).
pub fn v1_operator_set() -> OperatorSet {
    OperatorSet {
        operator_set_id: OPERATOR_SET_ID,
        version: OPERATOR_SET_VERSION,
        operators: vec![
            Operator {
                name: "drop-guard",
                definition: "replace a rule guard condition with the literal false so the rejecting branch is never taken",
                default: true,
                rationale: None,
            },
            Operator {
                name: "invert-condition",
                definition: "negate or invert a rule condition so the branch taken is the opposite of the declared rule",
                default: true,
                rationale: None,
            },
            Operator {
                name: "weaken-boundary",
                definition: "move an integer comparison boundary by one (< -> <=, > -> >=, > 1 -> > 2) while keeping the expression well-typed",
                default: true,
                rationale: None,
            },
            Operator {
                name: "swap-verdict-status",
                definition: "replace a rule verdict, status or classification literal with a different legal value of the same vocabulary",
                default: true,
                rationale: None,
            },
            Operator {
                name: "drop-finding",
                definition: "delete one rule finding statement so the rule reports no finding for the mutated branch",
                default: true,
                rationale: None,
            },
            Operator {
                name: "swap-mapping-key",
                definition: "replace a schema-visible mapped identifier, prefix, mapping key or mapped count with a different legal value",
                default: false,
                rationale: Some("mutates schema-visible claim-mapping identifiers, keys, prefixes and mapped counts outside the rule condition branches; enabled with recorded rationale for the V1 claim-mapping campaign only"),
            },
        ],
    }
}

fn spec(
    id: &str,
    class: &str,
    file: &str,
    anchor: &str,
    operator: &str,
    replacement: &str,
    description: &str,
) -> MutantSpec {
    MutantSpec {
        id: id.to_string(),
        class: class.to_string(),
        file: file.to_string(),
        anchor: anchor.to_string(),
        operator: operator.to_string(),
        replacement: replacement.to_string(),
        description: description.to_string(),
        equivalent_justification: None,
    }
}

const OBLIGATIONS: &str = "compiler/crates/verify/src/obligations.rs";
const VALIDATE: &str = "compiler/crates/translator/src/validate.rs";
const TCTL: &str = "compiler/crates/translator/src/tctl.rs";
const GENERATE: &str = "compiler/crates/translator/src/generate.rs";

const VERIFY_CMD: &str =
    "cd compiler && cargo test -q -p themis-verify --test obligations --test verify";
const TRANSLATOR_CMD: &str = "cd compiler && cargo build -q -p themis-translator && cargo test -q -p themis-translator --test translator && cd .. && python3 tests/translator/run_translator_suite.py";

pub fn verifier_class() -> TargetClass {
    TargetClass {
        target_class: "verifier_rules".to_string(),
        domain: "verify".to_string(),
        assurance_profile: "development".to_string(),
        test_corpus_id: "corpus_e14_verifier_rules_v1".to_string(),
        test_run_id: "evd_test_e14_verify".to_string(),
        scope_target: "themis-verify:ruleset:v2".to_string(),
        test_command: VERIFY_CMD.to_string(),
        mutants: vec![
            spec("mut_ver_01", "verifier_rules", OBLIGATIONS, "if sites.len() > 1 {\n            failed = true;\n            let location = sites[1].loc.clone();", "weaken-boundary", "if sites.len() > 2 {\n            failed = true;\n            let location = sites[1].loc.clone();", "OWN linear use used more than twice"),
            spec("mut_ver_02", "verifier_rules", OBLIGATIONS, "if def.order >= instr.order {", "weaken-boundary", "if def.order > instr.order {", "OWN live linear definition order"),
            spec("mut_ver_03", "verifier_rules", OBLIGATIONS, "if !used_before {", "invert-condition", "if used_before {", "OWN panic live linear used-before predicate"),
            spec("mut_ver_04", "verifier_rules", OBLIGATIONS, "if !declared.contains(&region) {\n                    *failed = true;", "drop-guard", "if false {\n                    *failed = true;", "LIFE borrow type undeclared region"),
            spec("mut_ver_05", "verifier_rules", OBLIGATIONS, "if result_of_move || moved_earlier {", "invert-condition", "if result_of_move && moved_earlier {", "LIFE borrow after move"),
            spec("mut_ver_06", "verifier_rules", OBLIGATIONS, "if !entries.iter().any(|entry| entry.allocator == allocator) {", "drop-guard", "if false {", "RGN allocator mismatch"),
            spec("mut_ver_07", "verifier_rules", OBLIGATIONS, ".find(|site| !region_ids.contains(&site.region_id))", "drop-guard", ".find(|site| false)", "RGN region escape"),
            spec("mut_ver_08", "verifier_rules", OBLIGATIONS, "if region.get(field).is_none() {\n                        missing.push(field);", "drop-guard", "if false {\n                        missing.push(field);", "SCP scope region required fields"),
            spec("mut_ver_09", "verifier_rules", OBLIGATIONS, "if !scope_names.contains(parent_scope) {", "invert-condition", "if scope_names.contains(parent_scope) {", "SCP task parent scope"),
            spec("mut_ver_10", "verifier_rules", OBLIGATIONS, "if !model.effects.contains(keyword) {", "drop-guard", "if false {", "EFF callee effect outside declared set"),
            spec("mut_ver_11", "verifier_rules", OBLIGATIONS, "verdict: \"failed\",", "swap-verdict-status", "verdict: \"unknown\",", "rule failed verdict swapped to unknown"),
            spec("mut_ver_12", "verifier_rules", OBLIGATIONS, "let valid_kind = matches!(operand_kind, Some(\"result\" | \"option\"));", "invert-condition", "let valid_kind = !matches!(operand_kind, Some(\"result\" | \"option\"));", "ERR propagate operand kind"),
            spec("mut_ver_13", "verifier_rules", OBLIGATIONS, "if model.coverage_effects == \"incomplete\" {", "drop-guard", "if false {", "EFF incomplete analysis unknown verdict"),
        ],
    }
}

pub fn tctl_validator_class() -> TargetClass {
    TargetClass {
        target_class: "tctl_validator_rules".to_string(),
        domain: "trans".to_string(),
        assurance_profile: "development".to_string(),
        test_corpus_id: "corpus_e14_tctl_validator_rules_v1".to_string(),
        test_run_id: "evd_test_e14_tctl".to_string(),
        scope_target: "themis-translate:validate:tctl:v1".to_string(),
        test_command: TRANSLATOR_CMD.to_string(),
        mutants: vec![
            spec("mut_tctl_01", "tctl_validator_rules", VALIDATE, "if get_str(report, \"record_kind\") != Some(\"themis.translation_report.v1\") {", "invert-condition", "if get_str(report, \"record_kind\") == Some(\"themis.translation_report.v1\") {", "TRP-VR-01 record_kind check"),
            spec("mut_tctl_02", "tctl_validator_rules", VALIDATE, "if get_str(report, \"schema_version\") != Some(\"1.0\") {", "invert-condition", "if get_str(report, \"schema_version\") == Some(\"1.0\") {", "TRP-VR-01 schema_version check"),
            spec("mut_tctl_03", "tctl_validator_rules", VALIDATE, "        None => {\n            findings.push(finding(\n                \"TRP-VR-02\",\n                \"coverage_summary\",\n                \"The report coverage_summary is missing or not an object.\",\n            ));\n        }", "drop-finding", "        None => {}", "TRP-VR-02 missing coverage_summary finding"),
            spec("mut_tctl_04", "tctl_validator_rules", VALIDATE, "if !claim_ids_set.contains(&id) {", "drop-guard", "if false {", "TRP-VR-04 dangling section claim id"),
            spec("mut_tctl_05", "tctl_validator_rules", VALIDATE, "                for reference in &evidence_refs {\n                    let id = reference\n                        .get(\"evidence_id\")\n                        .and_then(Value::as_str)\n                        .unwrap_or(\"\");\n                    if !index.evidence.contains(id) {", "drop-guard", "                for reference in &evidence_refs {\n                    let id = reference\n                        .get(\"evidence_id\")\n                        .and_then(Value::as_str)\n                        .unwrap_or(\"\");\n                    if false {", "TRP-VR-05 dangling evidence ref id"),
            spec("mut_tctl_06", "tctl_validator_rules", VALIDATE, "            Some(status) if STATUSES.contains(&status) => {}", "drop-guard", "            Some(_status) => {}", "TRP-VR-06 assurance_status enum"),
            spec("mut_tctl_07", "tctl_validator_rules", VALIDATE, "if item_status != Some(claim_status) {", "drop-guard", "if false {", "TRP-VR-06 status preservation mismatch"),
            spec("mut_tctl_08", "tctl_validator_rules", VALIDATE, "if status != Some(\"valid\") {", "drop-guard", "if false {", "TRP-VR-07 tctl_validation not valid"),
            spec("mut_tctl_09", "tctl_validator_rules", VALIDATE, "if !all_satisfied {", "drop-guard", "if false {", "TRP-VR-14 reviewed requires satisfied reviews"),
            spec("mut_tctl_10", "tctl_validator_rules", TCTL, "if rule_id == \"TCTL-AMBIGUOUS-WORDING\" {", "invert-condition", "if rule_id != \"TCTL-AMBIGUOUS-WORDING\" {", "TCTL finding severity mapping"),
            spec("mut_tctl_11", "tctl_validator_rules", TCTL, "if !status_matches_assurance || !status_matches_kind {", "drop-guard", "if false {", "TCTL-STATUS-TERM-MISMATCH"),
            spec("mut_tctl_12", "tctl_validator_rules", TCTL, "                    if contains_substring_ci(statement, phrase) {\n                        findings.push(tctl_finding(\n                            \"TCTL-BANNED-TERM\",", "drop-guard", "                    if false {\n                        findings.push(tctl_finding(\n                            \"TCTL-BANNED-TERM\",", "TCTL-BANNED-TERM prohibited term"),
            spec("mut_tctl_13", "tctl_validator_rules", TCTL, "            if whole_word_contains(statement, word)\n                && !registered.contains(&word.to_ascii_lowercase())\n            {", "drop-guard", "            if false {", "TCTL-UNKNOWN-TERM unregistered term"),
            spec("mut_tctl_14", "tctl_validator_rules", TCTL, "        if item.get(\"source_revision\").and_then(Value::as_str) != Some(report_source_revision)\n            || item.get(\"tir_hash\") != Some(&report_tir_hash)\n        {", "drop-guard", "        if false {", "TCTL-REVISION-MISMATCH"),
            spec("mut_tctl_15", "tctl_validator_rules", TCTL, "            if facts_empty && claims_empty {", "drop-guard", "            if false {", "TCTL-MISSING-REF claim statement reference"),
            spec("mut_tctl_16", "tctl_validator_rules", TCTL, "        None => {\n            findings.push(tctl_finding(\n                \"TCTL-MISSING-COVERAGE\",\n                \"coverage_summary\",\n                \"The report has no coverage_summary declaration.\",\n                \"coverage_summary\",\n                None,\n                None,\n            ));\n        }", "drop-finding", "        None => {}", "TCTL-MISSING-COVERAGE absent coverage_summary finding"),
            spec("mut_tctl_17", "tctl_validator_rules", TCTL, "if !seen_ids.insert(id.to_string()) {", "drop-guard", "if false {", "TCTL-REG-DUPLICATE-ID"),
        ],
    }
}

pub fn claim_mapping_class() -> TargetClass {
    TargetClass {
        target_class: "claim_mapping_rules".to_string(),
        domain: "trans".to_string(),
        assurance_profile: "development".to_string(),
        test_corpus_id: "corpus_e14_claim_mapping_rules_v1".to_string(),
        test_run_id: "evd_test_e14_claim_mapping".to_string(),
        scope_target: "themis-translate:claim-mapping:v1".to_string(),
        test_command: TRANSLATOR_CMD.to_string(),
        mutants: vec![
            spec("mut_map_01", "claim_mapping_rules", GENERATE, "        (\"assurance_status\", string(assurance_status)),", "swap-verdict-status", "        (\"assurance_status\", string(claim_kind)),", "queue item assurance_status mapped from claim_kind"),
            spec("mut_map_02", "claim_mapping_rules", GENERATE, "        (\"claim_kind\", string(claim_kind)),", "swap-verdict-status", "        (\"claim_kind\", string(assurance_status)),", "queue item claim_kind mapped from assurance_status"),
            spec("mut_map_03", "claim_mapping_rules", GENERATE, "            \"claim_statement\",\n            \"tpl.claim_status_statement.v1\",", "swap-verdict-status", "            \"evidence_digest\",\n            \"tpl.claim_status_statement.v1\",", "claim statement rendering_class mapping"),
            spec("mut_map_04", "claim_mapping_rules", GENERATE, "if coverage_status == \"complete\" && assurance_status != \"unknown\" {", "invert-condition", "if !(coverage_status == \"complete\" && assurance_status != \"unknown\") {", "item_limitations mapping"),
            spec("mut_map_05", "claim_mapping_rules", GENERATE, "            \"claim_statement\",\n            \"tpl.claim_status_statement.v1\",", "swap-mapping-key", "            \"claim_statement\",\n            \"tpl.tir_symbol_fact.v1\",", "claim statement template_id mapping"),
            spec("mut_map_06", "claim_mapping_rules", GENERATE, "    {\n        \"complete\"\n    } else if projection.semantic_query_coverage != \"unknown\"", "swap-verdict-status", "    {\n        \"partial\"\n    } else if projection.semantic_query_coverage != \"unknown\"", "coverage_status mapping"),
            spec("mut_map_07", "claim_mapping_rules", GENERATE, "let report_scope_hash = if coverage_status == \"complete\" {", "invert-condition", "let report_scope_hash = if coverage_status != \"complete\" {", "report_scope_hash mapping"),
            spec("mut_map_08", "claim_mapping_rules", GENERATE, "let id = item.get(\"evidence_id\").and_then(Value::as_str)?;", "swap-mapping-key", "let id = item.get(\"evidence_ref_id\").and_then(Value::as_str)?;", "evidence record id mapping"),
            spec("mut_map_09", "claim_mapping_rules", GENERATE, "        \"capability_effect_change\"\n    } else if", "swap-verdict-status", "        \"contract_change\"\n    } else if", "classify_change mapping"),
            spec("mut_map_10", "claim_mapping_rules", GENERATE, "get_strings(claim, \"evidence_ids\")", "swap-mapping-key", "get_strings(claim, \"evidence_refs\")", "claim_evidence_ids mapping"),
            spec("mut_map_11", "claim_mapping_rules", GENERATE, "            source_ref(\"claim\", &source.claim_id, &source_revision, &tir_hash),", "swap-mapping-key", "            source_ref(\"symbol\", &source.claim_id, &source_revision, &tir_hash),", "claim source_ref kind mapping"),
            spec("mut_map_12", "claim_mapping_rules", GENERATE, "        (\"summary\", summary),\n        (\"total_claim_count\", Value::Int(total as i64)),", "swap-mapping-key", "        (\"summary\", summary),\n        (\"total_claim_count\", Value::Int(total as i64 + 1)),", "summary total_claim_count mapping"),
            spec("mut_map_13", "claim_mapping_rules", GENERATE, "    let status = get_str(claim, \"status\")", "swap-mapping-key", "    let status = get_str(claim, \"claim_kind\")", "parse_claim status mapping"),
            spec("mut_map_15", "claim_mapping_rules", GENERATE, "            &source.assumption_ids,\n            status_basis(&source.basis_kind, Some(&source.claim_id), None),", "swap-mapping-key", "            &source.assumption_ids,\n            status_basis(&source.basis_kind, None, None),", "status_basis assurance_claim_id mapping"),
            spec("mut_map_16", "claim_mapping_rules", GENERATE, "            source.status,\n            source.claim_id,", "swap-verdict-status", "            \"unknown\".to_string(),\n            source.claim_id,", "statement status prefix mapping"),
            spec("mut_map_17", "claim_mapping_rules", GENERATE, "        let fact_ids = vec![claim_fact_id(&source.subject_id)];", "swap-mapping-key", "        let fact_ids: Vec<String> = Vec::new();", "claim semantic fact id mapping"),
            spec("mut_map_18", "claim_mapping_rules", GENERATE, "        let projections = projections_for(&source.evidence_ids, &evidence_records);\n        let fact_ids =", "swap-mapping-key", "        let projections: Vec<Value> = Vec::new();\n        let fact_ids =", "claim evidence projection list mapping"),
            spec("mut_map_19", "claim_mapping_rules", GENERATE, "        (\"claim_id\", string(claim_id)),\n        (\"report_id\", string(&report_id)),", "swap-mapping-key", "        (\"claim_id\", string(&report_id)),\n        (\"report_id\", string(&report_id)),", "queue item claim_id key mapping"),
            spec("mut_map_20", "claim_mapping_rules", GENERATE, "            item_limitations(coverage_status, assurance_status, claim_id),\n        ),\n        (\"source_revision\", string(source_revision)),", "swap-mapping-key", "            item_limitations(coverage_status, assurance_status, claim_id),\n        ),\n        (\"source_revision\", string(\"rev-zero\")),", "queue item source_revision mapping"),
            spec("mut_map_21", "claim_mapping_rules", GENERATE, "        if let Some(status) = item.get(\"assurance_status\").and_then(Value::as_str) {\n            if let Some(count) = counts_by_status_map.get_mut(status) {\n                *count += 1;", "swap-mapping-key", "        if let Some(status) = item.get(\"assurance_status\").and_then(Value::as_str) {\n            if let Some(count) = counts_by_status_map.get_mut(status) {\n                *count += 2;", "counts_by_status mapping"),
            spec("mut_map_22", "claim_mapping_rules", GENERATE, "        let fact_ids = snapshot_fact_ids(symbol_id, snapshot);", "swap-mapping-key", "        let fact_ids: Vec<String> = Vec::new();", "TIR symbol snapshot fact id mapping"),
            spec("mut_map_23", "claim_mapping_rules", GENERATE, "        (\"template_id\", string(template_id)),\n        (\"template_version\", string(TEMPLATE_VERSION)),", "swap-mapping-key", "        (\"template_id\", string(template_id)),\n        (\"template_version\", string(\"0.0.9\")),", "rendered template_version mapping"),
        ],
    }
}

pub fn v1_classes() -> Vec<TargetClass> {
    vec![
        verifier_class(),
        tctl_validator_class(),
        claim_mapping_class(),
    ]
}

pub const TRIAGE_RULE: &str = "A mutant is classified equivalent only when a recorded per-mutant review proves identical observable behaviour for every input under the invariant at the mutated site; every excluded equivalent mutant carries a non-empty justification, an unclassified surviving mutant counts as survived, and an exclusion without justification leaves the mutant in the denominator.";

pub const SEED: &str = "seed=20270101-e14-v1";

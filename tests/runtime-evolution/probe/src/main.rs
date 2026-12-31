//! QA probe for the runtime-evolution library surface that the released
//! `themis-runtime-demo` binary does not expose (quiesce tier mapping, handle
//! categories, unknown generation, unload gates, rollback switch, stale
//! durable write_seq).
//!
//! The probe only calls public API of `themis-runtime` and
//! `themis-supervisor` and prints raw observations as one JSON line. All
//! assertions live in `run_runtime_evolution_suite.py`.

use std::env;
use std::fs;
use std::path::Path;

use themis_runtime::evolution::{
    json_escape, quiescence_level_for_tier, Carrier, EvolutionError, EvolutionRuntime,
    HandleCategory, Tier,
};
use themis_runtime::load_fixtures::{fixture_digest, manifest_for, slot, unit};
use themis_supervisor::records::{GenerationRef, HashRecord, RollbackTarget, SupervisorState};
use themis_supervisor::state as durable;

fn s(value: &str) -> String {
    format!("\"{}\"", json_escape(value))
}

fn opt_s(value: &Option<String>) -> String {
    match value {
        Some(v) => s(v),
        None => "null".to_string(),
    }
}

fn opt_u(value: Option<u64>) -> String {
    match value {
        Some(v) => v.to_string(),
        None => "null".to_string(),
    }
}

fn error_code(err: &EvolutionError) -> String {
    err.code.as_str().to_string()
}

fn error_json(err: &EvolutionError) -> String {
    let resources = err
        .resources
        .iter()
        .map(|r| format!("{{\"category\":{}}}", s(r.category.as_str())))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"code\":{},\"message\":{},\"resources\":[{}]}}",
        s(err.code.as_str()),
        s(&err.message),
        resources
    )
}

fn new_rt() -> EvolutionRuntime {
    EvolutionRuntime::new(fixture_digest('b'))
}

fn call_i64(rt: &EvolutionRuntime, module: &str, export: &str) -> String {
    match rt.call(module, export, &[]) {
        Ok(value) => format!("{:?}", value),
        Err(err) => format!("err:{}", error_code(&err)),
    }
}

fn tier_from_str(text: &str) -> Option<Tier> {
    match text {
        "L0" => Some(Tier::L0),
        "L1" => Some(Tier::L1),
        "L2" => Some(Tier::L2),
        "L3" => Some(Tier::L3),
        "L4" => Some(Tier::L4),
        _ => None,
    }
}

fn scenario_quiesce_tier(tier_text: &str) -> String {
    let tier = tier_from_str(tier_text).expect("tier");
    let module = format!("qa.tier.{}", tier.as_str().to_lowercase());
    let generation = format!("{}@g1", module);
    let mut manifest = manifest_for(&module, &generation, vec![slot("run", "f.main")], '1');
    manifest.tier = tier;
    if tier == Tier::L4 {
        manifest.carrier = Carrier::Bytecode;
    } else {
        manifest.carrier = Carrier::AotNative;
        manifest.bytecode_version = None;
    }
    let manifest_valid = manifest.validate().is_ok();
    let level = quiescence_level_for_tier(tier).as_str().to_string();
    let (_, artifact) = unit(&module, 1, "f.main", "run", 1, '1');
    let mut rt = new_rt();
    match rt.load_unit(&manifest, artifact) {
        Ok(loaded) => {
            let record = rt.quiesce(&module, &generation);
            let (accepted, record_level, after_seq, resources) = match record {
                Ok(r) => (
                    r.accepted,
                    Some(r.quiescence_level.as_str().to_string()),
                    r.accepted_after_seq,
                    r.reachable_resources.len(),
                ),
                Err(_) => (false, None, None, 999),
            };
            format!(
                "{{\"scenario\":\"quiesce-tier\",\"tier\":{},\"manifest_valid\":{},\"load_error\":null,\"loaded_generation\":{},\"mapped_level\":{},\"quiesce_accepted\":{},\"quiesce_level\":{},\"accepted_after_seq\":{},\"reachable_count\":{}}}",
                s(tier.as_str()),
                manifest_valid,
                s(&loaded.name),
                s(&level),
                accepted,
                opt_s(&record_level),
                opt_u(after_seq),
                resources
            )
        }
        Err(err) => format!(
            "{{\"scenario\":\"quiesce-tier\",\"tier\":{},\"manifest_valid\":{},\"load_error\":{},\"loaded_generation\":null,\"mapped_level\":{},\"quiesce_accepted\":false,\"quiesce_level\":null,\"accepted_after_seq\":null,\"reachable_count\":0}}",
            s(tier.as_str()),
            manifest_valid,
            error_json(&err),
            s(&level)
        ),
    }
}

fn scenario_category(cat_text: &str) -> String {
    let category = HandleCategory::from_str(cat_text).expect("category");
    let module = format!("qa.cat.{}", category.as_str());
    let generation = format!("{}@g1", module);
    let mut rt = new_rt();
    let (m1, a1) = unit(&module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(&module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let handle = rt
        .register_handle(&module, &generation, category, category.as_str())
        .expect("register");
    let report = rt.reachability_report(&module, &generation).expect("report");
    let report_categories: Vec<&str> = report
        .reachable_resources
        .iter()
        .map(|r| r.category.as_str())
        .collect();
    let unload_blocked = match rt.unload(&module, &generation) {
        Ok(_) => None,
        Err(err) => Some(err),
    };
    let reclaimed_while_held = rt.is_generation_reclaimed(&module, &generation);
    let (blocked_code, blocked_resources, blocked_has_code) = match &unload_blocked {
        Some(err) => (
            Some(error_code(err)),
            err.resources.iter().map(|r| r.category.as_str().to_string()).collect::<Vec<_>>(),
            err.message.contains("REV-E-REACHABLE"),
        ),
        None => (None, Vec::new(), false),
    };
    rt.release_handle(handle).expect("release");
    let quiesce = rt.quiesce(&module, &generation).expect("quiesce");
    let unloaded_ok = rt.unload(&module, &generation).is_ok();
    let reclaimed_after = rt.is_generation_reclaimed(&module, &generation);
    let old_after = rt.old_generation(&module).map(|g| g.name);
    let categories_json = report_categories
        .iter()
        .map(|c| s(c))
        .collect::<Vec<_>>()
        .join(",");
    let blocked_resources_json = blocked_resources
        .iter()
        .map(|c| s(c))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"scenario\":\"category\",\"category\":{},\"report_reclaimable\":{},\"report_categories\":[{}],\"blocked_code\":{},\"blocked_resources\":[{}],\"blocked_has_code\":{},\"reclaimed_while_held\":{},\"after_release_quiesce_accepted\":{},\"unloaded_ok\":{},\"reclaimed_after\":{},\"old_after\":{},\"call_after\":{}}}",
        s(category.as_str()),
        report.reclaimable,
        categories_json,
        opt_s(&blocked_code),
        blocked_resources_json,
        blocked_has_code,
        reclaimed_while_held,
        quiesce.accepted,
        unloaded_ok,
        reclaimed_after,
        opt_s(&old_after),
        s(&call_i64(&rt, &module, "run"))
    )
}

fn scenario_unknown_generation() -> String {
    let module = "qa.unknown";
    let missing = "qa.unknown@g9";
    let mut rt = new_rt();
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let report_code = match rt.reachability_report(module, missing) {
        Ok(_) => "none".to_string(),
        Err(err) => error_code(&err),
    };
    let register_code = match rt.register_handle(module, missing, HandleCategory::Task, "owner") {
        Ok(_) => "none".to_string(),
        Err(err) => error_code(&err),
    };
    let unload_code = match rt.unload(module, missing) {
        Ok(_) => "none".to_string(),
        Err(err) => error_code(&err),
    };
    let call_code = match rt.call_generation(module, missing, "run", &[]) {
        Ok(_) => "none".to_string(),
        Err(err) => error_code(&err),
    };
    let current = rt.current_generation(module).map(|g| g.name);
    format!(
        "{{\"scenario\":\"unknown-generation\",\"report_code\":{},\"register_code\":{},\"unload_code\":{},\"call_code\":{},\"current\":{},\"call_current\":{}}}",
        s(&report_code),
        s(&register_code),
        s(&unload_code),
        s(&call_code),
        opt_s(&current),
        s(&call_i64(&rt, module, "run"))
    )
}

fn scenario_unload_without_quiesce() -> String {
    let module = "qa.unload.gate";
    let generation = "qa.unload.gate@g1";
    let mut rt = new_rt();
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let blocked = match rt.unload(module, generation) {
        Ok(_) => None,
        Err(err) => Some(err),
    };
    let (code, has_code) = match &blocked {
        Some(err) => (Some(error_code(err)), err.message.contains("REVO-ERR-QUIESCE")),
        None => (None, false),
    };
    let old_after_block = rt.old_generation(module).map(|g| g.name);
    let reclaimed_block = rt.is_generation_reclaimed(module, generation);
    let quiesce = rt.quiesce(module, generation).expect("quiesce");
    let unload_after = rt.unload(module, generation).is_ok();
    let reclaimed_after = rt.is_generation_reclaimed(module, generation);
    let evidence = rt.runtime_evidence();
    let outcomes: Vec<&str> = evidence
        .replacement_events
        .iter()
        .map(|e| e.outcome.as_str())
        .collect();
    let outcomes_json = outcomes.iter().map(|o| s(o)).collect::<Vec<_>>().join(",");
    format!(
        "{{\"scenario\":\"unload-without-quiesce\",\"blocked_code\":{},\"blocked_has_code\":{},\"old_after_block\":{},\"reclaimed_while_blocked\":{},\"quiesce_accepted\":{},\"unloaded_after_quiesce\":{},\"reclaimed_after\":{},\"call\":{},\"replacement_outcomes\":[{}]}}",
        opt_s(&code),
        has_code,
        opt_s(&old_after_block),
        reclaimed_block,
        quiesce.accepted,
        unload_after,
        reclaimed_after,
        s(&call_i64(&rt, module, "run")),
        outcomes_json
    )
}

fn scenario_unload_current() -> String {
    let module = "qa.unload.current";
    let mut rt = new_rt();
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let first = match rt.unload(module, "qa.unload.current@g1") {
        Ok(_) => None,
        Err(err) => Some(err),
    };
    let first_code = first.as_ref().map(error_code);
    let current_after = rt.current_generation(module).map(|g| g.name);
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let second = match rt.unload(module, "qa.unload.current@g2") {
        Ok(_) => None,
        Err(err) => Some(err),
    };
    let second_code = second.as_ref().map(error_code);
    format!(
        "{{\"scenario\":\"unload-current\",\"g1_unload_code\":{},\"current_after\":{},\"g2_unload_code\":{},\"call\":{}}}",
        opt_s(&first_code),
        opt_s(&current_after),
        opt_s(&second_code),
        s(&call_i64(&rt, module, "run"))
    )
}

fn scenario_quiesce_blocked() -> String {
    let module = "qa.quiesce.blocked";
    let generation = "qa.quiesce.blocked@g1";
    let mut rt = new_rt();
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let handle = rt
        .register_handle(module, generation, HandleCategory::Task, "scope-task")
        .expect("register");
    let blocked = rt.quiesce(module, generation).expect("quiesce blocked");
    let blocked_cats: Vec<&str> = blocked
        .reachable_resources
        .iter()
        .map(|r| r.category.as_str())
        .collect();
    let blocked_json = blocked.to_json();
    rt.release_handle(handle).expect("release");
    let accepted = rt.quiesce(module, generation).expect("quiesce accepted");
    let accepted_json = accepted.to_json();
    let blocked_cats_json = blocked_cats.iter().map(|c| s(c)).collect::<Vec<_>>().join(",");
    format!(
        "{{\"scenario\":\"quiesce-blocked\",\"blocked_accepted\":{},\"blocked_after_seq\":{},\"blocked_categories\":[{}],\"blocked_record\":{},\"accepted\":{},\"accepted_after_seq\":{},\"accepted_level\":{},\"accepted_record\":{}}}",
        blocked.accepted,
        opt_u(blocked.accepted_after_seq),
        blocked_cats_json,
        s(&blocked_json),
        accepted.accepted,
        opt_u(accepted.accepted_after_seq),
        s(accepted.quiescence_level.as_str()),
        s(&accepted_json)
    )
}

fn scenario_rollback_switch() -> String {
    let module = "qa.rollback";
    let mut rt = new_rt();
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let rollback = rt.rollback(module).expect("rollback");
    let evidence_json = rt.runtime_evidence_json();
    let evidence = rt.runtime_evidence();
    let last_rollback = evidence.rollback_events.last();
    let (rb_result, rb_state, rb_to) = match last_rollback {
        Some(event) => (
            Some(event.result.as_str().to_string()),
            Some(event.state_migration.as_str().to_string()),
            Some(event.to_generation.clone()),
        ),
        None => (None, None, None),
    };
    format!(
        "{{\"scenario\":\"rollback-switch\",\"current\":{},\"previous\":{},\"state_migration\":{},\"event_result\":{},\"via_current\":{},\"via_old\":{},\"via_dispatch\":{},\"call\":{},\"evidence_current\":{},\"evidence_old\":{},\"rb_result\":{},\"rb_state\":{},\"rb_to\":{},\"evidence\":{}}}",
        s(&rollback.current.name),
        s(&rollback.previous.name),
        s(rollback.state_migration.as_str()),
        s(rollback.event.result.as_str()),
        opt_s(&rt.current_generation(module).map(|g| g.name)),
        opt_s(&rt.old_generation(module).map(|g| g.name)),
        opt_s(&rt.dispatch_target(module, "run").map(|t| t.generation)),
        s(&call_i64(&rt, module, "run")),
        opt_s(&evidence.module_generations.iter().find(|g| g.state == themis_runtime::evolution::GenerationState::Current).map(|g| g.generation.clone())),
        opt_s(&evidence.module_generations.iter().find(|g| g.state == themis_runtime::evolution::GenerationState::Old).map(|g| g.generation.clone())),
        opt_s(&rb_result),
        opt_s(&rb_state),
        opt_s(&rb_to),
        s(&evidence_json)
    )
}

fn scenario_layout_change() -> String {
    // LOAD-05 layout change scope (THEMIS-REVEVO-001 6.2 and 9.3 item 7):
    // abi_profile.structures is the only layout-bearing manifest member; a
    // change in it is rejected REVO-ERR-ABI, while a body-only candidate with
    // the same manifest members is accepted (field-level record layout is not
    // carried by the manifest or the bytecode v0.0.1 payload).
    let module = "qa.layout.change";
    let mut rt = new_rt();
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (mut m_abi, a_abi) = unit(module, 2, "f.main", "run", 2, '2');
    m_abi.abi_profile.structures = vec![
        "fat_value".to_string(),
        "handle".to_string(),
        "record".to_string(),
        "scalar".to_string(),
    ];
    let abi_error = rt.replace_unit(&m_abi, a_abi, None).err();
    let abi_code = abi_error.as_ref().map(error_code);
    let current_after_abi = rt.current_generation(module).map(|g| g.name);
    let evidence = rt.runtime_evidence();
    let (aborted_outcome, aborted_code) = match evidence.replacement_events.last() {
        Some(event) => (
            Some(event.outcome.as_str().to_string()),
            event.rejection_code.clone(),
        ),
        None => (None, None),
    };
    let default_structures = m1.abi_profile.structures.clone();
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    let body_only_ok = rt.replace_unit(&m2, a2, None).is_ok();
    let current_after_body = rt.current_generation(module).map(|g| g.name);
    let structures_json = default_structures
        .iter()
        .map(|item| s(item))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"scenario\":\"layout-change\",\"default_structures\":[{}],\"abi_code\":{},\"current_after_abi\":{},\"aborted_outcome\":{},\"aborted_code\":{},\"body_only_ok\":{},\"current_after_body\":{},\"call\":{}}}",
        structures_json,
        opt_s(&abi_code),
        opt_s(&current_after_abi),
        opt_s(&aborted_outcome),
        opt_s(&aborted_code),
        body_only_ok,
        opt_s(&current_after_body),
        s(&call_i64(&rt, module, "run"))
    )
}

fn scenario_stale_write_seq(dir_text: &str) -> String {
    let dir = Path::new(dir_text);
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).expect("mkdir");
    let sample = |write_seq: i64| SupervisorState {
        supervisor_id: "supervisor-01".into(),
        current_generation: GenerationRef {
            module_id: "fixture.revevo.order".into(),
            generation: "fixture.revevo.order@g1".into(),
        },
        rollback_target: RollbackTarget {
            module_id: "fixture.revevo.order".into(),
            generation: "fixture.revevo.order@g1".into(),
            archive_digest: HashRecord::of_bytes(b"archive"),
        },
        durable_state_ref: "cp-0001".into(),
        committed_replacement_id: None,
        pending_replacement_id: None,
        write_seq,
    };
    durable::write_state(dir, &sample(2)).expect("first write");
    let equal_code = durable::write_state(dir, &sample(2))
        .err()
        .map(|e| e.code.to_string())
        .unwrap_or_else(|| "none".to_string());
    let lower_code = durable::write_state(dir, &sample(1))
        .err()
        .map(|e| e.code.to_string())
        .unwrap_or_else(|| "none".to_string());
    let higher_ok = durable::write_state(dir, &sample(3)).is_ok();
    let loaded_seq = durable::load_state(dir)
        .ok()
        .flatten()
        .map(|state| state.write_seq)
        .unwrap_or(-1);
    format!(
        "{{\"scenario\":\"stale-write-seq\",\"equal_code\":{},\"lower_code\":{},\"higher_ok\":{},\"loaded_seq\":{}}}",
        s(&equal_code),
        s(&lower_code),
        higher_ok,
        loaded_seq
    )
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: runtime-evolution-qa-probe <scenario> [arg]");
        std::process::exit(2);
    }
    let arg = args.get(2).map(String::as_str).unwrap_or("");
    let output = match args[1].as_str() {
        "quiesce-tier" => scenario_quiesce_tier(arg),
        "category" => scenario_category(arg),
        "unknown-generation" => scenario_unknown_generation(),
        "unload-without-quiesce" => scenario_unload_without_quiesce(),
        "unload-current" => scenario_unload_current(),
        "quiesce-blocked" => scenario_quiesce_blocked(),
        "rollback-switch" => scenario_rollback_switch(),
        "layout-change" => scenario_layout_change(),
        "stale-write-seq" => scenario_stale_write_seq(arg),
        other => {
            eprintln!("unknown scenario '{}'", other);
            std::process::exit(2);
        }
    };
    println!("{}", output);
}

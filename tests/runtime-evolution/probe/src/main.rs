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
    json_escape, quiescence_level_for_tier, EvolutionError, EvolutionRuntime, HandleCategory, Tier,
};
use themis_runtime::load_fixtures::{
    field_entry, fixture_digest, native_executable_unit, native_unit, unit,
};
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
    // L4 is carried as bytecode on the verified VM; L0-L3 are carried as
    // aot_native objects and executed through the runtime-side native symbol
    // table.
    let (manifest, artifact) = if tier == Tier::L4 {
        unit(&module, 1, "f.main", "run", 1, '1')
    } else {
        native_unit(&module, 1, "f.main", "run", 1, '1', tier)
    };
    let manifest_valid = manifest.validate().is_ok();
    let level = quiescence_level_for_tier(tier).as_str().to_string();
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
                "{{\"scenario\":\"quiesce-tier\",\"tier\":{},\"manifest_valid\":{},\"load_error\":null,\"loaded_generation\":{},\"mapped_level\":{},\"quiesce_accepted\":{},\"quiesce_level\":{},\"accepted_after_seq\":{},\"reachable_count\":{},\"call\":{}}}",
                s(tier.as_str()),
                manifest_valid,
                s(&loaded.name),
                s(&level),
                accepted,
                opt_s(&record_level),
                opt_u(after_seq),
                resources,
                s(&call_i64(&rt, &module, "run"))
            )
        }
        Err(err) => format!(
            "{{\"scenario\":\"quiesce-tier\",\"tier\":{},\"manifest_valid\":{},\"load_error\":{},\"loaded_generation\":null,\"mapped_level\":{},\"quiesce_accepted\":false,\"quiesce_level\":null,\"accepted_after_seq\":null,\"reachable_count\":0,\"call\":{}}}",
            s(tier.as_str()),
            manifest_valid,
            error_json(&err),
            s(&level),
            s(&call_i64(&rt, &module, "run"))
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
    let report = rt
        .reachability_report(&module, &generation)
        .expect("report");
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
            err.resources
                .iter()
                .map(|r| r.category.as_str().to_string())
                .collect::<Vec<_>>(),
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
        Some(err) => (
            Some(error_code(err)),
            err.message.contains("REVO-ERR-QUIESCE"),
        ),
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
    let blocked_cats_json = blocked_cats
        .iter()
        .map(|c| s(c))
        .collect::<Vec<_>>()
        .join(",");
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
    // LOAD-05 layout change detection (THEMIS-REVEVO-001 6.2 and 9.3 item 7):
    // an abi_profile.structures change and a per-record field_layout change
    // are both rejected REVO-ERR-ABI by the ABI compatibility check; a
    // body-only candidate with unchanged manifest members is accepted.
    let module = "qa.layout.change";
    let mut rt = new_rt();
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (mut m_abi, a_abi) = unit(module, 2, "f.main", "run", 2, '2');
    m_abi.abi_profile.structures = vec![
        "array".to_string(),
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

    // A same-size field-layout change: the id and amount fields are both i64
    // and 8 bytes, but their offsets are exchanged. The total record size,
    // field count, field types and abi_profile.structures are unchanged.
    let (mut m_layout, a_layout) = unit(module, 2, "f.main", "run", 2, '2');
    m_layout.field_layout = Some(vec![
        field_entry("Order", "amount", 0, 8, "i64"),
        field_entry("Order", "id", 8, 8, "i64"),
        field_entry("Order", "note", 16, 16, "text"),
    ]);
    let layout_error = rt.replace_unit(&m_layout, a_layout, None).err();
    let layout_code = layout_error.as_ref().map(error_code);
    let layout_message = layout_error.as_ref().map(|err| err.message.clone());
    let current_after_layout = rt.current_generation(module).map(|g| g.name);
    let (layout_outcome, layout_event_code) = match rt.runtime_evidence().replacement_events.last()
    {
        Some(event) => (
            Some(event.outcome.as_str().to_string()),
            event.rejection_code.clone(),
        ),
        None => (None, None),
    };

    // An incoming generation that omits field_layout while the current
    // generation carries it fails closed with REVO-ERR-ABI.
    let (mut m_omit, a_omit) = unit(module, 2, "f.main", "run", 2, '2');
    m_omit.field_layout = None;
    let omit_code = rt
        .replace_unit(&m_omit, a_omit, None)
        .err()
        .map(|err| error_code(&err));
    let current_after_omit = rt.current_generation(module).map(|g| g.name);

    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    let body_only_ok = rt.replace_unit(&m2, a2, None).is_ok();
    let current_after_body = rt.current_generation(module).map(|g| g.name);
    let structures_json = default_structures
        .iter()
        .map(|item| s(item))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"scenario\":\"layout-change\",\"default_structures\":[{}],\"abi_code\":{},\"current_after_abi\":{},\"aborted_outcome\":{},\"aborted_code\":{},\"field_layout_code\":{},\"field_layout_message\":{},\"field_layout_outcome\":{},\"field_layout_event_code\":{},\"current_after_layout\":{},\"omit_code\":{},\"current_after_omit\":{},\"body_only_ok\":{},\"current_after_body\":{},\"call\":{}}}",
        structures_json,
        opt_s(&abi_code),
        opt_s(&current_after_abi),
        opt_s(&aborted_outcome),
        opt_s(&aborted_code),
        opt_s(&layout_code),
        opt_s(&layout_message),
        opt_s(&layout_outcome),
        opt_s(&layout_event_code),
        opt_s(&current_after_layout),
        opt_s(&omit_code),
        opt_s(&current_after_omit),
        body_only_ok,
        opt_s(&current_after_body),
        s(&call_i64(&rt, module, "run"))
    )
}

fn scenario_native_lifecycle() -> String {
    // L0-L3 aot_native generation lifecycle: load, dispatch, live frame,
    // third-load rejection, reachability-gated unload, reload and rollback.
    let module = "qa.native.lifecycle";
    let g1 = "qa.native.lifecycle@g1";
    let g2 = "qa.native.lifecycle@g2";
    let g3 = "qa.native.lifecycle@g3";
    let mut rt = new_rt();
    let (m1, a1) = native_unit(module, 1, "f.main", "run", 1, '1', Tier::L2);
    let load_g1_ok = rt.load_unit(&m1, a1).is_ok();
    let call_g1 = call_i64(&rt, module, "run");
    let frame = rt.enter(module, "run").expect("enter native frame");
    let frame_g1 = format!("{:?}", frame.invoke(&[]));
    let (m2, a2) = native_unit(module, 2, "f.main", "run", 2, '2', Tier::L2);
    let replace_ok = rt.replace_unit(&m2, a2, None).is_ok();
    let call_g2 = call_i64(&rt, module, "run");
    let frame_after_replace = format!("{:?}", frame.invoke(&[]));
    let report = rt.reachability_report(module, g1).expect("report g1");
    let report_reclaimable = report.reclaimable;
    let report_categories: Vec<&str> = report
        .reachable_resources
        .iter()
        .map(|r| r.category.as_str())
        .collect();
    let blocked = rt.unload(module, g1).expect_err("unload blocked by frame");
    let blocked_code = error_code(&blocked);
    let (m3, a3) = native_unit(module, 3, "f.main", "run", 3, '3', Tier::L2);
    let third = rt.load_unit(&m3, a3).expect_err("third load rejected");
    let third_code = error_code(&third);
    let third_evidence = rt
        .runtime_evidence()
        .replacement_events
        .iter()
        .rev()
        .find(|event| {
            event.outcome == themis_runtime::evolution::ReplacementOutcome::RejectedThirdGeneration
        })
        .and_then(|event| event.rejection_code.clone());
    let g1_reclaimed_while_held = rt.is_generation_reclaimed(module, g1);
    rt.release_handle(frame.handle_id()).expect("release frame");
    drop(frame);
    let quiesce_g1 = rt.quiesce(module, g1).expect("quiesce g1");
    let quiesce_level = quiesce_g1.quiescence_level.as_str().to_string();
    let unload_g1_ok = rt.unload(module, g1).is_ok();
    let g1_reclaimed_after = rt.is_generation_reclaimed(module, g1);
    let rollback_before_g3 = rt.rollback(module).err().map(|err| error_code(&err));

    // Reload g3 after reclaiming g1: current g2, old g3 after rollback.
    let (m3b, a3b) = native_unit(module, 3, "f.main", "run", 3, '3', Tier::L2);
    let load_g3_ok = rt.load_unit(&m3b, a3b).is_ok();
    let call_g3 = call_i64(&rt, module, "run");
    let rollback = rt.rollback(module).expect("rollback native");
    let rollback_current = rollback.current.name.clone();
    let rollback_previous = rollback.previous.name.clone();
    let rollback_result = rollback.event.result.as_str().to_string();
    let call_after_rollback = call_i64(&rt, module, "run");
    let current_after_rollback = rt.current_generation(module).map(|g| g.name);
    let dispatch_generation = rt.dispatch_target(module, "run").map(|t| t.generation);
    let evidence = rt.runtime_evidence();
    let carriers: Vec<&str> = evidence
        .module_generations
        .iter()
        .map(|g| g.carrier.as_str())
        .collect();
    let carriers_json = carriers.iter().map(|c| s(c)).collect::<Vec<_>>().join(",");
    let categories_json = report_categories
        .iter()
        .map(|c| s(c))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"scenario\":\"native-lifecycle\",\"load_g1_ok\":{},\"call_g1\":{},\"frame_g1\":{},\"replace_ok\":{},\"call_g2\":{},\"frame_after_replace\":{},\"report_reclaimable\":{},\"report_categories\":[{}],\"blocked_code\":{},\"third_code\":{},\"third_evidence_code\":{},\"g1_reclaimed_while_held\":{},\"quiesce_accepted\":{},\"quiesce_level\":{},\"unload_g1_ok\":{},\"g1_reclaimed_after\":{},\"rollback_before_g3\":{},\"load_g3_ok\":{},\"call_g3\":{},\"rollback_current\":{},\"rollback_previous\":{},\"rollback_result\":{},\"call_after_rollback\":{},\"current_after_rollback\":{},\"dispatch_generation\":{},\"carriers\":[{}],\"current_g1\":{},\"current_g2\":{},\"current_g3\":{}}}",
        load_g1_ok,
        s(&call_g1),
        s(&frame_g1),
        replace_ok,
        s(&call_g2),
        s(&frame_after_replace),
        report_reclaimable,
        categories_json,
        s(&blocked_code),
        s(&third_code),
        opt_s(&third_evidence),
        g1_reclaimed_while_held,
        quiesce_g1.accepted,
        s(&quiesce_level),
        unload_g1_ok,
        g1_reclaimed_after,
        opt_s(&rollback_before_g3),
        load_g3_ok,
        s(&call_g3),
        s(&rollback_current),
        s(&rollback_previous),
        s(&rollback_result),
        s(&call_after_rollback),
        opt_s(&current_after_rollback),
        opt_s(&dispatch_generation),
        carriers_json,
        s(g1),
        s(g2),
        s(g3)
    )
}

fn scenario_native_executable(dir_text: &str) -> String {
    // Real LLVM-generated native executables (built by the suite with
    // `themis-build`) executed through the runtime's executable bridge.
    let dir = Path::new(dir_text);
    let module = "qa.native.exec";
    let g1 = "qa.native.exec@g1";
    let mut rt = new_rt();
    let (m1, a1) = native_executable_unit(module, 1, "run", dir.join("g1"), '1', Tier::L2);
    let load_g1_ok = rt.load_unit(&m1, a1).is_ok();
    let call_g1 = call_i64(&rt, module, "run");
    let frame = rt.enter(module, "run").expect("enter executable frame");
    let frame_g1 = format!("{:?}", frame.invoke(&[]));
    let (m2, a2) = native_executable_unit(module, 2, "run", dir.join("g2"), '2', Tier::L2);
    let replace_ok = rt.replace_unit(&m2, a2, None).is_ok();
    let call_g2 = call_i64(&rt, module, "run");
    let frame_after_replace = format!("{:?}", frame.invoke(&[]));
    let report = rt.reachability_report(module, g1).expect("report g1");
    let report_categories: Vec<&str> = report
        .reachable_resources
        .iter()
        .map(|r| r.category.as_str())
        .collect();
    let blocked = rt.unload(module, g1).expect_err("unload blocked by frame");
    let blocked_code = error_code(&blocked);
    let (m3, a3) = native_executable_unit(module, 3, "run", dir.join("g3"), '3', Tier::L2);
    let third = rt.load_unit(&m3, a3).expect_err("third load rejected");
    let third_code = error_code(&third);
    rt.release_handle(frame.handle_id()).expect("release");
    drop(frame);
    let quiesce = rt.quiesce(module, g1).expect("quiesce g1");
    let unload_g1_ok = rt.unload(module, g1).is_ok();
    let g1_reclaimed = rt.is_generation_reclaimed(module, g1);
    let (m3b, a3b) = native_executable_unit(module, 3, "run", dir.join("g3"), '3', Tier::L2);
    let load_g3_ok = rt.load_unit(&m3b, a3b).is_ok();
    let call_g3 = call_i64(&rt, module, "run");
    let rollback = rt.rollback(module).expect("rollback");
    let rollback_current = rollback.current.name.clone();
    let call_after_rollback = call_i64(&rt, module, "run");
    let evidence = rt.runtime_evidence();
    let carriers: Vec<&str> = evidence
        .module_generations
        .iter()
        .map(|g| g.carrier.as_str())
        .collect();
    let carriers_json = carriers.iter().map(|c| s(c)).collect::<Vec<_>>().join(",");
    let categories_json = report_categories
        .iter()
        .map(|c| s(c))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"scenario\":\"native-executable\",\"load_g1_ok\":{},\"call_g1\":{},\"frame_g1\":{},\"replace_ok\":{},\"call_g2\":{},\"frame_after_replace\":{},\"report_reclaimable\":{},\"report_categories\":[{}],\"blocked_code\":{},\"third_code\":{},\"quiesce_accepted\":{},\"quiesce_level\":{},\"unload_g1_ok\":{},\"g1_reclaimed\":{},\"load_g3_ok\":{},\"call_g3\":{},\"rollback_current\":{},\"call_after_rollback\":{},\"carriers\":[{}]}}",
        load_g1_ok,
        s(&call_g1),
        s(&frame_g1),
        replace_ok,
        s(&call_g2),
        s(&frame_after_replace),
        report.reclaimable,
        categories_json,
        s(&blocked_code),
        s(&third_code),
        quiesce.accepted,
        s(quiesce.quiescence_level.as_str()),
        unload_g1_ok,
        g1_reclaimed,
        load_g3_ok,
        s(&call_g3),
        s(&rollback_current),
        s(&call_after_rollback),
        carriers_json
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
        "native-lifecycle" => scenario_native_lifecycle(),
        "native-executable" => scenario_native_executable(arg),
        "stale-write-seq" => scenario_stale_write_seq(arg),
        other => {
            eprintln!("unknown scenario '{}'", other);
            std::process::exit(2);
        }
    };
    println!("{}", output);
}

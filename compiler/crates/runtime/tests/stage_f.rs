use themis_bytecode::encode;
use themis_runtime::evolution::*;
use themis_runtime::load_fixtures::*;
use themis_vm::Value;

fn new_rt() -> EvolutionRuntime {
    EvolutionRuntime::new(fixture_digest('b'))
}

fn std_checks() -> Vec<ValidationCheck> {
    vec![
        ValidationCheck {
            check_id: "STATE_FIELDS_PRESENT".to_string(),
            description: "every before field present in state".to_string(),
        },
        ValidationCheck {
            check_id: "TRANSFORM_COVERAGE".to_string(),
            description: "every before field covered by a rule".to_string(),
        },
    ]
}

fn contract(
    migration_id: &str,
    from_generation: &str,
    to_generation: &str,
    direction: MigrationDirection,
    transform_rules: &[&str],
    incompatible_fields: &[&str],
) -> StateMigrationContract {
    StateMigrationContract {
        record_kind: "themis.state_migration_contract.v1".to_string(),
        schema_version: "1.0".to_string(),
        migration_id: migration_id.to_string(),
        from_generation: from_generation.to_string(),
        to_generation: to_generation.to_string(),
        state_schema_before: "state.v1".to_string(),
        state_schema_after: "state.v2".to_string(),
        direction,
        transform_rules: transform_rules
            .iter()
            .map(|rule| rule.to_string())
            .collect(),
        validation_checks: std_checks(),
        incompatible_fields: incompatible_fields
            .iter()
            .map(|field| field.to_string())
            .collect(),
    }
}

fn state_map(pairs: &[(&str, &str)]) -> StateMap {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn state_transform(field_map: &[(&str, &str)], defaults: &[(&str, &str)]) -> StateTransform {
    StateTransform {
        field_map: field_map
            .iter()
            .map(|(field, target)| (field.to_string(), target.to_string()))
            .collect(),
        defaults: defaults
            .iter()
            .map(|(target, value)| (target.to_string(), value.to_string()))
            .collect(),
    }
}

fn migrate(
    rt: &mut EvolutionRuntime,
    module: &str,
    n: u64,
    result: i64,
    seed: char,
    contract: StateMigrationContract,
    transform: StateTransform,
) -> Result<ReplaceResult, EvolutionError> {
    let (manifest, artifact) = unit(module, n, "f.main", "run", result, seed);
    rt.replace_unit(
        &manifest,
        artifact,
        Some(MigrationRequest {
            contract,
            transform,
        }),
    )
}

fn evidence_hash_for(detail: &str) -> String {
    let mut rt = new_rt();
    let module = "m.evidence.hash";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    rt.record_supervisor_event("supervisor-01", SupervisorEventKind::HealthProbe, detail);
    rt.runtime_evidence_hash()
}

fn assert_fixture(id: &str) {
    let outcome = run_fixture(id).unwrap_or_else(|error| panic!("{} could not run: {}", id, error));
    if !outcome.passed {
        eprintln!("{} details: {:?}", id, outcome.details);
        eprintln!("{} records: {:?}", id, outcome.records);
    }
    assert!(outcome.passed);
    assert!(outcome.to_json().contains("\"passed\":true"));
}

#[test]
fn handle_categories_closed_six_and_roundtrip() {
    let names: Vec<&str> = HandleCategory::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "stack_frame",
            "callback",
            "thread",
            "task",
            "function_reference",
            "external_handle"
        ]
    );
    for category in HandleCategory::ALL {
        assert_eq!(HandleCategory::from_str(category.as_str()), Some(category));
        assert!(!category.handle_prefix().is_empty());
    }
    assert_eq!(HandleCategory::from_str("unknown"), None);
    assert_eq!(HandleCategory::ALL.len(), 6);
}

#[test]
fn report_order_and_reclaimable_invariant() {
    let mut rt = new_rt();
    let module = "m.report";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let generation = "m.report@g1";
    let h1 = rt
        .register_handle(
            module,
            generation,
            HandleCategory::ExternalHandle,
            "owner-ext",
        )
        .expect("register ext");
    let h2 = rt
        .register_handle(
            module,
            generation,
            HandleCategory::StackFrame,
            "owner-frame",
        )
        .expect("register frame");
    let h3 = rt
        .register_handle(
            module,
            generation,
            HandleCategory::Callback,
            "owner-callback",
        )
        .expect("register callback");
    let report = rt
        .reachability_report(module, generation)
        .expect("reachability report");
    assert_eq!(
        report
            .reachable_resources
            .iter()
            .map(|r| r.category)
            .collect::<Vec<_>>(),
        vec![
            HandleCategory::ExternalHandle,
            HandleCategory::StackFrame,
            HandleCategory::Callback
        ]
    );
    assert!(!report.reclaimable);
    assert!(report.validate().is_ok());

    let invalid = ReachabilityReport {
        module_id: report.module_id.clone(),
        generation: report.generation.clone(),
        query_seq: report.query_seq,
        reachable_resources: report.reachable_resources.clone(),
        reclaimable: true,
    };
    let error = invalid
        .validate()
        .expect_err("reclaimable with resources must fail");
    assert_eq!(error.code, EvolutionErrorCode::Report);

    for handle in [h1, h2, h3] {
        rt.release_handle(handle).expect("release handle");
    }
    let empty = rt
        .reachability_report(module, generation)
        .expect("empty report");
    assert!(empty.reachable_resources.is_empty());
    assert!(empty.reclaimable);
}

#[test]
fn unload_rejected_for_each_category_and_reclaimed_after_release() {
    for (idx, category) in HandleCategory::ALL.iter().enumerate() {
        let mut rt = new_rt();
        let module = format!("m.cat.{}", idx);
        let generation = format!("{}@g1", module);
        let (m1, a1) = unit(&module, 1, "f.main", "run", 1, '1');
        rt.load_unit(&m1, a1).expect("load g1");
        let (m2, a2) = unit(&module, 2, "f.main", "run", 2, '2');
        rt.replace_unit(&m2, a2, None).expect("replace g2");
        let handle = rt
            .register_handle(&module, &generation, *category, category.as_str())
            .expect("register handle");
        let error = rt
            .unload(&module, &generation)
            .expect_err("unload must fail while reachable");
        assert_eq!(error.code, EvolutionErrorCode::Reachable);
        assert_eq!(error.code.as_str(), "REV-E-REACHABLE");
        assert!(!error.resources.is_empty());
        assert_eq!(error.resources.len(), 1);
        assert_eq!(error.resources[0].category, *category);
        assert!(error.message.contains("REV-E-REACHABLE"));
        assert!(!rt.is_generation_reclaimed(&module, &generation));

        rt.release_handle(handle).expect("release handle");
        rt.quiesce(&module, &generation)
            .expect("quiesce after release");
        rt.unload(&module, &generation)
            .expect("unload after release and quiesce");
        assert!(rt.is_generation_reclaimed(&module, &generation));
    }
}

#[test]
fn quiesce_not_accepted_while_reachable_and_accepted_when_empty() {
    let mut rt = new_rt();
    let module = "m.quiesce";
    let generation = "m.quiesce@g1";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let handle = rt
        .register_handle(module, generation, HandleCategory::Task, "owner-task")
        .expect("register task");
    let blocked = rt.quiesce(module, generation).expect("quiesce report");
    assert!(!blocked.accepted);
    assert_eq!(blocked.accepted_after_seq, None);
    assert_eq!(blocked.reachable_resources.len(), 1);
    assert!(blocked.validate().is_ok());

    rt.release_handle(handle).expect("release task");
    let accepted = rt.quiesce(module, generation).expect("accepted quiesce");
    assert!(accepted.accepted);
    assert!(accepted.accepted_after_seq.is_some());
    assert!(accepted.accepted_after_seq.unwrap() >= 1);
    assert!(accepted.reachable_resources.is_empty());
    assert_eq!(accepted.quiescence_level, QuiescenceLevel::Generation);
    assert!(accepted.validate().is_ok());
}

#[test]
fn unload_requires_accepted_quiescence() {
    let mut rt = new_rt();
    let module = "m.unload.gate";
    let generation = "m.unload.gate@g1";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let error = rt
        .unload(module, generation)
        .expect_err("unload without quiescence must fail");
    assert_eq!(error.code, EvolutionErrorCode::Quiesce);
    assert_eq!(error.code.as_str(), "REVO-ERR-QUIESCE");
    assert!(error.message.contains("REVO-ERR-QUIESCE"));
    assert_eq!(
        rt.old_generation(module).map(|g| g.name),
        Some(generation.to_string())
    );

    rt.quiesce(module, generation).expect("quiesce");
    rt.unload(module, generation).expect("unload after quiesce");
}

#[test]
fn unload_succeeds_after_release_and_quiesce_and_marks_reclaimed() {
    let mut rt = new_rt();
    let module = "m.unload.success";
    let generation = "m.unload.success@g1";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let frame = rt.enter(module, "run").expect("enter current");
    rt.release_handle(frame.handle_id()).expect("release frame");
    drop(frame);

    let quiescence = rt.quiesce(module, generation).expect("quiesce");
    assert!(quiescence.accepted);
    let unloaded = rt.unload(module, generation).expect("unload");
    assert_eq!(unloaded.generation.name, generation);
    assert_eq!(unloaded.module_id, module);
    assert!(rt.is_generation_reclaimed(module, generation));
    assert_eq!(rt.old_generation(module), None);
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(2)));
}

#[test]
fn unload_current_generation_rejected() {
    let mut rt = new_rt();
    let module = "m.unload.current";
    let generation = "m.unload.current@g1";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let error = rt
        .unload(module, generation)
        .expect_err("current unload must be rejected");
    assert_eq!(error.code, EvolutionErrorCode::InvalidState);
    assert!(error.message.contains("current"));
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some(generation.to_string())
    );

    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let error = rt
        .unload(module, "m.unload.current@g2")
        .expect_err("new current unload must be rejected");
    assert_eq!(error.code, EvolutionErrorCode::InvalidState);
}

#[test]
fn quiescence_level_for_all_tiers() {
    assert_eq!(
        quiescence_level_for_tier(Tier::L0),
        QuiescenceLevel::Process
    );
    assert_eq!(
        quiescence_level_for_tier(Tier::L1),
        QuiescenceLevel::Process
    );
    assert_eq!(
        quiescence_level_for_tier(Tier::L2),
        QuiescenceLevel::Version
    );
    assert_eq!(
        quiescence_level_for_tier(Tier::L3),
        QuiescenceLevel::Version
    );
    assert_eq!(
        quiescence_level_for_tier(Tier::L4),
        QuiescenceLevel::Generation
    );
    assert_eq!(QuiescenceLevel::Process.as_str(), "process");
    assert_eq!(QuiescenceLevel::Version.as_str(), "version");
    assert_eq!(QuiescenceLevel::Generation.as_str(), "generation");
}

#[test]
fn manifest_validation_rejects_bad_record_kind_module_id_generation_and_slots() {
    let base = manifest_for(
        "m.manifest",
        "m.manifest@g1",
        vec![slot("run", "f.main")],
        '1',
    );
    assert!(base.validate().is_ok());

    let mut bad_kind = base.clone();
    bad_kind.record_kind = "themis.other.v1".to_string();
    let error = bad_kind.validate().expect_err("bad record_kind");
    assert_eq!(error.code, EvolutionErrorCode::Manifest);
    assert_eq!(error.code.as_str(), "REVO-ERR-MANIFEST");

    let mut bad_module = base.clone();
    bad_module.module_id = "bad module!".to_string();
    let error = bad_module.validate().expect_err("bad module_id");
    assert_eq!(error.code, EvolutionErrorCode::Manifest);
    assert_eq!(error.code.as_str(), "REVO-ERR-MANIFEST");

    let mut bad_generation = base.clone();
    bad_generation.generation = "not-a-generation".to_string();
    let error = bad_generation.validate().expect_err("bad generation");
    assert_eq!(error.code, EvolutionErrorCode::Manifest);
    assert_eq!(error.code.as_str(), "REVO-ERR-MANIFEST");

    let unsorted = manifest_for(
        "m.manifest",
        "m.manifest@g1",
        vec![slot("zeta", "f.z"), slot("alpha", "f.a")],
        '1',
    );
    let error = unsorted.validate().expect_err("unsorted dispatch slots");
    assert_eq!(error.code, EvolutionErrorCode::Manifest);
    assert_eq!(error.code.as_str(), "REVO-ERR-MANIFEST");
}

#[test]
fn tier_carrier_discipline_rejects_mismatches() {
    let base = manifest_for("m.tier", "m.tier@g1", vec![slot("run", "f.main")], '1');

    let mut l4_native = base.clone();
    l4_native.tier = Tier::L4;
    l4_native.carrier = Carrier::AotNative;
    l4_native.bytecode_version = None;
    let error = l4_native.validate().expect_err("L4 aot_native rejected");
    assert_eq!(error.code, EvolutionErrorCode::Tier);
    assert_eq!(error.code.as_str(), "REVO-ERR-TIER");

    let mut l0_bytecode = base.clone();
    l0_bytecode.tier = Tier::L0;
    l0_bytecode.carrier = Carrier::Bytecode;
    let error = l0_bytecode.validate().expect_err("L0 bytecode rejected");
    assert_eq!(error.code, EvolutionErrorCode::Tier);
    assert_eq!(error.code.as_str(), "REVO-ERR-TIER");

    let mut l0_native = base;
    l0_native.tier = Tier::L0;
    l0_native.carrier = Carrier::AotNative;
    l0_native.bytecode_version = None;
    assert!(l0_native.validate().is_ok());
}

#[test]
fn abi_mismatch_between_generations_rejected() {
    let mut rt = new_rt();
    let module = "m.abi";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (mut m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    m2.abi_profile.target_triple = "x86_64-unknown-linux-gnu".to_string();
    let error = rt
        .replace_unit(&m2, a2, None)
        .expect_err("ABI mismatch must reject");
    assert_eq!(error.code, EvolutionErrorCode::Abi);
    assert_eq!(error.code.as_str(), "REVO-ERR-ABI");
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.abi@g1".to_string())
    );
    assert_eq!(rt.old_generation(module), None);
    let evidence = rt.runtime_evidence();
    let last = evidence.replacement_events.last().expect("event");
    assert_eq!(last.outcome, ReplacementOutcome::Aborted);
    assert_eq!(last.rejection_code.as_deref(), Some("REVO-ERR-ABI"));
}

#[test]
fn change_class_abi_structure_class_change_rejected_abi() {
    let mut rt = new_rt();
    let module = "m.change.abi";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (mut m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    // Field-level record layout is not carried by the manifest/container
    // (documented limitation in README), so the ABI structure-class check is
    // the nearest available layout guard.
    m2.abi_profile.structures = vec![
        "fat_value".to_string(),
        "handle".to_string(),
        "record".to_string(),
        "scalar".to_string(),
    ];
    let error = rt
        .replace_unit(&m2, a2, None)
        .expect_err("ABI structure class change must reject");
    assert_eq!(error.code, EvolutionErrorCode::Abi);
    assert_eq!(error.code.as_str(), "REVO-ERR-ABI");
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.change.abi@g1".to_string())
    );
}

#[test]
fn container_manifest_identity_mismatch_rejected() {
    let mut rt = new_rt();
    let manifest = manifest_for(
        "m.identity.a",
        "m.identity.a@g1",
        vec![slot("run", "f.main")],
        '1',
    );
    let container = build_container(
        "m.identity.b",
        "m.identity.b@g1",
        "f.main",
        &[],
        "i64",
        1,
        '1',
        "run",
    );
    let error = rt
        .replace_unit(&manifest, UnitArtifact::Container(container), None)
        .expect_err("identity mismatch must reject");
    assert_eq!(error.code, EvolutionErrorCode::Manifest);
    assert_eq!(error.code.as_str(), "REVO-ERR-MANIFEST");
    assert_eq!(rt.current_generation("m.identity.a"), None);
    assert_eq!(rt.current_generation("m.identity.b"), None);
}

#[test]
fn generation_ids_monotonic_and_never_reused_after_unload() {
    let mut rt = new_rt();
    let module = "m.monotonic";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    let g1 = rt.load_unit(&m1, a1).expect("load g1");
    assert_eq!(g1.number, 1);
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    let g2 = rt
        .replace_unit(&m2, a2, None)
        .expect("replace g2")
        .generation;
    assert_eq!(g2.number, 2);

    rt.quiesce(module, "m.monotonic@g1").expect("quiesce g1");
    rt.unload(module, "m.monotonic@g1").expect("unload g1");
    assert!(rt.is_generation_reclaimed(module, "m.monotonic@g1"));

    let (m1_again, a1_again) = unit(module, 1, "f.main", "run", 9, '9');
    let error = rt
        .load_unit(&m1_again, a1_again)
        .expect_err("reclaimed generation id must not be reused");
    assert_eq!(error.code, EvolutionErrorCode::InvalidState);
    assert!(error.message.contains("reused") || error.message.contains("stale"));

    let (m2_again, a2_again) = unit(module, 2, "f.main", "run", 9, '9');
    let error = rt
        .load_unit(&m2_again, a2_again)
        .expect_err("current generation id must not be replayed");
    assert_eq!(error.code, EvolutionErrorCode::InvalidState);

    let (m3, a3) = unit(module, 3, "f.main", "run", 3, '3');
    let g3 = rt.load_unit(&m3, a3).expect("load g3");
    assert_eq!(g3.number, 3);
    assert_eq!(g3.name, "m.monotonic@g3");
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.monotonic@g3".to_string())
    );
    assert_eq!(
        rt.old_generation(module).map(|g| g.name),
        Some("m.monotonic@g2".to_string())
    );
}

#[test]
fn dispatch_slots_point_to_current_and_swap_on_replace() {
    let mut rt = new_rt();
    let module = "m.dispatch";
    let (m1, a1) = unit(module, 1, "f.place", "place_order", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let target = rt
        .dispatch_target(module, "place_order")
        .expect("g1 dispatch target");
    assert_eq!(target.export_name, "place_order");
    assert_eq!(target.slot_symbol, "themis_slot_f.place");
    assert_eq!(target.target_symbol, "f.place");
    assert_eq!(target.generation, "m.dispatch@g1");
    let table = rt.export_table(module);
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].generation, "m.dispatch@g1");

    let (m2, a2) = unit(module, 2, "f.place", "place_order", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    let target = rt
        .dispatch_target(module, "place_order")
        .expect("g2 dispatch target");
    assert_eq!(target.generation, "m.dispatch@g2");
    assert_eq!(target.target_symbol, "f.place");
    let table = rt.export_table(module);
    assert_eq!(table.len(), 1);
    assert_eq!(table[0].generation, "m.dispatch@g2");
    assert_eq!(rt.call(module, "place_order", &[]), Ok(Value::I64(2)));
}

#[test]
fn replace_keeps_old_frame_executable() {
    let mut rt = new_rt();
    let module = "m.frame";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let frame = rt.enter(module, "run").expect("enter g1");
    assert_eq!(frame.generation().name, "m.frame@g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    assert_eq!(frame.generation().name, "m.frame@g1");
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(2)));
    rt.release_handle(frame.handle_id()).expect("release frame");
    drop(frame);
}

#[test]
fn third_load_while_old_held_rejected_with_evidence_event() {
    let mut rt = new_rt();
    let module = "m.third";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let frame = rt.enter(module, "run").expect("enter g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");

    let (m3, a3) = unit(module, 3, "f.main", "run", 3, '3');
    let error = rt
        .load_unit(&m3, a3)
        .expect_err("third load must fail closed");
    assert_eq!(error.code, EvolutionErrorCode::ThirdLoad);
    assert_eq!(error.code.as_str(), "BC-GEN-THIRD-LOAD");
    assert!(error.message.contains("BC-GEN-THIRD-LOAD"));
    let evidence = rt.runtime_evidence();
    let rejected: Vec<_> = evidence
        .replacement_events
        .iter()
        .filter(|event| event.outcome == ReplacementOutcome::RejectedThirdGeneration)
        .collect();
    assert_eq!(rejected.len(), 1);
    assert_eq!(
        rejected[0].rejection_code.as_deref(),
        Some("BC-GEN-THIRD-LOAD")
    );
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(2)));
    assert_eq!(
        rt.old_generation(module).map(|g| g.name),
        Some("m.third@g1".to_string())
    );
    assert!(!rt.is_generation_reclaimed(module, "m.third@g1"));

    rt.release_handle(frame.handle_id()).expect("release frame");
    drop(frame);
    rt.quiesce(module, "m.third@g1").expect("quiesce g1");
    rt.unload(module, "m.third@g1").expect("unload g1");
    assert!(rt.is_generation_reclaimed(module, "m.third@g1"));
}

#[test]
fn rollback_switches_slot_back_to_old_generation() {
    let mut rt = new_rt();
    let module = "m.rollback";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    assert_eq!(
        rt.dispatch_target(module, "run").map(|t| t.generation),
        Some("m.rollback@g2".to_string())
    );
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(2)));

    let rollback = rt.rollback(module).expect("rollback to g1");
    assert_eq!(rollback.current.name, "m.rollback@g1");
    assert_eq!(rollback.previous.name, "m.rollback@g2");
    assert_eq!(rollback.state_migration, RollbackStateMigration::None);
    assert_eq!(rollback.event.result, RollbackResultKind::Succeeded);
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.rollback@g1".to_string())
    );
    assert_eq!(
        rt.old_generation(module).map(|g| g.name),
        Some("m.rollback@g2".to_string())
    );
    assert_eq!(
        rt.dispatch_target(module, "run").map(|t| t.generation),
        Some("m.rollback@g1".to_string())
    );
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
}

#[test]
fn rollback_irreversible_fails_closed() {
    let mut rt = new_rt();
    let module = "m.mig.irreversible";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    rt.seed_state(module, state_map(&[("amount", "7")]));
    let migration = contract(
        "mig.irrev",
        "m.mig.irreversible@g1",
        "m.mig.irreversible@g2",
        MigrationDirection::Irreversible,
        &["amount -> total"],
        &[],
    );
    let transform = state_transform(&[("amount", "total")], &[]);
    migrate(&mut rt, module, 2, 2, '2', migration, transform).expect("replace commits");
    assert_eq!(rt.state_map(module), state_map(&[("total", "7")]));

    let error = rt
        .rollback(module)
        .expect_err("irreversible rollback must fail closed");
    assert_eq!(error.code, EvolutionErrorCode::IrreversibleRollback);
    assert!(error.message.contains("failed_not_available"));
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.mig.irreversible@g2".to_string())
    );
    assert_eq!(rt.state_map(module), state_map(&[("total", "7")]));
    let evidence = rt.runtime_evidence();
    let last = evidence.rollback_events.last().expect("rollback event");
    assert_eq!(last.result, RollbackResultKind::FailedNotAvailable);
    assert_eq!(
        last.state_migration,
        RollbackStateMigration::IrreversibleNoReverse
    );
}

#[test]
fn rollback_reverse_applies_reverse_state_transform() {
    let mut rt = new_rt();
    let module = "m.mig.reverse";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    rt.seed_state(module, state_map(&[("amount", "7")]));
    let migration = contract(
        "mig.reverse",
        "m.mig.reverse@g1",
        "m.mig.reverse@g2",
        MigrationDirection::Reverse,
        &["amount -> total"],
        &[],
    );
    let transform = state_transform(&[("amount", "total")], &[]);
    migrate(&mut rt, module, 2, 2, '2', migration, transform).expect("replace commits");
    assert_eq!(rt.state_map(module), state_map(&[("total", "7")]));

    let rollback = rt.rollback(module).expect("reverse rollback");
    assert_eq!(
        rollback.state_migration,
        RollbackStateMigration::ReverseApplied
    );
    assert_eq!(rollback.event.result, RollbackResultKind::Succeeded);
    assert_eq!(
        rollback.event.state_migration,
        RollbackStateMigration::ReverseApplied
    );
    assert_eq!(rt.state_map(module), state_map(&[("amount", "7")]));
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.mig.reverse@g1".to_string())
    );
}

#[test]
fn migration_contract_forward_incompatible_fields_rejected() {
    let contract = contract(
        "mig.bad.shape",
        "m.shape@g1",
        "m.shape@g2",
        MigrationDirection::Forward,
        &["a -> b"],
        &["legacy"],
    );
    let error = contract
        .validate_shape()
        .expect_err("forward with incompatible_fields must fail");
    assert_eq!(error.code, EvolutionErrorCode::Migration);
    assert_eq!(error.code.as_str(), "REVO-ERR-MIGRATION");
    assert!(error.message.contains("REV-E-MIGRATION"));

    let mut allowed = contract;
    allowed.direction = MigrationDirection::Irreversible;
    assert!(allowed.validate_shape().is_ok());
}

#[test]
fn migration_coverage_missing_rule_rejected() {
    let mut rt = new_rt();
    let module = "m.mig.coverage";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    rt.seed_state(module, state_map(&[("a", "1")]));
    let migration = contract(
        "mig.coverage",
        "m.mig.coverage@g1",
        "m.mig.coverage@g2",
        MigrationDirection::Forward,
        &["b -> y"],
        &[],
    );
    let transform = state_transform(&[("a", "x")], &[]);
    let error = migrate(&mut rt, module, 2, 2, '2', migration, transform)
        .expect_err("rule missing field coverage must fail validation");
    assert_eq!(error.code, EvolutionErrorCode::MigrationValidation);
    assert!(error.message.contains("REV-E-MIGRATION"));
    let validation = rt
        .migration_validations()
        .last()
        .expect("validation record");
    assert!(!validation.validated);
    assert_eq!(validation.action, MigrationAction::AbortKeepOldGeneration);
    assert!(validation
        .failing_check_ids
        .iter()
        .any(|id| id == "TRANSFORM_COVERAGE"));
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
}

#[test]
fn state_without_contract_rejected() {
    let mut rt = new_rt();
    let module = "m.mig.nocontract";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    rt.seed_state(module, state_map(&[("a", "1")]));
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    let error = rt
        .replace_unit(&m2, a2, None)
        .expect_err("non-empty state without contract must fail");
    assert_eq!(error.code, EvolutionErrorCode::Migration);
    assert_eq!(error.code.as_str(), "REVO-ERR-MIGRATION");
    assert!(error.message.contains("REV-E-MIGRATION"));
    let evidence = rt.runtime_evidence();
    let last = evidence.replacement_events.last().expect("event");
    assert_eq!(last.outcome, ReplacementOutcome::Aborted);
    assert_eq!(last.rejection_code.as_deref(), Some("REVO-ERR-MIGRATION"));
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.mig.nocontract@g1".to_string())
    );
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
    assert_eq!(rt.state_map(module), state_map(&[("a", "1")]));
}

#[test]
fn transform_applies_renames_and_defaults() {
    let contract = contract(
        "mig.transform",
        "m.transform@g1",
        "m.transform@g2",
        MigrationDirection::Forward,
        &["a -> b"],
        &[],
    );
    let transform = state_transform(&[("a", "b")], &[("b", "default-b"), ("c", "42")]);
    let result = apply_state_transform(&contract, &transform, &state_map(&[("a", "1")]))
        .expect("transform applies");
    assert_eq!(result, state_map(&[("b", "1"), ("c", "42")]));

    let error = apply_state_transform(&contract, &transform, &state_map(&[("z", "9")]))
        .expect_err("uncovered field must fail");
    assert_eq!(error.code, EvolutionErrorCode::InvalidState);
}

#[test]
fn invalid_validation_aborts_and_keeps_old_generation() {
    let mut rt = new_rt();
    let module = "m.mig.abort";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    rt.seed_state(module, state_map(&[("cart_items", "3")]));
    let migration = contract(
        "mig.abort",
        "m.mig.abort@g1",
        "m.mig.abort@g2",
        MigrationDirection::Forward,
        &["cart_items -> lines", "missing_field -> other"],
        &[],
    );
    let transform = state_transform(&[("cart_items", "lines"), ("missing_field", "other")], &[]);
    let error = migrate(&mut rt, module, 2, 2, '2', migration, transform)
        .expect_err("validation failure aborts");
    assert_eq!(error.code, EvolutionErrorCode::MigrationValidation);
    assert!(error.message.contains("REV-E-MIGRATION"));
    let validation = rt
        .migration_validations()
        .last()
        .expect("validation record");
    assert!(!validation.validated);
    assert_eq!(validation.action, MigrationAction::AbortKeepOldGeneration);
    assert!(validation
        .failing_check_ids
        .iter()
        .any(|id| id == "STATE_FIELDS_PRESENT"));
    let evidence = rt.runtime_evidence();
    let last = evidence.replacement_events.last().expect("event");
    assert_eq!(last.outcome, ReplacementOutcome::Aborted);
    assert_eq!(
        last.rejection_code.as_deref(),
        Some("REVO-ERR-MIGRATION-VALIDATION")
    );
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.mig.abort@g1".to_string())
    );
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
}

#[test]
fn state_incompatibility_reject_switch_rollback() {
    let mut rt = new_rt();
    let module = "m.mig.incompat";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    rt.seed_state(module, state_map(&[("a", "1"), ("b", "2")]));
    let migration = contract(
        "mig.incompat",
        "m.mig.incompat@g1",
        "m.mig.incompat@g2",
        MigrationDirection::Forward,
        &["a -> x", "b -> x"],
        &[],
    );
    let transform = state_transform(&[("a", "x"), ("b", "x")], &[]);
    let error = migrate(&mut rt, module, 2, 2, '2', migration, transform)
        .expect_err("state collision rejects switch");
    assert_eq!(error.code, EvolutionErrorCode::Migration);
    let validation = rt
        .migration_validations()
        .last()
        .expect("validation record");
    assert_eq!(validation.action, MigrationAction::RejectSwitchRollback);
    let evidence = rt.runtime_evidence();
    let last = evidence.replacement_events.last().expect("event");
    assert_eq!(last.outcome, ReplacementOutcome::RolledBack);
    assert_eq!(last.rejection_code.as_deref(), Some("REVO-ERR-MIGRATION"));
    let rollback = evidence.rollback_events.last().expect("rollback event");
    assert_eq!(rollback.result, RollbackResultKind::FailedValidation);
    assert_eq!(rollback.state_migration, RollbackStateMigration::None);
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.mig.incompat@g1".to_string())
    );
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
}

#[test]
fn migration_validation_record_rejects_false_proceed() {
    let record = MigrationValidation {
        migration_id: "mig.record".to_string(),
        validated: false,
        checks: Vec::new(),
        failing_check_ids: Vec::new(),
        action: MigrationAction::Proceed,
    };
    let error = record
        .validate_shape()
        .expect_err("validated false with proceed must be rejected");
    assert_eq!(error.code, EvolutionErrorCode::MigrationValidation);
    assert!(error.message.contains("REV-E-MIGRATION"));

    let ok = MigrationValidation {
        migration_id: "mig.record".to_string(),
        validated: true,
        checks: Vec::new(),
        failing_check_ids: Vec::new(),
        action: MigrationAction::Proceed,
    };
    assert!(ok.validate_shape().is_ok());
}

#[test]
fn evidence_json_schema_fields_and_no_timestamps() {
    let mut rt = new_rt();
    let module = "m.evidence";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None).expect("replace g2");
    rt.rollback(module).expect("rollback");
    rt.record_supervisor_event(
        "supervisor-01",
        SupervisorEventKind::Recovery,
        "restored durable state",
    );
    let evidence = rt.runtime_evidence();
    assert!(evidence.validate_shape().is_ok());
    let json = evidence.to_json();
    for field in [
        "\"record_kind\":\"themis.runtime_evidence.v1\"",
        "\"schema_version\":\"1.0\"",
        "\"runtime_evidence_version\":\"0.0.1\"",
        "\"evidence_class\":\"test\"",
        "\"build_artifact_hash\":",
        "\"module_generations\":",
        "\"replacement_events\":",
        "\"rollback_events\":",
        "\"supervisor_events\":",
    ] {
        assert!(json.contains(field), "evidence JSON missing {}", field);
    }
    assert!(!json.to_lowercase().contains("timestamp"));
    assert!(!json.contains("\"time\""));
    assert_eq!(evidence.hash_hex().len(), 64);
    assert!(evidence
        .hash_hex()
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit()));
    assert!(!evidence.module_generations.is_empty());
    assert!(!evidence.replacement_events.is_empty());
    assert!(!evidence.rollback_events.is_empty());
    assert!(!evidence.supervisor_events.is_empty());
}

#[test]
fn evidence_hash_deterministic_and_changes_with_event() {
    let first = evidence_hash_for("probe-1");
    let second = evidence_hash_for("probe-1");
    let changed = evidence_hash_for("probe-2");
    assert_eq!(first, second);
    assert_ne!(first, changed);
    assert_eq!(first.len(), 64);

    let mut rt_a = new_rt();
    let mut rt_b = new_rt();
    let (m1, a1) = unit("m.det", 1, "f.main", "run", 1, '1');
    rt_a.load_unit(&m1, a1.clone()).expect("load a");
    rt_b.load_unit(&m1, a1).expect("load b");
    assert_eq!(rt_a.runtime_evidence_hash(), rt_b.runtime_evidence_hash());
    assert_eq!(rt_a.runtime_evidence_json(), rt_b.runtime_evidence_json());
    rt_b.record_supervisor_event(
        "supervisor-01",
        SupervisorEventKind::Restart,
        "restart worker",
    );
    assert_ne!(rt_a.runtime_evidence_hash(), rt_b.runtime_evidence_hash());
}

#[test]
fn supervisor_event_recorded_in_evidence() {
    let mut rt = new_rt();
    let event_id = rt.record_supervisor_event(
        "supervisor-01",
        SupervisorEventKind::HealthProbe,
        "probe target worker-1",
    );
    assert_eq!(event_id, "sup-0001");
    let evidence = rt.runtime_evidence();
    assert_eq!(evidence.supervisor_events.len(), 1);
    let event = &evidence.supervisor_events[0];
    assert_eq!(event.event_id, "sup-0001");
    assert_eq!(event.supervisor_id, "supervisor-01");
    assert_eq!(event.event, SupervisorEventKind::HealthProbe);
    assert_eq!(event.detail, "probe target worker-1");
    let json = evidence.to_json();
    assert!(json.contains("\"supervisor_id\":\"supervisor-01\""));
    assert!(json.contains("\"event\":\"health_probe\""));
    assert!(json.contains("probe target worker-1"));
}

#[test]
fn change_class_body_only_accepted() {
    let mut rt = new_rt();
    let module = "m.class.body";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit(module, 2, "f.main", "run", 2, '2');
    let result = rt
        .replace_unit(&m2, a2, None)
        .expect("body-only change accepted");
    assert_eq!(result.generation.name, "m.class.body@g2");
    assert_eq!(
        result.previous.map(|g| g.name),
        Some("m.class.body@g1".to_string())
    );
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(2)));
    let evidence = rt.runtime_evidence();
    assert!(evidence
        .replacement_events
        .iter()
        .any(|event| event.outcome == ReplacementOutcome::Committed));
}

#[test]
fn change_class_export_change_rejected() {
    let mut rt = new_rt();
    let module = "m.class.export";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let container = build_container(
        module,
        "m.class.export@g2",
        "f.main",
        &[],
        "i64",
        2,
        '2',
        "renamed",
    );
    let manifest = manifest_for(
        module,
        "m.class.export@g2",
        vec![slot("renamed", "f.main")],
        '2',
    );
    let error = rt
        .replace_unit(&manifest, UnitArtifact::Container(container), None)
        .expect_err("export change must reject");
    assert_eq!(error.code, EvolutionErrorCode::ChangeClass);
    assert_eq!(error.code.as_str(), "TIR-CHANGE-CLASS-01");
    assert!(error.message.contains("TIR-CHANGE-CLASS-01"));
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.class.export@g1".to_string())
    );
    assert_eq!(rt.old_generation(module), None);
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
    let evidence = rt.runtime_evidence();
    let last = evidence.replacement_events.last().expect("event");
    assert_eq!(last.outcome, ReplacementOutcome::Aborted);
    assert_eq!(last.rejection_code.as_deref(), Some("TIR-CHANGE-CLASS-01"));
}

#[test]
fn change_class_signature_change_rejected() {
    let mut rt = new_rt();
    let module = "m.class.signature";
    let (m1, a1) = unit(module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1).expect("load g1");
    let (m2, a2) = unit_with_params(module, 2, "f.main", "run", &[("p0", "i64")], 2, '2');
    let error = rt
        .replace_unit(&m2, a2, None)
        .expect_err("signature change must reject");
    assert_eq!(error.code, EvolutionErrorCode::ChangeClass);
    assert_eq!(error.code.as_str(), "TIR-CHANGE-CLASS-01");
    assert_eq!(
        rt.current_generation(module).map(|g| g.name),
        Some("m.class.signature@g1".to_string())
    );
    assert_eq!(rt.old_generation(module), None);
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(1)));
}

#[test]
fn artifact_bytes_roundtrip_loads_and_executes() {
    let mut rt = new_rt();
    let module = "m.bytes";
    let generation = "m.bytes@g1";
    let mut container = build_container(module, generation, "f.main", &[], "i64", 9, '9', "run");
    // The bytecode decoder requires a numeric dotted canonicalization tuple.
    container.header.tir_hash.canonicalization_version = "0.0.5".to_string();
    let mut manifest = manifest_for(module, generation, vec![slot("run", "f.main")], '9');
    manifest.tir_hash.canonicalization_version = "0.0.5".to_string();
    let bytes = encode(&container);
    let loaded = rt
        .load_unit(&manifest, UnitArtifact::Bytes(bytes))
        .expect("load from encoded container bytes");
    assert_eq!(loaded.name, generation);
    assert_eq!(rt.call(module, "run", &[]), Ok(Value::I64(9)));
}

#[test]
fn fixture_load_01() {
    assert_fixture("LOAD-01");
}

#[test]
fn fixture_load_02() {
    assert_fixture("LOAD-02");
}

#[test]
fn fixture_load_03() {
    assert_fixture("LOAD-03");
}

#[test]
fn fixture_load_04() {
    assert_fixture("LOAD-04");
}

#[test]
fn fixture_load_05() {
    assert_fixture("LOAD-05");
}

#[test]
fn fixture_mig_01() {
    assert_fixture("MIG-01");
}

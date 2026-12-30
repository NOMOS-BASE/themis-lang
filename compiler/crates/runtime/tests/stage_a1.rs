use themis_bytecode::{
    encode, Container, Header, Provenance, Section, TirHash, CODE_TAG, FORMAT_VERSION, MAGIC,
    REQUIRED_BIT, REQUIRED_TAG, SCHEMA_VERSION,
};
use themis_runtime::{ExportKind, ExportSpec, HandleKind, ModuleId, Runtime, RuntimeErrorCode};
use themis_vm::{Block, Function, Instr, Module, Param, Terminator, Value, ValueType};

fn const_module(module_id: &str, function_id: &str, result: i64) -> Module {
    Module {
        module_id: module_id.to_string(),
        functions: vec![Function {
            id: function_id.to_string(),
            name: function_id.to_string(),
            params: vec![],
            result: ValueType::I64,
            entry_block: "b0".to_string(),
            blocks: vec![Block {
                id: "b0".to_string(),
                instructions: vec![Instr::Const {
                    id: "v0".to_string(),
                    value: Value::I64(result),
                }],
                terminator: Terminator::Return("v0".to_string()),
            }],
        }],
    }
}

fn run_export(function_id: &str) -> Vec<ExportSpec> {
    vec![ExportSpec {
        name: "run".to_string(),
        function: function_id.to_string(),
    }]
}

fn load_generation(rt: &mut Runtime, module_id: &str, result: i64) -> themis_runtime::GenerationId {
    rt.load(const_module(module_id, "f0", result), &run_export("f0"))
        .expect("load should succeed")
}

fn container_facts(function_id: &str) -> Vec<String> {
    ["ownership", "lifetime", "effect", "capability"]
        .iter()
        .map(|obligation| {
            format!(
                "{{\"analysis\":\"complete\",\"coverage\":\"absent\",\"fragment\":\"in\",\"obligation\":\"{obligation}\",\"subject\":\"{function_id}\"}}"
            )
        })
        .collect()
}

fn container_with_facts(
    module_id: &str,
    generation_id: &str,
    function_id: &str,
    result: i64,
    facts: &[String],
) -> Container {
    let module_payload = format!(
        "{{\"exports\":[{{\"function_id\":\"{function_id}\",\"symbol\":\"run\"}}],\"facts\":[{}],\"functions\":[{{\"function_id\":\"{function_id}\",\"params\":[],\"result\":\"i64\"}}],\"generation_id\":\"{generation_id}\",\"kind\":\"module\",\"module_id\":\"{module_id}\"}}",
        facts.join(",")
    )
    .into_bytes();
    let code_payload = format!(
        "{{\"functions\":[{{\"body\":{{\"items\":[{{\"id\":\"v0\",\"literal\":{result},\"op\":\"const\",\"type\":\"i64\"}}],\"term\":{{\"op\":\"return\",\"value\":\"v0\"}}}},\"function_id\":\"{function_id}\"}}],\"kind\":\"code\"}}"
    )
    .into_bytes();
    Container {
        magic: MAGIC.to_string(),
        format_version: FORMAT_VERSION.to_string(),
        schema_version: SCHEMA_VERSION.to_string(),
        header: Header {
            module_id: module_id.to_string(),
            generation_id: generation_id.to_string(),
            tir_hash: TirHash {
                canonicalization_version: "0.0.5".to_string(),
                hash_algorithm: "sha-256".to_string(),
                digest: "a".repeat(64),
            },
            provenance: Provenance {
                compiler_version: "0.0.1".to_string(),
                toolchain_pin: None,
            },
        },
        sections: vec![
            Section {
                tag: REQUIRED_TAG,
                flags: REQUIRED_BIT,
                payload: module_payload,
            },
            Section {
                tag: CODE_TAG,
                flags: 0,
                payload: code_payload,
            },
        ],
    }
}

fn valid_container(
    module_id: &str,
    generation_id: &str,
    function_id: &str,
    result: i64,
) -> Container {
    let facts = container_facts(function_id);
    container_with_facts(module_id, generation_id, function_id, result, &facts)
}

#[test]
fn stage_a1_a_live_frame_on_gen1_completes_while_new_calls_dispatch_to_gen2() {
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("mod.a").expect("valid module id");

    let gen1 = load_generation(&mut rt, "mod.a", 1);
    assert_eq!(gen1.as_u64(), 1);

    let frame = rt.enter(&module_id, "run").expect("enter frame on gen1");
    assert_eq!(frame.generation(), gen1);
    assert!(rt.is_reachable(&module_id, gen1));
    let callback = rt
        .register_handle(&module_id, gen1, HandleKind::Callback)
        .expect("register callback on gen1");

    let gen2 = load_generation(&mut rt, "mod.a", 2);
    assert_eq!(gen2.as_u64(), 2);
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));

    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(2)));
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));

    rt.release_handle(frame.handle_id())
        .expect("release frame handle");
    rt.release_handle(callback)
        .expect("release callback handle");
    drop(frame);
}

#[test]
fn stage_a1_b_third_load_while_gen1_reachable_is_rejected_fail_closed() {
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("mod.b").expect("valid module id");

    let gen1 = load_generation(&mut rt, "mod.b", 1);
    let frame = rt.enter(&module_id, "run").expect("enter frame on gen1");
    let gen2 = load_generation(&mut rt, "mod.b", 2);

    let third = const_module("mod.b", "f0", 3);
    let error = rt
        .load(third, &run_export("f0"))
        .expect_err("third load must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::LoadRejectedOldReachable);
    assert_eq!(error.code.as_str(), "RT-03");

    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(1)));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(2)));

    rt.release_handle(frame.handle_id())
        .expect("release frame handle");
    assert_eq!(rt.reclaim_old(&module_id), Ok(gen1));
    assert_eq!(rt.old_generation(&module_id), None);
}

#[test]
fn stage_a1_c_old_generation_unloads_after_all_handles_released() {
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("mod.c").expect("valid module id");

    let gen1 = load_generation(&mut rt, "mod.c", 1);
    let frame = rt.enter(&module_id, "run").expect("enter frame on gen1");
    let callback = rt
        .register_handle(&module_id, gen1, HandleKind::Callback)
        .expect("register callback");
    let function_ref = rt
        .register_handle(&module_id, gen1, HandleKind::FunctionRef)
        .expect("register function ref");
    let gen2 = load_generation(&mut rt, "mod.c", 2);

    let error = rt
        .reclaim_old(&module_id)
        .expect_err("old generation is still reachable");
    assert_eq!(error.code, RuntimeErrorCode::UnloadRejectedOldReachable);
    assert_eq!(error.code.as_str(), "RT-04");
    assert_eq!(rt.old_generation(&module_id), Some(gen1));

    rt.release_handle(frame.handle_id())
        .expect("release frame handle");
    drop(frame);
    rt.release_handle(callback).expect("release callback");
    rt.release_handle(function_ref)
        .expect("release function ref");
    assert!(!rt.is_reachable(&module_id, gen1));

    assert_eq!(rt.reclaim_old(&module_id), Ok(gen1));
    assert_eq!(rt.old_generation(&module_id), None);

    let gen3 = load_generation(&mut rt, "mod.c", 3);
    assert_eq!(gen3.as_u64(), 3);
    assert_eq!(rt.current_generation(&module_id), Some(gen3));
    assert_eq!(rt.old_generation(&module_id), Some(gen2));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(3)));
}

#[test]
fn stage_a1_d_rollback_switches_current_to_previous_generation() {
    // State migration is out of scope for Stage A1: rollback only switches
    // dispatch between the two generations; no state is carried between them.
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("mod.d").expect("valid module id");

    let gen1 = load_generation(&mut rt, "mod.d", 1);
    let gen2 = load_generation(&mut rt, "mod.d", 2);
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(2)));

    assert_eq!(rt.rollback(&module_id), Ok(gen1));
    assert_eq!(rt.current_generation(&module_id), Some(gen1));
    assert_eq!(rt.old_generation(&module_id), Some(gen2));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(1)));

    let fresh = ModuleId::new("mod.fresh").expect("valid module id");
    load_generation(&mut rt, "mod.fresh", 9);
    let error = rt
        .rollback(&fresh)
        .expect_err("rollback without an old generation");
    assert_eq!(error.code, RuntimeErrorCode::RollbackUnavailable);
    assert_eq!(error.code.as_str(), "RT-05");
}

#[test]
fn stage_a1_e_thread_handle_blocks_third_load() {
    // State migration is out of scope for Stage A1: rollback only switches
    // dispatch between the two generations; no state is carried between them.
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("mod.thread").expect("valid module id");

    let gen1 = load_generation(&mut rt, "mod.thread", 1);
    let handle = rt
        .register_handle(&module_id, gen1, HandleKind::Thread)
        .expect("register thread handle");
    assert!(rt.is_reachable(&module_id, gen1));
    let gen2 = load_generation(&mut rt, "mod.thread", 2);

    let error = rt
        .load(const_module("mod.thread", "f0", 3), &run_export("f0"))
        .expect_err("third load must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::LoadRejectedOldReachable);
    assert_eq!(error.code.as_str(), "RT-03");
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));

    rt.release_handle(handle).expect("release thread handle");
    assert!(!rt.is_reachable(&module_id, gen1));
    assert_eq!(rt.reclaim_old(&module_id), Ok(gen1));
    assert_eq!(rt.old_generation(&module_id), None);

    let gen3 = load_generation(&mut rt, "mod.thread", 3);
    assert_eq!(gen3.as_u64(), 3);
    assert_eq!(rt.current_generation(&module_id), Some(gen3));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(3)));

    assert_eq!(rt.rollback(&module_id), Ok(gen2));
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(2)));
}

#[test]
fn stage_a1_f_task_handle_blocks_third_load() {
    // State migration is out of scope for Stage A1: rollback only switches
    // dispatch between the two generations; no state is carried between them.
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("mod.task").expect("valid module id");

    let gen1 = load_generation(&mut rt, "mod.task", 1);
    let handle = rt
        .register_handle(&module_id, gen1, HandleKind::Task)
        .expect("register task handle");
    assert!(rt.is_reachable(&module_id, gen1));
    let gen2 = load_generation(&mut rt, "mod.task", 2);

    let error = rt
        .load(const_module("mod.task", "f0", 3), &run_export("f0"))
        .expect_err("third load must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::LoadRejectedOldReachable);
    assert_eq!(error.code.as_str(), "RT-03");
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));

    rt.release_handle(handle).expect("release task handle");
    assert!(!rt.is_reachable(&module_id, gen1));
    assert_eq!(rt.reclaim_old(&module_id), Ok(gen1));
    assert_eq!(rt.old_generation(&module_id), None);

    let gen3 = load_generation(&mut rt, "mod.task", 3);
    assert_eq!(gen3.as_u64(), 3);
    assert_eq!(rt.current_generation(&module_id), Some(gen3));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(3)));

    assert_eq!(rt.rollback(&module_id), Ok(gen2));
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(2)));
}

#[test]
fn stage_a1_load_assigns_stable_module_id_and_monotonic_generations() {
    let mut rt = Runtime::new();
    assert_eq!(
        ModuleId::new("").expect_err("empty module id").code,
        RuntimeErrorCode::InvalidExportTable
    );
    let module_id = ModuleId::new("mod.e").expect("valid module id");
    assert_eq!(module_id.as_str(), "mod.e");

    let gen1 = load_generation(&mut rt, "mod.e", 1);
    let gen2 = load_generation(&mut rt, "mod.e", 2);
    assert_eq!(gen1.as_u64(), 1);
    assert_eq!(gen2.as_u64(), 2);
    assert_eq!(format!("{}", gen1), "gen-0001");
    assert_eq!(format!("{}", gen2), "gen-0002");
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));

    // New generation ids are monotonic and never reused.
    assert_eq!(rt.reclaim_old(&module_id), Ok(gen1));
    let gen3 = load_generation(&mut rt, "mod.e", 3);
    assert_eq!(gen3.as_u64(), 3);
}

#[test]
fn stage_a1_export_table_carries_kind_type_and_generation() {
    let mut rt = Runtime::new();
    let module = Module {
        module_id: "mod.types".to_string(),
        functions: vec![Function {
            id: "f0".to_string(),
            name: "f0".to_string(),
            params: vec![Param {
                id: "v0".to_string(),
                ty: ValueType::I64,
            }],
            result: ValueType::I64,
            entry_block: "b0".to_string(),
            blocks: vec![Block {
                id: "b0".to_string(),
                instructions: vec![],
                terminator: Terminator::Return("v0".to_string()),
            }],
        }],
    };
    let module_id = ModuleId::new("mod.types").expect("valid module id");
    let gen1 = rt
        .load(module.clone(), &run_export("f0"))
        .expect("load gen1");
    let gen2 = rt.load(module, &run_export("f0")).expect("load gen2");

    let table = rt
        .current_export_table(&module_id)
        .expect("current export table");
    assert_eq!(table.len(), 1);
    let entry = table.get("run").expect("run export");
    assert_eq!(entry.name, "run");
    assert_eq!(entry.kind, ExportKind::Function);
    assert_eq!(entry.ty.params, vec![ValueType::I64]);
    assert_eq!(entry.ty.result, ValueType::I64);
    assert_eq!(entry.function, "f0");
    assert_eq!(entry.generation, gen2);
    let entries: Vec<_> = table.iter().collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries.first().map(|(name, _)| *name), Some("run"));

    assert_eq!(
        rt.call(&module_id, "run", &[Value::I64(9)]),
        Ok(Value::I64(9))
    );
    let error = rt
        .call(&module_id, "missing", &[])
        .expect_err("unknown export");
    assert_eq!(error.code, RuntimeErrorCode::UnknownExport);
    assert_eq!(error.code.as_str(), "RT-02");
    assert_ne!(gen1, gen2);
}

#[test]
fn stage_a1_runtime_error_codes_cover_remaining_variants() {
    let mut rt = Runtime::new();
    let missing = ModuleId::new("missing").expect("valid module id");
    assert_eq!(
        rt.call(&missing, "run", &[])
            .expect_err("unknown module")
            .code,
        RuntimeErrorCode::UnknownModule
    );

    // RT-06: duplicate export names, unknown target function, empty module id.
    let module_id = ModuleId::new("mod.err").expect("valid module id");
    assert_eq!(
        rt.load(
            const_module("mod.err", "f0", 1),
            &[
                ExportSpec {
                    name: "run".to_string(),
                    function: "f0".to_string(),
                },
                ExportSpec {
                    name: "run".to_string(),
                    function: "f0".to_string(),
                },
            ],
        )
        .expect_err("duplicate export")
        .code,
        RuntimeErrorCode::InvalidExportTable
    );
    assert_eq!(
        rt.load(const_module("mod.err", "f0", 1), &run_export("nope"))
            .expect_err("unknown target function")
            .code,
        RuntimeErrorCode::InvalidExportTable
    );
    assert_eq!(
        rt.load(const_module("", "f0", 1), &run_export("f0"))
            .expect_err("empty module id")
            .code,
        RuntimeErrorCode::InvalidExportTable
    );

    let gen1 = load_generation(&mut rt, "mod.err", 1);
    assert_eq!(
        rt.reclaim_old(&module_id)
            .expect_err("no old generation")
            .code,
        RuntimeErrorCode::ReclaimUnavailable
    );

    let frame = rt.enter(&module_id, "run").expect("enter frame");
    let frame_handle = frame.handle_id();
    rt.release_handle(frame_handle)
        .expect("release frame handle");
    assert_eq!(
        rt.release_handle(frame_handle)
            .expect_err("double release")
            .code,
        RuntimeErrorCode::InvalidHandle
    );
    drop(frame);

    // RT-08: handle on an inactive generation.
    load_generation(&mut rt, "mod.err", 2);
    assert_eq!(rt.reclaim_old(&module_id), Ok(gen1));
    assert_eq!(
        rt.register_handle(&module_id, gen1, HandleKind::ExternalHandle)
            .expect_err("inactive generation")
            .code,
        RuntimeErrorCode::UnknownGeneration
    );

    // RT-09: VM error message carries the VM code.
    let typed = Module {
        module_id: "mod.vmerr".to_string(),
        functions: vec![Function {
            id: "f0".to_string(),
            name: "f0".to_string(),
            params: vec![Param {
                id: "v0".to_string(),
                ty: ValueType::I64,
            }],
            result: ValueType::I64,
            entry_block: "b0".to_string(),
            blocks: vec![Block {
                id: "b0".to_string(),
                instructions: vec![],
                terminator: Terminator::Return("v0".to_string()),
            }],
        }],
    };
    let typed_id = ModuleId::new("mod.vmerr").expect("valid module id");
    rt.load(typed, &run_export("f0"))
        .expect("load typed module");
    let vm_error = rt
        .call(&typed_id, "run", &[Value::Bool(true)])
        .expect_err("argument type mismatch");
    assert_eq!(vm_error.code, RuntimeErrorCode::VmError);
    assert_eq!(vm_error.code.as_str(), "RT-09");
    assert!(vm_error.message.contains("VM-05"));

    let codes: Vec<&str> = RuntimeErrorCode::ALL
        .iter()
        .map(|code| code.as_str())
        .collect();
    assert_eq!(
        codes,
        vec![
            "RT-01", "RT-02", "RT-03", "RT-04", "RT-05", "RT-06", "RT-07", "RT-08", "RT-09",
            "RT-10", "RT-11", "RT-12"
        ]
    );
}

#[test]
fn stage_a1_container_generation_id_from_header_and_dispatch() {
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("m.runtime.container").expect("valid module id");

    let bytes = encode(&valid_container(
        "m.runtime.container",
        "gen-0001",
        "f.main",
        7,
    ));
    let gen1 = rt
        .load(&bytes[..], &run_export("f.main"))
        .expect("load gen-0001 container bytes");
    assert_eq!(gen1.as_u64(), 1);
    assert_eq!(format!("{}", gen1), "gen-0001");
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(7)));

    let frame = rt.enter(&module_id, "run").expect("enter frame on gen1");
    assert_eq!(frame.generation(), gen1);
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(7)));

    let gen2 = rt
        .load(
            valid_container("m.runtime.container", "gen-0002", "f.main", 8),
            &run_export("f.main"),
        )
        .expect("load gen-0002 container");
    assert_eq!(gen2.as_u64(), 2);
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(8)));
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(7)));

    rt.release_handle(frame.handle_id())
        .expect("release frame handle");
    drop(frame);
}

#[test]
fn stage_a1_container_generation_conflict_rejected_fail_closed() {
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("m.runtime.conflict").expect("valid module id");
    let bytes = encode(&valid_container(
        "m.runtime.conflict",
        "gen-0001",
        "f.main",
        7,
    ));

    let gen1 = rt
        .load(&bytes[..], &run_export("f.main"))
        .expect("first gen-0001 load");
    let error = rt
        .load(&bytes[..], &run_export("f.main"))
        .expect_err("replay gen-0001 must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::GenerationMismatch);
    assert_eq!(error.code.as_str(), "RT-12");
    assert_eq!(rt.current_generation(&module_id), Some(gen1));
    assert_eq!(rt.old_generation(&module_id), None);
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(7)));

    let gen2 = rt
        .load(
            valid_container("m.runtime.conflict", "gen-0002", "f.main", 8),
            &run_export("f.main"),
        )
        .expect("load gen-0002");
    assert_eq!(gen2.as_u64(), 2);
    let error = rt
        .load(&bytes[..], &run_export("f.main"))
        .expect_err("gen-0001 after gen-0002 must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::GenerationMismatch);
    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.old_generation(&module_id), Some(gen1));

    let opaque_id = ModuleId::new("m.runtime.opaque").expect("valid module id");
    let error = rt
        .load(
            valid_container("m.runtime.opaque", "gen.fixture.0001", "f.main", 9),
            &run_export("f.main"),
        )
        .expect_err("non-canonical container generation must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::GenerationMismatch);
    assert_eq!(error.code.as_str(), "RT-12");
    assert_eq!(rt.current_generation(&opaque_id), None);
}

#[test]
fn stage_a1_entry_stale_reclaimed_generation_rejected() {
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("m.runtime.stale").expect("valid module id");

    let gen1 = rt
        .load(
            valid_container("m.runtime.stale", "gen-0001", "f.main", 7),
            &run_export("f.main"),
        )
        .expect("load gen1");
    let frame = rt
        .enter_generation(&module_id, gen1, "run")
        .expect("enter frame on gen1");
    assert_eq!(frame.invoke(&[]), Ok(Value::I64(7)));

    let gen2 = rt
        .load(
            valid_container("m.runtime.stale", "gen-0002", "f.main", 8),
            &run_export("f.main"),
        )
        .expect("load gen2");
    rt.release_handle(frame.handle_id())
        .expect("release frame handle");
    drop(frame);
    assert_eq!(rt.reclaim_old(&module_id), Ok(gen1));
    assert_eq!(rt.old_generation(&module_id), None);

    let error = rt
        .enter_generation(&module_id, gen1, "run")
        .expect_err("stale generation must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::GenerationMismatch);
    assert_eq!(error.code.as_str(), "RT-12");
    assert!(error.message.contains("stale") || error.message.contains("reclaimed"));
    assert!(!rt.is_reachable(&module_id, gen1));

    let error = rt
        .call_generation(&module_id, gen1, "run", &[])
        .expect_err("stale generation dispatch must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::GenerationMismatch);
    assert_eq!(error.code.as_str(), "RT-12");

    assert_eq!(rt.current_generation(&module_id), Some(gen2));
    assert_eq!(rt.call(&module_id, "run", &[]), Ok(Value::I64(8)));
    assert_eq!(
        rt.call_generation(&module_id, gen2, "run", &[]),
        Ok(Value::I64(8))
    );
}

#[test]
fn stage_a1_unvalidated_container_rejected_at_runtime_load() {
    let mut rt = Runtime::new();
    let module_id = ModuleId::new("m.runtime.invalid").expect("valid module id");

    let facts = container_facts("f.main");
    let missing_fact =
        container_with_facts("m.runtime.invalid", "gen-0001", "f.main", 7, &facts[..3]);
    let error = rt
        .load(missing_fact, &run_export("f.main"))
        .expect_err("invalid payload must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::InvalidContainer);
    assert_eq!(error.code.as_str(), "RT-11");
    assert!(error.message.contains("BV-"));
    assert_eq!(rt.current_generation(&module_id), None);

    let valid_bytes = encode(&valid_container(
        "m.runtime.invalid",
        "gen-0001",
        "f.main",
        7,
    ));
    let truncated = &valid_bytes[..valid_bytes.len() / 2];
    let error = rt
        .load(truncated, &run_export("f.main"))
        .expect_err("truncated bytes must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::InvalidContainer);
    assert_eq!(error.code.as_str(), "RT-11");
    assert!(error.message.contains("BC-"));
    assert_eq!(rt.current_generation(&module_id), None);

    let error = rt
        .load(&b"not-json"[..], &run_export("f.main"))
        .expect_err("malformed bytes must fail closed");
    assert_eq!(error.code, RuntimeErrorCode::InvalidContainer);
    assert!(error.message.contains("BC-"));
    assert_eq!(rt.current_generation(&module_id), None);
}

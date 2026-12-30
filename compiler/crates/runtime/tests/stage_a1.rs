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
            "RT-10"
        ]
    );
}

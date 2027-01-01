//! LOAD-02 / LOAD-03 / LOAD-04 runtime projection scenarios.

use themis_runtime::{ExportSpec, HandleId, HandleKind, ModuleId, Runtime, RuntimeErrorCode};
use themis_tir::Value as JsonValue;
use themis_vm::{Block, Function, Instr, Module, Terminator, Value, ValueType};

use crate::metadata::ModuleMeta;
use crate::runtime_real::{self, RealPlan};
use crate::Check;

const ALL_KINDS: [&str; 6] = [
    "Frame",
    "Callback",
    "FunctionRef",
    "ExternalHandle",
    "Thread",
    "Task",
];

struct Projection {
    module: Module,
    exports: Vec<ExportSpec>,
}

fn build_projection(module_id: &str, export_names: &[String], gen_value: i64) -> Projection {
    let mut functions = Vec::new();
    let mut exports = Vec::new();
    for (index, export_name) in export_names.iter().enumerate() {
        let function_id = format!("projection_fn_{}", index);
        functions.push(Function {
            id: function_id.clone(),
            name: export_name.clone(),
            params: Vec::new(),
            result: ValueType::I64,
            entry_block: "b0".to_string(),
            blocks: vec![Block {
                id: "b0".to_string(),
                instructions: vec![Instr::Const {
                    id: "c0".to_string(),
                    value: Value::I64(gen_value),
                }],
                terminator: Terminator::Return("c0".to_string()),
            }],
        });
        exports.push(ExportSpec {
            name: export_name.clone(),
            function: function_id,
        });
    }
    Projection {
        module: Module {
            module_id: module_id.to_string(),
            functions,
        },
        exports,
    }
}

fn parse_handle_kind(name: &str) -> Option<HandleKind> {
    match name {
        "Frame" => Some(HandleKind::Frame),
        "Callback" => Some(HandleKind::Callback),
        "FunctionRef" => Some(HandleKind::FunctionRef),
        "ExternalHandle" => Some(HandleKind::ExternalHandle),
        "Thread" => Some(HandleKind::Thread),
        "Task" => Some(HandleKind::Task),
        _ => None,
    }
}

fn fn_export_names(meta: &ModuleMeta) -> Vec<String> {
    meta.exports
        .iter()
        .filter(|export| export.kind == "fn")
        .map(|export| export.export_name.clone())
        .collect()
}

fn json_str<'a>(value: &'a JsonValue, key: &str) -> Option<&'a str> {
    value.get(key).and_then(JsonValue::as_str)
}

fn json_i64(value: &JsonValue, key: &str) -> Option<i64> {
    value.get(key).and_then(JsonValue::as_i64)
}

fn describe_expected(value: &JsonValue) -> String {
    match value {
        JsonValue::Int(number) => number.to_string(),
        JsonValue::Bool(flag) => flag.to_string(),
        JsonValue::String(text) => format!("\"{}\"", text),
        JsonValue::Null => "unit".to_string(),
        other => format!("{:?}", other),
    }
}

fn describe_value(value: &Value) -> String {
    match value {
        Value::I64(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Text(bytes) => format!("\"{}\"", String::from_utf8_lossy(bytes)),
        Value::Unit => "unit".to_string(),
        Value::Bytes(bytes) => format!("bytes[{}]", bytes.len()),
        Value::Fn(id) => format!("fn {}", id),
    }
}

fn matches_expected(actual: &Value, expected: &JsonValue) -> bool {
    match (actual, expected) {
        (Value::I64(value), JsonValue::Int(number)) => value == number,
        (Value::Bool(flag), JsonValue::Bool(wanted)) => flag == wanted,
        (Value::Text(bytes), JsonValue::String(text)) => bytes.as_slice() == text.as_bytes(),
        (Value::Unit, JsonValue::Null) => true,
        _ => false,
    }
}

fn expect_json_value(
    checks: &mut Vec<Check>,
    name: &str,
    actual: Result<Value, themis_runtime::RuntimeError>,
    expected: &JsonValue,
) {
    match actual {
        Ok(value) => {
            let ok = matches_expected(&value, expected);
            checks.push(Check::new(
                name,
                ok,
                format!(
                    "got {} expected {}",
                    describe_value(&value),
                    describe_expected(expected)
                ),
            ));
        }
        Err(error) => checks.push(Check::new(
            name,
            false,
            format!(
                "call failed: {} ({}) expected {}",
                error.code.as_str(),
                error.message,
                describe_expected(expected)
            ),
        )),
    }
}

fn load_exports(
    runtime: &mut Runtime,
    module: &themis_vm::Module,
    exports: &[ExportSpec],
    label: &str,
    expected: Option<i64>,
    checks: &mut Vec<Check>,
) -> Option<themis_runtime::GenerationId> {
    match runtime.load(module.clone(), exports) {
        Ok(generation) => {
            if let Some(expected) = expected {
                let ok = generation.as_u64() == expected as u64;
                checks.push(Check::new(
                    label,
                    ok,
                    format!(
                        "loaded generation {} (expected {})",
                        generation.as_u64(),
                        expected
                    ),
                ));
            }
            Some(generation)
        }
        Err(error) => {
            checks.push(Check::new(
                label,
                false,
                format!("load failed: {} ({})", error.code.as_str(), error.message),
            ));
            None
        }
    }
}

fn resolve_real_plan(
    meta: &ModuleMeta,
    expected: &JsonValue,
    tir: Option<&JsonValue>,
    export_name: &str,
    checks: &mut Vec<Check>,
) -> Option<Option<RealPlan>> {
    let Some(tir) = tir else {
        return Some(None);
    };
    if expected.get("real_binding").is_none() {
        return Some(None);
    }
    match runtime_real::build_plan(meta, tir, expected, export_name) {
        Ok(plan) => {
            if let Some(plan) = plan.as_ref() {
                checks.push(Check::new(
                    "real_compiled_module",
                    true,
                    format!(
                        "real compiled TIR functions `{}` (generation 1) and `{}` (generation 2) loaded as a themis_vm::Module through the production TIR-to-VM converter",
                        plan.gen1_function, plan.gen2_function
                    ),
                ));
            }
            Some(plan)
        }
        Err(error) => {
            checks.push(Check::new("real_compiled_module", false, error));
            None
        }
    }
}

fn handle_kind_list(
    expected: &JsonValue,
    field: &str,
) -> Result<Vec<(String, HandleKind)>, String> {
    let items = expected
        .get(field)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| format!("expected.{} must be an array", field))?;
    let mut kinds = Vec::new();
    for item in items {
        let name = item
            .as_str()
            .ok_or_else(|| format!("expected.{} entries must be strings", field))?;
        let kind =
            parse_handle_kind(name).ok_or_else(|| format!("unknown handle kind `{}`", name))?;
        kinds.push((name.to_string(), kind));
    }
    Ok(kinds)
}

pub fn run_load_case(
    meta: &ModuleMeta,
    expected: &JsonValue,
    case: &str,
    tir: Option<&JsonValue>,
) -> Vec<Check> {
    match case {
        "load_02" => run_load_02(meta, expected, tir),
        "load_03" => run_load_03(meta, expected, tir),
        "load_04" => run_load_04(meta, expected, tir),
        other => vec![Check::new(
            "runtime_projection",
            false,
            format!("unsupported runtime projection case `{}`", other),
        )],
    }
}

pub fn run_projection_case(meta: &ModuleMeta, expected: &JsonValue, case: &str) -> Vec<Check> {
    run_load_case(meta, expected, case, None)
}

fn run_load_02(meta: &ModuleMeta, expected: &JsonValue, tir: Option<&JsonValue>) -> Vec<Check> {
    let mut checks = Vec::new();
    let mut required_ok = true;
    let generations = expected.get("generations");
    let g1 = generations
        .and_then(|value| json_i64(value, "g1"))
        .unwrap_or(1);
    let g2 = generations
        .and_then(|value| json_i64(value, "g2"))
        .unwrap_or(2);
    if generations
        .and_then(|value| json_i64(value, "g1"))
        .is_none()
        || generations
            .and_then(|value| json_i64(value, "g2"))
            .is_none()
    {
        checks.push(Check::new(
            "descriptor_fields",
            false,
            "missing generations g1/g2",
        ));
        required_ok = false;
    }
    let export_name = match json_str(expected, "export_name") {
        Some(name) => name.to_string(),
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing expected.export_name",
            ));
            return checks;
        }
    };
    let live_frame_result = match expected.get("live_frame_result") {
        Some(value) => value.clone(),
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing expected.live_frame_result",
            ));
            return checks;
        }
    };
    let dispatch_result = match expected.get("dispatch_result") {
        Some(value) => value.clone(),
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing expected.dispatch_result",
            ));
            return checks;
        }
    };
    if !required_ok {
        return checks;
    }

    let export_names = fn_export_names(meta);
    let has_export = export_names.iter().any(|name| *name == export_name);
    checks.push(Check::new(
        "projection_export",
        has_export,
        if has_export {
            format!("export `{}` present in metadata fn exports", export_name)
        } else {
            format!(
                "export `{}` not found among metadata fn exports {:?}",
                export_name, export_names
            )
        },
    ));
    if export_names.is_empty() {
        checks.push(Check::new(
            "projection_functions",
            false,
            "metadata has no fn exports to project",
        ));
        return checks;
    }

    let mid = match ModuleId::new(&meta.module_id) {
        Ok(mid) => mid,
        Err(error) => {
            checks.push(Check::new("module_id", false, error.message));
            return checks;
        }
    };
    let real_plan = match resolve_real_plan(meta, expected, tir, &export_name, &mut checks) {
        Some(plan) => plan,
        None => return checks,
    };
    let mut runtime = Runtime::new();
    let (module1, module2, exports1, exports2, args1, args2) = match real_plan {
        Some(plan) => (
            plan.module.clone(),
            plan.module,
            plan.gen1_exports,
            plan.gen2_exports,
            plan.gen1_args,
            plan.gen2_args,
        ),
        None => {
            let proj1 = build_projection(&meta.module_id, &export_names, 1);
            let proj2 = build_projection(&meta.module_id, &export_names, 2);
            (
                proj1.module,
                proj2.module,
                proj1.exports,
                proj2.exports,
                Vec::new(),
                Vec::new(),
            )
        }
    };

    let gen1 = match load_exports(
        &mut runtime,
        &module1,
        &exports1,
        "load_g1",
        Some(g1),
        &mut checks,
    ) {
        Some(gen) => gen,
        None => return checks,
    };
    let frame = match runtime.enter(&mid, &export_name) {
        Ok(frame) => Some(frame),
        Err(error) => {
            checks.push(Check::new(
                "enter_frame",
                false,
                format!("{} ({})", error.code.as_str(), error.message),
            ));
            None
        }
    };
    let gen2 = match load_exports(
        &mut runtime,
        &module2,
        &exports2,
        "load_g2",
        Some(g2),
        &mut checks,
    ) {
        Some(gen) => gen,
        None => return checks,
    };

    expect_json_value(
        &mut checks,
        "dispatch_result",
        runtime.call(&mid, &export_name, &args2),
        &dispatch_result,
    );
    if let Some(frame) = frame {
        expect_json_value(
            &mut checks,
            "live_frame_result",
            frame.invoke(&args1),
            &live_frame_result,
        );
    } else {
        checks.push(Check::new(
            "live_frame_result",
            false,
            "no live frame available",
        ));
    }
    let current_ok = runtime.current_generation(&mid) == Some(gen2);
    checks.push(Check::new(
        "current_generation",
        current_ok,
        format!(
            "current_generation {:?}, expected gen {}",
            runtime.current_generation(&mid).map(|g| g.as_u64()),
            gen2.as_u64()
        ),
    ));
    let old_ok = runtime.old_generation(&mid) == Some(gen1);
    checks.push(Check::new(
        "old_generation",
        old_ok,
        format!(
            "old_generation {:?}, expected gen {}",
            runtime.old_generation(&mid).map(|g| g.as_u64()),
            gen1.as_u64()
        ),
    ));
    checks
}

fn run_load_03(meta: &ModuleMeta, expected: &JsonValue, tir: Option<&JsonValue>) -> Vec<Check> {
    let mut checks = Vec::new();
    let expected_code = json_str(expected, "error_code").unwrap_or("");
    checks.push(Check::new(
        "descriptor_error_code",
        expected_code == "RT-03",
        format!("expected error_code `{}`, required `RT-03`", expected_code),
    ));
    let state = match expected.get("state") {
        Some(state) => state,
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing expected.state",
            ));
            return checks;
        }
    };
    let current_generation = match json_i64(state, "current_generation") {
        Some(value) => value,
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing state.current_generation",
            ));
            return checks;
        }
    };
    let old_generation = match json_i64(state, "old_generation") {
        Some(value) => value,
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing state.old_generation",
            ));
            return checks;
        }
    };
    let live_frame_result = match state.get("live_frame_result") {
        Some(value) => value.clone(),
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing state.live_frame_result",
            ));
            return checks;
        }
    };
    let call_result = match state.get("call_result") {
        Some(value) => value.clone(),
        None => {
            checks.push(Check::new(
                "descriptor_fields",
                false,
                "missing state.call_result",
            ));
            return checks;
        }
    };
    let kinds = match handle_kind_list(expected, "reachable_handle_kinds") {
        Ok(kinds) => kinds,
        Err(error) => {
            checks.push(Check::new("reachable_handle_kinds", false, error));
            return checks;
        }
    };
    let kinds_non_empty = !kinds.is_empty();
    let kinds_subset = kinds.len() <= ALL_KINDS.len();
    checks.push(Check::new(
        "reachable_handle_kinds",
        kinds_non_empty && kinds_subset,
        format!(
            "{:?}",
            kinds.iter().map(|(name, _)| name).collect::<Vec<_>>()
        ),
    ));
    if !kinds_non_empty || !kinds_subset {
        return checks;
    }

    let export_names = fn_export_names(meta);
    let Some(export_name) = export_names.first().cloned() else {
        checks.push(Check::new(
            "projection_functions",
            false,
            "metadata has no fn exports to project",
        ));
        return checks;
    };
    let mid = match ModuleId::new(&meta.module_id) {
        Ok(mid) => mid,
        Err(error) => {
            checks.push(Check::new("module_id", false, error.message));
            return checks;
        }
    };
    let real_plan = match resolve_real_plan(meta, expected, tir, &export_name, &mut checks) {
        Some(plan) => plan,
        None => return checks,
    };
    let mut runtime = Runtime::new();
    let (module1, module2, third_module, exports1, exports2, args1, args2) = match real_plan {
        Some(plan) => (
            plan.module.clone(),
            plan.module.clone(),
            plan.module,
            plan.gen1_exports.clone(),
            plan.gen2_exports,
            plan.gen1_args,
            plan.gen2_args,
        ),
        None => {
            let proj1 = build_projection(&meta.module_id, &export_names, 1);
            let proj2 = build_projection(&meta.module_id, &export_names, 2);
            let proj3 = build_projection(&meta.module_id, &export_names, 3);
            (
                proj1.module,
                proj2.module,
                proj3.module,
                proj1.exports,
                proj2.exports,
                Vec::new(),
                Vec::new(),
            )
        }
    };
    let third_exports = exports1.clone();

    let gen1 = match load_exports(
        &mut runtime,
        &module1,
        &exports1,
        "load_g1",
        Some(1),
        &mut checks,
    ) {
        Some(gen) => gen,
        None => return checks,
    };
    let frame = match runtime.enter(&mid, &export_name) {
        Ok(frame) => frame,
        Err(error) => {
            checks.push(Check::new(
                "enter_frame",
                false,
                format!("{} ({})", error.code.as_str(), error.message),
            ));
            return checks;
        }
    };
    let gen2 = match load_exports(
        &mut runtime,
        &module2,
        &exports2,
        "load_g2",
        Some(2),
        &mut checks,
    ) {
        Some(gen) => gen,
        None => return checks,
    };

    let mut register_errors = Vec::new();
    for (name, kind) in &kinds {
        if *kind == HandleKind::Frame {
            let _ = frame.handle_id();
            continue;
        }
        if let Err(error) = runtime.register_handle(&mid, gen1, *kind) {
            register_errors.push(format!(
                "register {} failed: {} ({})",
                name,
                error.code.as_str(),
                error.message
            ));
        }
    }
    checks.push(Check::new(
        "reachable_handles",
        register_errors.is_empty(),
        if register_errors.is_empty() {
            "all listed handle kinds registered on gen1".to_string()
        } else {
            register_errors.join("; ")
        },
    ));
    checks.push(Check::new(
        "gen1_reachable",
        runtime.is_reachable(&mid, gen1),
        format!("gen1 reachable={}", runtime.is_reachable(&mid, gen1)),
    ));

    match runtime.load(third_module, &third_exports) {
        Ok(generation) => checks.push(Check::new(
            "third_load_rejected",
            false,
            format!(
                "third load unexpectedly succeeded with generation {}",
                generation.as_u64()
            ),
        )),
        Err(error) => {
            let code_ok = error.code == RuntimeErrorCode::LoadRejectedOldReachable
                && error.code.as_str() == "RT-03"
                && expected_code == "RT-03";
            checks.push(Check::new(
                "third_load_rejected",
                code_ok,
                format!("error code {} ({})", error.code.as_str(), error.message),
            ));
        }
    }

    let current_ok = runtime.current_generation(&mid).map(|g| g.as_u64())
        == Some(current_generation as u64)
        && runtime.current_generation(&mid) == Some(gen2);
    checks.push(Check::new(
        "state_current_generation",
        current_ok,
        format!(
            "current_generation {:?}, expected {}",
            runtime.current_generation(&mid).map(|g| g.as_u64()),
            current_generation
        ),
    ));
    let old_ok = runtime.old_generation(&mid).map(|g| g.as_u64()) == Some(old_generation as u64)
        && runtime.old_generation(&mid) == Some(gen1);
    checks.push(Check::new(
        "state_old_generation",
        old_ok,
        format!(
            "old_generation {:?}, expected {}",
            runtime.old_generation(&mid).map(|g| g.as_u64()),
            old_generation
        ),
    ));
    expect_json_value(
        &mut checks,
        "state_live_frame_result",
        frame.invoke(&args1),
        &live_frame_result,
    );
    expect_json_value(
        &mut checks,
        "state_call_result",
        runtime.call(&mid, &export_name, &args2),
        &call_result,
    );
    checks
}

fn run_load_04(meta: &ModuleMeta, expected: &JsonValue, tir: Option<&JsonValue>) -> Vec<Check> {
    let mut checks = Vec::new();
    let expected_code = json_str(expected, "error_code_while_reachable").unwrap_or("");
    checks.push(Check::new(
        "descriptor_error_code",
        expected_code == "RT-04",
        format!(
            "expected error_code_while_reachable `{}`, required `RT-04`",
            expected_code
        ),
    ));
    let unload_after_release = expected
        .get("unload_after_release")
        .and_then(JsonValue::as_bool);
    checks.push(Check::new(
        "descriptor_unload_after_release",
        unload_after_release == Some(true),
        format!("unload_after_release={:?}", unload_after_release),
    ));
    let old_after = expected.get("old_generation_after_unload");
    checks.push(Check::new(
        "descriptor_old_generation_after_unload",
        matches!(old_after, Some(JsonValue::Null)),
        "old_generation_after_unload must be null".to_string(),
    ));
    let kinds = match handle_kind_list(expected, "handle_kinds") {
        Ok(kinds) => kinds,
        Err(error) => {
            checks.push(Check::new("handle_kinds", false, error));
            return checks;
        }
    };
    let mut names: Vec<String> = kinds.iter().map(|(name, _)| name.clone()).collect();
    names.sort();
    names.dedup();
    let mut all: Vec<String> = ALL_KINDS.iter().map(|name| name.to_string()).collect();
    all.sort();
    let kinds_ok = names == all && kinds.len() == ALL_KINDS.len();
    checks.push(Check::new(
        "handle_kinds",
        kinds_ok,
        format!(
            "handle_kinds={:?}",
            kinds.iter().map(|(name, _)| name).collect::<Vec<_>>()
        ),
    ));
    if !kinds_ok {
        return checks;
    }

    let export_names = fn_export_names(meta);
    let Some(export_name) = export_names.first().cloned() else {
        checks.push(Check::new(
            "projection_functions",
            false,
            "metadata has no fn exports to project",
        ));
        return checks;
    };
    let mid = match ModuleId::new(&meta.module_id) {
        Ok(mid) => mid,
        Err(error) => {
            checks.push(Check::new("module_id", false, error.message));
            return checks;
        }
    };
    let real_plan = match resolve_real_plan(meta, expected, tir, &export_name, &mut checks) {
        Some(plan) => plan,
        None => return checks,
    };
    let mut runtime = Runtime::new();
    let (module1, module2, exports1, exports2) = match real_plan {
        Some(plan) => (
            plan.module.clone(),
            plan.module,
            plan.gen1_exports,
            plan.gen2_exports,
        ),
        None => {
            let proj1 = build_projection(&meta.module_id, &export_names, 1);
            let proj2 = build_projection(&meta.module_id, &export_names, 2);
            (proj1.module, proj2.module, proj1.exports, proj2.exports)
        }
    };

    let gen1 = match load_exports(
        &mut runtime,
        &module1,
        &exports1,
        "load_g1",
        Some(1),
        &mut checks,
    ) {
        Some(gen) => gen,
        None => return checks,
    };
    let frame = match runtime.enter(&mid, &export_name) {
        Ok(frame) => frame,
        Err(error) => {
            checks.push(Check::new(
                "enter_frame",
                false,
                format!("{} ({})", error.code.as_str(), error.message),
            ));
            return checks;
        }
    };
    let _gen2 = match load_exports(
        &mut runtime,
        &module2,
        &exports2,
        "load_g2",
        Some(2),
        &mut checks,
    ) {
        Some(gen) => gen,
        None => return checks,
    };

    let mut registered: Vec<HandleId> = Vec::new();
    let mut register_errors = Vec::new();
    for (name, kind) in &kinds {
        if *kind == HandleKind::Frame {
            continue;
        }
        match runtime.register_handle(&mid, gen1, *kind) {
            Ok(id) => registered.push(id),
            Err(error) => register_errors.push(format!(
                "register {} failed: {} ({})",
                name,
                error.code.as_str(),
                error.message
            )),
        }
    }
    checks.push(Check::new(
        "register_handles",
        register_errors.is_empty(),
        if register_errors.is_empty() {
            "all non-Frame handle kinds registered on gen1".to_string()
        } else {
            register_errors.join("; ")
        },
    ));

    match runtime.reclaim_old(&mid) {
        Ok(generation) => checks.push(Check::new(
            "reclaim_rejected",
            false,
            format!(
                "reclaim_old unexpectedly succeeded (generation {})",
                generation.as_u64()
            ),
        )),
        Err(error) => {
            let code_ok = error.code == RuntimeErrorCode::UnloadRejectedOldReachable
                && error.code.as_str() == "RT-04"
                && expected_code == "RT-04";
            checks.push(Check::new(
                "reclaim_rejected",
                code_ok,
                format!("error code {} ({})", error.code.as_str(), error.message),
            ));
        }
    }

    let mut release_errors = Vec::new();
    if let Err(error) = runtime.release_handle(frame.handle_id()) {
        release_errors.push(format!(
            "release frame handle failed: {} ({})",
            error.code.as_str(),
            error.message
        ));
    }
    for id in &registered {
        if let Err(error) = runtime.release_handle(*id) {
            release_errors.push(format!(
                "release handle {} failed: {} ({})",
                id.as_u64(),
                error.code.as_str(),
                error.message
            ));
        }
    }
    checks.push(Check::new(
        "release_handles",
        release_errors.is_empty(),
        if release_errors.is_empty() {
            "all handles released".to_string()
        } else {
            release_errors.join("; ")
        },
    ));

    match runtime.reclaim_old(&mid) {
        Ok(generation) => {
            let ok = generation == gen1;
            checks.push(Check::new(
                "reclaim_after_release",
                ok,
                format!(
                    "reclaimed generation {} expected {}",
                    generation.as_u64(),
                    gen1.as_u64()
                ),
            ));
        }
        Err(error) => checks.push(Check::new(
            "reclaim_after_release",
            false,
            format!("{} ({})", error.code.as_str(), error.message),
        )),
    }
    let old_none = runtime.old_generation(&mid).is_none();
    checks.push(Check::new(
        "old_generation_after_unload",
        old_none,
        format!(
            "old_generation={:?}",
            runtime.old_generation(&mid).map(|g| g.as_u64())
        ),
    ));
    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_builds_one_fn_per_export() {
        let proj = build_projection("std.core.types", &["a".to_string(), "b".to_string()], 1);
        assert_eq!(proj.module.functions.len(), 2);
        assert_eq!(proj.module.functions[0].id, "projection_fn_0");
        assert_eq!(proj.exports[1].name, "b");
    }

    #[test]
    fn handle_kind_names_cover_all_kinds() {
        for name in ALL_KINDS {
            assert!(parse_handle_kind(name).is_some());
        }
        assert!(parse_handle_kind("Nope").is_none());
    }
}

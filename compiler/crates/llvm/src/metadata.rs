use std::collections::BTreeMap;

use themis_tir::Value;

use crate::{
    req, req_array, req_str, LowerError, ABI_PROFILE_VERSION, PASS_ID, PASS_VERSION,
    TIR_SCHEMA_VERSION,
};

#[derive(Debug, Clone)]
pub(crate) struct RuntimeCheckInfo {
    pub check_id: String,
    pub record: String,
    pub record_symbol: String,
    pub record_len: i64,
    pub record_sha256: String,
}

fn fail(code: &str, message: impl Into<String>) -> LowerError {
    LowerError::new(code, message)
}

pub(crate) fn validate_abi_names(module: &Value) -> Result<(), LowerError> {
    let module_id = req_str(module, "module_id")?;
    // Decision: TIR-lower module ids contain '.', which ABI 3.3's [A-Za-z0-9_]
    // grammar excludes. Accept '[A-Za-z0-9_.]' here and document the divergence.
    if module_id.is_empty()
        || !module_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
    {
        return Err(fail(
            "LLVM-E-ABI",
            format!("module_id {:?} is outside [A-Za-z0-9_.]", module_id),
        ));
    }
    let export_table = req(module, "export_table")?;
    let exports = req_array(export_table, "exports")?;
    for export in exports {
        let export_name = req_str(export, "export_name")?;
        if !is_export_identifier(export_name) {
            return Err(fail(
                "LLVM-E-ABI",
                format!(
                    "export_name {:?} does not match ^[A-Za-z_][A-Za-z0-9_]*$",
                    export_name
                ),
            ));
        }
        let kind = req_str(export, "kind")?;
        if kind == "fn" && export_name == "themis_main" {
            let symbol_id = req_str(export, "symbol_id")?;
            let function = find_function_by_symbol(module, symbol_id)?;
            let signature = req(function, "signature")?;
            let params = req_array(signature, "params")?;
            let result = req(signature, "result")?;
            let result_is_i64 = result.get("kind").and_then(Value::as_str) == Some("i64")
                && result
                    .as_object()
                    .map(|obj| obj.len() == 1)
                    .unwrap_or(false);
            if !params.is_empty() || !result_is_i64 {
                return Err(fail(
                    "LLVM-E-ABI",
                    "themis_main signature must be () -> i64",
                ));
            }
        }
    }
    Ok(())
}

fn is_export_identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) fn find_function_by_symbol<'a>(
    module: &'a Value,
    symbol: &str,
) -> Result<&'a Value, LowerError> {
    let functions = req_array(module, "functions")?;
    for function in functions {
        if function.get("symbol_id").and_then(Value::as_str) == Some(symbol) {
            return Ok(function);
        }
    }
    Err(fail(
        "LLVM-E-ABI",
        format!("unresolved function symbol {}", symbol),
    ))
}

pub(crate) fn find_decl_by_symbol<'a>(
    module: &'a Value,
    symbol: &str,
) -> Result<&'a Value, LowerError> {
    let declarations = req_array(module, "declarations")?;
    for decl in declarations {
        if decl.get("symbol_id").and_then(Value::as_str) == Some(symbol) {
            return Ok(decl);
        }
    }
    Err(fail(
        "LLVM-E-VALIDATION",
        format!("unresolved declaration symbol {}", symbol),
    ))
}

pub(crate) fn first_fn_export_by_symbol<'a>(
    module: &'a Value,
    symbol_id: &str,
) -> Result<Option<&'a Value>, LowerError> {
    let exports = req_array(req(module, "export_table")?, "exports")?;
    for export in exports {
        if export.get("kind").and_then(Value::as_str) == Some("fn")
            && export.get("symbol_id").and_then(Value::as_str) == Some(symbol_id)
        {
            return Ok(Some(export));
        }
    }
    Ok(None)
}

fn export_native_symbol(
    module: &Value,
    kind: &str,
    export_name: &str,
) -> Result<String, LowerError> {
    let module_id = req_str(module, "module_id")?;
    match kind {
        "fn" if export_name == "themis_main" => Ok("themis_main".to_string()),
        "fn" | "const" => Ok(format!("themis_{}_{}", module_id, export_name)),
        "capability" => Ok(String::new()),
        _ => Err(fail(
            "LLVM-E-ABI",
            format!("unsupported export kind {}", kind),
        )),
    }
}

pub(crate) fn function_symbols(module: &Value) -> Result<BTreeMap<String, String>, LowerError> {
    let module_id = req_str(module, "module_id")?;
    let functions = req_array(module, "functions")?;
    let mut out = BTreeMap::new();
    for function in functions {
        let id = req_str(function, "id")?.to_string();
        let symbol_id = req_str(function, "symbol_id")?;
        let visibility = req_str(function, "visibility")?;
        let display_name = req_str(function, "display_name")?;
        let symbol = if let Some(export) = first_fn_export_by_symbol(module, symbol_id)? {
            let export_name = req_str(export, "export_name")?;
            if export_name == "themis_main" {
                "themis_main".to_string()
            } else {
                format!("themis_{}_{}", module_id, export_name)
            }
        } else if visibility == "public" {
            format!("themis_{}_{}", module_id, display_name)
        } else {
            format!("themis_fn_{}_{}", module_id, symbol_id)
        };
        out.insert(id, symbol);
    }
    Ok(out)
}

pub(crate) fn const_global(module: &Value, decl: &Value) -> Result<(String, bool), LowerError> {
    let module_id = req_str(module, "module_id")?;
    let symbol_id = req_str(decl, "symbol_id")?;
    let exports = req_array(req(module, "export_table")?, "exports")?;
    for export in exports {
        if export.get("kind").and_then(Value::as_str) == Some("const")
            && export.get("symbol_id").and_then(Value::as_str) == Some(symbol_id)
        {
            let export_name = req_str(export, "export_name")?;
            return Ok((format!("themis_{}_{}", module_id, export_name), true));
        }
    }
    Ok((format!("themis_const_{}", symbol_id), false))
}

pub(crate) fn dispatch_slot_symbol(module_id: &str, export_name: &str) -> String {
    format!("themis_slot_{}_{}", module_id, export_name)
}

pub(crate) fn export_fn_entry_by_name<'a>(
    module: &'a Value,
    export_name: &str,
) -> Result<&'a Value, LowerError> {
    let exports = req_array(req(module, "export_table")?, "exports")?;
    for export in exports {
        if export.get("kind").and_then(Value::as_str) == Some("fn")
            && export.get("export_name").and_then(Value::as_str) == Some(export_name)
        {
            return Ok(export);
        }
    }
    Err(fail(
        "LLVM-E-ABI",
        format!("unresolved fn export {}", export_name),
    ))
}

fn program_point_is_panic(
    module: &Value,
    function_id: &str,
    block_id: &str,
    instruction_id: &str,
) -> Result<bool, LowerError> {
    let functions = req_array(module, "functions")?;
    for function in functions {
        if function.get("id").and_then(Value::as_str) != Some(function_id) {
            continue;
        }
        let regions = req_array(function, "regions")?;
        for region in regions {
            let blocks = req_array(region, "blocks")?;
            for block in blocks {
                if block.get("id").and_then(Value::as_str) != Some(block_id) {
                    continue;
                }
                let instructions = req_array(block, "instructions")?;
                for instruction in instructions {
                    if instruction.get("id").and_then(Value::as_str) == Some(instruction_id) {
                        return Ok(instruction.get("kind").and_then(Value::as_str) == Some("panic"));
                    }
                }
                return Ok(false);
            }
        }
        return Ok(false);
    }
    Ok(false)
}

pub(crate) fn build_runtime_check_plan(
    module: &Value,
) -> Result<Vec<RuntimeCheckInfo>, LowerError> {
    let module_id = req_str(module, "module_id")?.to_string();
    let entries = module
        .get("runtime_checks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut pending: Vec<(String, String)> = Vec::new();
    for entry in &entries {
        let behavior = req_str(entry, "failure_behavior")?;
        if behavior == "return_error" {
            continue;
        }
        if !matches!(behavior, "trap" | "panic_record" | "abort") {
            return Err(fail(
                "LLVM-E-UNSUPPORTED",
                format!("runtime check failure_behavior {} unsupported", behavior),
            ));
        }
        let check_id = req_str(entry, "check_id")?.to_string();
        let check_kind = req_str(entry, "check_kind")?;
        let point = req(entry, "program_point")?;
        let function = req_str(point, "function")?;
        let block = req_str(point, "block")?;
        let instruction = point.get("instruction").and_then(Value::as_str);
        let names_panic = match instruction {
            Some(instruction_id) => {
                program_point_is_panic(module, function, block, instruction_id)?
            }
            None => false,
        };
        if !names_panic {
            return Err(fail(
                "LLVM-E-UNSUPPORTED",
                format!(
                    "runtime check {}: TIR 0.0.7 carries no boolean condition operand to test",
                    check_id
                ),
            ));
        }
        let program_point = match instruction {
            Some(instruction_id) => format!("{}.{}.{}", function, block, instruction_id),
            None => format!("{}.{}", function, block),
        };
        let mandatory = entry
            .get("mandatory")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let record = format!(
            "themis.runtime_check.v1;check_id={};check_kind={};failure_behavior={};program_point={};mandatory={}",
            check_id,
            check_kind,
            behavior,
            program_point,
            if mandatory { 1 } else { 0 }
        );
        pending.push((check_id, record));
    }
    pending.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Vec::with_capacity(pending.len());
    for (ordinal, (check_id, record)) in pending.into_iter().enumerate() {
        let record_symbol = format!("themis_rc_{}_{}", module_id, ordinal);
        let bytes = record.as_bytes();
        out.push(RuntimeCheckInfo {
            check_id,
            record_len: bytes.len() as i64,
            record_sha256: themis_tir::sha256_hex(bytes),
            record_symbol,
            record,
        });
    }
    Ok(out)
}

pub(crate) fn build_module_meta(
    document: &Value,
    module: &Value,
    span_table_sha256: &str,
    runtime_checks: &[RuntimeCheckInfo],
    provenance_len: i64,
) -> Result<String, LowerError> {
    let module_id = req_str(module, "module_id")?;
    let tir_hash = themis_tir::tir_hash_record(document)
        .map_err(|e| fail("LLVM-E-INPUT", format!("tir hash failed: {}", e)))?
        .to_value();
    let export_table = req(module, "export_table")?;
    let export_schema = req_str(export_table, "schema_version")?;
    let exports = req_array(export_table, "exports")?;
    let mut exports_out = Vec::new();
    for export in exports {
        let kind = req_str(export, "kind")?;
        let export_name = req_str(export, "export_name")?;
        let mut map = export
            .as_object()
            .cloned()
            .ok_or_else(|| fail("LLVM-E-INPUT", "export entry is not an object"))?;
        let native = export_native_symbol(module, kind, export_name)?;
        let visibility = if kind == "capability" {
            "none"
        } else {
            "global"
        };
        map.insert("native_symbol".to_string(), Value::String(native));
        map.insert(
            "visibility".to_string(),
            Value::String(visibility.to_string()),
        );
        exports_out.push(Value::Object(map));
    }
    let mut export_table_out = BTreeMap::new();
    export_table_out.insert(
        "schema_version".to_string(),
        Value::String(export_schema.to_string()),
    );
    export_table_out.insert("exports".to_string(), Value::Array(exports_out));

    let fn_symbols = function_symbols(module)?;
    let functions = req_array(module, "functions")?;
    let mut bindings: Vec<(String, Value)> = Vec::new();
    for function in functions {
        let symbol_id = req_str(function, "symbol_id")?.to_string();
        let display_name = req_str(function, "display_name")?;
        let visibility = req_str(function, "visibility")?;
        let id = req_str(function, "id")?;
        let native_symbol = fn_symbols.get(id).cloned().unwrap_or_default();
        let binding = if visibility == "public" {
            "global"
        } else {
            "local"
        };
        let mut map = BTreeMap::new();
        map.insert("symbol_id".to_string(), Value::String(symbol_id.clone()));
        map.insert(
            "display_name".to_string(),
            Value::String(display_name.to_string()),
        );
        map.insert("native_symbol".to_string(), Value::String(native_symbol));
        map.insert("binding".to_string(), Value::String(binding.to_string()));
        bindings.push((symbol_id, Value::Object(map)));
    }
    bindings.sort_by(|a, b| a.0.cmp(&b.0));
    let symbol_bindings = bindings.into_iter().map(|(_, value)| value).collect();

    let mut dispatch_slots: Vec<(String, Value)> = Vec::new();
    for export in exports {
        if export.get("kind").and_then(Value::as_str) != Some("fn") {
            continue;
        }
        let export_name = req_str(export, "export_name")?.to_string();
        let slot_symbol = dispatch_slot_symbol(module_id, &export_name);
        let target_symbol = export_native_symbol(module, "fn", &export_name)?;
        let mut map = BTreeMap::new();
        map.insert(
            "export_name".to_string(),
            Value::String(export_name.clone()),
        );
        map.insert("slot_symbol".to_string(), Value::String(slot_symbol));
        map.insert("target_symbol".to_string(), Value::String(target_symbol));
        dispatch_slots.push((export_name, Value::Object(map)));
    }
    dispatch_slots.sort_by(|a, b| a.0.cmp(&b.0));
    let dispatch_slots: Vec<Value> = dispatch_slots.into_iter().map(|(_, value)| value).collect();

    let mut runtime_out: Vec<(String, Value)> = Vec::new();
    for info in runtime_checks {
        let mut map = BTreeMap::new();
        map.insert("check_id".to_string(), Value::String(info.check_id.clone()));
        map.insert(
            "record_symbol".to_string(),
            Value::String(info.record_symbol.clone()),
        );
        map.insert("record_len".to_string(), Value::Int(info.record_len));
        map.insert(
            "record_sha256".to_string(),
            Value::String(info.record_sha256.clone()),
        );
        runtime_out.push((info.check_id.clone(), Value::Object(map)));
    }
    runtime_out.sort_by(|a, b| a.0.cmp(&b.0));
    let runtime_out: Vec<Value> = runtime_out.into_iter().map(|(_, value)| value).collect();

    let mut record = BTreeMap::new();
    record.insert(
        "schema_version".to_string(),
        Value::String("1.0".to_string()),
    );
    record.insert(
        "record_kind".to_string(),
        Value::String("module_meta".to_string()),
    );
    record.insert(
        "abi_profile_version".to_string(),
        Value::String(ABI_PROFILE_VERSION.to_string()),
    );
    record.insert(
        "module_id".to_string(),
        Value::String(module_id.to_string()),
    );
    record.insert(
        "generation_id".to_string(),
        Value::String(req_str(module, "generation_id")?.to_string()),
    );
    record.insert(
        "module_name".to_string(),
        Value::String(req_str(module, "module_name")?.to_string()),
    );
    record.insert(
        "tir_schema_version".to_string(),
        Value::String(TIR_SCHEMA_VERSION.to_string()),
    );
    record.insert("tir_hash".to_string(), tir_hash);
    record.insert("export_table".to_string(), Value::Object(export_table_out));
    record.insert("symbol_bindings".to_string(), Value::Array(symbol_bindings));
    record.insert("dispatch_slots".to_string(), Value::Array(dispatch_slots));
    record.insert("entry_grants".to_string(), Value::Array(Vec::new()));
    record.insert("runtime_checks".to_string(), Value::Array(runtime_out));
    record.insert(
        "span_table_sha256".to_string(),
        Value::String(span_table_sha256.to_string()),
    );
    record.insert(
        "provenance_symbol".to_string(),
        Value::String(format!("themis_pv_{}", module_id)),
    );
    // Zero when no provenance record is embedded (bare themis-llc lowering);
    // the build driver passes the canonical provenance record byte length.
    record.insert("provenance_len".to_string(), Value::Int(provenance_len));
    let without_meta = Value::Object(record.clone());
    let meta_bytes = themis_tir::canonical_json(&without_meta).map_err(|e| {
        fail(
            "LLVM-E-INPUT",
            format!("module_meta canonicalization failed: {}", e),
        )
    })?;
    let meta_sha256 = themis_tir::sha256_hex(&meta_bytes);
    record.insert("meta_sha256".to_string(), Value::String(meta_sha256));
    let final_value = Value::Object(record);
    let final_bytes = themis_tir::canonical_json(&final_value).map_err(|e| {
        fail(
            "LLVM-E-INPUT",
            format!("module_meta canonicalization failed: {}", e),
        )
    })?;
    String::from_utf8(final_bytes)
        .map_err(|_| fail("LLVM-E-INPUT", "module_meta canonical JSON is not UTF-8"))
}

pub(crate) fn build_transform_base(
    document: &Value,
    span_table_sha256: &str,
) -> Result<Value, LowerError> {
    let input_hash = themis_tir::tir_hash_record(document)
        .map_err(|e| fail("LLVM-E-INPUT", format!("tir hash failed: {}", e)))?
        .to_value();
    let mut record = BTreeMap::new();
    record.insert(
        "schema_version".to_string(),
        Value::String("1.0".to_string()),
    );
    record.insert(
        "record_kind".to_string(),
        Value::String("transform_record".to_string()),
    );
    record.insert("pass_id".to_string(), Value::String(PASS_ID.to_string()));
    record.insert(
        "pass_version".to_string(),
        Value::String(PASS_VERSION.to_string()),
    );
    record.insert(
        "contract".to_string(),
        Value::String("preserves-observable-behaviour-on-defined-tir-subset".to_string()),
    );
    record.insert("mechanism".to_string(), Value::String("none".to_string()));
    record.insert("tcb_member".to_string(), Value::Bool(true));
    record.insert(
        "tcb_justification".to_string(),
        Value::String("TIR-to-LLVM lowering is a TCB member under DR-ARCH-D05".to_string()),
    );
    record.insert("input_hash".to_string(), input_hash);
    record.insert("evidence_ref".to_string(), Value::Null);
    record.insert(
        "runtime_checks_removed".to_string(),
        Value::Array(Vec::new()),
    );
    record.insert(
        "span_table_sha256".to_string(),
        Value::String(span_table_sha256.to_string()),
    );
    Ok(Value::Object(record))
}

pub(crate) fn canonical_json_string(value: &Value) -> Result<String, LowerError> {
    let bytes = themis_tir::canonical_json(value)
        .map_err(|e| fail("LLVM-E-INPUT", format!("canonical JSON failed: {}", e)))?;
    String::from_utf8(bytes).map_err(|_| fail("LLVM-E-INPUT", "canonical JSON is not UTF-8"))
}

pub(crate) fn transform_with_output_hash(base: &Value, ir: &str) -> Result<String, LowerError> {
    let mut record = base
        .as_object()
        .cloned()
        .ok_or_else(|| fail("LLVM-E-INPUT", "transform record is not an object"))?;
    let mut output_hash = BTreeMap::new();
    output_hash.insert(
        "canonicalization_version".to_string(),
        Value::String("ir-text".to_string()),
    );
    output_hash.insert(
        "hash_algorithm".to_string(),
        Value::String("sha-256".to_string()),
    );
    output_hash.insert(
        "digest".to_string(),
        Value::String(themis_tir::sha256_hex(ir.as_bytes())),
    );
    record.insert("output_hash".to_string(), Value::Object(output_hash));
    canonical_json_string(&Value::Object(record))
}

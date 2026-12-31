use std::collections::BTreeMap;

use themis_tir::Value;

use crate::{
    req, req_array, req_str, LowerError, ABI_PROFILE_VERSION, PASS_ID, PASS_VERSION,
    TIR_SCHEMA_VERSION,
};

#[derive(Debug, Clone)]
pub(crate) struct RuntimeCheckInfo {
    pub check_id: String,
    pub check_kind: String,
    pub function: String,
    pub block: String,
    pub instruction: Option<String>,
    pub record: String,
    pub record_symbol: String,
    pub record_len: i64,
    pub record_sha256: String,
    pub inputs: Vec<(String, String)>,
}

fn fail(code: &str, message: impl Into<String>) -> LowerError {
    LowerError::new(code, message)
}

pub(crate) fn escape_segment(segment: &str) -> Result<String, LowerError> {
    if segment.is_empty() {
        return Err(fail("LLVM-E-ABI", "empty identifier segment"));
    }
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() {
            out.push(byte as char);
        } else {
            out.push_str(&format!("_x{:02x}", byte));
        }
    }
    Ok(out)
}

pub(crate) fn validate_abi_names(module: &Value) -> Result<(), LowerError> {
    let module_id = req_str(module, "module_id")?;
    if module_id.is_empty() {
        return Err(fail("LLVM-E-ABI", "module_id must not be empty"));
    }
    let export_table = req(module, "export_table")?;
    let exports = req_array(export_table, "exports")?;
    for export in exports {
        let export_name = req_str(export, "export_name")?;
        if export_name.is_empty() {
            return Err(fail("LLVM-E-ABI", "export_name must not be empty"));
        }
        let kind = req_str(export, "kind")?;
        if kind == "fn" && export_name == "themis_main" {
            let symbol_id = req_str(export, "symbol_id")?;
            let function = find_function_by_symbol(module, symbol_id)?;
            let arguments = req_array(function, "arguments")?;
            let caller_visible = arguments
                .iter()
                .filter(|arg| arg.get("modifier").and_then(Value::as_str) != Some("grant"))
                .count();
            let signature = req(function, "signature")?;
            let result = req(signature, "result")?;
            let result_is_i64 = result.get("kind").and_then(Value::as_str) == Some("i64")
                && result
                    .as_object()
                    .map(|obj| obj.len() == 1)
                    .unwrap_or(false);
            if caller_visible != 0 || !result_is_i64 {
                return Err(fail(
                    "LLVM-E-ABI",
                    "themis_main signature must be () -> i64 (grant parameters are host-provisioned and excluded)",
                ));
            }
        }
    }
    Ok(())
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
        "fn" | "const" => Ok(format!(
            "themis_{}__{}",
            escape_segment(module_id)?,
            escape_segment(export_name)?
        )),
        "capability" => Ok(String::new()),
        _ => Err(fail(
            "LLVM-E-ABI",
            format!("unsupported export kind {}", kind),
        )),
    }
}

// ABI 0.3.0 section 7.1: the module_meta export_table mirrors the TIR export
// table, and the export `signature` is the caller-visible signature of the
// emitted native symbol. Parameters whose TIR `arguments[]` entry carries
// modifier "grant" are host-provisioned at module init (section 3.5) and are
// excluded from the native call signature (emit.rs skips them), so they are
// dropped here. Decision: metadata-only. The TIR `signature` (and the
// tir-lower `signature_value`) keeps the grant parameter because the TIR
// schema requires the export signature to equal the function signature and
// `arguments` to match `signature.params` in order; the TIR document is not
// the caller-visible surface.
fn caller_visible_signature(module: &Value, export: &Value) -> Result<Option<Value>, LowerError> {
    let Some(signature) = export.get("signature") else {
        return Ok(None);
    };
    let signature_map = signature
        .as_object()
        .ok_or_else(|| fail("LLVM-E-INPUT", "export signature is not an object"))?;
    let symbol_id = req_str(export, "symbol_id")?;
    let function = find_function_by_symbol(module, symbol_id)?;
    let arguments = req_array(function, "arguments")?;
    let params = req_array(signature, "params")?;
    if arguments.len() != params.len() {
        return Err(fail(
            "LLVM-E-INPUT",
            format!(
                "export signature for {} has {} params but the function has {} arguments",
                symbol_id,
                params.len(),
                arguments.len()
            ),
        ));
    }
    let mut filtered = Vec::with_capacity(params.len());
    for (param, argument) in params.iter().zip(arguments.iter()) {
        if argument.get("modifier").and_then(Value::as_str) == Some("grant") {
            continue;
        }
        filtered.push(param.clone());
    }
    let mut out = signature_map.clone();
    out.insert("params".to_string(), Value::Array(filtered));
    Ok(Some(Value::Object(out)))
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
                format!(
                    "themis_{}__{}",
                    escape_segment(module_id)?,
                    escape_segment(export_name)?
                )
            }
        } else if visibility == "public" {
            format!(
                "themis_{}__{}",
                escape_segment(module_id)?,
                escape_segment(display_name)?
            )
        } else {
            format!(
                "themis_fn_{}__{}",
                escape_segment(module_id)?,
                escape_segment(symbol_id)?
            )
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
            return Ok((
                format!(
                    "themis_{}__{}",
                    escape_segment(module_id)?,
                    escape_segment(export_name)?
                ),
                true,
            ));
        }
    }
    Ok((
        format!("themis_const_{}", escape_segment(symbol_id)?),
        false,
    ))
}

pub(crate) fn dispatch_slot_symbol(
    module_id: &str,
    export_name: &str,
) -> Result<String, LowerError> {
    Ok(format!(
        "themis_slot_{}__{}",
        escape_segment(module_id)?,
        escape_segment(export_name)?
    ))
}

pub(crate) fn runtime_check_symbol(module_id: &str, ordinal: usize) -> Result<String, LowerError> {
    Ok(format!(
        "themis_rc_{}__{}",
        escape_segment(module_id)?,
        ordinal
    ))
}

pub(crate) fn provenance_symbol(module_id: &str) -> Result<String, LowerError> {
    Ok(format!("themis_pv_{}", escape_segment(module_id)?))
}

pub(crate) fn module_meta_symbol(module_id: &str) -> Result<String, LowerError> {
    Ok(format!("themis_meta_{}", escape_segment(module_id)?))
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
    let mut pending: Vec<(String, RuntimeCheckInfoSeed)> = Vec::new();
    let mut used_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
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
        let check_kind = req_str(entry, "check_kind")?.to_string();
        let point = req(entry, "program_point")?;
        let function = req_str(point, "function")?.to_string();
        let block = req_str(point, "block")?.to_string();
        let instruction = point
            .get("instruction")
            .and_then(Value::as_str)
            .map(|text| text.to_string());
        let names_panic = match instruction.as_deref() {
            Some(instruction_id) => {
                program_point_is_panic(module, &function, &block, instruction_id)?
            }
            None => false,
        };
        if !names_panic {
            let lowered_kind = if check_kind == "overflow" {
                let Some(instruction_id) = instruction.as_deref() else {
                    return Err(fail(
                        "LLVM-E-UNSUPPORTED",
                        format!(
                            "runtime check {}: overflow check requires program_point.instruction on an i64 add/sub/mul binop",
                            check_id
                        ),
                    ));
                };
                let instr = find_instruction(module, &function, &block, instruction_id)
                    .ok_or_else(|| {
                        fail(
                            "LLVM-E-VALIDATION",
                            format!(
                                "runtime check {} names unresolved instruction {}",
                                check_id, instruction_id
                            ),
                        )
                    })?;
                if !is_i64_arith_binop(instr) {
                    return Err(fail(
                        "LLVM-E-UNSUPPORTED",
                        format!(
                            "runtime check {}: overflow check is not attached to an i64 add/sub/mul binop",
                            check_id
                        ),
                    ));
                }
                true
            } else if check_kind == "resource_quota" && instruction.is_none() {
                // DB-0.1 5.2 call-depth bound (256 nested frames). Guarded at
                // each call site entering the function.
                true
            } else if check_kind == "capability_rights" {
                // ABI 3.4 `_themis_rt_capability_check` guard: the check is
                // attached to the program_point instruction and lowers to a
                // handle/rights-mask call before that instruction (see emit.rs).
                let Some(instruction_id) = instruction.as_deref() else {
                    return Err(fail(
                        "LLVM-E-UNSUPPORTED",
                        format!(
                            "runtime check {}: capability_rights requires program_point.instruction",
                            check_id
                        ),
                    ));
                };
                find_instruction(module, &function, &block, instruction_id).ok_or_else(|| {
                    fail(
                        "LLVM-E-VALIDATION",
                        format!(
                            "runtime check {} names unresolved instruction {}",
                            check_id, instruction_id
                        ),
                    )
                })?;
                true
            } else {
                false
            };
            if !lowered_kind {
                return Err(fail(
                    "LLVM-E-UNSUPPORTED",
                    format!(
                        "runtime check {}: TIR 0.0.7 carries no boolean condition operand to test",
                        check_id
                    ),
                ));
            }
        }
        let program_point = match &instruction {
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
        used_ids.insert(check_id.clone());
        let mut inputs = Vec::new();
        if let Some(items) = entry.get("inputs").and_then(Value::as_array) {
            for item in items {
                let value = item
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let role = item
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                inputs.push((value, role));
            }
        }
        pending.push((
            check_id.clone(),
            RuntimeCheckInfoSeed {
                check_id,
                check_kind,
                function,
                block,
                instruction,
                record,
                inputs,
            },
        ));
    }

    // DB-0.1 5.2 also requires checked i64 add/sub/mul (VM-07) and the
    // 256-frame call bound (VM-08). A hand-written TIR input may omit the
    // runtime_checks records for those rules; synthesize deterministic
    // mandatory trap records so native lowering still traps with a traceable
    // themis.runtime_check.v1 record. When the document carries the schema
    // 0.0.8 recursion_budget metadata the synthesized record uses the
    // resource_exhaustion panic_record failure behavior.
    let recursion_budget_present = module
        .get("metadata")
        .and_then(|meta| meta.get("recursion_budget"))
        .and_then(|budget| budget.get("limit"))
        .and_then(Value::as_i64)
        .is_some();
    let functions = req_array(module, "functions")?;
    for function in functions {
        let function_id = req_str(function, "id")?.to_string();
        let entry_block = req_str(function, "entry_block")?.to_string();
        let mut has_call = false;
        let mut has_depth_check = false;
        let mut overflow_zero: std::collections::BTreeMap<(String, String, String), bool> =
            std::collections::BTreeMap::new();
        for region in req_array(function, "regions")? {
            for block in req_array(region, "blocks")? {
                let block_id = req_str(block, "id")?.to_string();
                for instruction in req_array(block, "instructions")? {
                    let kind = instruction.get("kind").and_then(Value::as_str);
                    let instruction_id = req_str(instruction, "id")?.to_string();
                    if kind == Some("call") {
                        has_call = true;
                    }
                    if is_i64_arith_binop(instruction) {
                        overflow_zero.insert(
                            (function_id.clone(), block_id.clone(), instruction_id),
                            true,
                        );
                    }
                }
            }
        }
        for (key, _) in &overflow_zero {
            let covered = pending.iter().any(|(_, seed)| {
                seed.check_kind == "overflow"
                    && seed.function == key.0
                    && seed.block == key.1
                    && seed.instruction.as_deref() == Some(key.2.as_str())
            });
            if !covered {
                let check_id = next_check_id(&used_ids, &key.0, &key.1);
                used_ids.insert(check_id.clone());
                let program_point = format!("{}.{}.{}", key.0, key.1, key.2);
                let record = format!(
                    "themis.runtime_check.v1;check_id={};check_kind=overflow;failure_behavior=trap;program_point={};mandatory=1",
                    check_id, program_point
                );
                pending.push((
                    check_id.clone(),
                    RuntimeCheckInfoSeed {
                        check_id,
                        check_kind: "overflow".to_string(),
                        function: key.0.clone(),
                        block: key.1.clone(),
                        instruction: Some(key.2.clone()),
                        record,
                        inputs: Vec::new(),
                    },
                ));
            }
        }
        for (check_id, seed) in &pending {
            if seed.check_kind == "resource_quota"
                && seed.function == function_id
                && seed.instruction.is_none()
            {
                let _ = check_id;
                has_depth_check = true;
            }
        }
        if has_call && !has_depth_check {
            let check_id = next_check_id(&used_ids, &function_id, &entry_block);
            used_ids.insert(check_id.clone());
            let program_point = format!("{}.{}", function_id, entry_block);
            let behavior = if recursion_budget_present {
                "panic_record"
            } else {
                "trap"
            };
            let record = format!(
                "themis.runtime_check.v1;check_id={};check_kind=resource_quota;failure_behavior={};program_point={};mandatory=1",
                check_id, behavior, program_point
            );
            pending.push((
                check_id.clone(),
                RuntimeCheckInfoSeed {
                    check_id,
                    check_kind: "resource_quota".to_string(),
                    function: function_id.clone(),
                    block: entry_block,
                    instruction: None,
                    record,
                    inputs: Vec::new(),
                },
            ));
        }
    }

    pending.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Vec::with_capacity(pending.len());
    for (ordinal, (_check_id, seed)) in pending.into_iter().enumerate() {
        let record_symbol = runtime_check_symbol(&module_id, ordinal)?;
        let bytes = seed.record.as_bytes();
        out.push(RuntimeCheckInfo {
            check_id: seed.check_id,
            check_kind: seed.check_kind,
            function: seed.function,
            block: seed.block,
            instruction: seed.instruction,
            record_len: bytes.len() as i64,
            record_sha256: themis_tir::sha256_hex(bytes),
            record_symbol,
            record: seed.record,
            inputs: seed.inputs,
        });
    }
    Ok(out)
}

struct RuntimeCheckInfoSeed {
    check_id: String,
    check_kind: String,
    function: String,
    block: String,
    instruction: Option<String>,
    record: String,
    inputs: Vec<(String, String)>,
}

fn next_check_id(used: &std::collections::BTreeSet<String>, function: &str, block: &str) -> String {
    let mut ordinal = 0u64;
    loop {
        let candidate = format!("rc.{}.{}.{}", function, block, ordinal);
        if !used.contains(&candidate) {
            return candidate;
        }
        ordinal += 1;
    }
}

fn find_instruction<'a>(
    module: &'a Value,
    function_id: &str,
    block_id: &str,
    instruction_id: &str,
) -> Option<&'a Value> {
    let functions = module.get("functions").and_then(Value::as_array)?;
    for function in functions {
        if function.get("id").and_then(Value::as_str) != Some(function_id) {
            continue;
        }
        let regions = function.get("regions").and_then(Value::as_array)?;
        for region in regions {
            let blocks = region.get("blocks").and_then(Value::as_array)?;
            for block in blocks {
                if block.get("id").and_then(Value::as_str) != Some(block_id) {
                    continue;
                }
                let instructions = block.get("instructions").and_then(Value::as_array)?;
                for instruction in instructions {
                    if instruction.get("id").and_then(Value::as_str) == Some(instruction_id) {
                        return Some(instruction);
                    }
                }
            }
        }
    }
    None
}

fn is_i64_arith_binop(instruction: &Value) -> bool {
    let kind = instruction.get("kind").and_then(Value::as_str);
    let op = instruction.get("op").and_then(Value::as_str);
    let ty = instruction
        .get("type")
        .and_then(|ty| ty.get("kind"))
        .and_then(Value::as_str);
    kind == Some("binop") && matches!(op, Some("add" | "sub" | "mul")) && ty == Some("i64")
}

fn entry_grants_out(module: &Value) -> Result<Vec<Value>, LowerError> {
    let declarations = req_array(module, "declarations")?;
    let mut capabilities: Vec<(String, String, Option<String>)> = Vec::new();
    let mut grants: Vec<(String, String, bool)> = Vec::new();
    for decl in declarations {
        match decl.get("kind").and_then(Value::as_str) {
            Some("capability") => {
                let name = req_str(decl, "name")?.to_string();
                let symbol_id = req_str(decl, "symbol_id")?.to_string();
                let class = decl
                    .get("class")
                    .and_then(Value::as_str)
                    .map(|class| class.to_string());
                capabilities.push((name, symbol_id, class));
            }
            Some("grant") => {
                let capability = req_str(decl, "capability")?.to_string();
                let boundary = req_str(decl, "boundary")?.to_string();
                let audit = decl.get("audit").and_then(Value::as_bool).unwrap_or(false);
                grants.push((capability, boundary, audit));
            }
            _ => {}
        }
    }
    let exports = req_array(req(module, "export_table")?, "exports")?;
    let mut entries: Vec<((String, String), Value)> = Vec::new();
    for export in exports {
        if export.get("kind").and_then(Value::as_str) != Some("capability") {
            continue;
        }
        let capability_symbol_id = req_str(export, "symbol_id")?.to_string();
        let export_name = req_str(export, "export_name")?;
        let declaration = capabilities
            .iter()
            .find(|(_, symbol_id, _)| symbol_id == &capability_symbol_id)
            .or_else(|| capabilities.iter().find(|(name, _, _)| name == export_name));
        let Some((capability_name, _, class)) = declaration else {
            continue;
        };
        // TIR omitted class is the default attenuable generic class; the
        // entry_grants schema requires a class identifier string.
        let class = class.clone().unwrap_or_else(|| "generic".to_string());
        for (grant_capability, boundary, audit) in &grants {
            if grant_capability == capability_name || grant_capability == export_name {
                let mut map = BTreeMap::new();
                map.insert(
                    "capability_symbol_id".to_string(),
                    Value::String(capability_symbol_id.clone()),
                );
                map.insert("boundary".to_string(), Value::String(boundary.clone()));
                map.insert("class".to_string(), Value::String(class.clone()));
                map.insert("audit".to_string(), Value::Bool(*audit));
                entries.push((
                    (capability_symbol_id.clone(), boundary.clone()),
                    Value::Object(map),
                ));
            }
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries.into_iter().map(|(_, value)| value).collect())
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
        if kind == "fn" {
            if let Some(signature) = caller_visible_signature(module, export)? {
                map.insert("signature".to_string(), signature);
            }
        }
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
        let slot_symbol = dispatch_slot_symbol(module_id, &export_name)?;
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
    // Populated for any object (program or library) that declares an exported
    // capability grant (ABI 0.3.0 section 3.5 / 7.1, Q9); empty only when none.
    record.insert(
        "entry_grants".to_string(),
        Value::Array(entry_grants_out(module)?),
    );
    record.insert("runtime_checks".to_string(), Value::Array(runtime_out));
    record.insert(
        "span_table_sha256".to_string(),
        Value::String(span_table_sha256.to_string()),
    );
    record.insert(
        "provenance_symbol".to_string(),
        Value::String(provenance_symbol(module_id)?),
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

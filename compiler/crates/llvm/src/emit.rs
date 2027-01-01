use std::collections::{BTreeMap, BTreeSet};

use themis_tir::Value;

use crate::abi::{self, layout_in, payload_size_in, tuple_offsets_for, Layout};
use crate::host_bindings::{HostBinding, HostType};
use crate::metadata::{self, RuntimeCheckInfo};
use crate::{
    req, req_array, req_str, round_up, LowerError, Lowered, Options, ABI_PROFILE_VERSION,
    DATA_LAYOUT, PASS_VERSION, TARGET_TRIPLE, TIR_SCHEMA_VERSION,
};

const TEXT_EQ_HELPER: &str = "define internal i8 @themis_text_eq(ptr %a.ptr, i64 %a.len, ptr %b.ptr, i64 %b.len) #0 {\nentry:\n  %len.eq = icmp eq i64 %a.len, %b.len\n  br i1 %len.eq, label %cmp, label %ne\ncmp:\n  %i = phi i64 [ 0, %entry ], [ %i.next, %cont ]\n  %done = icmp eq i64 %i, %a.len\n  br i1 %done, label %eq, label %loop\nloop:\n  %ap = getelementptr i8, ptr %a.ptr, i64 %i\n  %bp = getelementptr i8, ptr %b.ptr, i64 %i\n  %ab = load i8, ptr %ap, align 1\n  %bb = load i8, ptr %bp, align 1\n  %same = icmp eq i8 %ab, %bb\n  br i1 %same, label %cont, label %ne\ncont:\n  %i.next = add i64 %i, 1\n  br label %cmp\neq:\n  ret i8 1\nne:\n  ret i8 0\n}\n";

// Byte copy helper for text_slice/bytes_slice/text_concat/bytes_concat: copies
// `len` bytes from `src` to `dst`; a non-positive length copies nothing.
const BYTES_COPY_HELPER: &str = "define internal void @themis_bytes_copy(ptr %dst, ptr %src, i64 %len) #0 {\nentry:\n  %empty = icmp sle i64 %len, 0\n  br i1 %empty, label %done, label %loop\nloop:\n  %i = phi i64 [ 0, %entry ], [ %i.next, %cont ]\n  %sp = getelementptr i8, ptr %src, i64 %i\n  %dp = getelementptr i8, ptr %dst, i64 %i\n  %b = load i8, ptr %sp, align 1\n  store i8 %b, ptr %dp, align 1\n  %i.next = add i64 %i, 1\n  %more = icmp slt i64 %i.next, %len\n  br i1 %more, label %cont, label %done\ncont:\n  br label %loop\ndone:\n  ret void\n}\n";

fn fail(code: &str, message: impl Into<String>) -> LowerError {
    LowerError::new(code, message)
}

fn unsupported(message: impl Into<String>) -> LowerError {
    LowerError::new("LLVM-E-UNSUPPORTED", message)
}

fn is_grant_argument(arg: &Value) -> bool {
    arg.get("modifier").and_then(Value::as_str) == Some("grant")
}

/// Direct successor block ids of one TIR terminator, in deterministic order.
fn terminator_targets(term: &Value) -> Vec<String> {
    let mut out = Vec::new();
    match term.get("kind").and_then(Value::as_str).unwrap_or("") {
        "br" => {
            if let Some(target) = term.get("target").and_then(Value::as_str) {
                out.push(target.to_string());
            }
        }
        "cond_br" => {
            for edge in ["then", "else"] {
                if let Some(target) = term
                    .get(edge)
                    .and_then(|value| value.get("target"))
                    .and_then(Value::as_str)
                {
                    out.push(target.to_string());
                }
            }
        }
        "switch" => {
            if let Some(arms) = term.get("arms").and_then(Value::as_array) {
                for arm in arms {
                    if let Some(target) = arm.get("target").and_then(Value::as_str) {
                        out.push(target.to_string());
                    }
                }
            }
            if let Some(default) = term.get("default") {
                if !matches!(default, Value::Null) {
                    if let Some(target) = default.get("target").and_then(Value::as_str) {
                        out.push(target.to_string());
                    }
                }
            }
        }
        _ => {}
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Repr {
    Unit,
    Val(String),
    Slot(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReprKind {
    None,
    Scalar,
    Aggregate,
}

/// ABI parameter form for the Apple ARM64 profile (§1.3 rules 4 and 5).
/// `Native` keeps the raw LLVM type (scalars, HFAs, small integer-only composites).
/// `IntPair` is the two-x-register form `[2 x i64]` for a non-HFA composite of
/// 9..16 bytes whose raw struct would otherwise be split into x/d registers.
/// `ByAddress` is a `ptr` to a caller-owned copy for a non-HFA composite >16 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ParamAbi {
    Native(String),
    IntPair,
    ByAddress,
}

/// ABI result form for the Apple ARM64 profile (§1.4): a non-HFA composite
/// larger than 16 bytes is returned through the `x8` sret buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RetAbi {
    Native(String),
    Sret(String),
}

#[derive(Debug, Clone)]
struct Incoming {
    block_decl_idx: usize,
    local_edge_idx: usize,
    pred_label: String,
    values: Vec<Option<String>>,
}

#[derive(Debug, Clone)]
struct BlockInfo {
    id: String,
    params: Vec<Value>,
    instructions: Vec<Value>,
    terminator: Value,
    decl_idx: usize,
}

#[derive(Debug, Clone)]
struct RegionInfo {
    kind: String,
    name: Option<String>,
}

pub(crate) fn escape_llvm_bytes(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &byte in bytes {
        match byte {
            b'"' => out.push_str("\\22"),
            b'\\' => out.push_str("\\5C"),
            0x20..=0x7E => out.push(byte as char),
            _ => out.push_str(&format!("\\{:02X}", byte)),
        }
    }
    out
}

fn symbol_is_plain(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'$' | b'-'))
}

pub(crate) fn llvm_symbol_ref(name: &str) -> String {
    if symbol_is_plain(name) {
        format!("@{}", name)
    } else {
        format!("@\"{}\"", escape_llvm_bytes(name.as_bytes()))
    }
}

/// Render the provenance global exactly as it appears in the emitted IR. The
/// build driver uses the same helper to patch a placeholder provenance record
/// into its final digest without lowering the module a second time.
pub(crate) fn provenance_global_line(
    module_id: &str,
    provenance: &str,
) -> Result<String, LowerError> {
    let bytes = provenance.as_bytes();
    Ok(format!(
        "{} = private unnamed_addr constant [{} x i8] c\"{}\", align 1\n",
        llvm_symbol_ref(&metadata::provenance_symbol(module_id)?),
        bytes.len(),
        escape_llvm_bytes(bytes)
    ))
}

fn decode_hex(text: &str) -> Result<Vec<u8>, LowerError> {
    let bytes = text.as_bytes();
    if bytes.len() % 2 != 0 {
        return Err(fail("LLVM-E-INPUT", "hex literal has odd length"));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        let hi = decode_nibble(pair[0])?;
        let lo = decode_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn decode_nibble(byte: u8) -> Result<u8, LowerError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(fail("LLVM-E-INPUT", "invalid hex digit")),
    }
}

fn parse_float_bits(value: &Value) -> Result<u64, LowerError> {
    let text = value
        .as_str()
        .ok_or_else(|| fail("LLVM-E-ABI", "f64 literal must be a decimal string"))?;
    let number = text
        .parse::<f64>()
        .map_err(|_| fail("LLVM-E-ABI", format!("invalid f64 literal {}", text)))?;
    Ok(number.to_bits())
}

fn float_hex(bits: u64) -> String {
    format!("0x{:016X}", bits)
}

fn import_fn_contract<'a>(
    module: &'a Value,
    module_id: &str,
    export_name: &str,
) -> Result<&'a Value, LowerError> {
    let Some(imports) = module.get("imports").and_then(Value::as_array) else {
        return Err(fail(
            "LLVM-E-ABI",
            format!(
                "dispatch_external to {}.{} has no module.imports table",
                module_id, export_name
            ),
        ));
    };
    for import in imports {
        if import.get("module_id").and_then(Value::as_str) != Some(module_id) {
            continue;
        }
        let Some(exports) = import.get("exports").and_then(Value::as_array) else {
            continue;
        };
        for export in exports {
            if export.get("kind").and_then(Value::as_str) == Some("fn")
                && export.get("export_name").and_then(Value::as_str) == Some(export_name)
            {
                return Ok(export);
            }
        }
    }
    Err(fail(
        "LLVM-E-ABI",
        format!(
            "unresolved imported fn export {}.{} in module.imports contract",
            module_id, export_name
        ),
    ))
}

fn llvm_type_in(ty: &Value, module: Option<&Value>) -> Result<String, LowerError> {
    let kind = req_str(ty, "kind")?;
    match kind {
        "i64" => Ok("i64".to_string()),
        "bool" => Ok("i8".to_string()),
        "unit" => Ok("{}".to_string()),
        "f64" => Ok("double".to_string()),
        "allocator" | "region" | "arena" | "capability" => Ok("i64".to_string()),
        "borrow" | "fn" => Ok("ptr".to_string()),
        "text" | "bytes" | "slice" => Ok("{ ptr, i64 }".to_string()),
        "linear" => llvm_type_in(req(ty, "element")?, module),
        "atomic" => {
            abi::check_atomic_element(ty)?;
            let element_kind = req_str(req(ty, "element")?, "kind")?;
            match element_kind {
                "bool" => Ok("i8".to_string()),
                _ => Ok("i64".to_string()),
            }
        }
        "record" => {
            let fields = req_array(ty, "fields")?;
            let mut parts = Vec::with_capacity(fields.len());
            for field in fields {
                parts.push(llvm_type_in(req(field, "type")?, module)?);
            }
            if parts.is_empty() {
                Ok("{}".to_string())
            } else {
                Ok(format!("{{ {} }}", parts.join(", ")))
            }
        }
        "tuple" => {
            let elements = req_array(ty, "elements")?;
            let mut parts = Vec::with_capacity(elements.len());
            for element in elements {
                parts.push(llvm_type_in(element, module)?);
            }
            if parts.is_empty() {
                Ok("{}".to_string())
            } else {
                Ok(format!("{{ {} }}", parts.join(", ")))
            }
        }
        "array" => {
            let size = req(ty, "size")?
                .as_i64()
                .filter(|n| *n >= 0)
                .ok_or_else(|| fail("LLVM-E-ABI", "array size must be non-negative"))?;
            let element = llvm_type_in(req(ty, "element")?, module)?;
            Ok(format!("[{} x {}]", size, element))
        }
        "enum" | "result" | "option" => {
            let payload = payload_size_in(ty, module)?;
            let padded = round_up(payload, 8);
            if padded == 0 {
                Ok("{ i64 }".to_string())
            } else {
                Ok(format!("{{ i64, [{} x i8] }}", padded))
            }
        }
        "param" => Err(unsupported("param type unsupported")),
        _ => Err(fail("LLVM-E-ABI", format!("unknown type kind {}", kind))),
    }
}

fn type_contains_param(ty: &Value) -> bool {
    let Some(kind) = ty.get("kind").and_then(Value::as_str) else {
        return false;
    };
    if kind == "param" {
        return true;
    }
    match kind {
        "linear" | "atomic" | "slice" | "array" | "option" => {
            ty.get("element").map(type_contains_param).unwrap_or(false)
        }
        "result" => {
            ty.get("ok").map(type_contains_param).unwrap_or(false)
                || ty.get("error").map(type_contains_param).unwrap_or(false)
        }
        "record" | "tuple" | "enum" => {
            let fields = ty
                .get("fields")
                .and_then(Value::as_array)
                .cloned()
                .or_else(|| ty.get("elements").and_then(Value::as_array).cloned())
                .or_else(|| ty.get("args").and_then(Value::as_array).cloned())
                .unwrap_or_default();
            fields.iter().any(|item| {
                if let Some(inner) = item.get("type") {
                    type_contains_param(inner)
                } else {
                    type_contains_param(item)
                }
            })
        }
        "borrow" => ty.get("target").map(type_contains_param).unwrap_or(false),
        "fn" => {
            let params = ty
                .get("params")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            params.iter().any(type_contains_param)
                || ty.get("result").map(type_contains_param).unwrap_or(false)
        }
        _ => false,
    }
}

fn signature_contains_param(signature: &Value) -> bool {
    let params = signature
        .get("params")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    params.iter().any(type_contains_param)
        || signature
            .get("result")
            .map(type_contains_param)
            .unwrap_or(false)
}

struct Emitter<'a> {
    module: &'a Value,
    module_id: String,
    host_bindings: &'a [HostBinding],
    bound_decls: BTreeMap<String, (String, Vec<String>)>,
    fn_symbols: BTreeMap<String, String>,
    runtime_by_check: BTreeMap<String, RuntimeCheckInfo>,
    overflow_checks: BTreeMap<(String, String, String), RuntimeCheckInfo>,
    depth_checks: BTreeMap<String, RuntimeCheckInfo>,
    capability_checks: BTreeMap<(String, String, String), Vec<RuntimeCheckInfo>>,
    alloc_used: bool,
    free_used: bool,
    arena_used: bool,
    cap_check_used: bool,
    capability_grant_used: bool,
    capability_derive_used: bool,
    capability_revoke_used: bool,
    string_globals: Vec<String>,
    string_counter: usize,
    const_global_lines: Vec<String>,
    const_emitted: BTreeMap<String, String>,
    dispatch_global_lines: Vec<String>,
    /// External dispatch slots referenced by `dispatch_external` in this
    /// module; declared as external globals and resolved at link time.
    external_slot_symbols: BTreeSet<String>,
    runtime_global_lines: Vec<String>,
    meta_global_line: String,
    functions_lines: Vec<String>,
    text_eq_used: bool,
    bytes_copy_used: bool,
    depth_budget: Option<i64>,
    panic_used: bool,
    sadd_used: bool,
    ssub_used: bool,
    smul_used: bool,
    depth_used: bool,
    trap_counter: usize,
    debug: Option<crate::debug::DebugInfo>,
    // Current function lowering state.
    current_fn_id: String,
    current_result_ty: Value,
    current_sret: Option<String>,
    blocks: Vec<BlockInfo>,
    block_index: BTreeMap<String, usize>,
    entry_block: String,
    value_types: BTreeMap<String, Value>,
    reprs: BTreeMap<String, Repr>,
    temp_counter: usize,
    edge_counter: usize,
    incoming_edges: BTreeMap<String, Vec<Incoming>>,
    block_bodies: BTreeMap<String, String>,
    // Current function region/allocator model (ABI 3.4 G1 call sites).
    allocator_args: BTreeMap<String, String>,
    regions_info: BTreeMap<String, RegionInfo>,
    block_region: BTreeMap<String, String>,
    region_entry_blocks: std::collections::BTreeSet<String>,
    region_handle_slots: BTreeMap<String, String>,
}

impl<'a> Emitter<'a> {
    fn layout(&self, ty: &Value) -> Result<Layout, LowerError> {
        layout_in(ty, Some(self.module))
    }

    fn llty(&self, ty: &Value) -> Result<String, LowerError> {
        llvm_type_in(ty, Some(self.module))
    }

    /// Apple ARM64 parameter coercion (THEMIS-ABI-ARM64 §1.3 rules 4 and 5).
    fn param_abi(&self, ty: &Value) -> Result<ParamAbi, LowerError> {
        let l = self.layout(ty)?;
        if l.size == 0 {
            return Ok(ParamAbi::Native(String::new()));
        }
        let llty = self.llty(ty)?;
        match abi::classify_in_module(ty, self.module)? {
            abi::AbiClass::CompositeByAddress => Ok(ParamAbi::ByAddress),
            abi::AbiClass::CompositeRegs => {
                // A non-HFA 16-byte composite with a double leaf is classified by
                // LLVM as x0/d0; the profile requires two x registers (ABI-09).
                if l.size == 16 && llty.contains("double") {
                    Ok(ParamAbi::IntPair)
                } else {
                    Ok(ParamAbi::Native(llty))
                }
            }
            _ => Ok(ParamAbi::Native(llty)),
        }
    }

    /// Apple ARM64 result coercion (THEMIS-ABI-ARM64 §1.4, ABI-12).
    fn ret_abi(&self, ty: &Value) -> Result<RetAbi, LowerError> {
        let llty = self.llty(ty)?;
        if abi::classify_in_module(ty, self.module)? == abi::AbiClass::CompositeByAddress {
            Ok(RetAbi::Sret(llty))
        } else {
            Ok(RetAbi::Native(llty))
        }
    }

    fn value_type(&self, id: &str) -> Result<Value, LowerError> {
        self.value_types
            .get(id)
            .cloned()
            .ok_or_else(|| fail("LLVM-E-VALIDATION", format!("undefined value {}", id)))
    }

    fn regex_kind(&self, ty: &Value) -> Result<ReprKind, LowerError> {
        let l = self.layout(ty)?;
        if l.size == 0 {
            return Ok(ReprKind::None);
        }
        let kind = req_str(ty, "kind")?;
        match kind {
            "i64" | "bool" | "f64" | "allocator" | "region" | "arena" | "capability" | "borrow"
            | "fn" => Ok(ReprKind::Scalar),
            "linear" => self.regex_kind(req(ty, "element")?),
            "atomic" => {
                abi::check_atomic_element(ty)?;
                Ok(ReprKind::Aggregate)
            }
            _ => Ok(ReprKind::Aggregate),
        }
    }

    fn fresh_temp(&mut self) -> String {
        let name = format!("%t{}", self.temp_counter);
        self.temp_counter += 1;
        name
    }

    fn insert_repr(&mut self, id: &str, repr: Repr) {
        self.reprs.insert(id.to_string(), repr);
    }

    fn get_repr(&self, id: &str) -> Result<Repr, LowerError> {
        self.reprs.get(id).cloned().ok_or_else(|| {
            fail(
                "LLVM-E-VALIDATION",
                format!("value {} used before definition", id),
            )
        })
    }

    fn create_string_global(&mut self, bytes: &[u8]) -> String {
        let index = self.string_counter;
        self.string_counter += 1;
        let symbol = format!("themis_str_{}", index);
        self.string_globals.push(format!(
            "{} = private unnamed_addr constant [{} x i8] c\"{}\", align 1\n",
            llvm_symbol_ref(&symbol),
            bytes.len(),
            escape_llvm_bytes(bytes)
        ));
        llvm_symbol_ref(&symbol)
    }

    fn ensure_const_global(&mut self, decl: &Value) -> Result<String, LowerError> {
        let symbol_id = req_str(decl, "symbol_id")?.to_string();
        if let Some(existing) = self.const_emitted.get(&symbol_id) {
            return Ok(existing.clone());
        }
        let (raw_symbol, exported) = metadata::const_global(self.module, decl)?;
        let ty = req(decl, "type")?.clone();
        let llty = self.llty(&ty)?;
        let init = self.const_initializer(decl, &ty)?;
        let name = llvm_symbol_ref(&raw_symbol);
        let line = if exported {
            format!("{} = constant {} {}\n", name, llty, init)
        } else {
            format!(
                "{} = private unnamed_addr constant {} {}\n",
                name, llty, init
            )
        };
        self.const_global_lines.push(line);
        self.const_emitted.insert(symbol_id, raw_symbol.clone());
        Ok(raw_symbol)
    }

    fn const_initializer(&mut self, decl: &Value, ty: &Value) -> Result<String, LowerError> {
        let value = req(decl, "value")?;
        let kind = req_str(ty, "kind")?;
        match kind {
            "i64" => Ok(value
                .as_i64()
                .ok_or_else(|| fail("LLVM-E-ABI", "invalid i64 const"))?
                .to_string()),
            "bool" => Ok(if value
                .as_bool()
                .ok_or_else(|| fail("LLVM-E-ABI", "invalid bool const"))?
            {
                "1"
            } else {
                "0"
            }
            .to_string()),
            "f64" => Ok(float_hex(parse_float_bits(value)?)),
            "text" | "bytes" => {
                let bytes = if kind == "text" {
                    value
                        .as_str()
                        .ok_or_else(|| fail("LLVM-E-ABI", "invalid text const"))?
                        .as_bytes()
                        .to_vec()
                } else {
                    let text = value
                        .as_str()
                        .ok_or_else(|| fail("LLVM-E-ABI", "invalid bytes const"))?;
                    decode_hex(text)?
                };
                if bytes.is_empty() {
                    Ok("{ ptr null, i64 0 }".to_string())
                } else {
                    let ptr = self.create_string_global(&bytes);
                    Ok(format!("{{ ptr {}, i64 {} }}", ptr, bytes.len()))
                }
            }
            "unit" => Ok("zeroinitializer".to_string()),
            _ => Err(unsupported(format!("unsupported const type {}", kind))),
        }
    }

    fn operand_val(&mut self, id: &str, buf: &mut String) -> Result<String, LowerError> {
        let repr = self.get_repr(id)?;
        match repr {
            Repr::Val(value) => Ok(value),
            Repr::Slot(ptr) => {
                let ty = self.value_type(id)?;
                let llty = self.llty(&ty)?;
                let l = self.layout(&ty)?;
                let tmp = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = load {}, ptr {}, align {}\n",
                    tmp, llty, ptr, l.align
                ));
                Ok(tmp)
            }
            Repr::Unit => Err(unsupported("use of zero-sized value")),
        }
    }

    fn scalar_operand(&self, id: &str) -> Result<String, LowerError> {
        match self.get_repr(id)? {
            Repr::Val(value) => Ok(value),
            _ => Err(unsupported(format!("operand {} is not a scalar value", id))),
        }
    }

    fn place_ptr(&mut self, id: &str, buf: &mut String) -> Result<String, LowerError> {
        let repr = self.get_repr(id)?;
        match repr {
            Repr::Slot(ptr) => Ok(ptr),
            Repr::Val(operand) => {
                let ty = self.value_type(id)?;
                let l = self.layout(&ty)?;
                if l.size == 0 {
                    return Err(unsupported("borrow/place of zero-sized value"));
                }
                let llty = self.llty(&ty)?;
                let tmp = self.fresh_temp();
                buf.push_str(&format!("  {} = alloca {}, align {}\n", tmp, llty, l.align));
                buf.push_str(&format!(
                    "  store {} {}, ptr {}, align {}\n",
                    llty, operand, tmp, l.align
                ));
                Ok(tmp)
            }
            Repr::Unit => Err(unsupported("borrow/place of zero-sized value")),
        }
    }

    fn store_at_offset(
        &mut self,
        slot: &str,
        offset: u64,
        ty: &Value,
        operand: &str,
        align: u64,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let llty = self.llty(ty)?;
        let ptr = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 {}\n",
            ptr, slot, offset
        ));
        buf.push_str(&format!(
            "  store {} {}, ptr {}, align {}\n",
            llty, operand, ptr, align
        ));
        Ok(())
    }

    fn load_text_parts(
        &mut self,
        slot: &str,
        buf: &mut String,
    ) -> Result<(String, String), LowerError> {
        let p0 = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 0\n",
            p0, slot
        ));
        let ptr = self.fresh_temp();
        buf.push_str(&format!("  {} = load ptr, ptr {}, align 8\n", ptr, p0));
        let p1 = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 8\n",
            p1, slot
        ));
        let len = self.fresh_temp();
        buf.push_str(&format!("  {} = load i64, ptr {}, align 8\n", len, p1));
        Ok((ptr, len))
    }

    fn lower_function(&mut self, function: &Value) -> Result<String, LowerError> {
        let fn_id = req_str(function, "id")?.to_string();
        let symbol_id = req_str(function, "symbol_id")?.to_string();
        let visibility = req_str(function, "visibility")?.to_string();
        let symbol = self
            .fn_symbols
            .get(&fn_id)
            .cloned()
            .ok_or_else(|| fail("LLVM-E-ABI", format!("no symbol for function {}", fn_id)))?;
        let is_internal = visibility == "private"
            && metadata::first_fn_export_by_symbol(self.module, &symbol_id)?.is_none();
        let signature = req(function, "signature")?;
        let result_ty = req(signature, "result")?.clone();
        self.current_fn_id = fn_id.clone();
        self.current_result_ty = result_ty.clone();
        self.current_sret = None;
        self.temp_counter = 0;
        self.edge_counter = 0;
        self.value_types.clear();
        self.reprs.clear();
        self.incoming_edges.clear();
        self.block_bodies.clear();
        self.blocks.clear();
        self.block_index.clear();
        self.allocator_args.clear();
        self.regions_info.clear();
        self.block_region.clear();
        self.region_entry_blocks.clear();
        self.region_handle_slots.clear();

        let arguments = req_array(function, "arguments")?;
        let mut param_list: Vec<String> = Vec::new();
        for arg in arguments {
            if is_grant_argument(arg) {
                continue;
            }
            let arg_id = req_str(arg, "id")?.to_string();
            let arg_ty = req(arg, "type")?.clone();
            if req_str(&arg_ty, "kind")? == "allocator" {
                self.allocator_args
                    .insert(req_str(arg, "name")?.to_string(), arg_id.clone());
            }
            self.value_types.insert(arg_id.clone(), arg_ty.clone());
            let l = self.layout(&arg_ty)?;
            if l.size == 0 {
                self.reprs.insert(arg_id, Repr::Unit);
                continue;
            }
            match self.param_abi(&arg_ty)? {
                ParamAbi::ByAddress => {
                    // ABI-07: the caller passes the address of a copy; the callee
                    // reads its fields through that incoming pointer.
                    param_list.push(format!("ptr %{}.slot", arg_id));
                    self.reprs
                        .insert(arg_id.clone(), Repr::Slot(format!("%{}.slot", arg_id)));
                }
                ParamAbi::IntPair => {
                    // ABI-09: non-HFA 9..16-byte composites arrive in x0/x1.
                    param_list.push(format!("[2 x i64] %{}", arg_id));
                    self.reprs
                        .insert(arg_id.clone(), Repr::Slot(format!("%{}.slot", arg_id)));
                }
                ParamAbi::Native(llty) => {
                    param_list.push(format!("{} %{}", llty, arg_id));
                    match self.regex_kind(&arg_ty)? {
                        ReprKind::Scalar => {
                            self.reprs
                                .insert(arg_id.clone(), Repr::Val(format!("%{}", arg_id)));
                        }
                        ReprKind::Aggregate => {
                            self.reprs
                                .insert(arg_id.clone(), Repr::Slot(format!("%{}.slot", arg_id)));
                        }
                        ReprKind::None => {
                            self.reprs.insert(arg_id, Repr::Unit);
                        }
                    }
                }
            }
        }

        // ABI-12: a composite result larger than 16 bytes is returned through the
        // x8 sret buffer, so the function takes that buffer pointer first.
        let result_abi = self.ret_abi(&result_ty)?;
        if let RetAbi::Sret(llty) = &result_abi {
            let rl = self.layout(&result_ty)?;
            param_list.insert(
                0,
                format!("ptr sret({}) align {} %abi_sret", llty, rl.align),
            );
            self.current_sret = Some("%abi_sret".to_string());
        }

        let entry_block = req_str(function, "entry_block")?.to_string();
        self.entry_block = entry_block.clone();
        let regions = req_array(function, "regions")?;
        let mut decl_idx = 0usize;
        for region in regions {
            let region_id = req_str(region, "id")?.to_string();
            let region_kind = req_str(region, "kind")?.to_string();
            let region_name = region
                .get("name")
                .and_then(Value::as_str)
                .map(|name| name.to_string());
            let blocks = req_array(region, "blocks")?;
            if matches!(region_kind.as_str(), "region_alloc" | "arena") {
                self.region_handle_slots
                    .insert(region_id.clone(), format!("%region.{}.handle", region_id));
                if let Some(first) = blocks.first() {
                    if let Some(first_id) = first.get("id").and_then(Value::as_str) {
                        self.region_entry_blocks.insert(first_id.to_string());
                    }
                }
            }
            self.regions_info.insert(
                region_id.clone(),
                RegionInfo {
                    kind: region_kind,
                    name: region_name,
                },
            );
            for block in blocks {
                let block_id = req_str(block, "id")?.to_string();
                self.block_region
                    .insert(block_id.clone(), region_id.clone());
                let params = block
                    .get("params")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let instructions = req_array(block, "instructions")?.clone();
                let terminator = req(block, "terminator")?.clone();
                for param in &params {
                    let pid = req_str(param, "id")?.to_string();
                    let pty = req(param, "type")?.clone();
                    self.value_types.insert(pid.clone(), pty.clone());
                    let l = self.layout(&pty)?;
                    if l.size == 0 {
                        self.reprs.insert(pid, Repr::Unit);
                    } else {
                        match self.regex_kind(&pty)? {
                            ReprKind::Scalar => {
                                self.reprs
                                    .insert(pid.clone(), Repr::Val(format!("%{}", pid)));
                            }
                            ReprKind::Aggregate => {
                                self.reprs
                                    .insert(pid.clone(), Repr::Slot(format!("%{}.slot", pid)));
                            }
                            ReprKind::None => {
                                self.reprs.insert(pid, Repr::Unit);
                            }
                        }
                    }
                }
                for instr in &instructions {
                    let iid = req_str(instr, "id")?.to_string();
                    let ity = req(instr, "type")?.clone();
                    self.value_types.insert(iid, ity);
                }
                if self.block_index.contains_key(&block_id) {
                    return Err(fail("LLVM-E-VALIDATION", "duplicate block id"));
                }
                self.block_index.insert(block_id.clone(), self.blocks.len());
                self.blocks.push(BlockInfo {
                    id: block_id,
                    params,
                    instructions,
                    terminator,
                    decl_idx,
                });
                decl_idx += 1;
            }
        }
        if !self.block_index.contains_key(&entry_block) {
            return Err(fail(
                "LLVM-E-VALIDATION",
                format!("unresolved entry block {}", entry_block),
            ));
        }

        let mut entry_prelude = String::new();
        let region_slots: Vec<String> = self.region_handle_slots.values().cloned().collect();
        for slot in region_slots {
            entry_prelude.push_str(&format!("  {} = alloca i64, align 8\n", slot));
        }
        for arg in arguments {
            if is_grant_argument(arg) {
                continue;
            }
            let arg_id = req_str(arg, "id")?;
            let arg_ty = req(arg, "type")?.clone();
            let l = self.layout(&arg_ty)?;
            if l.size == 0 {
                continue;
            }
            match self.param_abi(&arg_ty)? {
                ParamAbi::ByAddress => continue,
                ParamAbi::IntPair => {
                    let llty = self.llty(&arg_ty)?;
                    entry_prelude.push_str(&format!(
                        "  %{}.slot = alloca {}, align {}\n",
                        arg_id, llty, l.align
                    ));
                    entry_prelude.push_str(&format!(
                        "  store [2 x i64] %{}, ptr %{}.slot, align {}\n",
                        arg_id, arg_id, l.align
                    ));
                }
                ParamAbi::Native(_) => {
                    if self.regex_kind(&arg_ty)? == ReprKind::Aggregate {
                        let llty = self.llty(&arg_ty)?;
                        entry_prelude.push_str(&format!(
                            "  %{}.slot = alloca {}, align {}\n",
                            arg_id, llty, l.align
                        ));
                        entry_prelude.push_str(&format!(
                            "  store {} %{}, ptr %{}.slot, align {}\n",
                            llty, arg_id, arg_id, l.align
                        ));
                    }
                }
            }
        }

        let order = self.block_order(&entry_block);
        for block_id in &order {
            let index = *self
                .block_index
                .get(block_id)
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "unresolved block"))?;
            let block = self.blocks[index].clone();
            let mut body = if block_id == &entry_block {
                entry_prelude.clone()
            } else {
                String::new()
            };
            if self.region_entry_blocks.contains(&block.id) {
                let region_id = self
                    .block_region
                    .get(&block.id)
                    .cloned()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "block has no region"))?;
                let region = self
                    .regions_info
                    .get(&region_id)
                    .cloned()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "unresolved region"))?;
                let scope = if region.kind == "arena" { 2 } else { 1 };
                let slot = self
                    .region_handle_slots
                    .get(&region_id)
                    .cloned()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "region has no handle slot"))?;
                let handle_tmp = self.fresh_temp();
                body.push_str(&format!(
                    "  {} = call i64 @themis_rt_arena_create(i64 {}, i64 0)\n",
                    handle_tmp, scope
                ));
                body.push_str(&format!(
                    "  store i64 {}, ptr {}, align 8\n",
                    handle_tmp, slot
                ));
                self.arena_used = true;
            }
            for instr in &block.instructions {
                let start = body.len();
                let instr_id = req_str(instr, "id")?.to_string();
                let caps = self
                    .capability_checks
                    .get(&(
                        self.current_fn_id.clone(),
                        block.id.clone(),
                        instr_id.clone(),
                    ))
                    .cloned()
                    .unwrap_or_default();
                for info in &caps {
                    self.emit_capability_check(info, &mut body)?;
                }
                self.lower_instruction(instr, &block.id, &mut body)?;
                if let Some(debug) = &self.debug {
                    let node = format!("{}.{}.{}", self.current_fn_id, block.id, instr_id);
                    if let Some(meta_id) = debug.location(&node) {
                        attach_debug(&mut body, start, meta_id);
                    }
                }
            }
            if let Some(region_id) = self.block_region.get(&block.id).cloned() {
                if self.region_handle_slots.contains_key(&region_id)
                    && self.region_exits(&block.terminator, &region_id)?
                {
                    let slot = self.region_handle_slots.get(&region_id).cloned().unwrap();
                    let handle_tmp = self.fresh_temp();
                    body.push_str(&format!(
                        "  {} = load i64, ptr {}, align 8\n",
                        handle_tmp, slot
                    ));
                    body.push_str(&format!(
                        "  call void @themis_rt_arena_destroy(i64 {})\n",
                        handle_tmp
                    ));
                    self.arena_used = true;
                }
            }
            {
                let start = body.len();
                self.lower_terminator(&block.id, block.decl_idx, &block.terminator, &mut body)?;
                if let Some(debug) = &self.debug {
                    let node = format!("{}.{}.term", self.current_fn_id, block.id);
                    if let Some(meta_id) = debug.location(&node) {
                        attach_debug(&mut body, start, meta_id);
                    }
                }
            }
            self.block_bodies.insert(block.id.clone(), body);
        }

        let mut out = String::new();
        let ret_type = if self.layout(&result_ty)?.size == 0 {
            "void".to_string()
        } else {
            match &result_abi {
                RetAbi::Sret(_) => "void".to_string(),
                RetAbi::Native(llty) => llty.clone(),
            }
        };
        let linkage = if is_internal { "internal " } else { "" };
        let subprogram = self
            .debug
            .as_ref()
            .and_then(|debug| debug.subprogram(&fn_id));
        if let Some(sub_id) = subprogram {
            out.push_str(&format!(
                "define {}{} {}({}) #0 !dbg !{} {{\n",
                linkage,
                ret_type,
                llvm_symbol_ref(&symbol),
                param_list.join(", "),
                sub_id
            ));
        } else {
            out.push_str(&format!(
                "define {}{} {}({}) #0 {{\n",
                linkage,
                ret_type,
                llvm_symbol_ref(&symbol),
                param_list.join(", ")
            ));
        }
        for block_id in &order {
            let index = *self.block_index.get(block_id).unwrap();
            let block = self.blocks[index].clone();
            let body = self.block_bodies.get(block_id).cloned().unwrap_or_default();
            let mut prelude = String::new();
            if !block.params.is_empty() {
                let mut incoming = self
                    .incoming_edges
                    .get(block_id)
                    .cloned()
                    .unwrap_or_default();
                if incoming.is_empty() {
                    return Err(unsupported(format!(
                        "block {} has parameters but no predecessor",
                        block_id
                    )));
                }
                incoming.sort_by_key(|edge| (edge.block_decl_idx, edge.local_edge_idx));
                for (param_index, param) in block.params.iter().enumerate() {
                    let pid = req_str(param, "id")?;
                    let pty = req(param, "type")?;
                    let l = self.layout(pty)?;
                    if l.size == 0 {
                        continue;
                    }
                    let llty = self.llty(pty)?;
                    let mut entries = Vec::new();
                    for edge in &incoming {
                        let value = edge
                            .values
                            .get(param_index)
                            .and_then(|v| v.as_ref().cloned())
                            .ok_or_else(|| {
                                fail(
                                    "LLVM-E-VALIDATION",
                                    format!(
                                        "missing incoming value for block {} parameter {}",
                                        block_id, pid
                                    ),
                                )
                            })?;
                        entries.push(format!("[ {}, %{} ]", value, edge.pred_label));
                    }
                    prelude.push_str(&format!(
                        "  %{} = phi {} {}\n",
                        pid,
                        llty,
                        entries.join(", ")
                    ));
                }
                for param in &block.params {
                    let pid = req_str(param, "id")?;
                    let pty = req(param, "type")?;
                    let l = self.layout(pty)?;
                    if l.size == 0 {
                        continue;
                    }
                    if self.regex_kind(pty)? == ReprKind::Aggregate {
                        let llty = self.llty(pty)?;
                        prelude.push_str(&format!(
                            "  %{}.slot = alloca {}, align {}\n",
                            pid, llty, l.align
                        ));
                        prelude.push_str(&format!(
                            "  store {} %{}, ptr %{}.slot, align {}\n",
                            llty, pid, pid, l.align
                        ));
                    }
                }
            }
            out.push_str(&format!("{}:\n", block_id));
            out.push_str(&prelude);
            out.push_str(&body);
        }
        out.push_str("}\n");
        Ok(out)
    }

    /// Whether the terminator leaves the enclosing region. Mixed successors
    /// (some inside, some outside) need per-edge cleanup blocks that are not
    /// emitted in this card; they are rejected deterministically.
    fn region_exits(&self, term: &Value, region_id: &str) -> Result<bool, LowerError> {
        let inside =
            |target: &str| self.block_region.get(target).map(String::as_str) == Some(region_id);
        match req_str(term, "kind")? {
            "return" | "unreachable" => Ok(true),
            "br" => {
                let target = req_str(term, "target")?;
                Ok(!inside(target))
            }
            "cond_br" => {
                let then_target = req_str(req(term, "then")?, "target")?;
                let else_target = req_str(req(term, "else")?, "target")?;
                let then_in = inside(then_target);
                let else_in = inside(else_target);
                if then_in != else_in {
                    return Err(unsupported(format!(
                        "mixed region-exit edges for region {} at {}.{}.term",
                        region_id, self.current_fn_id, "cond_br"
                    )));
                }
                Ok(!then_in)
            }
            "switch" => {
                let mut flags = Vec::new();
                for arm in req_array(term, "arms")? {
                    flags.push(inside(req_str(arm, "target")?));
                }
                if let Some(default_edge) = term.get("default") {
                    if !matches!(default_edge, Value::Null) {
                        flags.push(inside(req_str(default_edge, "target")?));
                    }
                }
                if flags.iter().any(|flag| *flag) && flags.iter().any(|flag| !*flag) {
                    return Err(unsupported(format!(
                        "mixed region-exit switch edges for region {}",
                        region_id
                    )));
                }
                Ok(flags.is_empty() || !flags.iter().any(|flag| *flag))
            }
            _ => Ok(false),
        }
    }

    /// Lowers a `capability_rights` runtime check (ABI section 3.4
    /// `_themis_rt_capability_check`). Mapping choice: the `inputs[]` entry with
    /// role `handle` is the capability handle; when an `operand` input has scalar
    /// type `i64` it supplies the rights mask, otherwise the mask is derived from
    /// the attached `capability_derive` rights list (`read`=1, `write`=2,
    /// `call`=4, `attenuate`=16) and defaults to 0 (liveness-only check).
    /// Reopening condition: TIR 0.0.7 has no typed rights field in the runtime
    /// check record, so a dedicated `rights` input role or field should replace
    /// this mapping when the schema adds one.
    fn emit_capability_check(
        &mut self,
        info: &RuntimeCheckInfo,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let mut handle_operand: Option<String> = None;
        let mut mask_operand: Option<String> = None;
        for (value, role) in &info.inputs {
            match role.as_str() {
                "handle" => {
                    if handle_operand.is_none() {
                        handle_operand = Some(self.scalar_operand(value)?);
                    }
                }
                "operand" => {
                    let is_i64 = self
                        .value_types
                        .get(value)
                        .and_then(|ty| ty.get("kind"))
                        .and_then(Value::as_str)
                        == Some("i64");
                    if is_i64 && mask_operand.is_none() {
                        mask_operand = Some(self.scalar_operand(value)?);
                    }
                }
                _ => {}
            }
        }
        let handle = handle_operand.ok_or_else(|| {
            fail(
                "LLVM-E-VALIDATION",
                format!(
                    "runtime check {}: capability_rights requires an inputs[] entry with role handle",
                    info.check_id
                ),
            )
        })?;
        let mask = match mask_operand {
            Some(mask) => mask,
            None => {
                let mut bits = 0i64;
                if let Some(instr_id) = &info.instruction {
                    if let Some(instr) = self
                        .blocks
                        .iter()
                        .find(|block| block.id == info.block)
                        .and_then(|block| {
                            block.instructions.iter().find(|i| {
                                i.get("id").and_then(Value::as_str) == Some(instr_id.as_str())
                            })
                        })
                    {
                        if instr.get("kind").and_then(Value::as_str) == Some("capability_derive") {
                            if let Some(rights) = instr.get("rights").and_then(Value::as_array) {
                                for right in rights {
                                    match right.as_str() {
                                        Some("read") => bits |= 1,
                                        Some("write") => bits |= 2,
                                        Some("call") => bits |= 4,
                                        Some("attenuate") => bits |= 16,
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                }
                bits.to_string()
            }
        };
        let ok = self.fresh_temp();
        let bad = self.fresh_temp();
        let k = self.trap_counter;
        self.trap_counter += 1;
        buf.push_str(&format!(
            "  {} = call i32 @themis_rt_capability_check(i64 {}, i64 {})\n",
            ok, handle, mask
        ));
        buf.push_str(&format!("  {} = icmp eq i32 {}, 0\n", bad, ok));
        buf.push_str(&format!(
            "  br i1 {}, label %cap.trap.{}, label %cap.ok.{}\n",
            bad, k, k
        ));
        buf.push_str(&format!("cap.trap.{}:\n", k));
        buf.push_str(&format!(
            "  call void @themis_rt_panic(i64 ptrtoint (ptr {} to i64), i64 {})\n",
            llvm_symbol_ref(&info.record_symbol),
            info.record_len
        ));
        buf.push_str("  unreachable\n");
        buf.push_str(&format!("cap.ok.{}:\n", k));
        self.cap_check_used = true;
        self.panic_used = true;
        Ok(())
    }

    /// Lowers the TIR `alloc` instruction to ABI section 3.4
    /// `_themis_rt_alloc`/`_themis_rt_free` call sites. Mapping choice: the
    /// `allocator` identifier resolves to the enclosing region handle when it
    /// equals a `region_alloc`/`arena` region name, else to a function argument
    /// of allocator type with that name, else to handle 0 (the runtime crate's
    /// default heap allocator). The block is zero-initialised, copied into the
    /// by-value TIR representation and released immediately with
    /// `_themis_rt_free`; TIR 0.0.7 has no release instruction and `alloc`
    /// yields a value of the allocated type. Reopening condition: when TIR
    /// gains a release surface or observable heap lifetime, move the free to
    /// region/generation exit.
    fn lower_alloc(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let ty = req(instr, "type")?.clone();
        let allocator_ident = req_str(instr, "allocator")?.to_string();
        let region_name = instr
            .get("region")
            .and_then(Value::as_str)
            .map(|name| name.to_string());
        let allocator = if let Some(region_id) = self.regions_info.iter().find_map(|(rid, info)| {
            if info.name.as_deref() == Some(allocator_ident.as_str())
                && matches!(info.kind.as_str(), "region_alloc" | "arena")
            {
                Some(rid.clone())
            } else {
                None
            }
        }) {
            if let Some(slot) = self.region_handle_slots.get(&region_id).cloned() {
                let tmp = self.fresh_temp();
                buf.push_str(&format!("  {} = load i64, ptr {}, align 8\n", tmp, slot));
                tmp
            } else {
                "0".to_string()
            }
        } else if let Some(arg_id) = self.allocator_args.get(&allocator_ident).cloned() {
            self.scalar_operand(&arg_id)?
        } else {
            "0".to_string()
        };
        let l = self.layout(&ty)?;
        let size = if l.size == 0 { 1 } else { l.size };
        let align = if l.align == 0 || l.align > 8 {
            8
        } else {
            l.align
        };
        let ptr = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = call i64 @themis_rt_alloc(i64 {}, i64 {}, i64 {})\n",
            ptr, allocator, size, align
        ));
        self.alloc_used = true;
        let ptr_mem = self.fresh_temp();
        buf.push_str(&format!("  {} = inttoptr i64 {} to ptr\n", ptr_mem, ptr));
        let llty = self.llty(&ty)?;
        match self.regex_kind(&ty)? {
            ReprKind::None => {
                self.insert_repr(id, Repr::Unit);
            }
            ReprKind::Scalar => {
                buf.push_str(&format!(
                    "  store {} zeroinitializer, ptr {}, align {}\n",
                    llty, ptr_mem, align
                ));
                buf.push_str(&format!(
                    "  %{} = load {}, ptr {}, align {}\n",
                    id, llty, ptr_mem, align
                ));
                self.insert_repr(id, Repr::Val(format!("%{}", id)));
            }
            ReprKind::Aggregate => {
                let slot = format!("%{}.slot", id);
                buf.push_str(&format!(
                    "  store {} zeroinitializer, ptr {}, align {}\n",
                    llty, ptr_mem, align
                ));
                buf.push_str(&format!("  {} = alloca {}, align {}\n", slot, llty, align));
                let tmp = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = load {}, ptr {}, align {}\n",
                    tmp, llty, ptr_mem, align
                ));
                buf.push_str(&format!(
                    "  store {} {}, ptr {}, align {}\n",
                    llty, tmp, slot, align
                ));
                self.insert_repr(id, Repr::Slot(slot));
            }
        }
        buf.push_str(&format!(
            "  call void @themis_rt_free(i64 {}, i64 {}, i64 {}, i64 {})\n",
            allocator, ptr, size, align
        ));
        self.free_used = true;
        let _ = (block_id, region_name);
        Ok(())
    }

    /// `text_len` / `bytes_len`: byte length of a text/bytes fat pointer.
    fn lower_text_len(
        &mut self,
        id: &str,
        instr: &Value,
        _block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let text_id = req_str(instr, "text")?;
        let slot = self.place_ptr(text_id, buf)?;
        let (_ptr, len) = self.load_text_parts(&slot, buf)?;
        self.insert_repr(id, Repr::Val(len));
        Ok(())
    }

    fn lower_bytes_len(
        &mut self,
        id: &str,
        instr: &Value,
        _block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let bytes_id = req_str(instr, "bytes")?;
        let slot = self.place_ptr(bytes_id, buf)?;
        let (_ptr, len) = self.load_text_parts(&slot, buf)?;
        self.insert_repr(id, Repr::Val(len));
        Ok(())
    }

    /// `text_byte_at` / `bytes_get`: `some(b)` with the unsigned byte value
    /// for `0 <= index < len`, `none` for every other index.
    fn lower_index_read(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
        field: &str,
    ) -> Result<(), LowerError> {
        let base_id = req_str(instr, field)?;
        let index_id = req_str(instr, "index")?;
        let base_slot = self.place_ptr(base_id, buf)?;
        let (base_ptr, len) = self.load_text_parts(&base_slot, buf)?;
        let index = self.scalar_operand(index_id)?;
        let ty = req(instr, "type")?.clone();
        let l = self.layout(&ty)?;
        let llty = self.llty(&ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        let ge = self.fresh_temp();
        let lt = self.fresh_temp();
        let ok = self.fresh_temp();
        let k = self.trap_counter;
        self.trap_counter += 1;
        buf.push_str(&format!("  {} = icmp sge i64 {}, 0\n", ge, index));
        buf.push_str(&format!("  {} = icmp slt i64 {}, {}\n", lt, index, len));
        buf.push_str(&format!("  {} = and i1 {}, {}\n", ok, ge, lt));
        buf.push_str(&format!(
            "  br i1 {}, label %prim.some.{}, label %prim.none.{}\n",
            ok, k, k
        ));
        buf.push_str(&format!("prim.some.{}:\n", k));
        let byte_ptr = self.fresh_temp();
        let byte8 = self.fresh_temp();
        let byte64 = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr i8, ptr {}, i64 {}\n",
            byte_ptr, base_ptr, index
        ));
        buf.push_str(&format!(
            "  {} = load i8, ptr {}, align 1\n",
            byte8, byte_ptr
        ));
        buf.push_str(&format!("  {} = zext i8 {} to i64\n", byte64, byte8));
        buf.push_str(&format!("  store i64 1, ptr {}, align 8\n", slot));
        let pay_ok = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 8\n",
            pay_ok, slot
        ));
        buf.push_str(&format!(
            "  store i64 {}, ptr {}, align 8\n",
            byte64, pay_ok
        ));
        buf.push_str(&format!("  br label %prim.end.{}\n", k));
        buf.push_str(&format!("prim.none.{}:\n", k));
        buf.push_str(&format!("  store i64 0, ptr {}, align 8\n", slot));
        let pay_none = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 8\n",
            pay_none, slot
        ));
        buf.push_str(&format!("  store i64 0, ptr {}, align 8\n", pay_none));
        buf.push_str(&format!("  br label %prim.end.{}\n", k));
        buf.push_str(&format!("prim.end.{}:\n", k));
        let _ = block_id;
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    fn store_fat_pointer(
        &mut self,
        slot: &str,
        base_offset: u64,
        ptr_operand: &str,
        len_operand: &str,
        buf: &mut String,
    ) {
        let p = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 {}\n",
            p, slot, base_offset
        ));
        buf.push_str(&format!(
            "  store ptr {}, ptr {}, align 8\n",
            ptr_operand, p
        ));
        let l = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 {}\n",
            l,
            slot,
            base_offset + 8
        ));
        buf.push_str(&format!(
            "  store i64 {}, ptr {}, align 8\n",
            len_operand, l
        ));
    }

    /// Resolve the allocator handle an allocating instruction allocates from.
    ///
    /// An explicit allocator parameter/handle (`allocator heap: Allocator`)
    /// wins: the allocation goes through that handle directly and outlives the
    /// call (host heap handle 0 is the process-lifetime default heap), so a
    /// value such as a joined path or a converted Bytes returned from the
    /// function is not freed by the lexical region block that enclosed the
    /// allocating call. The region/arena handle is used only when the allocator
    /// identifier names the enclosing region itself (no allocator parameter of
    /// that name is in scope), which keeps the DR-LDS-O06 region-bounded
    /// allocation rule for region-owned allocators. Reopening condition: a
    /// region-escape rule for allocator-parameter allocations.
    fn allocator_handle_for(
        &mut self,
        allocator_ident: &str,
        region_name: &str,
        buf: &mut String,
    ) -> Result<String, LowerError> {
        if let Some(arg_id) = self.allocator_args.get(allocator_ident).cloned() {
            return self.scalar_operand(&arg_id);
        }
        let region_id = self.regions_info.iter().find_map(|(rid, info)| {
            if info.name.as_deref() == Some(region_name)
                && matches!(info.kind.as_str(), "region_alloc" | "arena")
            {
                Some(rid.clone())
            } else {
                None
            }
        });
        if let Some(rid) = region_id {
            if let Some(slot) = self.region_handle_slots.get(&rid).cloned() {
                let tmp = self.fresh_temp();
                buf.push_str(&format!("  {} = load i64, ptr {}, align 8\n", tmp, slot));
                return Ok(tmp);
            }
        }
        Ok("0".to_string())
    }

    /// `text_slice` / `bytes_slice`: `some(s)` with a fresh allocated copy of
    /// the bytes `[start, end)` when `0 <= start <= end <= len`, `none`
    /// otherwise. The result option is a tagged aggregate `{i64, [payload]}`.
    fn lower_slice(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
        field: &str,
    ) -> Result<(), LowerError> {
        let base_id = req_str(instr, field)?;
        let start_id = req_str(instr, "start")?;
        let end_id = req_str(instr, "end")?;
        let allocator_ident = req_str(instr, "allocator")?.to_string();
        let region_name = req_str(instr, "region")?.to_string();
        let base_slot = self.place_ptr(base_id, buf)?;
        let (base_ptr, len) = self.load_text_parts(&base_slot, buf)?;
        let start = self.scalar_operand(start_id)?;
        let end = self.scalar_operand(end_id)?;
        let ty = req(instr, "type")?.clone();
        let l = self.layout(&ty)?;
        let llty = self.llty(&ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        let c1 = self.fresh_temp();
        let c2 = self.fresh_temp();
        let c3 = self.fresh_temp();
        let c12 = self.fresh_temp();
        let valid = self.fresh_temp();
        buf.push_str(&format!("  {} = icmp sle i64 0, {}\n", c1, start));
        buf.push_str(&format!("  {} = icmp sle i64 {}, {}\n", c2, start, end));
        buf.push_str(&format!("  {} = icmp sle i64 {}, {}\n", c3, end, len));
        buf.push_str(&format!("  {} = and i1 {}, {}\n", c12, c1, c2));
        buf.push_str(&format!("  {} = and i1 {}, {}\n", valid, c12, c3));
        let k = self.trap_counter;
        self.trap_counter += 1;
        buf.push_str(&format!(
            "  br i1 {}, label %prim.ok.{}, label %prim.no.{}\n",
            valid, k, k
        ));
        buf.push_str(&format!("prim.ok.{}:\n", k));
        let sublen = self.fresh_temp();
        let src = self.fresh_temp();
        let allocator = self.allocator_handle_for(&allocator_ident, &region_name, buf)?;
        let size = self.fresh_temp();
        let raw = self.fresh_temp();
        let dst = self.fresh_temp();
        buf.push_str(&format!("  {} = sub i64 {}, {}\n", sublen, end, start));
        buf.push_str(&format!(
            "  {} = getelementptr i8, ptr {}, i64 {}\n",
            src, base_ptr, start
        ));
        buf.push_str(&format!("  {} = add i64 {}, 1\n", size, sublen));
        buf.push_str(&format!(
            "  {} = call i64 @themis_rt_alloc(i64 {}, i64 {}, i64 1)\n",
            raw, allocator, size
        ));
        self.alloc_used = true;
        buf.push_str(&format!("  {} = inttoptr i64 {} to ptr\n", dst, raw));
        buf.push_str(&format!(
            "  call void @themis_bytes_copy(ptr {}, ptr {}, i64 {})\n",
            dst, src, sublen
        ));
        self.bytes_copy_used = true;
        buf.push_str(&format!("  store i64 1, ptr {}, align 8\n", slot));
        self.store_fat_pointer(&slot, 8, &dst, &sublen, buf);
        buf.push_str(&format!("  br label %prim.end.{}\n", k));
        buf.push_str(&format!("prim.no.{}:\n", k));
        buf.push_str(&format!("  store i64 0, ptr {}, align 8\n", slot));
        self.store_fat_pointer(&slot, 8, "null", "0", buf);
        buf.push_str(&format!("  br label %prim.end.{}\n", k));
        buf.push_str(&format!("prim.end.{}:\n", k));
        let _ = block_id;
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    /// `text_concat` / `bytes_concat`: fresh allocated value of left followed
    /// by right bytes.
    fn lower_concat(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let left_id = req_str(instr, "left")?;
        let right_id = req_str(instr, "right")?;
        let allocator_ident = req_str(instr, "allocator")?.to_string();
        let region_name = req_str(instr, "region")?.to_string();
        let left_slot = self.place_ptr(left_id, buf)?;
        let (left_ptr, left_len) = self.load_text_parts(&left_slot, buf)?;
        let right_slot = self.place_ptr(right_id, buf)?;
        let (right_ptr, right_len) = self.load_text_parts(&right_slot, buf)?;
        let ty = req(instr, "type")?.clone();
        let l = self.layout(&ty)?;
        let llty = self.llty(&ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        let total = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = add i64 {}, {}\n",
            total, left_len, right_len
        ));
        let allocator = self.allocator_handle_for(&allocator_ident, &region_name, buf)?;
        let size = self.fresh_temp();
        let raw = self.fresh_temp();
        let dst = self.fresh_temp();
        buf.push_str(&format!("  {} = add i64 {}, 1\n", size, total));
        buf.push_str(&format!(
            "  {} = call i64 @themis_rt_alloc(i64 {}, i64 {}, i64 1)\n",
            raw, allocator, size
        ));
        self.alloc_used = true;
        buf.push_str(&format!("  {} = inttoptr i64 {} to ptr\n", dst, raw));
        buf.push_str(&format!(
            "  call void @themis_bytes_copy(ptr {}, ptr {}, i64 {})\n",
            dst, left_ptr, left_len
        ));
        let dst2 = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr i8, ptr {}, i64 {}\n",
            dst2, dst, left_len
        ));
        buf.push_str(&format!(
            "  call void @themis_bytes_copy(ptr {}, ptr {}, i64 {})\n",
            dst2, right_ptr, right_len
        ));
        self.bytes_copy_used = true;
        self.store_fat_pointer(&slot, 0, &dst, &total, buf);
        let _ = block_id;
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    /// `bytes_from_text` / `text_from_bytes`: fresh allocated value of the
    /// source bytes through the explicit allocator in the named region. Text
    /// and Bytes share the fat-pointer representation `(ptr, len)`; the copy
    /// is byte-for-byte and validates no UTF-8 (THEMIS-LANG-LDS-001 4.5).
    fn lower_bytes_conversion(
        &mut self,
        id: &str,
        kind: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let source_field = if kind == "bytes_from_text" {
            "text"
        } else {
            "bytes"
        };
        let source_id = req_str(instr, source_field)?;
        let allocator_ident = req_str(instr, "allocator")?.to_string();
        let region_name = req_str(instr, "region")?.to_string();
        let source_slot = self.place_ptr(source_id, buf)?;
        let (source_ptr, source_len) = self.load_text_parts(&source_slot, buf)?;
        let ty = req(instr, "type")?.clone();
        let l = self.layout(&ty)?;
        let llty = self.llty(&ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        let allocator = self.allocator_handle_for(&allocator_ident, &region_name, buf)?;
        let size = self.fresh_temp();
        let raw = self.fresh_temp();
        let dst = self.fresh_temp();
        buf.push_str(&format!("  {} = add i64 {}, 1\n", size, source_len));
        buf.push_str(&format!(
            "  {} = call i64 @themis_rt_alloc(i64 {}, i64 {}, i64 1)\n",
            raw, allocator, size
        ));
        self.alloc_used = true;
        buf.push_str(&format!("  {} = inttoptr i64 {} to ptr\n", dst, raw));
        buf.push_str(&format!(
            "  call void @themis_bytes_copy(ptr {}, ptr {}, i64 {})\n",
            dst, source_ptr, source_len
        ));
        self.bytes_copy_used = true;
        self.store_fat_pointer(&slot, 0, &dst, &source_len, buf);
        let _ = block_id;
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    /// `bytes_eq`: byte-wise equality of two `bytes` fat pointers. The helper
    /// is the same byte-wise compare the Text `eq`/`ne` binop uses.
    fn lower_bytes_eq(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let op = req_str(instr, "op")?;
        if op != "eq" && op != "ne" {
            return Err(unsupported(format!(
                "bytes_eq op {} at {}.{}.{}",
                op, self.current_fn_id, block_id, id
            )));
        }
        let operands = req_array(instr, "operands")?;
        if operands.len() != 2 {
            return Err(fail("LLVM-E-VALIDATION", "bytes_eq operand count"));
        }
        let left_id = operands[0]
            .as_str()
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "bytes_eq operand id"))?;
        let right_id = operands[1]
            .as_str()
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "bytes_eq operand id"))?;
        let left_slot = self.place_ptr(left_id, buf)?;
        let right_slot = self.place_ptr(right_id, buf)?;
        let (ap, al) = self.load_text_parts(&left_slot, buf)?;
        let (bp, bl) = self.load_text_parts(&right_slot, buf)?;
        self.text_eq_used = true;
        if op == "eq" {
            buf.push_str(&format!(
                "  %{} = call i8 @themis_text_eq(ptr {}, i64 {}, ptr {}, i64 {})\n",
                id, ap, al, bp, bl
            ));
        } else {
            let tmp = self.fresh_temp();
            buf.push_str(&format!(
                "  {} = call i8 @themis_text_eq(ptr {}, i64 {}, ptr {}, i64 {})\n",
                tmp, ap, al, bp, bl
            ));
            buf.push_str(&format!("  %{} = xor i8 {}, 1\n", id, tmp));
        }
        let _ = block_id;
        self.insert_repr(id, Repr::Val(format!("%{}", id)));
        Ok(())
    }

    /// `byte_text` (TIR 0.0.9): `some(t)` where `t` is a fresh one-byte Text
    /// whose single byte is `n` for `0 <= n <= 255`, and `none` otherwise. The
    /// one-byte Text is allocated through the explicit allocator in the named
    /// region (same rule as `text_slice`), with a trailing zero byte; the
    /// result is the tagged option aggregate `{i64, {ptr, i64}}`.
    fn lower_byte_text(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let n_id = req_str(instr, "n")?;
        let n = self.scalar_operand(n_id)?;
        let allocator_ident = req_str(instr, "allocator")?.to_string();
        let region_name = req_str(instr, "region")?.to_string();
        let ty = req(instr, "type")?.clone();
        let l = self.layout(&ty)?;
        let llty = self.llty(&ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        let c0 = self.fresh_temp();
        let c1 = self.fresh_temp();
        let valid = self.fresh_temp();
        buf.push_str(&format!("  {} = icmp sle i64 0, {}\n", c0, n));
        buf.push_str(&format!("  {} = icmp sle i64 {}, 255\n", c1, n));
        buf.push_str(&format!("  {} = and i1 {}, {}\n", valid, c0, c1));
        let k = self.trap_counter;
        self.trap_counter += 1;
        buf.push_str(&format!(
            "  br i1 {}, label %prim.ok.{}, label %prim.no.{}\n",
            valid, k, k
        ));
        buf.push_str(&format!("prim.ok.{}:\n", k));
        let allocator = self.allocator_handle_for(&allocator_ident, &region_name, buf)?;
        let raw = self.fresh_temp();
        let dst = self.fresh_temp();
        let byte = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = call i64 @themis_rt_alloc(i64 {}, i64 2, i64 1)\n",
            raw, allocator
        ));
        self.alloc_used = true;
        buf.push_str(&format!("  {} = inttoptr i64 {} to ptr\n", dst, raw));
        buf.push_str(&format!("  {} = trunc i64 {} to i8\n", byte, n));
        buf.push_str(&format!("  store i8 {}, ptr {}, align 1\n", byte, dst));
        buf.push_str(&format!("  store i64 1, ptr {}, align 8\n", slot));
        self.store_fat_pointer(&slot, 8, &dst, "1", buf);
        buf.push_str(&format!("  br label %prim.end.{}\n", k));
        buf.push_str(&format!("prim.no.{}:\n", k));
        buf.push_str(&format!("  store i64 0, ptr {}, align 8\n", slot));
        self.store_fat_pointer(&slot, 8, "null", "0", buf);
        buf.push_str(&format!("  br label %prim.end.{}\n", k));
        buf.push_str(&format!("prim.end.{}:\n", k));
        let _ = block_id;
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    /// `int_bitwise`: wrapping 64-bit two's-complement bitwise operations with
    /// a shift count reduced modulo 64 (low 6 bits) and arithmetic `shr`.
    fn lower_int_bitwise(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let op = req_str(instr, "op")?;
        let operands = req_array(instr, "operands")?;
        match op {
            "not" => {
                if operands.len() != 1 {
                    return Err(fail("LLVM-E-VALIDATION", "int_bitwise not arity"));
                }
                let operand_id = operands[0]
                    .as_str()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "int_bitwise operand id"))?;
                let operand = self.scalar_operand(operand_id)?;
                buf.push_str(&format!("  %{} = xor i64 {}, -1\n", id, operand));
            }
            "xor" | "and" | "or" => {
                if operands.len() != 2 {
                    return Err(fail("LLVM-E-VALIDATION", "int_bitwise binary arity"));
                }
                let left_id = operands[0]
                    .as_str()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "int_bitwise operand id"))?;
                let right_id = operands[1]
                    .as_str()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "int_bitwise operand id"))?;
                let left = self.scalar_operand(left_id)?;
                let right = self.scalar_operand(right_id)?;
                buf.push_str(&format!("  %{} = {} i64 {}, {}\n", id, op, left, right));
            }
            "shl" | "shr" => {
                if operands.len() != 2 {
                    return Err(fail("LLVM-E-VALIDATION", "int_bitwise shift arity"));
                }
                let left_id = operands[0]
                    .as_str()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "int_bitwise operand id"))?;
                let shift_id = operands[1]
                    .as_str()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "int_bitwise operand id"))?;
                let left = self.scalar_operand(left_id)?;
                let shift = self.scalar_operand(shift_id)?;
                let mask = self.fresh_temp();
                buf.push_str(&format!("  {} = and i64 {}, 63\n", mask, shift));
                let ins = if op == "shl" { "shl" } else { "ashr" };
                buf.push_str(&format!("  %{} = {} i64 {}, {}\n", id, ins, left, mask));
            }
            other => {
                return Err(unsupported(format!(
                    "unsupported int_bitwise op {} at {}.{}.{}",
                    other, self.current_fn_id, block_id, id
                )))
            }
        }
        self.insert_repr(id, Repr::Val(format!("%{}", id)));
        Ok(())
    }

    fn lower_capability_grant(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let capability = req_str(instr, "capability")?;
        let boundary = req_str(instr, "boundary")?;
        let declarations = req_array(self.module, "declarations")?;
        let mut capability_symbol_id: Option<String> = None;
        for decl in declarations {
            if decl.get("kind").and_then(Value::as_str) == Some("capability")
                && decl.get("name").and_then(Value::as_str) == Some(capability)
            {
                capability_symbol_id = Some(req_str(decl, "symbol_id")?.to_string());
                break;
            }
        }
        let capability_symbol_id = capability_symbol_id.ok_or_else(|| {
            fail(
                "LLVM-E-ABI",
                format!(
                    "capability_grant at {}.{}.{}: unresolved capability {}",
                    self.current_fn_id, block_id, id, capability
                ),
            )
        })?;
        let sym_bytes = capability_symbol_id.as_bytes();
        let sym_ref = if sym_bytes.is_empty() {
            "null".to_string()
        } else {
            self.create_string_global(sym_bytes)
        };
        let b_bytes = boundary.as_bytes();
        let b_ref = if b_bytes.is_empty() {
            "null".to_string()
        } else {
            self.create_string_global(b_bytes)
        };
        buf.push_str(&format!(
            "  %{} = call i64 @themis_rt_capability_grant(ptr {}, i64 {}, ptr {}, i64 {})\n",
            id,
            sym_ref,
            sym_bytes.len(),
            b_ref,
            b_bytes.len()
        ));
        self.capability_grant_used = true;
        self.insert_repr(id, Repr::Val(format!("%{}", id)));
        Ok(())
    }

    /// Lowers TIR `capability_derive` (ABI section 3.5): calls
    /// `_themis_rt_capability_derive(parent_handle, rights_mask)` with the
    /// closed rights bits read=1, write=2, call=4, attenuate=8. The host fails
    /// closed (returns 0) on an unknown parent, a widening request or a
    /// non-attenuable class; a 0 result is the absent capability handle.
    fn lower_capability_derive(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let parent = req_str(instr, "parent")?;
        let parent_operand = self.scalar_operand(parent)?;
        let rights = req_array(instr, "rights")?;
        let mut mask: i64 = 0;
        for right in rights {
            match right.as_str() {
                Some("read") => mask |= 1,
                Some("write") => mask |= 2,
                Some("call") => mask |= 4,
                Some("attenuate") => mask |= 8,
                other => {
                    return Err(fail(
                        "LLVM-E-VALIDATION",
                        format!(
                        "capability_derive at {}.{}.{}: right {:?} is not in the closed rights set",
                        self.current_fn_id, block_id, id, other
                    ),
                    ))
                }
            }
        }
        buf.push_str(&format!(
            "  %{} = call i64 @themis_rt_capability_derive(i64 {}, i64 {})\n",
            id, parent_operand, mask
        ));
        self.capability_derive_used = true;
        self.insert_repr(id, Repr::Val(format!("%{}", id)));
        Ok(())
    }

    /// Lowers TIR `capability_revoke` (ABI section 3.5): calls
    /// `_themis_rt_capability_revoke(handle)` and yields unit. The host marks
    /// the handle dead; later checks on it fail closed (`capability_check` 0,
    /// `capability_class` -1, capability-gated operations refused).
    fn lower_capability_revoke(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let value = req_str(instr, "value")?;
        let value_operand = self.scalar_operand(value)?;
        buf.push_str(&format!(
            "  %{} = call i32 @themis_rt_capability_revoke(i64 {})\n",
            id, value_operand
        ));
        let _ = block_id;
        self.capability_revoke_used = true;
        self.insert_repr(id, Repr::Unit);
        Ok(())
    }

    fn lower_instruction(
        &mut self,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let id = req_str(instr, "id")?.to_string();
        let kind = req_str(instr, "kind")?.to_string();
        match kind.as_str() {
            "const" => {
                let ty = req(instr, "type")?.clone();
                let value = req(instr, "value")?;
                let tkind = req_str(&ty, "kind")?;
                match tkind {
                    "i64" => {
                        let n = value
                            .as_i64()
                            .ok_or_else(|| fail("LLVM-E-ABI", "invalid i64 const instruction"))?;
                        self.insert_repr(&id, Repr::Val(n.to_string()));
                    }
                    "bool" => {
                        let flag = value
                            .as_bool()
                            .ok_or_else(|| fail("LLVM-E-ABI", "invalid bool const instruction"))?;
                        self.insert_repr(&id, Repr::Val(if flag { "1" } else { "0" }.to_string()));
                    }
                    "f64" => {
                        let bits = parse_float_bits(value)?;
                        self.insert_repr(&id, Repr::Val(float_hex(bits)));
                    }
                    "text" | "bytes" => {
                        let bytes = if tkind == "text" {
                            value
                                .as_str()
                                .ok_or_else(|| {
                                    fail("LLVM-E-ABI", "invalid text const instruction")
                                })?
                                .as_bytes()
                                .to_vec()
                        } else {
                            let text = value.as_str().ok_or_else(|| {
                                fail("LLVM-E-ABI", "invalid bytes const instruction")
                            })?;
                            decode_hex(text)?
                        };
                        let llty = self.llty(&ty)?;
                        let l = self.layout(&ty)?;
                        let slot = format!("%{}.slot", id);
                        buf.push_str(&format!(
                            "  {} = alloca {}, align {}\n",
                            slot, llty, l.align
                        ));
                        let ptr_operand = if bytes.is_empty() {
                            "null".to_string()
                        } else {
                            self.create_string_global(&bytes)
                        };
                        let p0 = self.fresh_temp();
                        buf.push_str(&format!(
                            "  {} = getelementptr inbounds i8, ptr {}, i64 0\n",
                            p0, slot
                        ));
                        buf.push_str(&format!(
                            "  store ptr {}, ptr {}, align 8\n",
                            ptr_operand, p0
                        ));
                        let p1 = self.fresh_temp();
                        buf.push_str(&format!(
                            "  {} = getelementptr inbounds i8, ptr {}, i64 8\n",
                            p1, slot
                        ));
                        buf.push_str(&format!(
                            "  store i64 {}, ptr {}, align 8\n",
                            bytes.len(),
                            p1
                        ));
                        self.insert_repr(&id, Repr::Slot(slot));
                    }
                    "unit" => {
                        self.insert_repr(&id, Repr::Unit);
                    }
                    _ => {
                        return Err(unsupported(format!(
                            "unsupported const type {} at {}.{}.{}",
                            tkind, self.current_fn_id, block_id, id
                        )))
                    }
                }
            }
            "let" | "move" => {
                let value_id = req_str(instr, "value")?;
                let repr = self.get_repr(value_id)?;
                self.insert_repr(&id, repr);
            }
            "const_ref" => {
                let symbol = req_str(instr, "symbol")?.to_string();
                let decl = metadata::find_decl_by_symbol(self.module, &symbol)?.clone();
                let global = self.ensure_const_global(&decl)?;
                let ty = req(instr, "type")?.clone();
                let tkind = req_str(&ty, "kind")?;
                let l = self.layout(&ty)?;
                let llty = self.llty(&ty)?;
                let sym_ref = llvm_symbol_ref(&global);
                match tkind {
                    "i64" | "bool" | "f64" => {
                        buf.push_str(&format!(
                            "  %{} = load {}, ptr {}, align {}\n",
                            id, llty, sym_ref, l.align
                        ));
                        self.insert_repr(&id, Repr::Val(format!("%{}", id)));
                    }
                    "unit" => {
                        self.insert_repr(&id, Repr::Unit);
                    }
                    "text" | "bytes" => {
                        let slot = format!("%{}.slot", id);
                        buf.push_str(&format!(
                            "  {} = alloca {}, align {}\n",
                            slot, llty, l.align
                        ));
                        let tmp = self.fresh_temp();
                        buf.push_str(&format!(
                            "  {} = load {}, ptr {}, align {}\n",
                            tmp, llty, sym_ref, l.align
                        ));
                        buf.push_str(&format!(
                            "  store {} {}, ptr {}, align {}\n",
                            llty, tmp, slot, l.align
                        ));
                        self.insert_repr(&id, Repr::Slot(slot));
                    }
                    _ => {
                        return Err(unsupported(format!(
                            "unsupported const_ref type {} at {}.{}.{}",
                            tkind, self.current_fn_id, block_id, id
                        )))
                    }
                }
            }
            "binop" => self.lower_binop(&id, instr, block_id, buf)?,
            "unary" => {
                let op = req_str(instr, "op")?;
                if op != "not" {
                    return Err(unsupported(format!(
                        "unsupported unary op {} at {}.{}.{}",
                        op, self.current_fn_id, block_id, id
                    )));
                }
                let operand_id = req_str(instr, "operand")?;
                let operand = self.scalar_operand(operand_id)?;
                buf.push_str(&format!("  %{} = xor i8 {}, 1\n", id, operand));
                self.insert_repr(&id, Repr::Val(format!("%{}", id)));
            }
            "tuple" => {
                let ty = req(instr, "type")?.clone();
                let elements = req_array(instr, "elements")?.clone();
                let types = req_array(&ty, "elements")?.clone();
                let layouts: Vec<Layout> = types
                    .iter()
                    .map(|t| self.layout(t))
                    .collect::<Result<_, _>>()?;
                let offsets = tuple_offsets_for(&layouts);
                let items: Vec<(Value, String, u64)> = types
                    .iter()
                    .zip(elements.iter())
                    .zip(offsets.iter())
                    .map(|((ty, value), offset)| {
                        (
                            ty.clone(),
                            value.as_str().unwrap_or("").to_string(),
                            *offset,
                        )
                    })
                    .collect();
                self.emit_aggregate_literal(&id, &ty, &items, buf)?;
            }
            "record_literal" => {
                let ty = req(instr, "type")?.clone();
                let literal_fields = req_array(instr, "fields")?.clone();
                let type_fields = req_array(&ty, "fields")?.clone();
                let offsets = abi::field_offsets_in(&ty, Some(self.module))?;
                if literal_fields.len() != type_fields.len() {
                    return Err(fail("LLVM-E-VALIDATION", "record_literal field count"));
                }
                let mut items = Vec::new();
                for (index, field) in literal_fields.iter().enumerate() {
                    let value_id = req_str(field, "value")?.to_string();
                    let field_ty = req(&type_fields[index], "type")?.clone();
                    items.push((field_ty, value_id, offsets[index].1));
                }
                self.emit_aggregate_literal(&id, &ty, &items, buf)?;
            }
            "array_literal" => {
                let ty = req(instr, "type")?.clone();
                let elements = req_array(instr, "elements")?.clone();
                let element_ty = req(&ty, "element")?.clone();
                let elem_layout = self.layout(&element_ty)?;
                let mut items = Vec::new();
                for (index, element) in elements.iter().enumerate() {
                    let value_id = element
                        .as_str()
                        .ok_or_else(|| fail("LLVM-E-VALIDATION", "element value id"))?
                        .to_string();
                    let offset = elem_layout.size.saturating_mul(index as u64);
                    items.push((element_ty.clone(), value_id, offset));
                }
                self.emit_aggregate_literal(&id, &ty, &items, buf)?;
            }
            "variant" => self.lower_variant(&id, instr, block_id, buf)?,
            "field" => self.lower_field(&id, instr, block_id, buf)?,
            "borrow" => {
                let value_id = req_str(instr, "value")?;
                let ptr = self.place_ptr(value_id, buf)?;
                self.insert_repr(&id, Repr::Val(ptr));
            }
            "atomic" => self.lower_atomic(&id, instr, block_id, buf)?,
            "load_atomic" => self.lower_load_atomic(&id, instr, block_id, buf)?,
            "store_atomic" => self.lower_store_atomic(&id, instr, block_id, buf)?,
            "cas" => self.lower_cas(&id, instr, block_id, buf)?,
            "dispatch" => self.lower_dispatch(&id, instr, block_id, buf)?,
            "dispatch_external" => self.lower_dispatch_external(&id, instr, buf)?,
            "call" => self.lower_call(&id, instr, block_id, buf)?,
            "fn_ref" => self.lower_fn_ref(&id, instr, block_id, buf)?,
            "call_indirect" => self.lower_call_indirect(&id, instr, block_id, buf)?,
            "ok" | "err" | "some" | "none" => {
                self.lower_constructor(&id, &kind, instr, block_id, buf)?
            }
            "payload" => self.lower_payload(&id, instr, block_id, buf)?,
            "variant_payload" => self.lower_variant_payload(&id, instr, block_id, buf)?,
            "scrutinee_field" => self.lower_scrutinee_field(&id, instr, block_id, buf)?,
            // The `region_alloc` marker instruction yields unit; the arena/region
            // handle itself is created at the entry of the region block.
            "region_alloc" => {
                self.insert_repr(&id, Repr::Unit);
            }
            "alloc" => self.lower_alloc(&id, instr, block_id, buf)?,
            "text_len" => self.lower_text_len(&id, instr, block_id, buf)?,
            "text_byte_at" => self.lower_index_read(&id, instr, block_id, buf, "text")?,
            "bytes_len" => self.lower_bytes_len(&id, instr, block_id, buf)?,
            "bytes_get" => self.lower_index_read(&id, instr, block_id, buf, "bytes")?,
            "text_slice" => self.lower_slice(&id, instr, block_id, buf, "text")?,
            "bytes_slice" => self.lower_slice(&id, instr, block_id, buf, "bytes")?,
            "text_concat" => self.lower_concat(&id, instr, block_id, buf)?,
            "bytes_concat" => self.lower_concat(&id, instr, block_id, buf)?,
            "bytes_from_text" | "text_from_bytes" => {
                self.lower_bytes_conversion(&id, &kind, instr, block_id, buf)?
            }
            "bytes_eq" => self.lower_bytes_eq(&id, instr, block_id, buf)?,
            "byte_text" => self.lower_byte_text(&id, instr, block_id, buf)?,
            "int_bitwise" => self.lower_int_bitwise(&id, instr, block_id, buf)?,
            "capability_grant" => self.lower_capability_grant(&id, instr, block_id, buf)?,
            "capability_derive" => self.lower_capability_derive(&id, instr, block_id, buf)?,
            "capability_revoke" => self.lower_capability_revoke(&id, instr, block_id, buf)?,
            "convert" => self.lower_convert(&id, instr, block_id, buf)?,
            "propagate" => self.lower_propagate(&id, instr, block_id, buf)?,
            "panic" => self.lower_panic(&id, instr, block_id, buf)?,
            _ => {
                return Err(unsupported(format!(
                    "unsupported instruction kind {} at {}.{}.{}",
                    kind, self.current_fn_id, block_id, id
                )))
            }
        }
        Ok(())
    }

    fn emit_aggregate_literal(
        &mut self,
        id: &str,
        ty: &Value,
        items: &[(Value, String, u64)],
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let l = self.layout(ty)?;
        if l.size == 0 {
            self.insert_repr(id, Repr::Unit);
            return Ok(());
        }
        let llty = self.llty(ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        for (field_ty, value_id, offset) in items {
            let fl = self.layout(field_ty)?;
            if fl.size == 0 {
                continue;
            }
            let operand = self.operand_val(value_id, buf)?;
            self.store_at_offset(&slot, *offset, field_ty, &operand, fl.align, buf)?;
        }
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    fn lower_binop(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let op = req_str(instr, "op")?;
        let operands = req_array(instr, "operands")?;
        if operands.len() != 2 {
            return Err(fail("LLVM-E-VALIDATION", "binop operand count"));
        }
        let left_id = operands[0]
            .as_str()
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "binop operand id"))?;
        let right_id = operands[1]
            .as_str()
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "binop operand id"))?;
        let left_ty = self.value_type(left_id)?;
        let left_kind = req_str(&left_ty, "kind")?.to_string();
        let result_ty = req(instr, "type")?.clone();
        let result_kind = req_str(&result_ty, "kind")?.to_string();

        if op == "eq" || op == "ne" {
            if left_kind == "text" {
                let left_slot = match self.get_repr(left_id)? {
                    Repr::Slot(ptr) => ptr,
                    _ => {
                        return Err(unsupported(format!(
                            "text binop operand is not a slot at {}.{}.{}",
                            self.current_fn_id, block_id, id
                        )))
                    }
                };
                let right_slot = match self.get_repr(right_id)? {
                    Repr::Slot(ptr) => ptr,
                    _ => {
                        return Err(unsupported(format!(
                            "text binop operand is not a slot at {}.{}.{}",
                            self.current_fn_id, block_id, id
                        )))
                    }
                };
                let (ap, al) = self.load_text_parts(&left_slot, buf)?;
                let (bp, bl) = self.load_text_parts(&right_slot, buf)?;
                self.text_eq_used = true;
                if op == "eq" {
                    buf.push_str(&format!(
                        "  %{} = call i8 @themis_text_eq(ptr {}, i64 {}, ptr {}, i64 {})\n",
                        id, ap, al, bp, bl
                    ));
                } else {
                    let tmp = self.fresh_temp();
                    buf.push_str(&format!(
                        "  {} = call i8 @themis_text_eq(ptr {}, i64 {}, ptr {}, i64 {})\n",
                        tmp, ap, al, bp, bl
                    ));
                    buf.push_str(&format!("  %{} = xor i8 {}, 1\n", id, tmp));
                }
                self.insert_repr(id, Repr::Val(format!("%{}", id)));
                return Ok(());
            }
            let left = self.scalar_operand(left_id)?;
            let right = self.scalar_operand(right_id)?;
            let tmp = self.fresh_temp();
            match left_kind.as_str() {
                "i64" => buf.push_str(&format!(
                    "  {} = icmp {} i64 {}, {}\n",
                    tmp, op, left, right
                )),
                "bool" => {
                    buf.push_str(&format!("  {} = icmp {} i8 {}, {}\n", tmp, op, left, right))
                }
                "f64" => {
                    let pred = if op == "eq" { "oeq" } else { "une" };
                    buf.push_str(&format!(
                        "  {} = fcmp {} double {}, {}\n",
                        tmp, pred, left, right
                    ));
                }
                _ => {
                    return Err(unsupported(format!(
                        "unsupported binop {} on {} at {}.{}.{}",
                        op, left_kind, self.current_fn_id, block_id, id
                    )))
                }
            }
            buf.push_str(&format!("  %{} = zext i1 {} to i8\n", id, tmp));
            self.insert_repr(id, Repr::Val(format!("%{}", id)));
            return Ok(());
        }

        if matches!(op, "add" | "sub" | "mul" | "div" | "rem") {
            let left = self.scalar_operand(left_id)?;
            let right = self.scalar_operand(right_id)?;
            match (left_kind.as_str(), op) {
                ("i64", "add") | ("i64", "sub") | ("i64", "mul") => {
                    // DB-0.1 5.2: i64 add/sub/mul is checked; an out-of-range
                    // result traps VM-07 instead of wrapping.
                    let info = self
                        .overflow_checks
                        .get(&(
                            self.current_fn_id.clone(),
                            block_id.to_string(),
                            id.to_string(),
                        ))
                        .cloned()
                        .ok_or_else(|| {
                            fail(
                                "LLVM-E-VALIDATION",
                                format!(
                                    "no overflow runtime check for {}.{}.{}",
                                    self.current_fn_id, block_id, id
                                ),
                            )
                        })?;
                    let intrinsic = match op {
                        "add" => {
                            self.sadd_used = true;
                            "llvm.sadd.with.overflow.i64"
                        }
                        "sub" => {
                            self.ssub_used = true;
                            "llvm.ssub.with.overflow.i64"
                        }
                        _ => {
                            self.smul_used = true;
                            "llvm.smul.with.overflow.i64"
                        }
                    };
                    let pair = self.fresh_temp();
                    let flag = self.fresh_temp();
                    let k = self.trap_counter;
                    self.trap_counter += 1;
                    buf.push_str(&format!(
                        "  {} = call {{ i64, i1 }} @{}(i64 {}, i64 {})\n",
                        pair, intrinsic, left, right
                    ));
                    buf.push_str(&format!(
                        "  %{} = extractvalue {{ i64, i1 }} {}, 0\n",
                        id, pair
                    ));
                    buf.push_str(&format!(
                        "  {} = extractvalue {{ i64, i1 }} {}, 1\n",
                        flag, pair
                    ));
                    buf.push_str(&format!(
                        "  br i1 {}, label %ovf.trap.{}, label %ovf.ok.{}\n",
                        flag, k, k
                    ));
                    buf.push_str(&format!("ovf.trap.{}:\n", k));
                    buf.push_str(&format!(
                        "  call void @themis_rt_panic(i64 ptrtoint (ptr {} to i64), i64 {})\n",
                        llvm_symbol_ref(&info.record_symbol),
                        info.record_len
                    ));
                    buf.push_str("  unreachable\n");
                    buf.push_str(&format!("ovf.ok.{}:\n", k));
                    self.panic_used = true;
                }
                ("i64", "div") | ("i64", "rem") => {
                    let ins = if op == "div" { "sdiv" } else { "srem" };
                    buf.push_str(&format!("  %{} = {} i64 {}, {}\n", id, ins, left, right));
                }
                ("f64", "add") | ("f64", "sub") | ("f64", "mul") | ("f64", "div") => {
                    let ins = match op {
                        "add" => "fadd",
                        "sub" => "fsub",
                        "mul" => "fmul",
                        _ => "fdiv",
                    };
                    buf.push_str(&format!("  %{} = {} double {}, {}\n", id, ins, left, right));
                }
                _ => {
                    return Err(unsupported(format!(
                        "unsupported binop {} on {} at {}.{}.{}",
                        op, left_kind, self.current_fn_id, block_id, id
                    )))
                }
            }
            self.insert_repr(id, Repr::Val(format!("%{}", id)));
            return Ok(());
        }

        if op == "and" || op == "or" {
            if left_kind != "bool" || result_kind != "bool" {
                return Err(unsupported(format!(
                    "unsupported binop {} on {} at {}.{}.{}",
                    op, left_kind, self.current_fn_id, block_id, id
                )));
            }
            let left = self.scalar_operand(left_id)?;
            let right = self.scalar_operand(right_id)?;
            buf.push_str(&format!("  %{} = {} i8 {}, {}\n", id, op, left, right));
            self.insert_repr(id, Repr::Val(format!("%{}", id)));
            return Ok(());
        }

        if matches!(op, "lt" | "le" | "gt" | "ge") {
            let left = self.scalar_operand(left_id)?;
            let right = self.scalar_operand(right_id)?;
            let tmp = self.fresh_temp();
            match left_kind.as_str() {
                "i64" => {
                    let pred = match op {
                        "lt" => "slt",
                        "le" => "sle",
                        "gt" => "sgt",
                        _ => "sge",
                    };
                    buf.push_str(&format!(
                        "  {} = icmp {} i64 {}, {}\n",
                        tmp, pred, left, right
                    ));
                }
                "f64" => {
                    let pred = match op {
                        "lt" => "olt",
                        "le" => "ole",
                        "gt" => "ogt",
                        _ => "oge",
                    };
                    buf.push_str(&format!(
                        "  {} = fcmp {} double {}, {}\n",
                        tmp, pred, left, right
                    ));
                }
                _ => {
                    return Err(unsupported(format!(
                        "unsupported binop {} on {} at {}.{}.{}",
                        op, left_kind, self.current_fn_id, block_id, id
                    )))
                }
            }
            buf.push_str(&format!("  %{} = zext i1 {} to i8\n", id, tmp));
            self.insert_repr(id, Repr::Val(format!("%{}", id)));
            return Ok(());
        }

        Err(unsupported(format!(
            "unsupported binop {} at {}.{}.{}",
            op, self.current_fn_id, block_id, id
        )))
    }

    fn lower_variant(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let enum_name = req_str(instr, "enum")?.to_string();
        let variant_name = req_str(instr, "variant")?.to_string();
        let ty = req(instr, "type")?.clone();
        let payload_values = req_array(instr, "payload")?.clone();
        let decl = abi::find_enum_decl(self.module, &enum_name)?
            .ok_or_else(|| {
                fail(
                    "LLVM-E-ABI",
                    format!(
                        "unresolved enum declaration {} at {}.{}.{}",
                        enum_name, self.current_fn_id, block_id, id
                    ),
                )
            })?
            .clone();
        let variants = req_array(&decl, "variants")?.clone();
        let mut variant_index: Option<usize> = None;
        let mut payload_types: Vec<Value> = Vec::new();
        let generic_names: Vec<String> = decl
            .get("generic_params")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("name").and_then(Value::as_str))
                    .map(|name| name.to_string())
                    .collect()
            })
            .unwrap_or_default();
        let type_args = ty
            .get("args")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut mapping = BTreeMap::new();
        for (name, arg) in generic_names.into_iter().zip(type_args.into_iter()) {
            mapping.insert(name, arg);
        }
        for (index, variant) in variants.iter().enumerate() {
            if variant.get("name").and_then(Value::as_str) == Some(variant_name.as_str()) {
                variant_index = Some(index);
                let payload = variant
                    .get("payload")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                payload_types = payload
                    .iter()
                    .map(|ty| abi::substitute_type(ty, &mapping))
                    .collect();
                break;
            }
        }
        let index = variant_index.ok_or_else(|| {
            fail(
                "LLVM-E-ABI",
                format!(
                    "variant {} not found in enum {} at {}.{}.{}",
                    variant_name, enum_name, self.current_fn_id, block_id, id
                ),
            )
        })?;
        let l = self.layout(&ty)?;
        let llty = self.llty(&ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        buf.push_str(&format!("  store i64 {}, ptr {}, align 8\n", index, slot));
        let layouts: Vec<Layout> = payload_types
            .iter()
            .map(|t| self.layout(t))
            .collect::<Result<_, _>>()?;
        let offsets = tuple_offsets_for(&layouts);
        for (payload_index, payload_ty) in payload_types.iter().enumerate() {
            let pl = self.layout(payload_ty)?;
            if pl.size == 0 {
                continue;
            }
            let value_id = payload_values
                .get(payload_index)
                .and_then(Value::as_str)
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "variant payload value missing"))?;
            let operand = self.operand_val(value_id, buf)?;
            self.store_at_offset(
                &slot,
                8 + offsets[payload_index],
                payload_ty,
                &operand,
                pl.align,
                buf,
            )?;
        }
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    fn field_type_by_name(ty: &Value, name: &str) -> Result<Value, LowerError> {
        let fields = req_array(ty, "fields")?;
        for field in fields {
            if field.get("name").and_then(Value::as_str) == Some(name) {
                return Ok(req(field, "type")?.clone());
            }
        }
        Err(fail(
            "LLVM-E-VALIDATION",
            format!("record field {} not found", name),
        ))
    }

    fn lower_field(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let base_id = req_str(instr, "base")?;
        let field_name = req_str(instr, "field")?;
        let base_ty = self.value_type(base_id)?;
        let offsets = abi::field_offsets_in(&base_ty, Some(self.module))?;
        let offset = offsets
            .iter()
            .find(|(name, _)| name == field_name)
            .map(|(_, offset)| *offset)
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "field not found"))?;
        let field_ty = req(instr, "type")?.clone();
        let fl = self.layout(&field_ty)?;
        if fl.size == 0 {
            self.insert_repr(id, Repr::Unit);
            return Ok(());
        }
        let base_slot = match self.get_repr(base_id)? {
            Repr::Slot(ptr) => ptr,
            _ => {
                return Err(unsupported(format!(
                    "field base is not a slot at {}.{}.{}",
                    self.current_fn_id, block_id, id
                )))
            }
        };
        let ptr = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 {}\n",
            ptr, base_slot, offset
        ));
        match self.regex_kind(&field_ty)? {
            ReprKind::Scalar => {
                let llty = self.llty(&field_ty)?;
                buf.push_str(&format!(
                    "  %{} = load {}, ptr {}, align {}\n",
                    id, llty, ptr, fl.align
                ));
                self.insert_repr(id, Repr::Val(format!("%{}", id)));
            }
            ReprKind::Aggregate => {
                self.insert_repr(id, Repr::Slot(ptr));
            }
            ReprKind::None => {
                self.insert_repr(id, Repr::Unit);
            }
        }
        Ok(())
    }

    fn atomic_storage(ty: &Value) -> Result<(&'static str, &Value), LowerError> {
        abi::check_atomic_element(ty)?;
        let element = req(ty, "element")?;
        let storage = if req_str(element, "kind")? == "bool" {
            "i8"
        } else {
            "i64"
        };
        Ok((storage, element))
    }

    fn atomic_ordering(tier: &str, block_id: &str, id: &str) -> Result<&'static str, LowerError> {
        match tier {
            "seq" => Ok("seq_cst"),
            "relaxed" => Ok("monotonic"),
            _ => Err(unsupported(format!(
                "unsupported atomic tier {} at {}.{}",
                tier, block_id, id
            ))),
        }
    }

    fn lower_atomic(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let ty = req(instr, "type")?.clone();
        let (storage, element) = Self::atomic_storage(&ty)?;
        let element = element.clone();
        let l = self.layout(&element)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, storage, l.align
        ));
        let value_id = req_str(instr, "value")?;
        let operand = self.operand_val(value_id, buf)?;
        let stored = if req_str(&element, "kind")? == "f64" {
            let tmp = self.fresh_temp();
            buf.push_str(&format!("  {} = bitcast double {} to i64\n", tmp, operand));
            tmp
        } else {
            operand
        };
        buf.push_str(&format!(
            "  store {} {}, ptr {}, align {}\n",
            storage, stored, slot, l.align
        ));
        let _ = block_id;
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    fn lower_load_atomic(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let place_id = req_str(instr, "place")?;
        let place_ty = self.value_type(place_id)?;
        let (storage, element) = Self::atomic_storage(&place_ty)?;
        let storage = storage.to_string();
        let element = element.clone();
        let tier = req_str(instr, "tier")?;
        let ordering = Self::atomic_ordering(tier, block_id, id)?;
        let l = self.layout(&element)?;
        let place_ptr = match self.get_repr(place_id)? {
            Repr::Slot(ptr) => ptr,
            _ => {
                return Err(unsupported(format!(
                    "atomic place is not a slot at {}.{}.{}",
                    self.current_fn_id, block_id, id
                )))
            }
        };
        if req_str(&element, "kind")? == "f64" {
            let tmp = self.fresh_temp();
            buf.push_str(&format!(
                "  {} = load atomic {}, ptr {} {}, align {}\n",
                tmp, storage, place_ptr, ordering, l.align
            ));
            buf.push_str(&format!("  %{} = bitcast i64 {} to double\n", id, tmp));
        } else {
            buf.push_str(&format!(
                "  %{} = load atomic {}, ptr {} {}, align {}\n",
                id, storage, place_ptr, ordering, l.align
            ));
        }
        self.insert_repr(id, Repr::Val(format!("%{}", id)));
        Ok(())
    }

    fn lower_store_atomic(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let place_id = req_str(instr, "place")?;
        let place_ty = self.value_type(place_id)?;
        let (storage, element) = Self::atomic_storage(&place_ty)?;
        let storage = storage.to_string();
        let element = element.clone();
        let tier = req_str(instr, "tier")?;
        let ordering = Self::atomic_ordering(tier, block_id, id)?;
        let l = self.layout(&element)?;
        let place_ptr = match self.get_repr(place_id)? {
            Repr::Slot(ptr) => ptr,
            _ => {
                return Err(unsupported(format!(
                    "atomic place is not a slot at {}.{}.{}",
                    self.current_fn_id, block_id, id
                )))
            }
        };
        let value_id = req_str(instr, "value")?;
        let operand = self.scalar_operand(value_id)?;
        let stored = if req_str(&element, "kind")? == "f64" {
            let tmp = self.fresh_temp();
            buf.push_str(&format!("  {} = bitcast double {} to i64\n", tmp, operand));
            tmp
        } else {
            operand
        };
        buf.push_str(&format!(
            "  store atomic {} {}, ptr {} {}, align {}\n",
            storage, stored, place_ptr, ordering, l.align
        ));
        self.insert_repr(id, Repr::Unit);
        Ok(())
    }

    fn lower_cas(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let place_id = req_str(instr, "place")?;
        let place_ty = self.value_type(place_id)?;
        let (storage, element) = Self::atomic_storage(&place_ty)?;
        let storage = storage.to_string();
        let element = element.clone();
        let tier = req_str(instr, "tier")?;
        let ordering = Self::atomic_ordering(tier, block_id, id)?;
        let l = self.layout(&element)?;
        let place_ptr = match self.get_repr(place_id)? {
            Repr::Slot(ptr) => ptr,
            _ => {
                return Err(unsupported(format!(
                    "atomic place is not a slot at {}.{}.{}",
                    self.current_fn_id, block_id, id
                )))
            }
        };
        let expected_id = req_str(instr, "expected")?;
        let desired_id = req_str(instr, "desired")?;
        let mut expected = self.scalar_operand(expected_id)?;
        let mut desired = self.scalar_operand(desired_id)?;
        if req_str(&element, "kind")? == "f64" {
            let tmp_e = self.fresh_temp();
            buf.push_str(&format!(
                "  {} = bitcast double {} to i64\n",
                tmp_e, expected
            ));
            expected = tmp_e;
            let tmp_d = self.fresh_temp();
            buf.push_str(&format!(
                "  {} = bitcast double {} to i64\n",
                tmp_d, desired
            ));
            desired = tmp_d;
        }
        let pair = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = cmpxchg ptr {}, {} {}, {} {} {} {}, align {}\n",
            pair, place_ptr, storage, expected, storage, desired, ordering, ordering, l.align
        ));
        let old = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = extractvalue {{ {}, i1 }} {}, 0\n",
            old, storage, pair
        ));
        let ok = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = icmp eq {} {}, {}\n",
            ok, storage, old, expected
        ));
        buf.push_str(&format!("  %{} = zext i1 {} to i8\n", id, ok));
        self.insert_repr(id, Repr::Val(format!("%{}", id)));
        Ok(())
    }

    fn lower_dispatch(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let callee = req_str(instr, "callee")?;
        let export = metadata::export_fn_entry_by_name(self.module, callee)?;
        let symbol_id = req_str(export, "symbol_id")?;
        let target_fn = metadata::find_function_by_symbol(self.module, symbol_id)?.clone();
        let target_id = req_str(&target_fn, "id")?;
        if !self.fn_symbols.contains_key(target_id) {
            return Err(fail(
                "LLVM-E-ABI",
                format!("dispatch target function {} has no symbol", target_id),
            ));
        }
        let signature = req(export, "signature")?;
        let params = req_array(signature, "params")?.clone();
        let result_ty = req(signature, "result")?.clone();
        let slot_symbol = metadata::dispatch_slot_symbol(&self.module_id, callee)?;
        let grant_indices: BTreeSet<usize> = req_array(&target_fn, "arguments")?
            .iter()
            .enumerate()
            .filter(|(_, a)| is_grant_argument(a))
            .map(|(i, _)| i)
            .collect();
        let _ = block_id;
        self.lower_slot_call(id, instr, &params, &result_ty, &slot_symbol, &grant_indices, buf)
    }

    /// Call an imported exported function through the target module's
    /// dispatch slot (`themis_slot_<module_id>__<export_name>`). The contract
    /// signature comes from `module.imports`; grant parameters are not
    /// represented in the import contract yet, so imported capability
    /// signatures remain outside this increment.
    fn lower_dispatch_external(
        &mut self,
        id: &str,
        instr: &Value,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let module_id = req_str(instr, "module_id")?;
        let export_name = req_str(instr, "export_name")?;
        let export_version = req(instr, "export_version")?.as_i64().unwrap_or(0);
        let contract = import_fn_contract(self.module, module_id, export_name)?;
        if contract.get("export_version").and_then(Value::as_i64) != Some(export_version) {
            return Err(fail(
                "LLVM-E-ABI",
                format!(
                    "imported dispatch target {}.{} version {} does not match contract",
                    module_id, export_name, export_version
                ),
            ));
        }
        let signature = req(contract, "signature")?;
        let params = req_array(signature, "params")?.clone();
        let result_ty = req(signature, "result")?.clone();
        let slot_symbol = metadata::dispatch_slot_symbol(module_id, export_name)?;
        self.external_slot_symbols.insert(slot_symbol.clone());
        let grant_indices: BTreeSet<usize> = BTreeSet::new();
        self.lower_slot_call(id, instr, &params, &result_ty, &slot_symbol, &grant_indices, buf)
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_slot_call(
        &mut self,
        id: &str,
        instr: &Value,
        params: &[Value],
        result_ty: &Value,
        slot_symbol: &str,
        grant_indices: &BTreeSet<usize>,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let fp = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = load ptr, ptr {}, align 8\n",
            fp,
            llvm_symbol_ref(slot_symbol)
        ));
        let arg_ids = req_array(instr, "arguments")?.clone();
        let mut rendered_args = Vec::new();
        for (index, param_ty) in params.iter().enumerate() {
            if grant_indices.contains(&index) {
                continue;
            }
            let l = self.layout(param_ty)?;
            if l.size == 0 {
                continue;
            }
            let arg_id = arg_ids
                .get(index)
                .and_then(Value::as_str)
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "dispatch argument missing"))?;
            let operand = self.param_operand(param_ty, arg_id, buf)?;
            rendered_args.push(operand);
        }
        let args_text = rendered_args.join(", ");
        let ret_layout = self.layout(result_ty)?;
        if ret_layout.size == 0 {
            buf.push_str(&format!("  call void {}({})\n", fp, args_text));
            self.insert_repr(id, Repr::Unit);
            return Ok(());
        }
        match self.ret_abi(result_ty)? {
            RetAbi::Sret(ret_llty) => {
                let slot = format!("%{}.slot", id);
                buf.push_str(&format!(
                    "  {} = alloca {}, align {}\n",
                    slot, ret_llty, ret_layout.align
                ));
                let sep = if args_text.is_empty() { "" } else { ", " };
                buf.push_str(&format!(
                    "  call void {}(ptr sret({}) align {} {}{}{})\n",
                    fp, ret_llty, ret_layout.align, slot, sep, args_text
                ));
                self.insert_repr(id, Repr::Slot(slot));
            }
            RetAbi::Native(ret_llty) => match self.regex_kind(result_ty)? {
                ReprKind::Scalar => {
                    buf.push_str(&format!(
                        "  %{} = call {} {}({})\n",
                        id, ret_llty, fp, args_text
                    ));
                    self.insert_repr(id, Repr::Val(format!("%{}", id)));
                }
                ReprKind::Aggregate => {
                    let tmp = self.fresh_temp();
                    buf.push_str(&format!(
                        "  {} = call {} {}({})\n",
                        tmp, ret_llty, fp, args_text
                    ));
                    let slot = format!("%{}.slot", id);
                    buf.push_str(&format!(
                        "  {} = alloca {}, align {}\n",
                        slot, ret_llty, ret_layout.align
                    ));
                    buf.push_str(&format!(
                        "  store {} {}, ptr {}, align {}\n",
                        ret_llty, tmp, slot, ret_layout.align
                    ));
                    self.insert_repr(id, Repr::Slot(slot));
                }
                ReprKind::None => {
                    buf.push_str(&format!("  call void {}({})\n", fp, args_text));
                    self.insert_repr(id, Repr::Unit);
                }
            },
        }
        Ok(())
    }

    fn resolve_call_target(&self, callee: &str) -> Result<Value, LowerError> {
        let functions = req_array(self.module, "functions")?;
        for function in functions {
            if function.get("id").and_then(Value::as_str) == Some(callee) {
                return Ok(function.clone());
            }
        }
        let metadata = req(self.module, "metadata")?;
        let specs = metadata
            .get("specializations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for spec in specs {
            if spec.get("identity").and_then(Value::as_str) == Some(callee) {
                let symbol_id = req_str(&spec, "symbol_id")?;
                return metadata::find_function_by_symbol(self.module, symbol_id).cloned();
            }
        }
        Err(fail(
            "LLVM-E-ABI",
            format!("unresolved call callee {}", callee),
        ))
    }

    /// DB-0.1 5.2: entering a call beyond 256 nested frames traps VM-08. The
    /// depth counter is one module global; the guard runs before the call and
    /// the matching decrement runs after the call returns.
    fn emit_depth_enter(&mut self, id: &str, buf: &mut String) -> Result<(), LowerError> {
        let info = self
            .depth_checks
            .get(&self.current_fn_id)
            .cloned()
            .ok_or_else(|| {
                fail(
                    "LLVM-E-VALIDATION",
                    format!(
                        "no call-depth runtime check for function {} at call {}",
                        self.current_fn_id, id
                    ),
                )
            })?;
        let loaded = self.fresh_temp();
        let next = self.fresh_temp();
        let over = self.fresh_temp();
        let k = self.trap_counter;
        self.trap_counter += 1;
        buf.push_str(&format!(
            "  {} = load i64, ptr @themis_rt_call_depth, align 8\n",
            loaded
        ));
        buf.push_str(&format!("  {} = add i64 {}, 1\n", next, loaded));
        buf.push_str(&format!(
            "  store i64 {}, ptr @themis_rt_call_depth, align 8\n",
            next
        ));
        match self.depth_budget {
            Some(limit) => {
                // THEMIS-LANG-LDS-001 section 4.6: a call that would exceed
                // the declared recursion depth budget fails closed as a
                // resource_exhaustion panic.
                buf.push_str(&format!("  {} = icmp sgt i64 {}, {}\n", over, next, limit));
            }
            None => {
                // Legacy DB-0.1 5.2 call-depth bound (256 nested frames) for
                // hand-written TIR without recursion_budget metadata.
                buf.push_str(&format!("  {} = icmp sge i64 {}, 256\n", over, next));
            }
        }
        buf.push_str(&format!(
            "  br i1 {}, label %depth.trap.{}, label %depth.ok.{}\n",
            over, k, k
        ));
        buf.push_str(&format!("depth.trap.{}:\n", k));
        buf.push_str(&format!(
            "  call void @themis_rt_panic(i64 ptrtoint (ptr {} to i64), i64 {})\n",
            llvm_symbol_ref(&info.record_symbol),
            info.record_len
        ));
        buf.push_str("  unreachable\n");
        buf.push_str(&format!("depth.ok.{}:\n", k));
        self.depth_used = true;
        self.panic_used = true;
        Ok(())
    }

    fn emit_depth_exit(&mut self, buf: &mut String) {
        let loaded = self.fresh_temp();
        let prev = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = load i64, ptr @themis_rt_call_depth, align 8\n",
            loaded
        ));
        buf.push_str(&format!("  {} = sub i64 {}, 1\n", prev, loaded));
        buf.push_str(&format!(
            "  store i64 {}, ptr @themis_rt_call_depth, align 8\n",
            prev
        ));
    }

    fn host_param_accepts(host_type: HostType, tir_kind: &str) -> bool {
        match host_type {
            // A first-class function value (`fn (...) -> ...`) is an integer-class
            // pointer at the ABI boundary: a bound host call passing a function
            // value passes its address as i64 (ptrtoint at the call site).
            HostType::I64 => matches!(tir_kind, "i64" | "capability" | "fn"),
            HostType::I32 => tir_kind == "i64",
            HostType::Text => tir_kind == "text",
            HostType::Void => false,
        }
    }

    fn host_type_name(host_type: HostType) -> &'static str {
        match host_type {
            HostType::I64 => "i64",
            HostType::I32 => "i32",
            HostType::Text => "text",
            HostType::Void => "void",
        }
    }

    /// Rewrites an intra-module `call` whose callee `(module_id,
    /// display_name)` matches a host binding to a direct call of the bound host
    /// runtime symbol. `dispatch` call sites are not rewritten (see the
    /// `host_bindings` module docs). The bound function's body still lowers
    /// normally; reopening condition: skip bodies when stdlib sources
    /// distinguish intrinsics from ordinary functions.
    fn lower_bound_call(
        &mut self,
        id: &str,
        instr: &Value,
        target: &Value,
        binding: &HostBinding,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let target_id = req_str(target, "id")?.to_string();
        let mismatch = |detail: String| {
            LowerError::new(
                "LLVM-E-BINDINGS-SIGNATURE",
                format!(
                    "host binding {}.{} at function {} call {}: {}",
                    binding.module_id, binding.function, target_id, id, detail
                ),
            )
        };
        let signature = req(target, "signature")?;
        let declared_params = req_array(signature, "params")?;
        if declared_params.len() != binding.params.len() {
            return Err(mismatch(format!(
                "callee declares {} params but binding has {}",
                declared_params.len(),
                binding.params.len()
            )));
        }
        for (index, param_ty) in declared_params.iter().enumerate() {
            let kind = req_str(param_ty, "kind")?;
            let expected = binding.params[index];
            if !Self::host_param_accepts(expected, kind) {
                return Err(mismatch(format!(
                    "callee param {} has TIR kind {} but binding param type is {}",
                    index,
                    kind,
                    Self::host_type_name(expected)
                )));
            }
        }
        let declared_result = req_str(req(signature, "result")?, "kind")?;
        match (&binding.result, declared_result) {
            (HostType::Void, "unit") => {}
            (HostType::I64 | HostType::I32, "i64") => {}
            (HostType::Text, _) => {
                return Err(mismatch("binding result type cannot be text".to_string()));
            }
            (expected, actual) => {
                let expected = match expected {
                    HostType::Void => "unit",
                    HostType::I64 | HostType::I32 => "i64",
                    HostType::Text => "text",
                };
                return Err(mismatch(format!(
                    "callee result kind {} does not match binding result ({})",
                    actual, expected
                )));
            }
        }
        let arg_ids = req_array(instr, "arguments")?;
        if arg_ids.len() != binding.params.len() {
            return Err(mismatch(format!(
                "call has {} arguments but binding has {} params",
                arg_ids.len(),
                binding.params.len()
            )));
        }
        let mut arg_names = Vec::with_capacity(arg_ids.len());
        for (index, arg) in arg_ids.iter().enumerate() {
            let arg_id = arg.as_str().ok_or_else(|| {
                fail(
                    "LLVM-E-VALIDATION",
                    format!("call argument {} is not a value id", index),
                )
            })?;
            let arg_ty = self.value_type(arg_id)?;
            let kind = req_str(&arg_ty, "kind")?;
            let expected = binding.params[index];
            if !Self::host_param_accepts(expected, kind) {
                return Err(mismatch(format!(
                    "argument {} has TIR kind {} but binding param type is {}",
                    index,
                    kind,
                    Self::host_type_name(expected)
                )));
            }
            arg_names.push(arg_id);
        }
        let instr_result = req_str(req(instr, "type")?, "kind")?;
        match (&binding.result, instr_result) {
            (HostType::Void, "unit") => {}
            (HostType::I64 | HostType::I32, "i64") => {}
            (HostType::Text, _) => {
                return Err(mismatch("binding result type cannot be text".to_string()));
            }
            (expected, actual) => {
                let expected = match expected {
                    HostType::Void => "unit",
                    HostType::I64 | HostType::I32 => "i64",
                    HostType::Text => "text",
                };
                return Err(mismatch(format!(
                    "call result kind {} does not match binding result ({})",
                    actual, expected
                )));
            }
        }

        let mut rendered_args = Vec::with_capacity(binding.abi_register_count());
        let mut param_lltys = Vec::with_capacity(binding.abi_register_count());
        for (index, host_type) in binding.params.iter().enumerate() {
            let arg_id = arg_names[index];
            match host_type {
                HostType::I64 => {
                    let operand = self.scalar_operand(arg_id)?;
                    let arg_kind = self
                        .value_type(arg_id)?
                        .get("kind")
                        .and_then(Value::as_str)
                        .map(|kind| kind.to_string())
                        .unwrap_or_default();
                    if arg_kind == "fn" {
                        // fn values and fn-typed parameters are opaque ptr SSA
                        // values; the bound i64 parameter receives the function
                        // address as an i64 register (ABI section 1.3).
                        let raw = self.fresh_temp();
                        buf.push_str(&format!("  {} = ptrtoint ptr {} to i64\n", raw, operand));
                        param_lltys.push("i64".to_string());
                        rendered_args.push(format!("i64 {}", raw));
                    } else {
                        param_lltys.push("i64".to_string());
                        rendered_args.push(format!("i64 {}", operand));
                    }
                }
                HostType::I32 => {
                    let operand = self.scalar_operand(arg_id)?;
                    param_lltys.push("i32".to_string());
                    let tmp = self.fresh_temp();
                    buf.push_str(&format!("  {} = trunc i64 {} to i32\n", tmp, operand));
                    rendered_args.push(format!("i32 {}", tmp));
                }
                HostType::Text => {
                    let slot = match self.get_repr(arg_id)? {
                        Repr::Slot(slot) => slot,
                        _ => {
                            return Err(mismatch(
                                "text argument requires text value repr".to_string(),
                            ));
                        }
                    };
                    let (ptr, len) = self.load_text_parts(&slot, buf)?;
                    param_lltys.push("ptr".to_string());
                    param_lltys.push("i64".to_string());
                    rendered_args.push(format!("ptr {}", ptr));
                    rendered_args.push(format!("i64 {}", len));
                }
                HostType::Void => {
                    return Err(mismatch("binding param type cannot be void".to_string()));
                }
            }
        }
        if rendered_args.len() != binding.abi_register_count()
            || param_lltys.len() != binding.abi_register_count()
        {
            return Err(mismatch(format!(
                "binding has {} ABI register arguments",
                binding.abi_register_count()
            )));
        }
        let ret_llty = match binding.result {
            HostType::Void => "void",
            HostType::I64 => "i64",
            HostType::I32 => "i32",
            HostType::Text => {
                return Err(mismatch("binding result type cannot be text".to_string()));
            }
        };
        self.bound_decls.insert(
            binding.host_symbol.clone(),
            (ret_llty.to_string(), param_lltys),
        );
        let args_text = rendered_args.join(", ");
        let sym_ref = llvm_symbol_ref(&binding.host_symbol);
        self.emit_depth_enter(id, buf)?;
        match binding.result {
            HostType::Void => {
                buf.push_str(&format!("  call void {}({})\n", sym_ref, args_text));
                self.emit_depth_exit(buf);
                self.insert_repr(id, Repr::Unit);
            }
            HostType::I64 => {
                buf.push_str(&format!(
                    "  %{} = call i64 {}({})\n",
                    id, sym_ref, args_text
                ));
                self.emit_depth_exit(buf);
                self.insert_repr(id, Repr::Val(format!("%{}", id)));
            }
            HostType::I32 => {
                buf.push_str(&format!(
                    "  %{}.raw = call i32 {}({})\n",
                    id, sym_ref, args_text
                ));
                buf.push_str(&format!("  %{} = zext i32 %{}.raw to i64\n", id, id));
                self.emit_depth_exit(buf);
                self.insert_repr(id, Repr::Val(format!("%{}", id)));
            }
            HostType::Text => {
                return Err(mismatch("binding result type cannot be text".to_string()));
            }
        }
        Ok(())
    }

    fn lower_call(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let callee = req_str(instr, "callee")?;
        let target = self.resolve_call_target(callee)?;
        let display_name = req_str(&target, "display_name")?.to_string();
        let binding = self
            .host_bindings
            .iter()
            .find(|binding| binding.module_id == self.module_id && binding.function == display_name)
            .cloned();
        if let Some(binding) = binding {
            return self.lower_bound_call(id, instr, &target, &binding, buf);
        }
        let signature = req(&target, "signature")?;
        if signature_contains_param(signature) {
            return Err(unsupported(format!(
                "call to param-typed function {} at {}.{}.{}",
                callee, self.current_fn_id, block_id, id
            )));
        }
        let target_id = req_str(&target, "id")?;
        let symbol = self
            .fn_symbols
            .get(target_id)
            .cloned()
            .ok_or_else(|| fail("LLVM-E-ABI", "call target has no symbol"))?;
        let params = req_array(signature, "params")?.clone();
        let grant_indices: BTreeSet<usize> = req_array(&target, "arguments")?
            .iter()
            .enumerate()
            .filter(|(_, a)| is_grant_argument(a))
            .map(|(i, _)| i)
            .collect();
        let arg_ids = req_array(instr, "arguments")?.clone();
        let mut rendered_args = Vec::new();
        for (index, param_ty) in params.iter().enumerate() {
            if grant_indices.contains(&index) {
                continue;
            }
            let l = self.layout(param_ty)?;
            if l.size == 0 {
                continue;
            }
            let arg_id = arg_ids
                .get(index)
                .and_then(Value::as_str)
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "call argument missing"))?;
            let operand = self.param_operand(param_ty, arg_id, buf)?;
            rendered_args.push(operand);
        }
        let args_text = rendered_args.join(", ");
        let result_ty = req(instr, "type")?.clone();
        let ret_layout = self.layout(&result_ty)?;
        let sym_ref = llvm_symbol_ref(&symbol);
        let ret_abi = if ret_layout.size == 0 {
            None
        } else {
            Some(self.ret_abi(&result_ty)?)
        };
        // Allocate the sret/aggregate result slot before the depth guard so the
        // alloca stays in the entry block (fixed frame offset) and only the
        // call itself follows the guard.
        let mut sret_llty = None;
        let mut sret_slot = None;
        let mut agg_ret_llty = None;
        let mut agg_slot = None;
        match &ret_abi {
            Some(RetAbi::Sret(llty)) => {
                let slot = format!("%{}.slot", id);
                buf.push_str(&format!(
                    "  {} = alloca {}, align {}\n",
                    slot, llty, ret_layout.align
                ));
                sret_llty = Some(llty.clone());
                sret_slot = Some(slot);
            }
            Some(RetAbi::Native(llty)) => {
                if self.regex_kind(&result_ty)? == ReprKind::Aggregate {
                    let slot = format!("%{}.slot", id);
                    buf.push_str(&format!(
                        "  {} = alloca {}, align {}\n",
                        slot, llty, ret_layout.align
                    ));
                    agg_ret_llty = Some(llty.clone());
                    agg_slot = Some(slot);
                }
            }
            None => {}
        }
        // The depth guard runs after argument/sret setup and immediately
        // before the actual call.
        self.emit_depth_enter(id, buf)?;
        if ret_layout.size == 0 {
            buf.push_str(&format!("  call void {}({})\n", sym_ref, args_text));
            self.emit_depth_exit(buf);
            self.insert_repr(id, Repr::Unit);
            return Ok(());
        }
        match ret_abi.unwrap() {
            RetAbi::Sret(ret_llty) => {
                let slot = sret_slot.unwrap();
                let sep = if args_text.is_empty() { "" } else { ", " };
                buf.push_str(&format!(
                    "  call void {}(ptr sret({}) align {} {}{}{})\n",
                    sym_ref,
                    sret_llty.unwrap(),
                    ret_layout.align,
                    slot,
                    sep,
                    args_text
                ));
                let _ = ret_llty;
                self.emit_depth_exit(buf);
                self.insert_repr(id, Repr::Slot(slot));
            }
            RetAbi::Native(ret_llty) => match self.regex_kind(&result_ty)? {
                ReprKind::Scalar => {
                    buf.push_str(&format!(
                        "  %{} = call {} {}({})\n",
                        id, ret_llty, sym_ref, args_text
                    ));
                    self.emit_depth_exit(buf);
                    self.insert_repr(id, Repr::Val(format!("%{}", id)));
                }
                ReprKind::Aggregate => {
                    let tmp = self.fresh_temp();
                    buf.push_str(&format!(
                        "  {} = call {} {}({})\n",
                        tmp, ret_llty, sym_ref, args_text
                    ));
                    let slot = agg_slot.unwrap();
                    let _ = agg_ret_llty;
                    buf.push_str(&format!(
                        "  store {} {}, ptr {}, align {}\n",
                        ret_llty, tmp, slot, ret_layout.align
                    ));
                    self.emit_depth_exit(buf);
                    self.insert_repr(id, Repr::Slot(slot));
                }
                ReprKind::None => {
                    buf.push_str(&format!("  call void {}({})\n", sym_ref, args_text));
                    self.emit_depth_exit(buf);
                    self.insert_repr(id, Repr::Unit);
                }
            },
        }
        Ok(())
    }

    /// `fn_ref`: the address of a module function as a first-class function
    /// value. Function values are opaque `ptr` scalars; the address is
    /// materialised through `ptrtoint`/`inttoptr` so it lives in an SSA
    /// register and can be passed, stored and called indirectly.
    fn lower_fn_ref(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let target_id = req_str(instr, "symbol")?;
        let symbol = self.fn_symbols.get(target_id).cloned().ok_or_else(|| {
            fail(
                "LLVM-E-ABI",
                format!("fn_ref target {} has no symbol", target_id),
            )
        })?;
        let raw = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = ptrtoint ptr {} to i64\n",
            raw,
            llvm_symbol_ref(&symbol)
        ));
        buf.push_str(&format!("  %{} = inttoptr i64 {} to ptr\n", id, raw));
        let _ = block_id;
        self.insert_repr(id, Repr::Val(format!("%{}", id)));
        Ok(())
    }

    /// `call_indirect`: a call through a first-class function value. The
    /// callee operand has a static `fn (...)` type that supplies the parameter
    /// and result types; the argument ABI coercion and sret/aggregate result
    /// handling mirror the direct `call` lowering.
    fn lower_call_indirect(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let callee_id = req_str(instr, "callee")?;
        let callee_ty = self.value_type(callee_id)?;
        if callee_ty.get("kind").and_then(Value::as_str) != Some("fn") {
            return Err(fail(
                "LLVM-E-VALIDATION",
                format!(
                    "call_indirect callee is not a fn value at {}.{}.{}",
                    self.current_fn_id, block_id, id
                ),
            ));
        }
        let callee = self.operand_val(callee_id, buf)?;
        let params = req_array(&callee_ty, "params")?.clone();
        let arg_ids = req_array(instr, "arguments")?.clone();
        let mut rendered_args = Vec::new();
        for (index, param_ty) in params.iter().enumerate() {
            let l = self.layout(param_ty)?;
            if l.size == 0 {
                continue;
            }
            let arg_id = arg_ids
                .get(index)
                .and_then(Value::as_str)
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "call_indirect argument missing"))?;
            let operand = self.param_operand(param_ty, arg_id, buf)?;
            rendered_args.push(operand);
        }
        let args_text = rendered_args.join(", ");
        let result_ty = req(instr, "type")?.clone();
        let ret_layout = self.layout(&result_ty)?;
        let ret_abi = if ret_layout.size == 0 {
            None
        } else {
            Some(self.ret_abi(&result_ty)?)
        };
        let mut sret_slot = None;
        let mut agg_slot = None;
        match &ret_abi {
            Some(RetAbi::Sret(llty)) => {
                let slot = format!("%{}.slot", id);
                buf.push_str(&format!(
                    "  {} = alloca {}, align {}\n",
                    slot, llty, ret_layout.align
                ));
                sret_slot = Some(slot);
            }
            Some(RetAbi::Native(llty)) => {
                if self.regex_kind(&result_ty)? == ReprKind::Aggregate {
                    let slot = format!("%{}.slot", id);
                    buf.push_str(&format!(
                        "  {} = alloca {}, align {}\n",
                        slot, llty, ret_layout.align
                    ));
                    agg_slot = Some(slot);
                }
            }
            None => {}
        }
        if ret_layout.size == 0 {
            buf.push_str(&format!("  call void {}({})\n", callee, args_text));
            self.insert_repr(id, Repr::Unit);
            return Ok(());
        }
        match ret_abi.unwrap() {
            RetAbi::Sret(ret_llty) => {
                let slot = sret_slot.unwrap();
                let sep = if args_text.is_empty() { "" } else { ", " };
                buf.push_str(&format!(
                    "  call void {}(ptr sret({}) align {} {}{}{})\n",
                    callee, ret_llty, ret_layout.align, slot, sep, args_text
                ));
                self.insert_repr(id, Repr::Slot(slot));
            }
            RetAbi::Native(ret_llty) => match self.regex_kind(&result_ty)? {
                ReprKind::Scalar => {
                    buf.push_str(&format!(
                        "  %{} = call {} {}({})\n",
                        id, ret_llty, callee, args_text
                    ));
                    self.insert_repr(id, Repr::Val(format!("%{}", id)));
                }
                ReprKind::Aggregate => {
                    let tmp = self.fresh_temp();
                    buf.push_str(&format!(
                        "  {} = call {} {}({})\n",
                        tmp, ret_llty, callee, args_text
                    ));
                    let slot = agg_slot.unwrap();
                    buf.push_str(&format!(
                        "  store {} {}, ptr {}, align {}\n",
                        ret_llty, tmp, slot, ret_layout.align
                    ));
                    self.insert_repr(id, Repr::Slot(slot));
                }
                ReprKind::None => {
                    buf.push_str(&format!("  call void {}({})\n", callee, args_text));
                    self.insert_repr(id, Repr::Unit);
                }
            },
        }
        Ok(())
    }

    /// Render one call argument under the ARM64 ABI profile coercion.
    fn param_operand(
        &mut self,
        param_ty: &Value,
        arg_id: &str,
        buf: &mut String,
    ) -> Result<String, LowerError> {
        let l = self.layout(param_ty)?;
        match self.param_abi(param_ty)? {
            ParamAbi::ByAddress => {
                // ABI-07: pass the address of a caller-owned copy of the value.
                let src = self.place_ptr(arg_id, buf)?;
                let llty = self.llty(param_ty)?;
                let copy = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = alloca {}, align {}\n",
                    copy, llty, l.align
                ));
                let tmp = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = load {}, ptr {}, align {}\n",
                    tmp, llty, src, l.align
                ));
                buf.push_str(&format!(
                    "  store {} {}, ptr {}, align {}\n",
                    llty, tmp, copy, l.align
                ));
                Ok(format!("ptr {}", copy))
            }
            ParamAbi::IntPair => {
                let ptr = self.place_ptr(arg_id, buf)?;
                let tmp = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = load [2 x i64], ptr {}, align {}\n",
                    tmp, ptr, l.align
                ));
                Ok(format!("[2 x i64] {}", tmp))
            }
            ParamAbi::Native(llty) => {
                let operand = self.operand_val(arg_id, buf)?;
                Ok(format!("{} {}", llty, operand))
            }
        }
    }

    fn lower_constructor(
        &mut self,
        id: &str,
        kind: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let ty = req(instr, "type")?.clone();
        let l = self.layout(&ty)?;
        let llty = self.llty(&ty)?;
        let slot = format!("%{}.slot", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            slot, llty, l.align
        ));
        let (tag, payload_ty, has_payload) = match kind {
            "ok" => (0i64, req(&ty, "ok")?.clone(), true),
            "err" => (1i64, req(&ty, "error")?.clone(), true),
            "some" => (1i64, req(&ty, "element")?.clone(), true),
            "none" => (0i64, req(&ty, "element")?.clone(), false),
            _ => {
                return Err(unsupported(format!(
                    "unsupported sum constructor {} at {}.{}.{}",
                    kind, self.current_fn_id, block_id, id
                )))
            }
        };
        buf.push_str(&format!("  store i64 {}, ptr {}, align 8\n", tag, slot));
        if has_payload {
            let pl = self.layout(&payload_ty)?;
            if pl.size > 0 {
                let value_id = req_str(instr, "value")?;
                let operand = self.operand_val(value_id, buf)?;
                self.store_at_offset(&slot, 8, &payload_ty, &operand, pl.align, buf)?;
            }
        }
        self.insert_repr(id, Repr::Slot(slot));
        Ok(())
    }

    fn load_payload_at(
        &mut self,
        id: &str,
        scrutinee_id: &str,
        offset: u64,
        ty: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let l = self.layout(ty)?;
        if l.size == 0 {
            self.insert_repr(id, Repr::Unit);
            return Ok(());
        }
        let scrutinee = match self.get_repr(scrutinee_id)? {
            Repr::Slot(ptr) => ptr,
            _ => {
                return Err(unsupported(format!(
                    "payload scrutinee is not a slot at {}.{}.{}",
                    self.current_fn_id, block_id, id
                )))
            }
        };
        let ptr = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = getelementptr inbounds i8, ptr {}, i64 {}\n",
            ptr, scrutinee, offset
        ));
        match self.regex_kind(ty)? {
            ReprKind::Scalar => {
                let llty = self.llty(ty)?;
                buf.push_str(&format!(
                    "  %{} = load {}, ptr {}, align {}\n",
                    id, llty, ptr, l.align
                ));
                self.insert_repr(id, Repr::Val(format!("%{}", id)));
            }
            ReprKind::Aggregate => {
                self.insert_repr(id, Repr::Slot(ptr));
            }
            ReprKind::None => {
                self.insert_repr(id, Repr::Unit);
            }
        }
        Ok(())
    }

    fn lower_payload(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let scrutinee_id = req_str(instr, "scrutinee")?;
        let case = req_str(instr, "case")?;
        let ty = req(instr, "type")?.clone();
        match case {
            "ok" | "err" | "some" => {}
            _ => {
                return Err(unsupported(format!(
                    "unsupported payload case {} at {}.{}.{}",
                    case, self.current_fn_id, block_id, id
                )))
            }
        }
        self.load_payload_at(id, scrutinee_id, 8, &ty, block_id, buf)
    }

    fn lower_variant_payload(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let scrutinee_id = req_str(instr, "scrutinee")?;
        let scrut_ty = self.value_type(scrutinee_id)?;
        let enum_name = req_str(&scrut_ty, "name")?.to_string();
        let variant_name = req_str(instr, "variant")?.to_string();
        let decl = abi::find_enum_decl(self.module, &enum_name)?
            .ok_or_else(|| {
                fail(
                    "LLVM-E-ABI",
                    format!("unresolved enum declaration {}", enum_name),
                )
            })?
            .clone();
        let generic_names: Vec<String> = decl
            .get("generic_params")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("name").and_then(Value::as_str))
                    .map(|name| name.to_string())
                    .collect()
            })
            .unwrap_or_default();
        let type_args = scrut_ty
            .get("args")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut mapping = BTreeMap::new();
        for (name, arg) in generic_names.into_iter().zip(type_args.into_iter()) {
            mapping.insert(name, arg);
        }
        let variants = req_array(&decl, "variants")?.clone();
        let mut payload_types: Option<Vec<Value>> = None;
        for variant in variants {
            if variant.get("name").and_then(Value::as_str) == Some(variant_name.as_str()) {
                let payload = variant
                    .get("payload")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                payload_types = Some(
                    payload
                        .iter()
                        .map(|ty| abi::substitute_type(ty, &mapping))
                        .collect(),
                );
                break;
            }
        }
        let payload_types = payload_types.ok_or_else(|| {
            fail(
                "LLVM-E-ABI",
                format!(
                    "variant {} not found in enum {} at {}.{}.{}",
                    variant_name, enum_name, self.current_fn_id, block_id, id
                ),
            )
        })?;
        let layouts: Vec<Layout> = payload_types
            .iter()
            .map(|t| self.layout(t))
            .collect::<Result<_, _>>()?;
        let offsets = tuple_offsets_for(&layouts);
        let index = req(instr, "index")?
            .as_i64()
            .filter(|index| *index >= 0)
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "variant_payload index"))?
            as usize;
        let payload_offset = *offsets
            .get(index)
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "variant_payload index out of range"))?;
        let ty = req(instr, "type")?.clone();
        self.load_payload_at(id, scrutinee_id, 8 + payload_offset, &ty, block_id, buf)
    }

    fn lower_scrutinee_field(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let scrutinee_id = req_str(instr, "scrutinee")?;
        let scrutinee_ty = self.value_type(scrutinee_id)?;
        let path = req_array(instr, "path")?.clone();
        let mut current_ty = scrutinee_ty;
        let mut offset = 0u64;
        for step in path {
            let name = step
                .as_str()
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "scrutinee_field path step"))?;
            let offsets = abi::field_offsets_in(&current_ty, Some(self.module))?;
            let step_offset = offsets
                .iter()
                .find(|(field, _)| field == name)
                .map(|(_, offset)| *offset)
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "scrutinee_field step not found"))?;
            offset = offset
                .checked_add(step_offset)
                .ok_or_else(|| fail("LLVM-E-ABI", "scrutinee_field offset overflow"))?;
            current_ty = Self::field_type_by_name(&current_ty, name)?;
        }
        let ty = req(instr, "type")?.clone();
        self.load_payload_at(id, scrutinee_id, offset, &ty, block_id, buf)
    }

    fn lower_panic(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let check_id = req_str(instr, "runtime_check_id")?.to_string();
        let entries = self
            .module
            .get("runtime_checks")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let raw = entries
            .iter()
            .find(|entry| entry.get("check_id").and_then(Value::as_str) == Some(check_id.as_str()))
            .ok_or_else(|| {
                fail(
                    "LLVM-E-VALIDATION",
                    format!("runtime check {} not found", check_id),
                )
            })?;
        let point = req(raw, "program_point")?;
        if req_str(point, "function")? != self.current_fn_id {
            return Err(fail(
                "LLVM-E-VALIDATION",
                format!(
                    "runtime check {} is not attributed to function {}",
                    check_id, self.current_fn_id
                ),
            ));
        }
        let termination = req_str(instr, "termination")?;
        if termination != "abort" {
            return Err(unsupported("termination unwind unsupported"));
        }
        let behavior = req_str(raw, "failure_behavior")?;
        if !matches!(behavior, "trap" | "panic_record" | "abort") {
            return Err(unsupported(format!(
                "panic failure_behavior {} unsupported",
                behavior
            )));
        }
        let info = self
            .runtime_by_check
            .get(&check_id)
            .cloned()
            .ok_or_else(|| {
                fail(
                    "LLVM-E-VALIDATION",
                    format!("runtime check {} has no lowered record", check_id),
                )
            })?;
        buf.push_str(&format!(
            "  call void @themis_rt_panic(i64 ptrtoint (ptr {} to i64), i64 {})\n",
            llvm_symbol_ref(&info.record_symbol),
            info.record_len
        ));
        self.panic_used = true;
        self.insert_repr(id, Repr::Unit);
        let _ = block_id;
        Ok(())
    }

    /// Resolve a module `conversion_relations` entry by id (TIR 0.0.7 §1.2.5).
    fn conversion_relation(&self, rel_id: &str) -> Result<(Value, Value), LowerError> {
        let entries = self
            .module
            .get("conversion_relations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let entry = entries
            .iter()
            .find(|entry| entry.get("id").and_then(Value::as_str) == Some(rel_id))
            .ok_or_else(|| {
                fail(
                    "LLVM-E-VALIDATION",
                    format!("conversion relation {} not found", rel_id),
                )
            })?;
        Ok((req(entry, "from")?.clone(), req(entry, "to")?.clone()))
    }

    /// Lower `convert` (TIR 0.0.7 §1.6.2, DR-LDS-O08). Only identity relations
    /// (`from == to`) are lowered: the value is unchanged and the result takes
    /// the target-type `Repr` form (scalar value, aggregate slot pointer or
    /// Unit). Aggregates reuse the operand slot pointer exactly like `let`
    /// and `move` (TIR values are immutable SSA values), so text/Result fat
    /// values are copied by representation rather than re-materialised.
    /// A non-identity relation is declared user code (`impl Convert ...
    /// convert_err`) and has no lowering yet, so it fails closed with
    /// `LLVM-E-CONVERT-UNSUPPORTED` instead of silently acting as identity.
    /// Reopening: emit the declared `convert_err` call when lowering gains
    /// cross-function conversion calls.
    fn lower_convert(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let operand_id = req_str(instr, "operand")?;
        let rel_id = req_str(instr, "conversion_relation_id")?;
        let ty = req(instr, "type")?.clone();
        let (from, to) = self.conversion_relation(rel_id)?;
        if from != to {
            return Err(fail(
                "LLVM-E-CONVERT-UNSUPPORTED",
                format!(
                    "non-identity conversion relation {} is not supported at {}.{}.{}",
                    rel_id, self.current_fn_id, block_id, id
                ),
            ));
        }
        let operand_ty = self.value_type(operand_id)?;
        if operand_ty != from || ty != to {
            return Err(fail(
                "LLVM-E-VALIDATION",
                format!(
                    "identity conversion types do not match relation {} at {}.{}.{}",
                    rel_id, self.current_fn_id, block_id, id
                ),
            ));
        }
        let l = self.layout(&ty)?;
        if l.size == 0 {
            self.insert_repr(id, Repr::Unit);
            return Ok(());
        }
        let repr = self.normalize_identity_repr(operand_id, &ty, l.align, buf)?;
        self.insert_repr(id, repr);
        Ok(())
    }

    /// Normalise an identity-converted value into the `Repr` form of the
    /// target type: scalar operands stay scalar, aggregate operands stay slot
    /// pointers, zero-sized targets are `Unit`. The defensive Scalar/Slot and
    /// Aggregate/Val pairs materialise the missing form so the result always
    /// matches the target-type representation.
    fn normalize_identity_repr(
        &mut self,
        operand_id: &str,
        ty: &Value,
        align: u64,
        buf: &mut String,
    ) -> Result<Repr, LowerError> {
        let repr = self.get_repr(operand_id)?;
        match self.regex_kind(ty)? {
            ReprKind::Scalar => match repr {
                Repr::Val(value) => Ok(Repr::Val(value)),
                Repr::Slot(ptr) => {
                    let llty = self.llty(ty)?;
                    let tmp = self.fresh_temp();
                    buf.push_str(&format!(
                        "  {} = load {}, ptr {}, align {}\n",
                        tmp, llty, ptr, align
                    ));
                    Ok(Repr::Val(tmp))
                }
                Repr::Unit => Err(fail(
                    "LLVM-E-VALIDATION",
                    format!("zero-sized operand {} for scalar target", operand_id),
                )),
            },
            ReprKind::Aggregate => match repr {
                Repr::Slot(ptr) => Ok(Repr::Slot(ptr)),
                Repr::Val(_) => {
                    let ptr = self.place_ptr(operand_id, buf)?;
                    Ok(Repr::Slot(ptr))
                }
                Repr::Unit => Err(fail(
                    "LLVM-E-VALIDATION",
                    format!("zero-sized operand {} for aggregate target", operand_id),
                )),
            },
            ReprKind::None => Ok(Repr::Unit),
        }
    }

    /// Lower `propagate` (TIR 0.0.7 §1.6.2, DR-ASR-D16): the operand carries a
    /// `Result<T, E>` or `Option<T>`. The success tag (ok = 0, some = 1) loads
    /// the ok/element payload as the instruction result; the failure tag
    /// returns from the enclosing function through the D-16
    /// `result_failure_return` path, building the `Err`/`None` value of the
    /// function return type with the identity-converted error payload (bytes
    /// copied from operand slot offset 8, mirrored from `lower_constructor`).
    /// Only identity relations (`from == to`) are lowered; a declared
    /// non-identity relation fails closed with `LLVM-E-CONVERT-UNSUPPORTED`
    /// (reopening: emit the `convert_err` call when lowering supports it).
    /// An early return inside a handle-owning region destroys the region
    /// handle first, mirroring the region-exit `arena_destroy` emitted for a
    /// `return` terminator.
    fn lower_propagate(
        &mut self,
        id: &str,
        instr: &Value,
        block_id: &str,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let operand_id = req_str(instr, "operand")?;
        let rel_id = req_str(instr, "conversion_relation_id")?;
        let ty = req(instr, "type")?.clone();
        let (from, to) = self.conversion_relation(rel_id)?;
        if from != to {
            return Err(fail(
                "LLVM-E-CONVERT-UNSUPPORTED",
                format!(
                    "non-identity conversion relation {} is not supported at {}.{}.{}",
                    rel_id, self.current_fn_id, block_id, id
                ),
            ));
        }
        let operand_ty = self.value_type(operand_id)?;
        let operand_kind = req_str(&operand_ty, "kind")?.to_string();
        let return_ty = self.current_result_ty.clone();
        let return_kind = req_str(&return_ty, "kind")?.to_string();
        let ok_tag = match operand_kind.as_str() {
            "result" => {
                if return_kind != "result"
                    || req(&return_ty, "ok")? != &ty
                    || req(&operand_ty, "ok")? != &ty
                    || req(&operand_ty, "error")? != &from
                    || req(&return_ty, "error")? != &to
                {
                    return Err(fail(
                        "LLVM-E-VALIDATION",
                        format!(
                            "propagate return types do not match the operand at {}.{}.{}",
                            self.current_fn_id, block_id, id
                        ),
                    ));
                }
                0i64
            }
            "option" => {
                if return_kind != "option"
                    || req(&return_ty, "element")? != &ty
                    || req(&operand_ty, "element")? != &ty
                    || req(&operand_ty, "element")? != &from
                {
                    return Err(fail(
                        "LLVM-E-VALIDATION",
                        format!(
                            "propagate return types do not match the operand at {}.{}.{}",
                            self.current_fn_id, block_id, id
                        ),
                    ));
                }
                1i64
            }
            _ => {
                return Err(fail(
                    "LLVM-E-VALIDATION",
                    format!(
                        "propagate operand {} is not a Result or Option at {}.{}.{}",
                        operand_id, self.current_fn_id, block_id, id
                    ),
                ))
            }
        };
        let operand_slot = match self.get_repr(operand_id)? {
            Repr::Slot(ptr) => ptr,
            _ => {
                return Err(fail(
                    "LLVM-E-VALIDATION",
                    format!(
                        "propagate operand {} is not a sum slot at {}.{}.{}",
                        operand_id, self.current_fn_id, block_id, id
                    ),
                ))
            }
        };
        let k = self.trap_counter;
        self.trap_counter += 1;
        let tag = self.fresh_temp();
        buf.push_str(&format!(
            "  {} = load i64, ptr {}, align 8\n",
            tag, operand_slot
        ));
        let is_ok = self.fresh_temp();
        buf.push_str(&format!("  {} = icmp eq i64 {}, {}\n", is_ok, tag, ok_tag));
        buf.push_str(&format!(
            "  br i1 {}, label %prop.ok.{}, label %prop.fail.{}\n",
            is_ok, k, k
        ));
        buf.push_str(&format!("prop.fail.{}:\n", k));
        let l = self.layout(&return_ty)?;
        let llty = self.llty(&return_ty)?;
        let fail_slot = format!("%{}.fail", id);
        buf.push_str(&format!(
            "  {} = alloca {}, align {}\n",
            fail_slot, llty, l.align
        ));
        let fail_tag: i64 = if operand_kind == "result" { 1 } else { 0 };
        buf.push_str(&format!(
            "  store i64 {}, ptr {}, align 8\n",
            fail_tag, fail_slot
        ));
        if operand_kind == "result" {
            let error_ty = req(&return_ty, "error")?.clone();
            let el = self.layout(&error_ty)?;
            if el.size > 0 {
                let elty = self.llty(&error_ty)?;
                let src = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = getelementptr inbounds i8, ptr {}, i64 8\n",
                    src, operand_slot
                ));
                let payload = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = load {}, ptr {}, align {}\n",
                    payload, elty, src, el.align
                ));
                let dst = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = getelementptr inbounds i8, ptr {}, i64 8\n",
                    dst, fail_slot
                ));
                buf.push_str(&format!(
                    "  store {} {}, ptr {}, align {}\n",
                    elty, payload, dst, el.align
                ));
            }
        }
        self.emit_region_exit_destroy(block_id, buf);
        self.emit_return_from_slot(&fail_slot, buf)?;
        buf.push_str(&format!("prop.ok.{}:\n", k));
        self.load_payload_at(id, operand_id, 8, &ty, block_id, buf)
    }

    /// Mirror the region-exit `arena_destroy` that `lower_function` emits
    /// before a block terminator when the block's region owns a handle slot.
    fn emit_region_exit_destroy(&mut self, block_id: &str, buf: &mut String) {
        if let Some(region_id) = self.block_region.get(block_id).cloned() {
            if let Some(slot) = self.region_handle_slots.get(&region_id).cloned() {
                let handle = self.fresh_temp();
                buf.push_str(&format!("  {} = load i64, ptr {}, align 8\n", handle, slot));
                buf.push_str(&format!(
                    "  call void @themis_rt_arena_destroy(i64 {})\n",
                    handle
                ));
                self.arena_used = true;
            }
        }
    }

    /// Emit a function return from an aggregate slot, mirroring the `return`
    /// terminator lowering (direct value or the Apple ARM64 x8 sret buffer).
    fn emit_return_from_slot(&mut self, slot: &str, buf: &mut String) -> Result<(), LowerError> {
        let result_ty = self.current_result_ty.clone();
        let l = self.layout(&result_ty)?;
        if l.size == 0 {
            buf.push_str("  ret void\n");
            return Ok(());
        }
        match self.ret_abi(&result_ty)? {
            RetAbi::Sret(llty) => {
                let sret_ptr = self
                    .current_sret
                    .clone()
                    .ok_or_else(|| fail("LLVM-E-ABI", "sret return without x8 slot"))?;
                let value = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = load {}, ptr {}, align {}\n",
                    value, llty, slot, l.align
                ));
                buf.push_str(&format!(
                    "  store {} {}, ptr {}, align {}\n",
                    llty, value, sret_ptr, l.align
                ));
                buf.push_str("  ret void\n");
            }
            RetAbi::Native(llty) => {
                let value = self.fresh_temp();
                buf.push_str(&format!(
                    "  {} = load {}, ptr {}, align {}\n",
                    value, llty, slot, l.align
                ));
                buf.push_str(&format!("  ret {} {}\n", llty, value));
            }
        }
        Ok(())
    }

    fn make_edge(
        &mut self,
        source_block: &str,
        source_decl_idx: usize,
        local_edge_idx: usize,
        target_id: &str,
        args: &[Value],
    ) -> Result<(String, Option<String>), LowerError> {
        let target_index = *self
            .block_index
            .get(target_id)
            .ok_or_else(|| fail("LLVM-E-VALIDATION", "unresolved branch target"))?;
        let target_params = self.blocks[target_index].params.clone();
        if target_params.is_empty() || args.is_empty() {
            return Ok((target_id.to_string(), None));
        }
        if args.len() != target_params.len() {
            return Err(fail(
                "LLVM-E-VALIDATION",
                "branch argument count does not match target params",
            ));
        }
        let label = format!("{}.e{}", source_block, self.edge_counter);
        self.edge_counter += 1;
        let mut edge_body = String::new();
        let mut values: Vec<Option<String>> = Vec::with_capacity(target_params.len());
        for (index, param) in target_params.iter().enumerate() {
            let pty = req(param, "type")?;
            let arg_id = args[index]
                .as_str()
                .ok_or_else(|| fail("LLVM-E-VALIDATION", "branch arg id"))?;
            let l = self.layout(pty)?;
            if l.size == 0 {
                values.push(None);
                continue;
            }
            match self.regex_kind(pty)? {
                ReprKind::Scalar => {
                    let operand = self.scalar_operand(arg_id)?;
                    values.push(Some(operand));
                }
                ReprKind::Aggregate => {
                    let ptr = match self.get_repr(arg_id)? {
                        Repr::Slot(ptr) => ptr,
                        _ => {
                            return Err(unsupported(format!(
                                "aggregate branch argument {} is not a slot",
                                arg_id
                            )))
                        }
                    };
                    let llty = self.llty(pty)?;
                    let tmp = self.fresh_temp();
                    edge_body.push_str(&format!(
                        "  {} = load {}, ptr {}, align {}\n",
                        tmp, llty, ptr, l.align
                    ));
                    values.push(Some(tmp));
                }
                ReprKind::None => values.push(None),
            }
        }
        edge_body.push_str(&format!("  br label %{}\n", target_id));
        let edge_text = format!("{}:\n{}", label, edge_body);
        self.incoming_edges
            .entry(target_id.to_string())
            .or_default()
            .push(Incoming {
                block_decl_idx: source_decl_idx,
                local_edge_idx,
                pred_label: label.clone(),
                values,
            });
        Ok((label, Some(edge_text)))
    }

    fn pattern_irrefutable(pattern: &Value) -> bool {
        match pattern.get("kind").and_then(Value::as_str) {
            Some("wildcard" | "ident") => true,
            Some("record") => {
                let fields = pattern
                    .get("fields")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                !fields.is_empty()
                    && fields.iter().all(|field| {
                        field
                            .get("pattern")
                            .map(Self::pattern_irrefutable)
                            .unwrap_or(false)
                    })
            }
            _ => false,
        }
    }

    /// Emit blocks in reverse postorder from the TIR entry block. Scope and
    /// task bodies live in their own TIR regions, so a value defined in a
    /// scope body can be used by a continuation block that is listed earlier
    /// in the function_body region. Reverse postorder respects dominance and
    /// therefore defines every SSA value before its uses; unreachable blocks
    /// keep their declaration order at the end.
    fn block_order(&self, entry: &str) -> Vec<String> {
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut postorder: Vec<String> = Vec::new();
        let mut stack: Vec<(String, bool)> = vec![(entry.to_string(), false)];
        while let Some((block_id, expanded)) = stack.pop() {
            if expanded {
                postorder.push(block_id);
                continue;
            }
            if !visited.insert(block_id.clone()) {
                continue;
            }
            stack.push((block_id.clone(), true));
            if let Some(index) = self.block_index.get(&block_id).copied() {
                let targets = terminator_targets(&self.blocks[index].terminator);
                // Push successors in declaration order so the stack pops the
                // last successor first; the reversed postorder then keeps the
                // natural then/else and arm order in the emitted function.
                for target in targets {
                    if self.block_index.contains_key(&target) && !visited.contains(&target) {
                        stack.push((target, false));
                    }
                }
            }
        }
        postorder.reverse();
        let mut order = postorder;
        for block in &self.blocks {
            if !visited.contains(&block.id) {
                order.push(block.id.clone());
            }
        }
        if let Some(position) = order.iter().position(|id| id == entry) {
            if position != 0 {
                let entry_block = order.remove(position);
                order.insert(0, entry_block);
            }
        }
        order
    }

    fn lower_terminator(
        &mut self,
        block_id: &str,
        source_decl_idx: usize,
        term: &Value,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let kind = req_str(term, "kind")?;
        match kind {
            "return" => {
                let value_id = req_str(term, "value")?;
                let result_ty = self.current_result_ty.clone();
                let l = self.layout(&result_ty)?;
                if l.size == 0 {
                    buf.push_str("  ret void\n");
                } else {
                    match self.ret_abi(&result_ty)? {
                        RetAbi::Sret(llty) => {
                            let sret_ptr = self
                                .current_sret
                                .clone()
                                .ok_or_else(|| fail("LLVM-E-ABI", "sret return without x8 slot"))?;
                            let operand = self.operand_val(value_id, buf)?;
                            buf.push_str(&format!(
                                "  store {} {}, ptr {}, align {}\n",
                                llty, operand, sret_ptr, l.align
                            ));
                            buf.push_str("  ret void\n");
                        }
                        RetAbi::Native(llty) => {
                            let operand = self.operand_val(value_id, buf)?;
                            buf.push_str(&format!("  ret {} {}\n", llty, operand));
                        }
                    }
                }
            }
            "br" => {
                let target = req_str(term, "target")?;
                let args = req_array(term, "args")?.clone();
                let (label, edge_text) =
                    self.make_edge(block_id, source_decl_idx, 0, target, &args)?;
                buf.push_str(&format!("  br label %{}\n", label));
                if let Some(edge) = edge_text {
                    buf.push_str(&edge);
                }
            }
            "cond_br" => {
                let cond_id = req_str(term, "cond")?;
                let cond = self.operand_val(cond_id, buf)?;
                let cmp = self.fresh_temp();
                buf.push_str(&format!("  {} = icmp ne i8 {}, 0\n", cmp, cond));
                let then_edge = req(term, "then")?;
                let else_edge = req(term, "else")?;
                let then_target = req_str(then_edge, "target")?;
                let then_args = req_array(then_edge, "args")?.clone();
                let else_target = req_str(else_edge, "target")?;
                let else_args = req_array(else_edge, "args")?.clone();
                let (then_label, then_text) =
                    self.make_edge(block_id, source_decl_idx, 0, then_target, &then_args)?;
                let (else_label, else_text) =
                    self.make_edge(block_id, source_decl_idx, 1, else_target, &else_args)?;
                buf.push_str(&format!(
                    "  br i1 {}, label %{}, label %{}\n",
                    cmp, then_label, else_label
                ));
                if let Some(edge) = then_text {
                    buf.push_str(&edge);
                }
                if let Some(edge) = else_text {
                    buf.push_str(&edge);
                }
            }
            "switch" => {
                self.lower_switch(block_id, source_decl_idx, term, buf)?;
            }
            "unreachable" => {
                buf.push_str("  unreachable\n");
            }
            _ => {
                return Err(unsupported(format!(
                    "unsupported terminator kind {} at {}.{}.term",
                    kind, self.current_fn_id, block_id
                )))
            }
        }
        Ok(())
    }

    fn lower_switch(
        &mut self,
        block_id: &str,
        source_decl_idx: usize,
        term: &Value,
        buf: &mut String,
    ) -> Result<(), LowerError> {
        let scrutinee_id = req_str(term, "scrutinee")?;
        let scrut_ty = self.value_type(scrutinee_id)?;
        let scrut_kind = req_str(&scrut_ty, "kind")?.to_string();
        let arms = req_array(term, "arms")?.clone();
        let default_edge = term.get("default").cloned();

        if scrut_kind == "text" {
            return Err(unsupported(
                "text match arms: no host string compare in closed runtime set",
            ));
        }

        let mut edge_texts: Vec<String> = Vec::new();
        let mut edge_seq = 0usize;
        let mut cases: Vec<(String, String)> = Vec::new();
        let mut catch_all: Option<String> = None;

        let scrut_value: Option<String>;
        let mut case_ty = "i64";
        match scrut_kind.as_str() {
            "enum" => {
                let ptr = match self.get_repr(scrutinee_id)? {
                    Repr::Slot(ptr) => ptr,
                    _ => return Err(unsupported("enum scrutinee is not a slot")),
                };
                let tag = self.fresh_temp();
                buf.push_str(&format!("  {} = load i64, ptr {}, align 8\n", tag, ptr));
                scrut_value = Some(tag);
                case_ty = "i64";
            }
            "result" | "option" => {
                let ptr = match self.get_repr(scrutinee_id)? {
                    Repr::Slot(ptr) => ptr,
                    _ => return Err(unsupported("sum scrutinee is not a slot")),
                };
                let tag = self.fresh_temp();
                buf.push_str(&format!("  {} = load i64, ptr {}, align 8\n", tag, ptr));
                scrut_value = Some(tag);
                case_ty = "i64";
            }
            "bool" => {
                scrut_value = Some(self.scalar_operand(scrutinee_id)?);
                case_ty = "i8";
            }
            "i64" => {
                scrut_value = Some(self.scalar_operand(scrutinee_id)?);
                case_ty = "i64";
            }
            "record" => {
                scrut_value = None;
            }
            _ => {
                return Err(unsupported(format!(
                    "switch on {} unsupported at {}.{}.term",
                    scrut_kind, self.current_fn_id, block_id
                )))
            }
        }

        let enum_variants: Vec<String> = if scrut_kind == "enum" {
            let name = req_str(&scrut_ty, "name")?;
            let decl = abi::find_enum_decl(self.module, name)?
                .ok_or_else(|| fail("LLVM-E-ABI", format!("unresolved enum {}", name)))?
                .clone();
            req_array(&decl, "variants")?
                .iter()
                .filter_map(|variant| {
                    variant
                        .get("name")
                        .and_then(Value::as_str)
                        .map(|name| name.to_string())
                })
                .collect()
        } else {
            Vec::new()
        };

        for arm in arms {
            let pattern_kind = req_str(&arm, "pattern_kind")?.to_string();
            let target = req_str(&arm, "target")?.to_string();
            let args = req_array(&arm, "args")?.clone();
            if pattern_kind == "record" {
                let fields = req_array(&arm, "fields")?.clone();
                let irrefutable = !fields.is_empty()
                    && fields.iter().all(|field| {
                        field
                            .get("pattern")
                            .map(|pattern| Self::pattern_irrefutable(pattern))
                            .unwrap_or(false)
                    });
                if !irrefutable {
                    return Err(unsupported("refutable record arm unsupported"));
                }
                let (label, edge_text) =
                    self.make_edge(block_id, source_decl_idx, edge_seq, &target, &args)?;
                edge_seq += 1;
                if let Some(edge) = edge_text {
                    edge_texts.push(edge);
                }
                if catch_all.is_none() {
                    catch_all = Some(label);
                }
                continue;
            }
            if matches!(pattern_kind.as_str(), "wildcard" | "ident") {
                let (label, edge_text) =
                    self.make_edge(block_id, source_decl_idx, edge_seq, &target, &args)?;
                edge_seq += 1;
                if let Some(edge) = edge_text {
                    edge_texts.push(edge);
                }
                if catch_all.is_none() {
                    catch_all = Some(label);
                }
                continue;
            }
            let case_value = match (scrut_kind.as_str(), pattern_kind.as_str()) {
                ("enum", "variant") => {
                    let variant = req_str(&arm, "variant")?;
                    let index = enum_variants
                        .iter()
                        .position(|name| name == variant)
                        .ok_or_else(|| {
                            fail("LLVM-E-VALIDATION", format!("unknown variant {}", variant))
                        })?;
                    index.to_string()
                }
                ("bool", "bool") => {
                    let value = req(&arm, "value")?
                        .as_bool()
                        .ok_or_else(|| fail("LLVM-E-VALIDATION", "bool arm value"))?;
                    if value { "1" } else { "0" }.to_string()
                }
                ("i64", "int") => req(&arm, "value")?
                    .as_i64()
                    .ok_or_else(|| fail("LLVM-E-VALIDATION", "int arm value"))?
                    .to_string(),
                ("result", "ok") => "0".to_string(),
                ("result", "err") => "1".to_string(),
                ("option", "some") => "1".to_string(),
                ("option", "none") => "0".to_string(),
                _ => {
                    return Err(unsupported(format!(
                        "unsupported switch arm {} on {} at {}.{}.term",
                        pattern_kind, scrut_kind, self.current_fn_id, block_id
                    )))
                }
            };
            let (label, edge_text) =
                self.make_edge(block_id, source_decl_idx, edge_seq, &target, &args)?;
            edge_seq += 1;
            if let Some(edge) = edge_text {
                edge_texts.push(edge);
            }
            cases.push((case_value, label));
        }

        let mut unreach_text: Option<String> = None;
        let default_label = if let Some(label) = catch_all {
            label
        } else if let Some(edge) = default_edge {
            if matches!(edge, Value::Null) {
                return Err(fail("LLVM-E-VALIDATION", "null switch default"));
            }
            let target = req_str(&edge, "target")?;
            let args = req_array(&edge, "args")?.clone();
            let (label, edge_text) =
                self.make_edge(block_id, source_decl_idx, edge_seq, target, &args)?;
            if let Some(text) = edge_text {
                edge_texts.push(text);
            }
            label
        } else {
            let label = format!("{}.unreach", block_id);
            unreach_text = Some(format!("{}:\n  unreachable\n", label));
            label
        };

        if scrut_kind == "record" {
            buf.push_str(&format!("  br label %{}\n", default_label));
        } else {
            let value = scrut_value.unwrap_or_else(|| "0".to_string());
            let case_text = if cases.is_empty() {
                "[]".to_string()
            } else {
                let entries: Vec<String> = cases
                    .iter()
                    .map(|(value, label)| format!("{} {}, label %{}", case_ty, value, label))
                    .collect();
                format!("[ {} ]", entries.join(" "))
            };
            buf.push_str(&format!(
                "  switch {} {}, label %{} {}\n",
                case_ty, value, default_label, case_text
            ));
        }
        for edge in edge_texts {
            buf.push_str(&edge);
        }
        if let Some(unreach) = unreach_text {
            buf.push_str(&unreach);
        }
        Ok(())
    }
}

fn attach_debug(buf: &mut String, start: usize, meta_id: u32) {
    // Append `, !dbg !<id>` to every LLVM instruction line emitted in the
    // slice `buf[start..]`. Labels (ending ':') and blank lines are skipped.
    if start >= buf.len() {
        return;
    }
    let slice = buf[start..].to_string();
    let mut rebuilt = String::new();
    for line in slice.split_inclusive('\n') {
        let trimmed = line.trim_end_matches('\n');
        let is_instruction = trimmed.starts_with("  ") && !trimmed.trim_end().ends_with(':');
        if is_instruction && !trimmed.contains("!dbg") {
            rebuilt.push_str(trimmed);
            rebuilt.push_str(&format!(", !dbg !{}\n", meta_id));
        } else {
            rebuilt.push_str(line);
        }
    }
    buf.truncate(start);
    buf.push_str(&rebuilt);
}

pub(crate) const PINNED_CLANG_VERSION: &str = "Apple clang 21.0.0 (clang-2100.5.3.3)";

pub(crate) fn lower_validated(document: &Value, options: &Options) -> Result<Lowered, LowerError> {
    let module = req(document, "module")?;
    metadata::validate_abi_names(module)?;
    let termination = module
        .get("termination")
        .and_then(Value::as_str)
        .unwrap_or("abort");
    if termination == "unwind" {
        return Err(unsupported("termination unwind unsupported"));
    }
    let (span_table, span_table_sha256) = crate::span::build_span_table(document, options)?;
    let runtime_infos = metadata::build_runtime_check_plan(module)?;
    let provenance_len = options
        .provenance
        .as_ref()
        .map(|text| text.len() as i64)
        .unwrap_or(0);
    let module_meta = metadata::build_module_meta(
        document,
        module,
        &span_table_sha256,
        &runtime_infos,
        provenance_len,
    )?;
    let debug_info = if options.debug_info {
        let table_value = themis_tir::parse_json_strict(span_table.as_bytes())
            .map_err(|e| fail("LLVM-E-INPUT", format!("span table parse failed: {}", e)))?;
        let driver_version = options
            .driver_version
            .clone()
            .unwrap_or_else(|| PASS_VERSION.to_string());
        crate::debug::DebugInfo::build(
            document,
            &table_value,
            &span_table_sha256,
            &driver_version,
            PINNED_CLANG_VERSION,
        )?
    } else {
        None
    };
    let transform_base = metadata::build_transform_base(document, &span_table_sha256)?;
    let transform_meta_json = metadata::canonical_json_string(&transform_base)?;
    let module_id = req_str(module, "module_id")?.to_string();
    let fn_symbols = metadata::function_symbols(module)?;

    let runtime_by_check: BTreeMap<String, RuntimeCheckInfo> = runtime_infos
        .iter()
        .map(|info| (info.check_id.clone(), info.clone()))
        .collect();
    let mut overflow_checks = BTreeMap::new();
    let mut depth_checks = BTreeMap::new();
    let mut capability_checks: BTreeMap<(String, String, String), Vec<RuntimeCheckInfo>> =
        BTreeMap::new();
    for info in &runtime_infos {
        if info.check_kind == "overflow" {
            if let Some(instruction) = &info.instruction {
                overflow_checks.insert(
                    (
                        info.function.clone(),
                        info.block.clone(),
                        instruction.clone(),
                    ),
                    info.clone(),
                );
            }
        } else if info.check_kind == "resource_quota" && info.instruction.is_none() {
            depth_checks
                .entry(info.function.clone())
                .or_insert_with(|| info.clone());
        } else if info.check_kind == "capability_rights" {
            if let Some(instruction) = &info.instruction {
                capability_checks
                    .entry((
                        info.function.clone(),
                        info.block.clone(),
                        instruction.clone(),
                    ))
                    .or_default()
                    .push(info.clone());
            }
        }
    }

    let meta_bytes = module_meta.as_bytes();
    let meta_global_line = format!(
        "{} = private unnamed_addr constant [{} x i8] c\"{}\", align 1\n",
        llvm_symbol_ref(&metadata::module_meta_symbol(&module_id)?),
        meta_bytes.len(),
        escape_llvm_bytes(meta_bytes)
    );

    let mut dispatch_global_lines = Vec::new();
    let exports = req_array(req(module, "export_table")?, "exports")?;
    for export in exports {
        if export.get("kind").and_then(Value::as_str) != Some("fn") {
            continue;
        }
        let export_name = req_str(export, "export_name")?;
        let symbol_id = req_str(export, "symbol_id")?;
        let target_fn = metadata::find_function_by_symbol(module, symbol_id)?;
        let target_id = req_str(target_fn, "id")?;
        let target_symbol = fn_symbols.get(target_id).cloned().ok_or_else(|| {
            fail(
                "LLVM-E-ABI",
                format!("export target function {} has no symbol", target_id),
            )
        })?;
        let slot_symbol = metadata::dispatch_slot_symbol(&module_id, export_name)?;
        dispatch_global_lines.push(format!(
            "{} = global ptr {}\n",
            llvm_symbol_ref(&slot_symbol),
            llvm_symbol_ref(&target_symbol)
        ));
    }
    let mut runtime_global_lines = Vec::new();
    for info in &runtime_infos {
        let bytes = info.record.as_bytes();
        runtime_global_lines.push(format!(
            "{} = private unnamed_addr constant [{} x i8] c\"{}\", align 1\n",
            llvm_symbol_ref(&info.record_symbol),
            bytes.len(),
            escape_llvm_bytes(bytes)
        ));
    }

    let depth_budget = module
        .get("metadata")
        .and_then(|meta| meta.get("recursion_budget"))
        .and_then(|budget| budget.get("limit"))
        .and_then(Value::as_i64);

    let mut emitter = Emitter {
        module,
        module_id: module_id.clone(),
        host_bindings: &options.host_bindings,
        bound_decls: BTreeMap::new(),
        fn_symbols,
        runtime_by_check,
        overflow_checks,
        depth_checks,
        capability_checks,
        alloc_used: false,
        free_used: false,
        arena_used: false,
        cap_check_used: false,
        capability_grant_used: false,
        capability_derive_used: false,
        capability_revoke_used: false,
        string_globals: Vec::new(),
        string_counter: 0,
        const_global_lines: Vec::new(),
        const_emitted: BTreeMap::new(),
        dispatch_global_lines,
        external_slot_symbols: BTreeSet::new(),
        runtime_global_lines,
        meta_global_line,
        functions_lines: Vec::new(),
        text_eq_used: false,
        bytes_copy_used: false,
        depth_budget,
        panic_used: false,
        sadd_used: false,
        ssub_used: false,
        smul_used: false,
        depth_used: false,
        trap_counter: 0,
        debug: debug_info,
        current_fn_id: String::new(),
        current_result_ty: Value::Null,
        current_sret: None,
        blocks: Vec::new(),
        block_index: BTreeMap::new(),
        entry_block: String::new(),
        value_types: BTreeMap::new(),
        reprs: BTreeMap::new(),
        temp_counter: 0,
        edge_counter: 0,
        incoming_edges: BTreeMap::new(),
        block_bodies: BTreeMap::new(),
        allocator_args: BTreeMap::new(),
        regions_info: BTreeMap::new(),
        block_region: BTreeMap::new(),
        region_entry_blocks: std::collections::BTreeSet::new(),
        region_handle_slots: BTreeMap::new(),
    };

    for export in exports {
        if export.get("kind").and_then(Value::as_str) != Some("const") {
            continue;
        }
        let symbol_id = req_str(export, "symbol_id")?;
        let decl = metadata::find_decl_by_symbol(module, symbol_id)?.clone();
        emitter.ensure_const_global(&decl)?;
    }

    let functions = req_array(module, "functions")?;
    for function in functions {
        let text = emitter.lower_function(function)?;
        emitter.functions_lines.push(text);
    }

    let mut lines = String::new();
    lines.push_str(&format!(
        "; Themis LLVM IR emitted by themis-llvm {}\n",
        PASS_VERSION
    ));
    lines.push_str(&format!(
        "; ABI profile {}; TIR schema {}\n",
        ABI_PROFILE_VERSION, TIR_SCHEMA_VERSION
    ));
    lines.push_str(&format!("target datalayout = \"{}\"\n", DATA_LAYOUT));
    lines.push_str(&format!("target triple = \"{}\"\n", TARGET_TRIPLE));
    if emitter.panic_used {
        lines.push_str("declare void @themis_rt_panic(i64, i64)\n");
    }
    if emitter.alloc_used {
        lines.push_str("declare i64 @themis_rt_alloc(i64, i64, i64)\n");
    }
    if emitter.free_used {
        lines.push_str("declare void @themis_rt_free(i64, i64, i64, i64)\n");
    }
    if emitter.arena_used {
        lines.push_str("declare i64 @themis_rt_arena_create(i64, i64)\n");
        lines.push_str("declare void @themis_rt_arena_destroy(i64)\n");
    }
    if emitter.cap_check_used {
        lines.push_str("declare i32 @themis_rt_capability_check(i64, i64)\n");
    }
    if emitter.capability_grant_used {
        lines.push_str("declare i64 @themis_rt_capability_grant(ptr, i64, ptr, i64)\n");
    }
    if emitter.capability_derive_used {
        lines.push_str("declare i64 @themis_rt_capability_derive(i64, i64)\n");
    }
    if emitter.capability_revoke_used {
        lines.push_str("declare i32 @themis_rt_capability_revoke(i64)\n");
    }
    for (symbol, (ret_llty, param_lltys)) in &emitter.bound_decls {
        let already_declared = match symbol.as_str() {
            "themis_rt_panic" => emitter.panic_used,
            "themis_rt_alloc" => emitter.alloc_used,
            "themis_rt_free" => emitter.free_used,
            "themis_rt_arena_create" | "themis_rt_arena_destroy" => emitter.arena_used,
            "themis_rt_capability_check" => emitter.cap_check_used,
            "themis_rt_capability_grant" => emitter.capability_grant_used,
            "themis_rt_capability_derive" => emitter.capability_derive_used,
            "themis_rt_capability_revoke" => emitter.capability_revoke_used,
            _ => false,
        };
        if !already_declared {
            lines.push_str(&format!(
                "declare {} @{}({})\n",
                ret_llty,
                symbol,
                param_lltys.join(", ")
            ));
        }
    }
    if emitter.sadd_used {
        lines.push_str("declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)\n");
    }
    if emitter.ssub_used {
        lines.push_str("declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)\n");
    }
    if emitter.smul_used {
        lines.push_str("declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)\n");
    }
    if emitter.depth_used {
        lines.push_str("@themis_rt_call_depth = internal global i64 0, align 8\n");
    }
    for line in &emitter.string_globals {
        lines.push_str(line);
    }
    for line in &emitter.const_global_lines {
        lines.push_str(line);
    }
    for symbol in &emitter.external_slot_symbols {
        lines.push_str(&format!("{} = external global ptr\n", llvm_symbol_ref(symbol)));
    }
    for line in &emitter.dispatch_global_lines {
        lines.push_str(line);
    }
    for line in &emitter.runtime_global_lines {
        lines.push_str(line);
    }
    lines.push_str(&emitter.meta_global_line);
    if let Some(provenance) = &options.provenance {
        lines.push_str(&provenance_global_line(&module_id, provenance)?);
    }
    for function in &emitter.functions_lines {
        lines.push_str(function);
    }
    if emitter.text_eq_used {
        lines.push_str(TEXT_EQ_HELPER);
    }
    if emitter.bytes_copy_used {
        lines.push_str(BYTES_COPY_HELPER);
    }
    lines.push_str("attributes #0 = { \"frame-pointer\"=\"non-leaf\" }\n");
    lines.push_str("!themis.module_meta = !{!0}\n");
    lines.push_str("!themis.span_table = !{!1}\n");
    lines.push_str("!themis.transform = !{!2}\n");
    lines.push_str(&format!(
        "!0 = !{{!\"{}\"}}\n",
        escape_llvm_bytes(module_meta.as_bytes())
    ));
    lines.push_str(&format!(
        "!1 = !{{!\"{}\"}}\n",
        escape_llvm_bytes(span_table.as_bytes())
    ));
    lines.push_str(&format!(
        "!2 = !{{!\"{}\"}}\n",
        escape_llvm_bytes(transform_meta_json.as_bytes())
    ));
    if let Some(debug) = &emitter.debug {
        lines.push_str(&debug.metadata_text());
    }

    let transform_record = metadata::transform_with_output_hash(&transform_base, &lines)?;
    let runtime_check_records = runtime_infos
        .iter()
        .map(|info| info.record.clone())
        .collect();

    Ok(Lowered {
        ir: lines,
        span_table,
        span_table_sha256,
        module_meta,
        transform_record,
        runtime_check_records,
    })
}

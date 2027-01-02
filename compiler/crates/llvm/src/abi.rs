use std::collections::BTreeMap;

use themis_tir::Value;

use crate::{req, req_array, req_str, round_up, LowerError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiClass {
    ZeroSized,
    Integer,
    Float,
    Hfa(usize),
    CompositeRegs,
    CompositeByAddress,
    Handle,
    Pointer,
}

pub fn layout(ty: &Value) -> Result<Layout, LowerError> {
    layout_in(ty, None)
}

pub fn classify(ty: &Value) -> Result<AbiClass, LowerError> {
    classify_in(ty, None)
}

/// Module-aware layout: needed for `enum` types, whose payload size is read from
/// the enum declaration in the module. `layout` rejects an `enum` without a module.
pub fn layout_in_module(ty: &Value, module: &Value) -> Result<Layout, LowerError> {
    layout_in(ty, Some(module))
}

/// Module-aware ABI class; same rule as `layout_in_module` for `enum`.
pub fn classify_in_module(ty: &Value, module: &Value) -> Result<AbiClass, LowerError> {
    classify_in(ty, Some(module))
}

pub(crate) fn layout_in(ty: &Value, module: Option<&Value>) -> Result<Layout, LowerError> {
    let kind = req_str(ty, "kind")?;
    match kind {
        "i64" | "f64" => Ok(Layout { size: 8, align: 8 }),
        "bool" => Ok(Layout { size: 1, align: 1 }),
        "unit" => Ok(Layout { size: 0, align: 1 }),
        "text" | "bytes" | "slice" => Ok(Layout { size: 16, align: 8 }),
        "allocator" | "region" | "arena" | "capability" | "borrow" | "fn" => {
            Ok(Layout { size: 8, align: 8 })
        }
        "linear" => layout_in(req(ty, "element")?, module),
        "atomic" => {
            check_atomic_element(ty)?;
            layout_in(req(ty, "element")?, module)
        }
        "record" => {
            let fields = req_array(ty, "fields")?;
            let mut types = Vec::with_capacity(fields.len());
            for field in fields {
                types.push(req(field, "type")?.clone());
            }
            layout_tuple_in(&types, module)
        }
        "tuple" => {
            let elements = req_array(ty, "elements")?;
            layout_tuple_in(elements, module)
        }
        "array" => {
            let element = req(ty, "element")?;
            let elem_layout = layout_in(element, module)?;
            if elem_layout.size == 0 {
                return Ok(Layout { size: 0, align: 1 });
            }
            let n = req(ty, "size")?
                .as_i64()
                .and_then(|n| if n >= 0 { Some(n as u64) } else { None })
                .ok_or_else(|| LowerError::new("LLVM-E-ABI", "array size must be non-negative"))?;
            let size = elem_layout
                .size
                .checked_mul(n)
                .ok_or_else(|| LowerError::new("LLVM-E-ABI", "array layout size overflow"))?;
            Ok(Layout {
                size,
                align: elem_layout.align,
            })
        }
        "enum" | "result" | "option" => {
            let payload_size = sum_payload_size(ty, module)?;
            let size = round_up(8 + payload_size, 8);
            Ok(Layout { size, align: 8 })
        }
        "param" => Err(LowerError::new(
            "LLVM-E-UNSUPPORTED",
            "param type unsupported",
        )),
        _ => Err(LowerError::new(
            "LLVM-E-ABI",
            format!("unknown type kind {}", kind),
        )),
    }
}

pub(crate) fn classify_in(ty: &Value, module: Option<&Value>) -> Result<AbiClass, LowerError> {
    let kind = req_str(ty, "kind")?;
    match kind {
        "i64" | "bool" => Ok(AbiClass::Integer),
        "unit" => Ok(AbiClass::ZeroSized),
        "f64" => Ok(AbiClass::Float),
        "text" | "bytes" | "slice" => Ok(AbiClass::CompositeRegs),
        "allocator" | "region" | "arena" | "capability" => Ok(AbiClass::Handle),
        "borrow" | "fn" => Ok(AbiClass::Pointer),
        "linear" => classify_in(req(ty, "element")?, module),
        "atomic" => {
            check_atomic_element(ty)?;
            classify_in(req(ty, "element")?, module)
        }
        "record" | "tuple" | "array" => {
            let l = layout_in(ty, module)?;
            if l.size == 0 {
                return Ok(AbiClass::ZeroSized);
            }
            if let Some(count) = hfa_count(ty, module)? {
                if (1..=4).contains(&count) {
                    return Ok(AbiClass::Hfa(count));
                }
            }
            if l.size <= 16 {
                Ok(AbiClass::CompositeRegs)
            } else {
                Ok(AbiClass::CompositeByAddress)
            }
        }
        "enum" | "result" | "option" => {
            let l = layout_in(ty, module)?;
            if l.size <= 16 {
                Ok(AbiClass::CompositeRegs)
            } else {
                Ok(AbiClass::CompositeByAddress)
            }
        }
        "param" => Err(LowerError::new(
            "LLVM-E-UNSUPPORTED",
            "param type unsupported",
        )),
        _ => Err(LowerError::new(
            "LLVM-E-ABI",
            format!("unknown type kind {}", kind),
        )),
    }
}

pub(crate) fn check_atomic_element(ty: &Value) -> Result<(), LowerError> {
    let element = req(ty, "element")?;
    let kind = req_str(element, "kind")?;
    if matches!(kind, "i64" | "f64" | "bool") {
        Ok(())
    } else {
        Err(LowerError::new(
            "LLVM-E-ABI",
            "atomic element type unsupported",
        ))
    }
}

pub(crate) fn payload_size_in(ty: &Value, module: Option<&Value>) -> Result<u64, LowerError> {
    sum_payload_size(ty, module)
}

fn sum_payload_size(ty: &Value, module: Option<&Value>) -> Result<u64, LowerError> {
    let kind = req_str(ty, "kind")?;
    match kind {
        "result" => {
            let ok = layout_in(req(ty, "ok")?, module)?.size;
            let error = layout_in(req(ty, "error")?, module)?.size;
            Ok(ok.max(error))
        }
        "option" => Ok(layout_in(req(ty, "element")?, module)?.size),
        "enum" => {
            let name = req_str(ty, "name")?;
            let args = ty
                .get("args")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            // An enum layout needs an enum declaration with the variants and
            // payload types. External enums (module_id present) carry no layout
            // in module.imports: the per-module TIR keeps a local materialized
            // layout witness declaration under the same name, and the link
            // verifier checks that witness against the provider interface and
            // provider TIR. Without the witness the payload size is unknown, so
            // this fails closed instead of assuming an 8-byte sum.
            let Some(module) = module else {
                return Err(LowerError::new(
                    "LLVM-E-ABI",
                    format!(
                        "enum layout of {} requires the module declarations (use layout_in_module)",
                        name
                    ),
                ));
            };
            let Some(decl) = find_enum_decl(module, name)? else {
                let detail = match ty.get("module_id").and_then(Value::as_str) {
                    Some(module_id) => format!(
                        "external enum {}.{} has no local layout witness declaration `{}`; module.imports contracts carry no enum layout",
                        module_id, name, name
                    ),
                    None => format!("unresolved enum declaration {}", name),
                };
                return Err(LowerError::new("LLVM-E-ABI", detail));
            };
            let params: Vec<String> = decl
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
            let mut mapping: BTreeMap<String, Value> = BTreeMap::new();
            for (name, arg) in params.into_iter().zip(args.into_iter()) {
                mapping.insert(name, arg);
            }
            let variants = decl
                .get("variants")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut payload_size = 0u64;
            for variant in variants {
                let payload = variant
                    .get("payload")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let substituted: Vec<Value> = payload
                    .iter()
                    .map(|item| substitute_type(item, &mapping))
                    .collect();
                let size = layout_tuple_in(&substituted, Some(module))?.size;
                if size > payload_size {
                    payload_size = size;
                }
            }
            Ok(payload_size)
        }
        _ => Err(LowerError::new("LLVM-E-ABI", "type is not a sum type")),
    }
}

pub(crate) fn find_enum_decl<'a>(
    module: &'a Value,
    name: &str,
) -> Result<Option<&'a Value>, LowerError> {
    if let Some(declarations) = module.get("declarations").and_then(Value::as_array) {
        for decl in declarations {
            if decl.get("kind").and_then(Value::as_str) == Some("enum")
                && decl.get("name").and_then(Value::as_str) == Some(name)
            {
                return Ok(Some(decl));
            }
        }
    }
    Ok(None)
}

pub(crate) fn substitute_type(ty: &Value, mapping: &BTreeMap<String, Value>) -> Value {
    let Some(kind) = ty.get("kind").and_then(Value::as_str) else {
        return ty.clone();
    };
    match kind {
        "param" => {
            let name = ty.get("name").and_then(Value::as_str).unwrap_or("");
            mapping.get(name).cloned().unwrap_or_else(|| ty.clone())
        }
        "linear" | "atomic" | "slice" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(element) = map.get("element").cloned() {
                map.insert("element".to_string(), substitute_type(&element, mapping));
            }
            Value::Object(map)
        }
        "array" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(element) = map.get("element").cloned() {
                map.insert("element".to_string(), substitute_type(&element, mapping));
            }
            Value::Object(map)
        }
        "result" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(ok) = map.get("ok").cloned() {
                map.insert("ok".to_string(), substitute_type(&ok, mapping));
            }
            if let Some(error) = map.get("error").cloned() {
                map.insert("error".to_string(), substitute_type(&error, mapping));
            }
            Value::Object(map)
        }
        "option" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(element) = map.get("element").cloned() {
                map.insert("element".to_string(), substitute_type(&element, mapping));
            }
            Value::Object(map)
        }
        "record" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(fields) = map.get("fields").and_then(Value::as_array).cloned() {
                let replaced: Vec<Value> = fields
                    .iter()
                    .map(|field| {
                        let mut fmap = field.as_object().cloned().unwrap_or_else(BTreeMap::new);
                        if let Some(ftype) = fmap.get("type").cloned() {
                            fmap.insert("type".to_string(), substitute_type(&ftype, mapping));
                        }
                        Value::Object(fmap)
                    })
                    .collect();
                map.insert("fields".to_string(), Value::Array(replaced));
            }
            if let Some(args) = map.get("args").and_then(Value::as_array).cloned() {
                let replaced: Vec<Value> = args
                    .iter()
                    .map(|arg| substitute_type(arg, mapping))
                    .collect();
                map.insert("args".to_string(), Value::Array(replaced));
            }
            Value::Object(map)
        }
        "tuple" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(elements) = map.get("elements").and_then(Value::as_array).cloned() {
                let replaced: Vec<Value> = elements
                    .iter()
                    .map(|element| substitute_type(element, mapping))
                    .collect();
                map.insert("elements".to_string(), Value::Array(replaced));
            }
            Value::Object(map)
        }
        "enum" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(args) = map.get("args").and_then(Value::as_array).cloned() {
                let replaced: Vec<Value> = args
                    .iter()
                    .map(|arg| substitute_type(arg, mapping))
                    .collect();
                map.insert("args".to_string(), Value::Array(replaced));
            }
            Value::Object(map)
        }
        "borrow" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(target) = map.get("target").cloned() {
                map.insert("target".to_string(), substitute_type(&target, mapping));
            }
            Value::Object(map)
        }
        "fn" => {
            let mut map = ty.as_object().cloned().unwrap_or_else(BTreeMap::new);
            if let Some(params) = map.get("params").and_then(Value::as_array).cloned() {
                let replaced: Vec<Value> = params
                    .iter()
                    .map(|param| substitute_type(param, mapping))
                    .collect();
                map.insert("params".to_string(), Value::Array(replaced));
            }
            if let Some(result) = map.get("result").cloned() {
                map.insert("result".to_string(), substitute_type(&result, mapping));
            }
            Value::Object(map)
        }
        _ => ty.clone(),
    }
}

fn layout_tuple_in(types: &[Value], module: Option<&Value>) -> Result<Layout, LowerError> {
    let mut offset = 0u64;
    let mut max_align = 1u64;
    for ty in types {
        let field = layout_in(ty, module)?;
        let aligned = round_up(offset, field.align);
        max_align = max_align.max(field.align);
        if field.size > 0 {
            offset = aligned
                .checked_add(field.size)
                .ok_or_else(|| LowerError::new("LLVM-E-ABI", "layout size overflow"))?;
        }
    }
    Ok(Layout {
        size: round_up(offset, max_align),
        align: max_align,
    })
}

pub(crate) fn tuple_offsets_for(types: &[Layout]) -> Vec<u64> {
    let mut offset = 0u64;
    let mut out = Vec::with_capacity(types.len());
    for ty in types {
        let aligned = round_up(offset, ty.align);
        out.push(aligned);
        if ty.size > 0 {
            offset = aligned.saturating_add(ty.size);
        }
    }
    out
}

pub fn tuple_offsets(types: &[Layout]) -> Vec<u64> {
    tuple_offsets_for(types)
}

pub fn field_offsets(ty: &Value) -> Result<Vec<(String, u64)>, LowerError> {
    field_offsets_in(ty, None)
}

pub(crate) fn field_offsets_in(
    ty: &Value,
    module: Option<&Value>,
) -> Result<Vec<(String, u64)>, LowerError> {
    let fields = req_array(ty, "fields")?;
    let mut offset = 0u64;
    let mut out = Vec::with_capacity(fields.len());
    for field in fields {
        let name = req_str(field, "name")?.to_string();
        let field_layout = layout_in(req(field, "type")?, module)?;
        let aligned = round_up(offset, field_layout.align);
        out.push((name, aligned));
        if field_layout.size > 0 {
            offset = aligned
                .checked_add(field_layout.size)
                .ok_or_else(|| LowerError::new("LLVM-E-ABI", "layout size overflow"))?;
        }
    }
    Ok(out)
}

fn hfa_count(ty: &Value, module: Option<&Value>) -> Result<Option<usize>, LowerError> {
    let l = layout_in(ty, module)?;
    if l.size == 0 {
        return Ok(Some(0));
    }
    let kind = req_str(ty, "kind")?;
    match kind {
        "f64" => Ok(Some(1)),
        "linear" => hfa_count(req(ty, "element")?, module),
        "record" => {
            let fields = req_array(ty, "fields")?;
            let mut total = 0usize;
            for field in fields {
                match hfa_count(req(field, "type")?, module)? {
                    Some(count) => total += count,
                    None => return Ok(None),
                }
            }
            Ok(Some(total))
        }
        "tuple" => {
            let elements = req_array(ty, "elements")?;
            let mut total = 0usize;
            for element in elements {
                match hfa_count(element, module)? {
                    Some(count) => total += count,
                    None => return Ok(None),
                }
            }
            Ok(Some(total))
        }
        "array" => {
            let element = req(ty, "element")?;
            let count = match hfa_count(element, module)? {
                Some(count) => count,
                None => return Ok(None),
            };
            if count == 0 {
                return Ok(Some(0));
            }
            let n = req(ty, "size")?
                .as_i64()
                .and_then(|n| if n >= 0 { Some(n as usize) } else { None })
                .unwrap_or(0);
            Ok(count.checked_mul(n))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use themis_tir::parse_json_strict;

    fn value(text: &str) -> Value {
        parse_json_strict(text.as_bytes()).expect("json")
    }

    #[test]
    fn external_enum_layout_resolves_from_local_witness() {
        let module = value(
            r#"{"declarations":[{"kind":"enum","name":"status","variants":[{"name":"idle","payload":[]},{"name":"done","payload":[{"kind":"i64"}]}]}]}"#,
        );
        let external =
            value(r#"{"kind":"enum","name":"status","args":[],"module_id":"demo.math"}"#);
        let local = value(r#"{"kind":"enum","name":"status","args":[]}"#);
        let external_layout = layout_in_module(&external, &module).expect("external layout");
        let local_layout = layout_in_module(&local, &module).expect("local layout");
        assert_eq!(external_layout, local_layout);
        assert_eq!(external_layout.size, 16);
        assert_eq!(external_layout.align, 8);
    }

    #[test]
    fn external_enum_without_local_witness_fails_closed() {
        let module = value(r#"{"declarations":[]}"#);
        let external =
            value(r#"{"kind":"enum","name":"status","args":[],"module_id":"demo.math"}"#);
        let error = layout_in_module(&external, &module).expect_err("must reject");
        assert_eq!(error.code, "LLVM-E-ABI");
        assert!(
            error.message.contains(
                "external enum demo.math.status has no local layout witness declaration `status`"
            ),
            "{}",
            error.message
        );
    }
}

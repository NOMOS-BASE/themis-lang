// SPDX-License-Identifier: Apache-2.0

//! Per-module checking and lowering against provider interface records
//! (stage 3a prototype).
//!
//! For each reachable module `M`, this module builds a synthetic single module
//! containing only `M`'s own items plus **stub declarations materialized from
//! the provider interface records** of `M`'s direct imports. Provider bodies,
//! private declarations and transitive source files are never read. The
//! existing single-module checker then checks `M` against those stubs and the
//! lowerer emits TIR. A small TIR transform removes the stub functions,
//! rewrites calls to them as `dispatch_external`, keeps materialized
//! constants/types/capabilities as local declarations, rebuilds `M`'s export
//! table and writes the `module.imports` contracts from the interfaces.
//!
//! This is intentionally not whole-program merged type checking: every module
//! is checked separately against provider interface records. The first
//! increment supports non-generic exported functions, records, enums,
//! constants and capabilities. Generic exported functions, exported traits,
//! cross-module function values, traits/impls and conversion relations remain
//! out of scope and fail with `MOD-ERR-UNSUPPORTED`.
//!
//! Imported record/const/capability declarations are materialized into the
//! consumer's TIR as local declarations (renamed with the deterministic link
//! prefix). Imported enums are materialized the same way, except that when the
//! enum name is unique across the target's direct providers and does not
//! collide with a target-local top-level name, the consumer uses the real
//! external `module_id` enum type form and keeps the materialized enum under
//! the provider's export name as a local layout witness declaration. The
//! module-import schema has no enum layout, so the LLVM ABI resolves an
//! external enum through that witness and the link verifier checks the witness
//! against the provider interface and provider TIR. Colliding enum names keep
//! the prefixed local materialization. Imported constants are materialized
//! from the interface literal value. TIR import contracts still copy every
//! provider interface export and bind the provider interface hash.

use std::collections::{BTreeMap, BTreeSet};

use themis_parser::{
    CapabilityClass, CapabilityDecl, ConstDecl, Diagnostic, Effects, EnumDecl, Expr, ExprKind,
    FieldDecl, FnDecl, GenericParam, Ident, Item, LifetimeParam, Module, Param, ParamMod, Prim,
    RecordDecl, Right, Span, Stmt, Type, Variant,
};
use themis_tir::Value;

use crate::diag::{diagnostic, file_span, sort_diagnostics};
use crate::graph::{module_facts, LinkedWorkspace};
use crate::interface::{ExportKind, InterfaceHash, ModuleInterface};
use crate::merge::merge_modules;
use crate::split::ModuleTirSet;

const TIR_SCHEMA_0_10: &str = "0.0.10";
const ABI_PROFILE_VERSION: &str = "0.0.1";
const BUILTIN_EFFECTS: [&str; 11] = [
    "memory_mutate",
    "filesystem",
    "network",
    "process_control",
    "clock",
    "random",
    "logging",
    "device",
    "environment",
    "task_control",
    "cancel",
];

fn unsupported(display: &str, message: String) -> Vec<Diagnostic> {
    vec![diagnostic(
        "MOD-ERR-UNSUPPORTED",
        &file_span(display),
        vec!["a module graph representable by per-module interface checking".to_string()],
        message,
        vec![
            "per-module checking materializes provider interface records; generic exported functions, traits, cross-module function values, conversion relations and transitive imported types in provider signatures are not yet supported"
                .to_string(),
        ],
        Vec::new(),
    )]
}

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn string(value: &str) -> Value {
    Value::String(value.to_string())
}

// ---------------------------------------------------------------------------
// Interface record helpers
// ---------------------------------------------------------------------------

fn interface_array<'a>(interface: &'a ModuleInterface, key: &str) -> Vec<&'a Value> {
    interface
        .record
        .get(key)
        .and_then(Value::as_array)
        .map(|items| items.iter().collect())
        .unwrap_or_default()
}

/// Synthetic span allocator for stub AST nodes. Every stub node gets a unique
/// span so typed-model records keyed by span (call targets, identifier
/// targets, type instantiations) cannot collide across stub declarations.
struct SpanAlloc {
    base: Span,
    next: std::cell::Cell<u64>,
}

impl SpanAlloc {
    /// Synthetic spans start far outside any real target source range: the
    /// typed model keys records by (module index, start_byte, end_byte) and
    /// ignores the file, so stub nodes must not share byte offsets with the
    /// target module's real spans.
    fn new(base: &Span, first_offset: u64) -> SpanAlloc {
        SpanAlloc {
            base: base.clone(),
            next: std::cell::Cell::new(first_offset),
        }
    }

    fn fresh(&self) -> Span {
        let offset = self.next.get();
        self.next.set(offset + 1);
        Span {
            file: self.base.file.clone(),
            start_byte: 4_000_000_000 + offset * 2,
            end_byte: 4_000_000_000 + offset * 2 + 1,
            start_line: 1,
            start_col: offset * 2 + 1,
            end_line: 1,
            end_col: offset * 2 + 2,
        }
    }
}

struct TypeCtx<'a> {
    provider: &'a str,
    type_names: &'a BTreeSet<String>,
    capability_names: &'a BTreeSet<String>,
    spans: &'a SpanAlloc,
}

fn convert_type(
    value: &Value,
    generics: &BTreeMap<i64, String>,
    regions: &BTreeMap<i64, String>,
    ctx: &TypeCtx,
) -> Result<Type, String> {
    let Some(kind) = value.get("kind").and_then(Value::as_str) else {
        return Err("interface type is missing `kind`".to_string());
    };
    let span = ctx.spans.fresh();
    let convert_args = |value: &Value, key: &str| -> Result<Vec<Type>, String> {
        let mut out = Vec::new();
        for arg in value.get(key).and_then(Value::as_array).cloned().unwrap_or_default().iter() {
            out.push(convert_type(arg, generics, regions, ctx)?);
        }
        Ok(out)
    };
    match kind {
        "prim" => {
            let name = value.get("name").and_then(Value::as_str).unwrap_or("");
            let prim = match name {
                "Int" => Prim::Int,
                "Float" => Prim::Float,
                "Bool" => Prim::Bool,
                "Text" => Prim::Text,
                "Bytes" => Prim::Bytes,
                "Unit" => Prim::Unit,
                "Allocator" => Prim::Allocator,
                other => return Err(format!("unsupported primitive type `{}`", other)),
            };
            Ok(Type::Prim { kind: prim, span })
        }
        "generic" => {
            let index = value.get("index").and_then(Value::as_i64).unwrap_or(-1);
            let name = generics
                .get(&index)
                .cloned()
                .ok_or_else(|| format!("interface generic index {} is out of range", index))?;
            Ok(Type::Named {
                name: Ident { name, span: span.clone() },
                args: Vec::new(),
                span,
            })
        }
        "named" => {
            let name = value.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let module_id = value.get("module_id").and_then(Value::as_str);
            if let Some(module_id) = module_id {
                if module_id != ctx.provider {
                    return Err(format!(
                        "provider `{}` signature references type `{}.{}` from another module; transitive imported types are not yet supported",
                        ctx.provider, module_id, name
                    ));
                }
            }
            let args = convert_args(value, "args")?;
            let builtin = matches!(name.as_str(), "Result" | "Option" | "Region" | "Arena");
            if !builtin && !ctx.type_names.contains(&name) {
                return Err(format!(
                    "provider `{}` signature references named type `{}` that is not in its interface",
                    ctx.provider, name
                ));
            }
            Ok(Type::Named {
                name: Ident { name, span: span.clone() },
                args,
                span,
            })
        }
        "capability" => {
            let name = value.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let module_id = value.get("module_id").and_then(Value::as_str);
            if let Some(module_id) = module_id {
                if module_id != ctx.provider {
                    return Err(format!(
                        "provider `{}` signature references capability `{}.{}` from another module; transitive imported capabilities are not yet supported",
                        ctx.provider, module_id, name
                    ));
                }
            }
            if !ctx.capability_names.contains(&name) {
                return Err(format!(
                    "provider `{}` signature references capability `{}` that is not in its interface",
                    ctx.provider, name
                ));
            }
            Ok(Type::Named {
                name: Ident {
                    name: "capability".to_string(),
                    span: span.clone(),
                },
                args: vec![Type::Named {
                    name: Ident { name, span: span.clone() },
                    args: Vec::new(),
                    span: span.clone(),
                }],
                span,
            })
        }
        "record" => {
            let mut fields = Vec::new();
            for field in value.get("fields").and_then(Value::as_array).cloned().unwrap_or_default().iter() {
                fields.push(FieldDecl {
                    name: Ident {
                        name: field.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                        span: span.clone(),
                    },
                    ty: convert_type(field.get("type").unwrap_or(&Value::Null), generics, regions, ctx)?,
                    span: span.clone(),
                });
            }
            Ok(Type::Record { fields, span })
        }
        "tuple" => Ok(Type::Tuple {
            elems: convert_args(value, "elements")?,
            span,
        }),
        "array" => {
            let elem = convert_type(value.get("element").unwrap_or(&Value::Null), generics, regions, ctx)?;
            let size = value.get("size").and_then(Value::as_str).unwrap_or("0").to_string();
            Ok(Type::Array {
                elem: Box::new(elem),
                size: Ident { name: size, span: span.clone() },
                span,
            })
        }
        "slice" => Ok(Type::Slice {
            elem: Box::new(convert_type(value.get("element").unwrap_or(&Value::Null), generics, regions, ctx)?),
            span,
        }),
        "linear" => Ok(Type::Linear {
            inner: Box::new(convert_type(value.get("inner").unwrap_or(&Value::Null), generics, regions, ctx)?),
            span,
        }),
        "atomic" => Ok(Type::Atomic {
            inner: Box::new(convert_type(value.get("inner").unwrap_or(&Value::Null), generics, regions, ctx)?),
            span,
        }),
        "secret" => Ok(Type::Secret {
            inner: Box::new(convert_type(value.get("inner").unwrap_or(&Value::Null), generics, regions, ctx)?),
            span,
        }),
        "borrow" => {
            let region_value = value.get("region").unwrap_or(&Value::Null);
            let region = match region_value.get("kind").and_then(Value::as_str) {
                Some("region_param") => {
                    let index = region_value.get("index").and_then(Value::as_i64).unwrap_or(-1);
                    regions
                        .get(&index)
                        .cloned()
                        .ok_or_else(|| format!("interface region index {} is out of range", index))?
                }
                _ => region_value
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("static")
                    .to_string(),
            };
            Ok(Type::Borrow {
                region: Ident { name: region, span: span.clone() },
                mutable: value.get("mutable").and_then(Value::as_bool).unwrap_or(false),
                target: Box::new(convert_type(value.get("target").unwrap_or(&Value::Null), generics, regions, ctx)?),
                span,
            })
        }
        "fn" => Ok(Type::Fn {
            params: convert_args(value, "params")?,
            ret: Box::new(convert_type(value.get("result").unwrap_or(&Value::Null), generics, regions, ctx)?),
            dependent: value.get("dependent").and_then(Value::as_bool).unwrap_or(false),
            span,
        }),
        other => Err(format!("interface type kind `{}` is not supported in per-module stubs", other)),
    }
}

fn convert_generic_params(
    entry: &Value,
    spans: &SpanAlloc,
) -> Result<(Vec<GenericParam>, BTreeMap<i64, String>), String> {
    let span = spans.fresh();
    let mut params = Vec::new();
    let mut names = BTreeMap::new();
    for generic in entry
        .get("generic_params")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
    {
        let index = generic.get("index").and_then(Value::as_i64).unwrap_or(-1);
        if generic.get("bound").map(|value| !matches!(value, Value::Null)).unwrap_or(false) {
            return Err("generic trait bounds in provider interface exports are not yet supported".to_string());
        }
        let name = format!("t{}", index);
        names.insert(index, name.clone());
        params.push(GenericParam {
            name: Ident { name, span: span.clone() },
            bound: None,
            span: span.clone(),
        });
    }
    Ok((params, names))
}

fn convert_lifetime_params(
    count: i64,
    spans: &SpanAlloc,
) -> (Vec<LifetimeParam>, BTreeMap<i64, String>) {
    let span = spans.fresh();
    let mut params = Vec::new();
    let mut names = BTreeMap::new();
    for index in 0..count.max(0) {
        let name = format!("r{}", index);
        names.insert(index, name.clone());
        params.push(LifetimeParam {
            name: Ident { name, span: span.clone() },
            span: span.clone(),
        });
    }
    (params, names)
}

fn convert_modifier(name: &str) -> Result<ParamMod, String> {
    match name {
        "move" => Ok(ParamMod::Move),
        "allocator" => Ok(ParamMod::Allocator),
        "grant" => Ok(ParamMod::Grant),
        "region" => Ok(ParamMod::Region),
        "cancel" => Ok(ParamMod::Cancel),
        other => Err(format!("unsupported parameter modifier `{}`", other)),
    }
}

fn convert_right(name: &str) -> Result<Right, String> {
    match name {
        "read" => Ok(Right::Read),
        "write" => Ok(Right::Write),
        "call" => Ok(Right::Call),
        "attenuate" => Ok(Right::Attenuate),
        other => Err(format!("unsupported capability right `{}`", other)),
    }
}

fn convert_effects(value: &Value, spans: &SpanAlloc) -> Result<Effects, String> {
    let span = spans.fresh();
    let names: Vec<String> = value
        .get("effects")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .map(|name| name.to_string())
        .collect();
    if names.is_empty() {
        return Ok(Effects::None { span: span.clone() });
    }
    for name in &names {
        if !BUILTIN_EFFECTS.contains(&name.as_str()) {
            return Err(format!(
                "user-defined effect `{}` in an imported signature is not yet supported",
                name
            ));
        }
    }
    Ok(Effects::Set {
        refs: names
            .into_iter()
            .map(|name| Ident { name, span: span.clone() })
            .collect(),
        span: span.clone(),
    })
}

fn convert_const_expr(value: &Value, spans: &SpanAlloc) -> Result<Expr, String> {
    let span = spans.fresh();
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("");
    let kind = match kind {
        "int" => ExprKind::Int {
            text: value.get("value").and_then(Value::as_i64).unwrap_or(0).to_string(),
        },
        "float" => ExprKind::Float {
            text: value.get("text").and_then(Value::as_str).unwrap_or("0.0").to_string(),
        },
        "string" => ExprKind::String {
            // Re-encode the decoded value as a source STRING token.
            text: format!("\"{}\"", value.get("value").and_then(Value::as_str).unwrap_or("")),
        },
        "bool" => ExprKind::Bool(value.get("value").and_then(Value::as_bool).unwrap_or(false)),
        "unit" => ExprKind::Unit,
        other => return Err(format!("unsupported exported const value kind `{}`", other)),
    };
    Ok(Expr {
        kind,
        ext: None,
        span: span.clone(),
    })
}

/// Build one stub module containing only the provider's exported declarations
/// materialized from its interface record.
fn stub_module_for(provider: &str, interface: &ModuleInterface, spans: &SpanAlloc) -> Result<Module, String> {
    let types: Vec<&Value> = interface_array(interface, "types");
    let exports: Vec<&Value> = interface_array(interface, "exports");
    let type_names: BTreeSet<String> = types
        .iter()
        .filter_map(|entry| entry.get("name").and_then(Value::as_str))
        .map(|name| name.to_string())
        .collect();
    let capability_names: BTreeSet<String> = exports
        .iter()
        .filter(|entry| entry.get("kind").and_then(Value::as_str) == Some("capability"))
        .filter_map(|entry| entry.get("name").and_then(Value::as_str))
        .map(|name| name.to_string())
        .collect();
    let ctx = TypeCtx {
        provider,
        type_names: &type_names,
        capability_names: &capability_names,
        spans,
    };
    let mut items: Vec<Item> = Vec::new();

    // Type definitions first.
    for entry in &types {
        let kind = entry.get("kind").and_then(Value::as_str).unwrap_or("");
        let name = entry.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let (generic_params, generics) = convert_generic_params(entry, spans)?;
        let (lifetime_params, regions) =
            convert_lifetime_params(entry.get("lifetime_params").and_then(Value::as_i64).unwrap_or(0), spans);
        match kind {
            "record" => {
                let mut fields = Vec::new();
                for field in entry.get("fields").and_then(Value::as_array).cloned().unwrap_or_default().iter() {
                    fields.push(FieldDecl {
                        name: Ident {
                            name: field.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                            span: spans.fresh(),
                        },
                        ty: convert_type(field.get("type").unwrap_or(&Value::Null), &generics, &regions, &ctx)?,
                        span: spans.fresh(),
                    });
                }
                items.push(Item::Record(RecordDecl {
                    name: Ident { name, span: spans.fresh() },
                    generic_params,
                    lifetime_params,
                    fields,
                    span: spans.fresh(),
                }));
            }
            "enum" => {
                let mut variants = Vec::new();
                for variant in entry.get("variants").and_then(Value::as_array).cloned().unwrap_or_default().iter() {
                    let mut payload = Vec::new();
                    for payload_type in variant.get("payload").and_then(Value::as_array).cloned().unwrap_or_default().iter() {
                        payload.push(convert_type(payload_type, &generics, &regions, &ctx)?);
                    }
                    variants.push(Variant {
                        name: Ident {
                            name: variant.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                            span: spans.fresh(),
                        },
                        payload,
                        span: spans.fresh(),
                    });
                }
                items.push(Item::Enum(EnumDecl {
                    name: Ident { name, span: spans.fresh() },
                    generic_params,
                    lifetime_params,
                    variants,
                    span: spans.fresh(),
                }));
            }
            other => {
                return Err(format!(
                    "provider `{}` exports a type of kind `{}` that is not yet supportable as a stub",
                    provider, other
                ))
            }
        }
    }

    // Value exports: constants, capabilities and functions.
    for entry in &exports {
        let kind = entry.get("kind").and_then(Value::as_str).unwrap_or("");
        let name = entry.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let empty_generics = BTreeMap::new();
        let empty_regions = BTreeMap::new();
        match kind {
            "const" => {
                let ty = convert_type(
                    entry.get("type").unwrap_or(&Value::Null),
                    &empty_generics,
                    &empty_regions,
                    &ctx,
                )?;
                let value = convert_const_expr(entry.get("value").unwrap_or(&Value::Null), spans)?;
                items.push(Item::Const(ConstDecl {
                    name: Ident { name, span: spans.fresh() },
                    ty,
                    value,
                    budget: Ident { name: "10".to_string(), span: spans.fresh() },
                    span: spans.fresh(),
                }));
            }
            "capability" => {
                let class = match entry.get("class").and_then(Value::as_str) {
                    Some("filesystem") => Some(CapabilityClass::Filesystem),
                    Some("network") => Some(CapabilityClass::Network),
                    Some("process_control") => Some(CapabilityClass::ProcessControl),
                    Some("ffi") => Some(CapabilityClass::Ffi),
                    Some("device") => Some(CapabilityClass::Device),
                    Some(other) => return Err(format!("unsupported capability class `{}`", other)),
                    None => None,
                };
                items.push(Item::Capability(CapabilityDecl {
                    name: Ident { name, span: spans.fresh() },
                    class,
                    span: spans.fresh(),
                }));
            }
            "fn" => {
                let signature = entry.get("signature").unwrap_or(&Value::Null);
                let (generic_params, _generics) = convert_generic_params(signature, spans)?;
                if !generic_params.is_empty() {
                    return Err(format!(
                        "provider `{}` exports generic function `{}`; imported generic functions are not yet supported by per-module checking",
                        provider, name
                    ));
                }
                let lifetimes = signature.get("lifetime_params").and_then(Value::as_i64).unwrap_or(0);
                let (lifetime_params, regions) = convert_lifetime_params(lifetimes, spans);
                let mut params = Vec::new();
                let mut arg_exprs = Vec::new();
                for (index, param) in signature
                    .get("params")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                {
                    let pname = format!("p{}", index);
                    let modifier = match param.get("modifier").and_then(Value::as_str) {
                        Some(value) => Some(convert_modifier(value)?),
                        None => None,
                    };
                    let mut requires = Vec::new();
                    for right in param.get("requires").and_then(Value::as_array).cloned().unwrap_or_default().iter() {
                        requires.push(convert_right(right.as_str().unwrap_or(""))?);
                    }
                    params.push(Param {
                        modifier,
                        name: Ident { name: pname.clone(), span: spans.fresh() },
                        ty: convert_type(param.get("type").unwrap_or(&Value::Null), &empty_generics, &regions, &ctx)?,
                        requires,
                        span: spans.fresh(),
                    });
                    // Parser-produced ASTs share one span between an
                    // identifier expression and its enclosing Expr node; the
                    // typed model records identifier targets by the enclosing
                    // expression span, so mirror that shape here.
                    let arg_span = spans.fresh();
                    arg_exprs.push(Expr {
                        kind: ExprKind::Ident(Ident { name: pname, span: arg_span.clone() }),
                        ext: None,
                        span: arg_span,
                    });
                }
                let ret = convert_type(signature.get("result").unwrap_or(&Value::Null), &empty_generics, &regions, &ctx)?;
                let effects = convert_effects(signature, spans)?;
                // Stub body: call itself with its own parameters. This
                // typechecks for every return type without synthesizing a
                // value and is never emitted (stub functions are removed from
                // the per-module TIR).
                let callee_span = spans.fresh();
                let self_call = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(Expr {
                            kind: ExprKind::Ident(Ident { name: name.clone(), span: callee_span.clone() }),
                            ext: None,
                            span: callee_span,
                        }),
                        args: arg_exprs,
                    },
                    ext: None,
                    span: spans.fresh(),
                };
                let body = vec![Stmt::Ret {
                    value: self_call,
                    span: spans.fresh(),
                }];
                items.push(Item::Fn(FnDecl {
                    name: Ident { name, span: spans.fresh() },
                    generic_params,
                    lifetime_params,
                    params,
                    ret,
                    effects,
                    body,
                    dependent: signature.get("dependent").and_then(Value::as_bool).unwrap_or(false),
                    span: spans.fresh(),
                }));
            }
            other => {
                return Err(format!(
                    "provider `{}` exports value kind `{}` that is not yet supportable as a stub",
                    provider, other
                ))
            }
        }
    }

    Ok(Module {
        name: Ident { name: "stub".to_string(), span: spans.fresh() },
        id: Ident { name: format!("\"{}\"", provider), span: spans.fresh() },
        generation: Ident { name: "1".to_string(), span: spans.fresh() },
        termination: None,
        imports: Vec::new(),
        items,
        span: spans.fresh(),
    })
}

// ---------------------------------------------------------------------------
// Per-module build
// ---------------------------------------------------------------------------

struct StubFunction {
    provider: String,
    export_name: String,
    export_version: i64,
}

struct BuildContext<'a> {
    linked: &'a LinkedWorkspace,
    target: &'a str,
    prefixes: BTreeMap<String, String>,
    stub_functions_by_name: BTreeMap<String, StubFunction>,
}

fn build_synthetic(
    linked: &LinkedWorkspace,
    target: &str,
) -> Result<(Module, BTreeMap<String, String>, BTreeMap<String, InterfaceHash>), Vec<Diagnostic>> {
    let display = linked
        .displays
        .get(target)
        .map(String::as_str)
        .unwrap_or(target);
    let target_interface = linked.interfaces[target].clone();
    let imports = target_interface.imports.clone();
    let mut order: Vec<String> = Vec::new();
    let mut modules: BTreeMap<String, Module> = BTreeMap::new();
    let mut facts: BTreeMap<String, crate::ModuleFacts> = BTreeMap::new();
    let mut interfaces: BTreeMap<String, ModuleInterface> = BTreeMap::new();
    for (provider_index, (provider, _)) in imports.iter().enumerate() {
        let provider_interface = &linked.interfaces[provider];
        let span = linked
            .modules
            .get(provider)
            .map(|module| module.span.clone())
            .unwrap_or_else(|| file_span(provider));
        let spans = SpanAlloc::new(&span, provider_index as u64 * 1_000_000);
        let stub = stub_module_for(provider, provider_interface, &spans)
            .map_err(|message| unsupported(display, message))?;
        facts.insert(provider.clone(), module_facts(&stub));
        interfaces.insert(provider.clone(), provider_interface.clone());
        modules.insert(provider.clone(), stub);
        order.push(provider.clone());
    }
    order.push(target.to_string());
    modules.insert(target.to_string(), linked.modules[target].clone());
    facts.insert(target.to_string(), linked.facts[target].clone());
    interfaces.insert(target.to_string(), target_interface);
    let mut diags: Vec<Diagnostic> = Vec::new();
    let (synthetic, prefixes) =
        merge_modules(&order, &modules, &facts, &interfaces, target, &mut diags);
    if !diags.is_empty() {
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    let mut provider_hashes: BTreeMap<String, InterfaceHash> = BTreeMap::new();
    for (provider, _) in &imports {
        provider_hashes.insert(provider.clone(), linked.interfaces[provider].hash.clone());
    }
    Ok((synthetic, prefixes, provider_hashes))
}

fn transform_calls(value: &Value, stub_functions: &BTreeMap<String, (String, String, i64)>) -> Value {
    match value {
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| transform_calls(item, stub_functions)).collect())
        }
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("call") {
                if let Some(callee) = map.get("callee").and_then(Value::as_str) {
                    if let Some((provider, export_name, version)) = stub_functions.get(callee) {
                        return object(vec![
                            ("kind", string("dispatch_external")),
                            ("id", map.get("id").cloned().unwrap_or(Value::Null)),
                            ("module_id", string(provider)),
                            ("export_name", string(export_name)),
                            ("export_version", Value::Int(*version)),
                            (
                                "arguments",
                                map.get("arguments").cloned().unwrap_or(Value::Array(Vec::new())),
                            ),
                            ("type", map.get("type").cloned().unwrap_or(Value::Null)),
                        ]);
                    }
                }
            }
            let mut out = BTreeMap::new();
            for (key, child) in map {
                out.insert(key.clone(), transform_calls(child, stub_functions));
            }
            Value::Object(out)
        }
        _ => value.clone(),
    }
}

/// Canonical module text with import declarations sorted by provider ID and
/// alias. Import declaration order is semantically irrelevant (and does not
/// affect the interface hash or link order), so the per-module TIR source
/// revision must not change when imports are reordered.
fn stable_module_source(module: &Module) -> String {
    if module.imports.len() <= 1 {
        return themis_parser::canonical_text(module);
    }
    let mut sorted = module.clone();
    sorted.imports.sort_by(|left, right| {
        let left_id = themis_parser::string_literal_value(&left.module_id.name);
        let right_id = themis_parser::string_literal_value(&right.module_id.name);
        left_id
            .cmp(&right_id)
            .then_with(|| left.alias.name.cmp(&right.alias.name))
    });
    themis_parser::canonical_text(&sorted)
}

fn build_one(
    linked: &LinkedWorkspace,
    target: &str,
) -> Result<(Value, String), Vec<Diagnostic>> {
    let display = linked
        .displays
        .get(target)
        .map(String::as_str)
        .unwrap_or(target);
    let (synthetic, prefixes, _provider_hashes) = build_synthetic(linked, target)?;
    let revision = format!(
        "sha256:{}",
        themis_tir::sha256_hex(stable_module_source(&linked.modules[target]).as_bytes())
    );
    let outcome = themis_tir_lower::lower_module_with_revision(&synthetic, &revision);
    if !outcome.ok {
        if let Some(internal) = outcome.internal_error {
            return Err(unsupported(display, format!("per-module lowering: {}", internal)));
        }
        let mut diags = outcome.diagnostics;
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    let Some(tir) = outcome.tir else {
        return Err(unsupported(display, "per-module lowering produced no TIR".to_string()));
    };

    // Stub function names are `<prefix><export_name>` for each direct import.
    let target_interface = &linked.interfaces[target];
    let mut stub_functions_by_name: BTreeMap<String, StubFunction> = BTreeMap::new();
    for (provider, _) in &target_interface.imports {
        let prefix = prefixes.get(provider).cloned().unwrap_or_default();
        let provider_interface = &linked.interfaces[provider];
        for export in provider_interface.value_exports() {
            if export.kind == ExportKind::Fn {
                stub_functions_by_name.insert(
                    format!("{}{}", prefix, export.name),
                    StubFunction {
                        provider: provider.clone(),
                        export_name: export.name.clone(),
                        export_version: export.version,
                    },
                );
            }
        }
    }
    let ctx = BuildContext {
        linked,
        target,
        prefixes,
        stub_functions_by_name,
    };
    let transformed = transform_tir(&tir, &ctx).map_err(|message| unsupported(display, message))?;
    let errors = themis_tir::validate_document(&transformed);
    if let Some(first) = errors.first() {
        return Err(unsupported(
            display,
            format!(
                "per-module TIR for `{}` failed validation: {} {}: {}",
                target,
                first.code.as_str(),
                first.path,
                first.message
            ),
        ));
    }
    let json = String::from_utf8(themis_tir::canonical_json(&transformed).unwrap_or_default())
        .unwrap_or_default();
    Ok((transformed, json))
}

/// Imported enum type externalization decision for one per-module TIR
/// document. `old_name` is the merge-prefixed materialized declaration name;
/// `name` is the provider's exported enum name, which is also the name of the
/// local layout witness declaration kept for the LLVM backend and validator
/// (the TIR schema has no enum layout in `module.imports`).
struct ExternalEnum {
    name: String,
    provider: String,
}

/// Decide which imported enums can be referenced with the real external
/// `module_id` type form. The enum name must be unique across the target's
/// direct providers and must not collide with a target-local top-level name;
/// otherwise the existing prefixed materialization is kept.
fn external_enum_map(
    ctx: &BuildContext,
    declarations: &[Value],
) -> BTreeMap<String, ExternalEnum> {
    let target_interface = &ctx.linked.interfaces[ctx.target];
    let mut local_names: BTreeSet<String> = BTreeSet::new();
    if let Some(facts) = ctx.linked.facts.get(ctx.target) {
        local_names.extend(facts.values.iter().cloned());
        local_names.extend(facts.types.iter().cloned());
        local_names.extend(facts.capabilities.iter().cloned());
    }
    let mut candidates: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (provider, _) in &target_interface.imports {
        let prefix = ctx.prefixes.get(provider).cloned().unwrap_or_default();
        let Some(provider_interface) = ctx.linked.interfaces.get(provider) else {
            continue;
        };
        for export in provider_interface.type_exports() {
            if export.kind != "enum" {
                continue;
            }
            candidates
                .entry(export.name.clone())
                .or_default()
                .push((provider.clone(), format!("{}{}", prefix, export.name)));
        }
    }
    let mut selected: BTreeMap<String, ExternalEnum> = BTreeMap::new();
    for (name, entries) in candidates {
        if entries.len() != 1 || local_names.contains(&name) {
            continue;
        }
        let Some((provider, old_name)) = entries.into_iter().next() else {
            continue;
        };
        let has_witness = declarations.iter().any(|declaration| {
            declaration.get("kind").and_then(Value::as_str) == Some("enum")
                && declaration.get("name").and_then(Value::as_str) == Some(old_name.as_str())
        });
        if !has_witness {
            continue;
        }
        selected.insert(old_name, ExternalEnum { name, provider });
    }
    selected
}

fn rewrite_external_enum_types(
    value: &Value,
    external_enums: &BTreeMap<String, ExternalEnum>,
) -> Value {
    match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| rewrite_external_enum_types(item, external_enums))
                .collect(),
        ),
        Value::Object(map) => {
            // Type object: enum with the materialized prefix name becomes the
            // external module_id form. Declarations are distinguished by their
            // `variants`/`symbol_id` keys and are renamed separately.
            if map.get("kind").and_then(Value::as_str) == Some("enum")
                && !map.contains_key("module_id")
                && !map.contains_key("variants")
                && !map.contains_key("symbol_id")
            {
                if let Some(name) = map.get("name").and_then(Value::as_str) {
                    if let Some(external) = external_enums.get(name) {
                        let args = map
                            .get("args")
                            .cloned()
                            .unwrap_or_else(|| Value::Array(Vec::new()));
                        return object(vec![
                            ("kind", string("enum")),
                            ("name", string(&external.name)),
                            ("args", rewrite_external_enum_types(&args, external_enums)),
                            ("module_id", string(&external.provider)),
                        ]);
                    }
                }
            }
            let mut out = BTreeMap::new();
            for (key, child) in map {
                out.insert(key.clone(), rewrite_external_enum_types(child, external_enums));
            }
            // A variant instruction names its enum declaration in `enum`; the
            // rewritten external type carries the unprefixed provider name.
            if out.get("kind").and_then(Value::as_str) == Some("variant") {
                if let Some(enum_name) = out.get("enum").and_then(Value::as_str) {
                    if let Some(external) = external_enums.get(enum_name) {
                        out.insert("enum".to_string(), string(&external.name));
                    }
                }
            }
            Value::Object(out)
        }
        _ => value.clone(),
    }
}

fn transform_tir(tir: &Value, ctx: &BuildContext) -> Result<Value, String> {
    let Some(module) = tir.get("module").cloned() else {
        return Err("synthetic TIR has no module".to_string());
    };
    let source_revision = tir.get("source_revision").cloned().unwrap_or(Value::Null);
    let mut module_map = match module {
        Value::Object(map) => map,
        _ => return Err("synthetic TIR module is not an object".to_string()),
    };
    let declarations = module_map
        .get("declarations")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let functions = module_map
        .get("functions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    // Identify stub fn declarations/function ids and keep materialized type,
    // const and capability declarations.
    let mut stub_fn_ids: BTreeMap<String, (String, String, i64)> = BTreeMap::new();
    let mut kept_declarations: Vec<Value> = Vec::new();
    let mut fn_decl_by_name: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut const_decl_by_name: BTreeMap<String, (String, Value)> = BTreeMap::new();
    let mut capability_decl_by_name: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    for declaration in &declarations {
        let kind = declaration.get("kind").and_then(Value::as_str).unwrap_or("");
        let name = declaration.get("name").and_then(Value::as_str).unwrap_or("");
        let symbol = declaration
            .get("symbol_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match kind {
            "fn" => {
                if let Some(stub) = ctx.stub_functions_by_name.get(name) {
                    let function_id = declaration
                        .get("function_id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    stub_fn_ids.insert(
                        function_id,
                        (stub.provider.clone(), stub.export_name.clone(), stub.export_version),
                    );
                    continue;
                }
                fn_decl_by_name.insert(name.to_string(), (symbol, name.to_string()));
                kept_declarations.push(declaration.clone());
            }
            "const" => {
                const_decl_by_name.insert(
                    name.to_string(),
                    (symbol, declaration.get("type").cloned().unwrap_or(Value::Null)),
                );
                kept_declarations.push(declaration.clone());
            }
            "capability" => {
                capability_decl_by_name.insert(
                    name.to_string(),
                    (
                        symbol,
                        declaration.get("class").and_then(Value::as_str).map(|v| v.to_string()),
                    ),
                );
                kept_declarations.push(declaration.clone());
            }
            _ => kept_declarations.push(declaration.clone()),
        }
    }

    // Choose imported enums that can use the real external module_id type
    // form with a local layout witness declaration named like the provider's
    // export; colliding names keep the existing prefixed materialization.
    let external_enums = external_enum_map(ctx, &kept_declarations);
    for declaration in &mut kept_declarations {
        if declaration.get("kind").and_then(Value::as_str) == Some("enum") {
            let old_name = declaration
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if let Some(external) = external_enums.get(&old_name) {
                if let Value::Object(map) = declaration {
                    map.insert("name".to_string(), string(&external.name));
                }
            }
        }
    }

    // Stub functions: capture contract signatures/effects and drop the
    // functions; rewrite calls in the target's functions to dispatch_external.
    let mut stub_signatures: BTreeMap<(String, String), (Value, Value)> = BTreeMap::new();
    let mut kept_functions: Vec<Value> = Vec::new();
    for function in &functions {
        let id = function.get("id").and_then(Value::as_str).unwrap_or("");
        if let Some((provider, export_name, _)) = stub_fn_ids.get(id) {
            stub_signatures.insert(
                (provider.clone(), export_name.clone()),
                (
                    function.get("signature").cloned().unwrap_or(Value::Null),
                    function.get("effects").cloned().unwrap_or(Value::Array(Vec::new())),
                ),
            );
            continue;
        }
        let rewritten = transform_calls(function, &stub_fn_ids);
        kept_functions.push(rewritten);
    }

    // Materialized stub declarations (provider types/consts/capabilities) have
    // prefixed names; map each provider export name to its TIR declaration.
    let prefix_for = |provider: &str| -> String { ctx.prefixes.get(provider).cloned().unwrap_or_default() };
    let mut fn_signature_by_export: BTreeMap<String, Value> = BTreeMap::new();
    for (name, (symbol, _)) in &fn_decl_by_name {
        if let Some(function) = kept_functions.iter().find(|function| {
            function.get("symbol_id").and_then(Value::as_str) == Some(symbol.as_str())
        }) {
            fn_signature_by_export.insert(
                name.clone(),
                function.get("signature").cloned().unwrap_or(Value::Null),
            );
        }
    }

    // Export table from the target module's own interface.
    let target_interface = &ctx.linked.interfaces[ctx.target];
    let mut exports: Vec<Value> = Vec::new();
    for export in target_interface.value_exports() {
        match export.kind {
            ExportKind::Fn => {
                let Some((symbol, _)) = fn_decl_by_name.get(&export.name) else {
                    return Err(format!("exported fn `{}` is missing from per-module TIR", export.name));
                };
                let signature = fn_signature_by_export
                    .get(&export.name)
                    .cloned()
                    .ok_or_else(|| format!("exported fn `{}` has no TIR function signature", export.name))?;
                exports.push(object(vec![
                    ("version", Value::Int(export.version)),
                    ("kind", string("fn")),
                    ("symbol_id", string(symbol)),
                    ("export_name", string(&export.name)),
                    ("signature", signature),
                ]));
            }
            ExportKind::Const => {
                let Some((symbol, _)) = const_decl_by_name.get(&export.name) else {
                    return Err(format!("exported const `{}` is missing from per-module TIR", export.name));
                };
                exports.push(object(vec![
                    ("version", Value::Int(export.version)),
                    ("kind", string("const")),
                    ("symbol_id", string(symbol)),
                    ("export_name", string(&export.name)),
                ]));
            }
            ExportKind::Capability => {
                let Some((symbol, _)) = capability_decl_by_name.get(&export.name) else {
                    return Err(format!(
                        "exported capability `{}` is missing from per-module TIR",
                        export.name
                    ));
                };
                exports.push(object(vec![
                    ("version", Value::Int(export.version)),
                    ("kind", string("capability")),
                    ("symbol_id", string(symbol)),
                    ("export_name", string(&export.name)),
                ]));
            }
        }
    }
    exports.sort_by(|left, right| {
        let left_name = left.get("export_name").and_then(Value::as_str).unwrap_or("");
        let right_name = right.get("export_name").and_then(Value::as_str).unwrap_or("");
        left_name.cmp(right_name)
    });

    // Import contracts from the direct imports' interface exports.
    let mut imports: Vec<Value> = Vec::new();
    for (provider, hash) in &target_interface.imports {
        let provider_interface = &ctx.linked.interfaces[provider];
        let prefix = prefix_for(provider);
        let mut contract: Vec<Value> = Vec::new();
        for export in provider_interface.value_exports() {
            match export.kind {
                ExportKind::Fn => {
                    let Some((signature, effects)) =
                        stub_signatures.get(&(provider.clone(), export.name.clone()))
                    else {
                        return Err(format!(
                            "provider `{}` exported fn `{}` has no stub TIR signature",
                            provider, export.name
                        ));
                    };
                    contract.push(object(vec![
                        ("kind", string("fn")),
                        ("export_name", string(&export.name)),
                        ("export_version", Value::Int(export.version)),
                        ("signature", signature.clone()),
                        ("effects", effects.clone()),
                    ]));
                }
                ExportKind::Const => {
                    let name = format!("{}{}", prefix, export.name);
                    let Some((_, ty)) = const_decl_by_name.get(&name) else {
                        return Err(format!(
                            "provider `{}` exported const `{}` has no materialized TIR declaration",
                            provider, export.name
                        ));
                    };
                    contract.push(object(vec![
                        ("kind", string("const")),
                        ("export_name", string(&export.name)),
                        ("export_version", Value::Int(export.version)),
                        ("type", ty.clone()),
                    ]));
                }
                ExportKind::Capability => {
                    let name = format!("{}{}", prefix, export.name);
                    let Some((_, class)) = capability_decl_by_name.get(&name) else {
                        return Err(format!(
                            "provider `{}` exported capability `{}` has no materialized TIR declaration",
                            provider, export.name
                        ));
                    };
                    let mut pairs = vec![
                        ("kind", string("capability")),
                        ("export_name", string(&export.name)),
                        ("export_version", Value::Int(export.version)),
                    ];
                    if let Some(class) = class {
                        pairs.push(("class", string(class)));
                    }
                    contract.push(object(pairs));
                }
            }
        }
        for export in provider_interface.type_exports() {
            contract.push(object(vec![
                ("kind", string(export.kind)),
                ("export_name", string(&export.name)),
                ("export_version", Value::Int(export.version)),
            ]));
        }
        contract.sort_by(|left, right| {
            let left_key = (
                left.get("export_name").and_then(Value::as_str).unwrap_or(""),
                left.get("kind").and_then(Value::as_str).unwrap_or(""),
            );
            let right_key = (
                right.get("export_name").and_then(Value::as_str).unwrap_or(""),
                right.get("kind").and_then(Value::as_str).unwrap_or(""),
            );
            left_key.cmp(&right_key)
        });
        imports.push(object(vec![
            ("module_id", string(provider)),
            ("interface_hash", hash.to_value()),
            ("abi_profile_version", string(ABI_PROFILE_VERSION)),
            ("exports", Value::Array(contract)),
        ]));
    }
    imports.sort_by(|left, right| {
        let left_id = left.get("module_id").and_then(Value::as_str).unwrap_or("");
        let right_id = right.get("module_id").and_then(Value::as_str).unwrap_or("");
        left_id.cmp(right_id)
    });

    // Filter runtime checks owned by stub functions (stub bodies are removed).
    let runtime_checks: Vec<Value> = module_map
        .get("runtime_checks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|check| {
            let function = check
                .get("program_point")
                .and_then(|point| point.get("function"))
                .and_then(Value::as_str)
                .unwrap_or("");
            !stub_fn_ids.contains_key(function)
        })
        .map(|check| transform_calls(&check, &stub_fn_ids))
        .collect();

    module_map.insert(
        "export_table".to_string(),
        object(vec![
            ("schema_version", string(TIR_SCHEMA_0_10)),
            ("exports", Value::Array(exports)),
        ]),
    );
    module_map.insert("declarations".to_string(), Value::Array(kept_declarations));
    module_map.insert("functions".to_string(), Value::Array(kept_functions));
    if runtime_checks.is_empty() {
        module_map.remove("runtime_checks");
    } else {
        module_map.insert("runtime_checks".to_string(), Value::Array(runtime_checks));
    }
    if imports.is_empty() {
        module_map.remove("imports");
    } else {
        module_map.insert("imports".to_string(), Value::Array(imports));
    }

    let module_value = Value::Object(module_map);
    let module_value = if external_enums.is_empty() {
        module_value
    } else {
        rewrite_external_enum_types(&module_value, &external_enums)
    };
    Ok(object(vec![
        ("tir_schema_version", string(TIR_SCHEMA_0_10)),
        ("canonical_form_version", string(TIR_SCHEMA_0_10)),
        ("source_revision", source_revision),
        ("module", module_value),
    ]))
}

/// Build one per-module TIR document for `target` using only its own source and
/// the provider interface records of its direct imports.
pub fn per_module_tir_for(
    linked: &LinkedWorkspace,
    target: &str,
) -> Result<(Value, String), Vec<Diagnostic>> {
    build_one(linked, target)
}

/// Build per-module TIR 0.0.10 documents for every reachable module. Each
/// module is checked separately against materialized provider interface stubs;
/// merged whole-program type checking is not used.
pub fn build_per_module_tir(linked: &LinkedWorkspace) -> Result<ModuleTirSet, Vec<Diagnostic>> {
    let mut documents: BTreeMap<String, Value> = BTreeMap::new();
    let mut json: BTreeMap<String, String> = BTreeMap::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    for target in &linked.order {
        match build_one(linked, target) {
            Ok((document, text)) => {
                documents.insert(target.clone(), document);
                json.insert(target.clone(), text);
            }
            Err(mut diags) => diagnostics.append(&mut diags),
        }
    }
    if !diagnostics.is_empty() {
        sort_diagnostics(&mut diagnostics);
        return Err(diagnostics);
    }
    Ok(ModuleTirSet {
        entry_id: linked.entry_id.clone(),
        order: linked.order.clone(),
        documents,
        json,
    })
}

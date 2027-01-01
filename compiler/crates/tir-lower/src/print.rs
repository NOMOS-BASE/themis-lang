// SPDX-License-Identifier: Apache-2.0

//! TIR v0.0.7 to canonical ANS source printer.
//!
//! Inverts the CFG and expression shapes emitted by `lower.rs`. The printed
//! text is canonicalized with `themis_parser::canonical_text` and parses back
//! cleanly; re-lowering it with the same `source_revision` yields the same
//! TIR document for the reconstructable shapes documented in README.md.

use std::collections::{HashMap, HashSet};

use themis_parser::{canonical_text, parse_module};
use themis_tir::{validate_document, Value};

fn unrecognized(message: String) -> String {
    if message.starts_with("unrecognized TIR shape: ") {
        message
    } else {
        format!("unrecognized TIR shape: {}", message)
    }
}

/// Print a TIR v0.0.7 document as canonical ANS source ending in one LF.
pub fn tir_to_ans(tir: &Value) -> Result<String, String> {
    let document = tir;
    let errors = validate_document(document);
    if let Some(first) = errors.first() {
        let mut message = format!(
            "invalid TIR document ({} error(s)): {} {}: {}",
            errors.len(),
            first.code.as_str(),
            first.path,
            first.message
        );
        if errors.len() > 1 {
            let second = &errors[1];
            message.push_str(&format!(
                "; plus {} {}: {}",
                second.code.as_str(),
                second.path,
                second.message
            ));
        }
        return Err(message);
    }
    let module = ModuleData::parse(document).map_err(unrecognized)?;
    let raw = module.print().map_err(unrecognized)?;
    let parsed = parse_module(raw.as_bytes(), "<printed>");
    if !parsed.ok || !parsed.diagnostics.is_empty() {
        let detail = parsed
            .diagnostics
            .first()
            .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.rendered))
            .unwrap_or_else(|| "parse failed without diagnostics".to_string());
        return Err(unrecognized(format!(
            "printed source does not parse: {}",
            detail
        )));
    }
    let parsed_module = parsed
        .module
        .ok_or_else(|| unrecognized("printed source parsed without a module".to_string()))?;
    Ok(canonical_text(&parsed_module))
}

fn object_field<'a>(value: &'a Value, key: &str, what: &str) -> Result<&'a Value, String> {
    value
        .get(key)
        .ok_or_else(|| format!("{} is missing field {:?}", what, key))
}

fn str_field(value: &Value, key: &str, what: &str) -> Result<String, String> {
    object_field(value, key, what)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{} field {:?} must be a string", what, key))
}

fn int_field(value: &Value, key: &str, what: &str) -> Result<i64, String> {
    object_field(value, key, what)?
        .as_i64()
        .ok_or_else(|| format!("{} field {:?} must be an integer", what, key))
}

fn bool_field(value: &Value, key: &str, what: &str) -> Result<bool, String> {
    object_field(value, key, what)?
        .as_bool()
        .ok_or_else(|| format!("{} field {:?} must be a boolean", what, key))
}

fn array_field<'a>(value: &'a Value, key: &str, what: &str) -> Result<&'a Vec<Value>, String> {
    object_field(value, key, what)?
        .as_array()
        .ok_or_else(|| format!("{} field {:?} must be an array", what, key))
}

fn array_value<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("{} must be an array", what))
}

fn object_value<'a>(value: &'a Value, what: &str) -> Result<&'a Value, String> {
    if value.as_object().is_none() {
        return Err(format!("{} must be an object", what));
    }
    Ok(value)
}

fn kind_of(value: &Value, what: &str) -> Result<String, String> {
    str_field(object_value(value, what)?, "kind", what)
}

fn require_ident(name: &str, what: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let first = chars
        .next()
        .ok_or_else(|| format!("{} identifier is empty", what))?;
    if !(first.is_ascii_alphabetic()) {
        return Err(format!(
            "{} identifier {:?} does not start with an ASCII letter",
            what, name
        ));
    }
    if !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return Err(format!(
            "{} identifier {:?} contains a non-identifier character",
            what, name
        ));
    }
    Ok(())
}

fn string_array_field(value: &Value, key: &str, what: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for item in array_field(value, key, what)? {
        out.push(
            item.as_str()
                .ok_or_else(|| format!("{} field {:?} entries must be strings", what, key))?
                .to_string(),
        );
    }
    Ok(out)
}

fn render_type(ty: &Value) -> Result<String, String> {
    let kind = kind_of(ty, "type")?;
    match kind.as_str() {
        "i64" => Ok("Int".to_string()),
        "f64" => Ok("Float".to_string()),
        "bool" => Ok("Bool".to_string()),
        "text" => Ok("Text".to_string()),
        "bytes" => Ok("Bytes".to_string()),
        "unit" => Ok("Unit".to_string()),
        "allocator" => Ok("Allocator".to_string()),
        "region" => Ok("Region".to_string()),
        "arena" => Ok("Arena".to_string()),
        "capability" => {
            let name = str_field(ty, "name", "capability type")?;
            require_ident(&name, "capability type")?;
            Ok(format!("capability {}", name))
        }
        "result" => Ok(format!(
            "Result <{}, {}>",
            render_type(object_field(ty, "ok", "result type")?)?,
            render_type(object_field(ty, "error", "result type")?)?
        )),
        "option" => Ok(format!(
            "Option <{}>",
            render_type(object_field(ty, "element", "option type")?)?
        )),
        "record" => {
            if ty.get("name").is_some() || ty.get("args").is_some() {
                let name = str_field(ty, "name", "record type")?;
                require_ident(&name, "record type alias")?;
                let args = array_field(ty, "args", "record type")?;
                if args.is_empty() {
                    return Ok(name);
                }
                let mut parts = Vec::new();
                for arg in args {
                    parts.push(render_type(arg)?);
                }
                return Ok(format!("{}<{}>", name, parts.join(", ")));
            }
            let fields = array_field(ty, "fields", "record type")?;
            let mut parts = Vec::new();
            for field in fields {
                let name = str_field(field, "name", "record type field")?;
                let field_ty = render_type(object_field(field, "type", "record type field")?)?;
                parts.push(format!("{}: {}", name, field_ty));
            }
            Ok(format!("record {{ {} }}", parts.join(", ")))
        }
        "enum" => {
            let name = str_field(ty, "name", "enum type")?;
            let args = array_field(ty, "args", "enum type")?;
            if args.is_empty() {
                Ok(name)
            } else {
                let mut parts = Vec::new();
                for arg in args {
                    parts.push(render_type(arg)?);
                }
                Ok(format!("{}<{}>", name, parts.join(", ")))
            }
        }
        "tuple" => {
            let elements = array_field(ty, "elements", "tuple type")?;
            if elements.is_empty() {
                return Err("tuple type has no elements".to_string());
            }
            let mut parts = Vec::new();
            for element in elements {
                parts.push(render_type(element)?);
            }
            Ok(format!("({})", parts.join(", ")))
        }
        "array" => {
            let element = render_type(object_field(ty, "element", "array type")?)?;
            let size = int_field(ty, "size", "array type")?;
            if size < 0 {
                return Err(format!("array type size {} is negative", size));
            }
            Ok(format!("array {} {}", element, size))
        }
        "slice" => {
            let element = render_type(object_field(ty, "element", "slice type")?)?;
            Ok(format!("slice {}", element))
        }
        "linear" => {
            let element = render_type(object_field(ty, "element", "linear type")?)?;
            Ok(format!("linear {}", element))
        }
        "atomic" => {
            let element = render_type(object_field(ty, "element", "atomic type")?)?;
            Ok(format!("atomic {}", element))
        }
        "borrow" => {
            let region = str_field(ty, "region", "borrow type")?;
            let mutable = bool_field(ty, "mutable", "borrow type")?;
            let target = render_type(object_field(ty, "target", "borrow type")?)?;
            let mutable_text = if mutable { " mut" } else { "" };
            Ok(format!("borrow {}{} {}", region, mutable_text, target))
        }
        "fn" => {
            let params = array_field(ty, "params", "fn type")?;
            let mut parts = Vec::new();
            for param in params {
                parts.push(render_type(param)?);
            }
            let result = render_type(object_field(ty, "result", "fn type")?)?;
            Ok(format!("fn ({}) -> {}", parts.join(", "), result))
        }
        "param" => str_field(ty, "name", "param type"),
        other => Err(format!("unknown type kind {:?}", other)),
    }
}

fn render_string_literal(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::from("\"");
    for (index, ch) in chars.iter().enumerate() {
        let code = *ch as u32;
        let printable = *ch != '"' && (0x20..=0x7E).contains(&code);
        let starts_escape = *ch == 'u' && chars.get(index + 1) == Some(&'{');
        if printable && !starts_escape {
            out.push(*ch);
        } else {
            out.push_str(&format!("u{{{:X}}}", code));
        }
    }
    out.push('"');
    out
}

fn render_float_literal(text: &str) -> Result<String, String> {
    let Some((int_part, frac_part)) = text.split_once('.') else {
        return Err(format!(
            "float value {:?} is not a decimal literal with a fraction",
            text
        ));
    };
    if int_part.is_empty()
        || frac_part.is_empty()
        || !int_part.chars().all(|ch| ch.is_ascii_digit())
        || !frac_part.chars().all(|ch| ch.is_ascii_digit())
    {
        return Err(format!(
            "float value {:?} is not a canonical decimal literal",
            text
        ));
    }
    Ok(text.to_string())
}

fn render_int_decl_value(value: i64) -> Result<String, String> {
    if value >= 0 {
        return Ok(value.to_string());
    }
    if value == i64::MIN {
        return Ok("((0 sub 9223372036854775807) sub 1)".to_string());
    }
    Ok(format!("(0 sub {})", value.unsigned_abs()))
}

fn render_generic_params(params: &[Value]) -> Result<String, String> {
    if params.is_empty() {
        return Ok(String::new());
    }
    let mut parts = Vec::new();
    for param in params {
        object_value(param, "generic parameter")?;
        let name = str_field(param, "name", "generic parameter")?;
        require_ident(&name, "generic parameter")?;
        match param.get("bound") {
            Some(bound) => {
                let bound = bound
                    .as_str()
                    .ok_or_else(|| "generic parameter bound must be a string".to_string())?;
                require_ident(bound, "generic parameter bound")?;
                parts.push(format!("{}: {}", name, bound));
            }
            None => parts.push(name),
        }
    }
    Ok(format!("[{}]", parts.join(", ")))
}

fn render_lifetime_params(params: &[String]) -> Result<String, String> {
    if params.is_empty() {
        return Ok(String::new());
    }
    let mut parts = Vec::new();
    for name in params {
        require_ident(name, "lifetime parameter")?;
        parts.push(format!("region {}", name));
    }
    Ok(format!("[{}]", parts.join(", ")))
}

fn lifetime_params_field(value: &Value, what: &str) -> Result<Vec<String>, String> {
    match value.get("lifetime_params") {
        None => Ok(Vec::new()),
        Some(_) => {
            let names = string_array_field(value, "lifetime_params", what)?;
            for name in &names {
                require_ident(name, "lifetime parameter")?;
            }
            Ok(names)
        }
    }
}

fn render_effects(effects: &[String]) -> String {
    if effects.is_empty() {
        "none".to_string()
    } else {
        effects.join(", ")
    }
}

struct ExportInfo {
    version: i64,
    kind: String,
    symbol_id: String,
    export_name: String,
}

struct ModuleData {
    module_name: String,
    module_id: String,
    generation_id: String,
    aliasing: String,
    termination: Option<String>,
    low_level: bool,
    declarations: Vec<Value>,
    exports: Vec<ExportInfo>,
    functions: Vec<FunctionData>,
    fn_by_id: HashMap<String, usize>,
    fn_by_symbol: HashMap<String, usize>,
    const_names: HashMap<String, String>,
    reserved_names: HashSet<String>,
}

struct FunctionData {
    id: String,
    symbol_id: String,
    display_name: String,
    visibility: String,
    signature: Value,
    argument_ids: Vec<String>,
    argument_names: Vec<String>,
    argument_types: Vec<Value>,
    argument_modifiers: Vec<Option<String>>,
    generic_params: Vec<Value>,
    lifetime_params: Vec<String>,
    effects: Vec<String>,
    low_level: bool,
    regions: Vec<RegionData>,
    block_lookup: HashMap<String, (usize, usize)>,
    instrs: HashMap<String, Value>,
}

struct RegionData {
    kind: String,
    name: Option<String>,
    allocator: Option<String>,
    policy: Option<String>,
    timeout: Option<(i64, String)>,
    cancel_token: Option<String>,
    parent_scope: Option<String>,
    blocks: Vec<BlockData>,
}

struct BlockData {
    id: String,
    params: Vec<(String, Value)>,
    scope_name: Option<String>,
    instructions: Vec<Value>,
    terminator: Value,
}

struct BlockSnapshot {
    region_idx: usize,
    block_idx: usize,
    params: Vec<(String, Value)>,
    scope_name: Option<String>,
    instructions: Vec<Value>,
    terminator: Value,
}

impl ModuleData {
    fn parse(document: &Value) -> Result<Self, String> {
        object_value(document, "document")?;
        let version = str_field(document, "tir_schema_version", "document")?;
        if version != "0.0.7" && version != "0.0.8" && version != "0.0.9" {
            return Err(format!("unsupported tir_schema_version {:?}", version));
        }
        let module = object_field(document, "module", "document")?;
        object_value(module, "module")?;
        let module_name = str_field(module, "module_name", "module")?;
        let module_id = str_field(module, "module_id", "module")?;
        let generation_id = str_field(module, "generation_id", "module")?;
        let aliasing = str_field(module, "aliasing", "module")?;
        require_ident(&module_name, "module name")?;
        if aliasing != "tree_borrows" {
            return Err(format!(
                "aliasing model {:?} has no ANS module header spelling",
                aliasing
            ));
        }
        let termination = match module.get("termination") {
            None => None,
            Some(value) => {
                let text = value
                    .as_str()
                    .ok_or_else(|| "module termination must be a string".to_string())?;
                if !matches!(text, "abort" | "unwind") {
                    return Err(format!("unknown module termination {:?}", text));
                }
                Some(text.to_string())
            }
        };
        let low_level = match module.get("low_level") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err("module low_level must be a boolean".to_string()),
        };
        let declarations = array_field(module, "declarations", "module")?.clone();
        let functions_value = array_field(module, "functions", "module")?;
        let mut functions = Vec::new();
        for function in functions_value {
            functions.push(FunctionData::parse(function)?);
        }
        let mut fn_by_id = HashMap::new();
        let mut fn_by_symbol = HashMap::new();
        for (index, function) in functions.iter().enumerate() {
            if fn_by_id.insert(function.id.clone(), index).is_some() {
                return Err(format!("duplicate function id {:?}", function.id));
            }
            if fn_by_symbol
                .insert(function.symbol_id.clone(), index)
                .is_some()
            {
                return Err(format!(
                    "duplicate function symbol_id {:?}",
                    function.symbol_id
                ));
            }
        }
        let export_table = object_field(module, "export_table", "module")?;
        let export_values = array_field(export_table, "exports", "export_table")?;
        let mut exports = Vec::new();
        for entry in export_values {
            object_value(entry, "export entry")?;
            let version = int_field(entry, "version", "export entry")?;
            if version < 1 {
                return Err(format!("export version {} is below 1", version));
            }
            exports.push(ExportInfo {
                version,
                kind: str_field(entry, "kind", "export entry")?,
                symbol_id: str_field(entry, "symbol_id", "export entry")?,
                export_name: str_field(entry, "export_name", "export entry")?,
            });
        }
        let mut const_names = HashMap::new();
        let mut decl_names = Vec::new();
        for decl in &declarations {
            object_value(decl, "declaration")?;
            let kind = kind_of(decl, "declaration")?;
            let name = str_field(decl, "name", "declaration")?;
            decl_names.push(name.clone());
            if kind == "const" {
                let symbol = str_field(decl, "symbol_id", "declaration")?;
                const_names.insert(symbol, name);
            }
        }
        let mut reserved_names: HashSet<String> = HashSet::new();
        for name in &decl_names {
            reserved_names.insert(name.clone());
        }
        for function in &functions {
            reserved_names.insert(function.display_name.clone());
            for param in &function.generic_params {
                if let Some(name) = param.get("name").and_then(Value::as_str) {
                    reserved_names.insert(name.to_string());
                }
            }
        }
        for function in &functions {
            for region in &function.regions {
                if let Some(name) = &region.name {
                    reserved_names.insert(name.clone());
                }
                for block in &region.blocks {
                    if let Some(name) = &block.scope_name {
                        reserved_names.insert(name.clone());
                    }
                    for instruction in &block.instructions {
                        if instruction.get("kind").and_then(Value::as_str) == Some("let") {
                            if let Some(name) = instruction.get("name").and_then(Value::as_str) {
                                reserved_names.insert(name.to_string());
                            }
                        }
                    }
                }
            }
        }
        Ok(ModuleData {
            module_name,
            module_id,
            generation_id,
            aliasing,
            termination,
            low_level,
            declarations,
            exports,
            functions,
            fn_by_id,
            fn_by_symbol,
            const_names,
            reserved_names,
        })
    }

    fn print(&self) -> Result<String, String> {
        let mut lines = Vec::new();
        let termination = match &self.termination {
            Some(value) => format!(" termination {}", value),
            None => String::new(),
        };
        lines.push(format!(
            "module {} id {} generation {} aliasing {}{} do",
            self.module_name,
            render_string_literal(&self.module_id),
            self.generation_id,
            self.aliasing,
            termination
        ));
        let mut export_map: HashMap<(String, String), &ExportInfo> = HashMap::new();
        for export in &self.exports {
            let key = (export.kind.clone(), export.symbol_id.clone());
            if export_map.insert(key, export).is_some() {
                return Err(format!(
                    "duplicate export for {} symbol {:?}",
                    export.kind, export.symbol_id
                ));
            }
        }
        let mut matched_exports: HashSet<(String, String)> = HashSet::new();
        let mut export_order: Vec<(String, String)> = Vec::new();
        let mut fn_decl_order: Vec<String> = Vec::new();
        let mut seen_functions: HashSet<String> = HashSet::new();
        let mut pending_low_level: Vec<(String, Option<i64>)> = Vec::new();
        let mut index = 0;
        while index < self.declarations.len() {
            let decl = &self.declarations[index];
            let kind = kind_of(decl, "declaration")?;
            let symbol_id = str_field(decl, "symbol_id", "declaration")?;
            let name = str_field(decl, "name", "declaration")?;
            match kind.as_str() {
                "record" => {
                    lines.extend(self.print_record_decl(decl)?);
                    index += 1;
                }
                "enum" => {
                    lines.extend(self.print_enum_decl(decl)?);
                    index += 1;
                }
                "trait" => {
                    lines.extend(self.print_trait_decl(decl)?);
                    index += 1;
                }
                "impl" => {
                    let methods = array_field(decl, "methods", "impl declaration")?;
                    let method_ids: Vec<String> = methods
                        .iter()
                        .map(|value| {
                            value
                                .as_str()
                                .map(str::to_string)
                                .ok_or_else(|| "impl method id must be a string".to_string())
                        })
                        .collect::<Result<_, _>>()?;
                    let mut method_decls = Vec::new();
                    for (offset, method_id) in method_ids.iter().enumerate() {
                        let decl_index = index + 1 + offset;
                        if decl_index >= self.declarations.len() {
                            return Err(format!(
                                "impl method function {:?} has no following fn declaration",
                                method_id
                            ));
                        }
                        let method_decl = &self.declarations[decl_index];
                        let method_kind = kind_of(method_decl, "declaration")?;
                        let method_func_id =
                            str_field(method_decl, "function_id", "fn declaration")?;
                        if method_kind != "fn" || &method_func_id != method_id {
                            return Err(format!(
                                "impl method function {:?} is not followed by its fn declaration",
                                method_id
                            ));
                        }
                        method_decls.push(method_decl);
                        fn_decl_order.push(method_func_id);
                    }
                    lines.extend(self.print_impl_decl(decl, &method_decls)?);
                    index += 1 + method_ids.len();
                }
                "capability" => {
                    let class = match decl.get("class") {
                        Some(value) => {
                            let text = value
                                .as_str()
                                .ok_or_else(|| "capability class must be a string".to_string())?;
                            format!(" {}", text)
                        }
                        None => String::new(),
                    };
                    let key = ("capability".to_string(), symbol_id.clone());
                    if let Some(export) = export_map.get(&key) {
                        if export.export_name != name {
                            return Err(format!(
                                "exported capability name {:?} does not match declaration {:?}",
                                export.export_name, name
                            ));
                        }
                        matched_exports.insert(key.clone());
                        export_order.push(key);
                        lines.push(format!(
                            "export version {} capability {}{}",
                            export.version, name, class
                        ));
                    } else {
                        lines.push(format!("capability {}{}", name, class));
                    }
                    index += 1;
                }
                "grant" => {
                    let capability = str_field(decl, "capability", "grant declaration")?;
                    let boundary = str_field(decl, "boundary", "grant declaration")?;
                    let audit = match decl.get("audit") {
                        Some(Value::Bool(true)) => " audit",
                        Some(Value::Bool(false)) | None => "",
                        Some(_) => return Err("grant audit must be a boolean".to_string()),
                    };
                    lines.push(format!(
                        "grant {} at boundary {}{}",
                        capability, boundary, audit
                    ));
                    index += 1;
                }
                "const" => {
                    let ty = object_field(decl, "type", "const declaration")?;
                    let value = object_field(decl, "value", "const declaration")?;
                    let budget = int_field(decl, "budget", "const declaration")?;
                    let rendered = render_const_decl_value(ty, value)?;
                    let body = format!(
                        "const {}: {} = {} budget {}",
                        name,
                        render_type(ty)?,
                        rendered,
                        budget
                    );
                    let key = ("const".to_string(), symbol_id.clone());
                    if let Some(export) = export_map.get(&key) {
                        if export.export_name != name {
                            return Err(format!(
                                "exported const name {:?} does not match declaration {:?}",
                                export.export_name, name
                            ));
                        }
                        matched_exports.insert(key.clone());
                        export_order.push(key);
                        lines.push(format!("export version {} {}", export.version, body));
                    } else {
                        lines.push(body);
                    }
                    index += 1;
                }
                "fn" => {
                    let function_id = str_field(decl, "function_id", "fn declaration")?;
                    let function = self.function_by_id(&function_id)?;
                    if function.display_name != name {
                        return Err(format!(
                            "fn declaration name {:?} does not match function display_name {:?}",
                            name, function.display_name
                        ));
                    }
                    if !seen_functions.insert(function_id.clone()) {
                        return Err(format!(
                            "function {} has more than one fn declaration",
                            function_id
                        ));
                    }
                    fn_decl_order.push(function_id.clone());
                    let key = ("fn".to_string(), symbol_id.clone());
                    let export_version = if let Some(export) = export_map.get(&key) {
                        if export.export_name != name {
                            return Err(format!(
                                "exported fn name {:?} does not match declaration {:?}",
                                export.export_name, name
                            ));
                        }
                        matched_exports.insert(key.clone());
                        export_order.push(key);
                        Some(export.version)
                    } else {
                        None
                    };
                    if export_version.is_some() {
                        if function.visibility != "public" {
                            return Err(format!(
                                "exported function {} has visibility {:?}",
                                function_id, function.visibility
                            ));
                        }
                    } else if function.visibility != "private" {
                        return Err(format!(
                            "function {} has visibility {:?} but no export entry",
                            function_id, function.visibility
                        ));
                    }
                    if function.low_level {
                        if !self.low_level {
                            return Err(format!(
                                "function {} is marked low_level but module.low_level is false",
                                function_id
                            ));
                        }
                        pending_low_level
                            .push((function_id.clone(), export_version.map(|v| v as i64)));
                        index += 1;
                        continue;
                    }
                    lines.extend(self.print_fn_decl(&function_id, export_version)?);
                    index += 1;
                }
                other => return Err(format!("unknown declaration kind {:?}", other)),
            }
        }
        for (key, export) in &export_map {
            if !matched_exports.contains(key) {
                return Err(format!(
                    "export entry {} symbol {:?} has no matching declaration",
                    export.kind, export.symbol_id
                ));
            }
        }
        let actual_export_order: Vec<(String, String)> = self
            .exports
            .iter()
            .map(|export| (export.kind.clone(), export.symbol_id.clone()))
            .collect();
        if actual_export_order != export_order {
            return Err("export table order does not match declaration order".to_string());
        }
        let expected_fn_order: Vec<String> = self
            .functions
            .iter()
            .map(|function| function.id.clone())
            .collect();
        if expected_fn_order != fn_decl_order {
            return Err("function order does not match fn declaration order".to_string());
        }
        if self.low_level {
            lines.push("low_level do".to_string());
            for (function_id, export_version) in &pending_low_level {
                lines.extend(self.print_fn_decl(function_id, *export_version)?);
            }
            lines.push("end".to_string());
        } else if !pending_low_level.is_empty() {
            return Err("low_level functions require module.low_level true".to_string());
        }
        lines.push("end".to_string());
        Ok(format!("{}\n", lines.join("\n")))
    }

    fn function_by_id(&self, id: &str) -> Result<&FunctionData, String> {
        let index = self
            .fn_by_id
            .get(id)
            .ok_or_else(|| format!("function {:?} is not in module.functions", id))?;
        Ok(&self.functions[*index])
    }

    fn print_record_decl(&self, decl: &Value) -> Result<Vec<String>, String> {
        let name = str_field(decl, "name", "record declaration")?;
        require_ident(&name, "record declaration")?;
        let generic =
            render_generic_params(array_field(decl, "generic_params", "record declaration")?)?;
        let lifetime = render_lifetime_params(&lifetime_params_field(decl, "record declaration")?)?;
        let fields = array_field(decl, "fields", "record declaration")?;
        let mut parts = Vec::new();
        for field in fields {
            let field_name = str_field(field, "name", "record field")?;
            let field_ty = render_type(object_field(field, "type", "record field")?)?;
            parts.push(format!("{}: {}", field_name, field_ty));
        }
        Ok(vec![format!(
            "record {}{}{} {{ {} }}",
            name,
            generic,
            lifetime,
            parts.join(", ")
        )])
    }

    fn print_enum_decl(&self, decl: &Value) -> Result<Vec<String>, String> {
        let name = str_field(decl, "name", "enum declaration")?;
        require_ident(&name, "enum declaration")?;
        let generic =
            render_generic_params(array_field(decl, "generic_params", "enum declaration")?)?;
        let lifetime = render_lifetime_params(&lifetime_params_field(decl, "enum declaration")?)?;
        let variants = array_field(decl, "variants", "enum declaration")?;
        let mut parts = Vec::new();
        for variant in variants {
            let variant_name = str_field(variant, "name", "enum variant")?;
            let payload = array_field(variant, "payload", "enum variant")?;
            if payload.is_empty() {
                parts.push(variant_name);
            } else {
                let mut rendered = Vec::new();
                for ty in payload {
                    rendered.push(render_type(ty)?);
                }
                parts.push(format!("{}({})", variant_name, rendered.join(", ")));
            }
        }
        Ok(vec![format!(
            "enum {}{}{} {{ {} }}",
            name,
            generic,
            lifetime,
            parts.join(", ")
        )])
    }

    fn print_trait_decl(&self, decl: &Value) -> Result<Vec<String>, String> {
        let name = str_field(decl, "name", "trait declaration")?;
        require_ident(&name, "trait declaration")?;
        let generic =
            render_generic_params(array_field(decl, "generic_params", "trait declaration")?)?;
        let lifetime = render_lifetime_params(&lifetime_params_field(decl, "trait declaration")?)?;
        let mut lines = Vec::new();
        lines.push(format!("trait {}{}{} do", name, generic, lifetime));
        let methods = array_field(decl, "methods", "trait declaration")?;
        for method in methods {
            let method_name = str_field(method, "name", "trait method")?;
            let signature = object_field(method, "signature", "trait method")?;
            let params = array_field(signature, "params", "trait method signature")?;
            let result = object_field(signature, "result", "trait method signature")?;
            let effects = string_array_field(method, "effects", "trait method")?;
            let method_lifetime =
                render_lifetime_params(&lifetime_params_field(method, "trait method")?)?;
            let mut param_parts = Vec::new();
            let mut seen_params = HashSet::new();
            for param in params {
                object_value(param, "trait parameter")?;
                let param_name = str_field(param, "name", "trait parameter")?;
                require_ident(&param_name, "trait parameter")?;
                if !seen_params.insert(param_name.clone()) {
                    return Err(format!(
                        "trait method {} has duplicate parameter name {:?}",
                        method_name, param_name
                    ));
                }
                let ty = object_field(param, "type", "trait parameter")?;
                param_parts.push(format!("{}: {}", param_name, render_type(ty)?));
            }
            lines.push(format!(
                "  fn {}{} ({}) -> {} effects {}",
                method_name,
                method_lifetime,
                param_parts.join(", "),
                render_type(result)?,
                render_effects(&effects)
            ));
        }
        lines.push("end".to_string());
        Ok(lines)
    }

    fn print_impl_decl(&self, decl: &Value, methods: &[&Value]) -> Result<Vec<String>, String> {
        let generic =
            render_generic_params(array_field(decl, "generic_params", "impl declaration")?)?;
        let lifetime = render_lifetime_params(&lifetime_params_field(decl, "impl declaration")?)?;
        let trait_name = str_field(decl, "trait_name", "impl declaration")?;
        let for_type = render_type(object_field(decl, "for_type", "impl declaration")?)?;
        let mut lines = Vec::new();
        lines.push(format!(
            "impl{}{} {} for {} do",
            generic, lifetime, trait_name, for_type
        ));
        for method_decl in methods {
            let function_id = str_field(method_decl, "function_id", "fn declaration")?;
            let function = self.function_by_id(&function_id)?;
            let decl_name = str_field(method_decl, "name", "fn declaration")?;
            if function.display_name != decl_name {
                return Err(format!(
                    "impl method name {:?} does not match function display_name {:?}",
                    decl_name, function.display_name
                ));
            }
            let key = ("fn".to_string(), function.symbol_id.clone());
            if self
                .exports
                .iter()
                .any(|export| export.kind == "fn" && export.symbol_id == function.symbol_id)
            {
                return Err(format!(
                    "impl method {} cannot be exported in ANS source",
                    function_id
                ));
            }
            let _ = key;
            let mut fn_lines = self.print_fn_decl(&function_id, None)?;
            for line in &mut fn_lines {
                line.insert_str(0, "  ");
            }
            lines.extend(fn_lines);
        }
        lines.push("end".to_string());
        Ok(lines)
    }

    fn print_fn_decl(
        &self,
        function_id: &str,
        export_version: Option<i64>,
    ) -> Result<Vec<String>, String> {
        let function = self.function_by_id(function_id)?;
        let mut printer = FunctionPrinter::new(self, function)?;
        let header = printer.header()?;
        let mut lines = Vec::new();
        lines.push(match export_version {
            Some(version) => {
                if function.visibility != "public" {
                    return Err(format!(
                        "exported function {} has visibility {:?}",
                        function_id, function.visibility
                    ));
                }
                format!("export version {} {}", version, header)
            }
            None => header,
        });
        let body = printer.print_body()?;
        for line in body {
            lines.push(format!("  {}", line));
        }
        lines.push("end".to_string());
        Ok(lines)
    }
}

fn render_const_decl_value(ty: &Value, value: &Value) -> Result<String, String> {
    let kind = kind_of(ty, "const declaration type")?;
    match kind.as_str() {
        "i64" => match value {
            Value::Int(number) => render_int_decl_value(*number),
            _ => Err("i64 const declaration value must be an integer".to_string()),
        },
        "bool" => match value {
            Value::Bool(flag) => Ok(flag.to_string()),
            _ => Err("bool const declaration value must be a boolean".to_string()),
        },
        "unit" => match value {
            Value::Null => Ok("unit".to_string()),
            _ => Err("unit const declaration value must be null".to_string()),
        },
        "text" => match value {
            Value::String(text) => Ok(render_string_literal(text)),
            _ => Err("text const declaration value must be a string".to_string()),
        },
        "f64" => match value {
            Value::String(text) => render_float_literal(text),
            _ => Err("f64 const declaration value must be a canonical decimal string".to_string()),
        },
        other => Err(format!(
            "const declaration of type kind {:?} has no ANS literal",
            other
        )),
    }
}

impl FunctionData {
    fn parse(value: &Value) -> Result<Self, String> {
        object_value(value, "function")?;
        let id = str_field(value, "id", "function")?;
        let symbol_id = str_field(value, "symbol_id", "function")?;
        let display_name = str_field(value, "display_name", "function")?;
        require_ident(&display_name, "function display_name")?;
        let visibility = str_field(value, "visibility", "function")?;
        if visibility != "public" && visibility != "private" {
            return Err(format!(
                "function {} visibility {:?} is invalid",
                id, visibility
            ));
        }
        let signature = object_field(value, "signature", "function")?.clone();
        object_value(&signature, "function signature")?;
        let sig_params = array_field(&signature, "params", "function signature")?;
        let arg_values = array_field(value, "arguments", "function")?;
        if sig_params.len() != arg_values.len() {
            return Err(format!(
                "function {} signature parameters do not match arguments",
                id
            ));
        }
        let mut argument_ids = Vec::new();
        let mut argument_names = Vec::new();
        let mut argument_types = Vec::new();
        let mut argument_modifiers = Vec::new();
        for (index, argument) in arg_values.iter().enumerate() {
            object_value(argument, "function argument")?;
            let arg_id = str_field(argument, "id", "function argument")?;
            let arg_name = str_field(argument, "name", "function argument")?;
            require_ident(&arg_name, "function argument name")?;
            if argument_names.iter().any(|name| name == &arg_name) {
                return Err(format!(
                    "function {} has duplicate argument name {:?}",
                    id, arg_name
                ));
            }
            let arg_ty = object_field(argument, "type", "function argument")?.clone();
            let param_ty = &sig_params[index];
            if &arg_ty != param_ty {
                return Err(format!(
                    "function {} argument {} type does not match signature",
                    id, index
                ));
            }
            let modifier = match argument.get("modifier") {
                None => None,
                Some(value) => {
                    let modifier = value.as_str().ok_or_else(|| {
                        format!(
                            "function {} argument {} modifier must be a string",
                            id, index
                        )
                    })?;
                    if !matches!(
                        modifier,
                        "move" | "allocator" | "grant" | "region" | "cancel"
                    ) {
                        return Err(format!(
                            "function {} argument {} modifier {:?} is invalid",
                            id, index, modifier
                        ));
                    }
                    Some(modifier.to_string())
                }
            };
            argument_ids.push(arg_id);
            argument_names.push(arg_name);
            argument_types.push(arg_ty);
            argument_modifiers.push(modifier);
        }
        let generic_params = array_field(value, "generic_params", "function")?.clone();
        let lifetime_params = lifetime_params_field(value, "function")?;
        let effects = string_array_field(value, "effects", "function")?;
        let region_values = array_field(value, "regions", "function")?;
        if region_values.is_empty() {
            return Err(format!("function {} has no regions", id));
        }
        let mut regions = Vec::new();
        let mut block_lookup = HashMap::new();
        let mut instrs = HashMap::new();
        for (region_index, region_value) in region_values.iter().enumerate() {
            object_value(region_value, "region")?;
            let region_id = str_field(region_value, "id", "region")?;
            let kind = kind_of(region_value, "region")?;
            let name = match region_value.get("name") {
                Some(value) => Some(
                    value
                        .as_str()
                        .ok_or_else(|| "region name must be a string".to_string())?
                        .to_string(),
                ),
                None => None,
            };
            let allocator = match region_value.get("allocator") {
                Some(value) => Some(
                    value
                        .as_str()
                        .ok_or_else(|| "region allocator must be a string".to_string())?
                        .to_string(),
                ),
                None => None,
            };
            let policy = match region_value.get("policy") {
                Some(value) => Some(
                    value
                        .as_str()
                        .ok_or_else(|| "region policy must be a string".to_string())?
                        .to_string(),
                ),
                None => None,
            };
            let timeout = match region_value.get("timeout") {
                Some(value) => {
                    object_value(value, "region timeout")?;
                    Some((
                        int_field(value, "value", "region timeout")?,
                        str_field(value, "unit", "region timeout")?,
                    ))
                }
                None => None,
            };
            let cancel_token = match region_value.get("cancel_token") {
                Some(value) => Some(
                    value
                        .as_str()
                        .ok_or_else(|| "region cancel_token must be a string".to_string())?
                        .to_string(),
                ),
                None => None,
            };
            let parent_scope = match region_value.get("parent_scope") {
                Some(value) => Some(
                    value
                        .as_str()
                        .ok_or_else(|| "region parent_scope must be a string".to_string())?
                        .to_string(),
                ),
                None => None,
            };
            let block_values = array_field(region_value, "blocks", "region")?;
            if block_values.is_empty() {
                return Err(format!("region {} has no blocks", region_id));
            }
            let mut blocks = Vec::new();
            for (block_index, block_value) in block_values.iter().enumerate() {
                object_value(block_value, "block")?;
                let block_id = str_field(block_value, "id", "block")?;
                if block_lookup
                    .insert(block_id.clone(), (region_index, block_index))
                    .is_some()
                {
                    return Err(format!("duplicate block id {:?}", block_id));
                }
                let mut params = Vec::new();
                if let Some(param_values) = block_value.get("params") {
                    for param in array_value(param_values, "block params")? {
                        let param_id = str_field(param, "id", "block parameter")?;
                        let param_ty = object_field(param, "type", "block parameter")?.clone();
                        params.push((param_id, param_ty));
                    }
                }
                let scope_name = match block_value.get("scope_name") {
                    Some(value) => Some(
                        value
                            .as_str()
                            .ok_or_else(|| "block scope_name must be a string".to_string())?
                            .to_string(),
                    ),
                    None => None,
                };
                let instructions = array_field(block_value, "instructions", "block")?.clone();
                for instruction in &instructions {
                    let instr_id = str_field(instruction, "id", "instruction")?;
                    if instrs
                        .insert(instr_id.clone(), instruction.clone())
                        .is_some()
                    {
                        return Err(format!("duplicate instruction id {:?}", instr_id));
                    }
                }
                let terminator = object_field(block_value, "terminator", "block")?.clone();
                blocks.push(BlockData {
                    id: block_id,
                    params,
                    scope_name,
                    instructions,
                    terminator,
                });
            }
            regions.push(RegionData {
                kind,
                name,
                allocator,
                policy,
                timeout,
                cancel_token,
                parent_scope,
                blocks,
            });
        }
        let entry_block = str_field(value, "entry_block", "function")?;
        if !block_lookup.contains_key(&entry_block) {
            return Err(format!(
                "function {} entry_block {:?} does not exist",
                id, entry_block
            ));
        }
        if regions[0].kind != "function_body" {
            return Err(format!(
                "function {} first region is {:?}, not function_body",
                id, regions[0].kind
            ));
        }
        if regions[0].blocks[0].id != entry_block {
            return Err(format!(
                "function {} entry_block is not the first block of the body region",
                id
            ));
        }
        for region in &regions {
            match region.kind.as_str() {
                "function_body" | "scope" | "region_alloc" | "arena" | "task" => {}
                other => {
                    return Err(format!(
                        "function {} region kind {:?} cannot be reconstructed",
                        id, other
                    ));
                }
            }
        }
        let low_level = match value.get("low_level") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err("function low_level must be a boolean".to_string()),
        };
        Ok(FunctionData {
            id,
            symbol_id,
            display_name,
            visibility,
            signature,
            argument_ids,
            argument_names,
            argument_types,
            argument_modifiers,
            generic_params,
            lifetime_params,
            effects,
            low_level,
            regions,
            block_lookup,
            instrs,
        })
    }

    fn region(&self, region_idx: usize) -> Result<&RegionData, String> {
        self.regions
            .get(region_idx)
            .ok_or_else(|| format!("function {} has no region index {}", self.id, region_idx))
    }

    fn block_snapshot(&self, block_id: &str) -> Result<BlockSnapshot, String> {
        let (region_idx, block_idx) = *self
            .block_lookup
            .get(block_id)
            .ok_or_else(|| format!("function {} has no block {:?}", self.id, block_id))?;
        let region = self.region(region_idx)?;
        let block = &region.blocks[block_idx];
        Ok(BlockSnapshot {
            region_idx,
            block_idx,
            params: block.params.clone(),
            scope_name: block.scope_name.clone(),
            instructions: block.instructions.clone(),
            terminator: block.terminator.clone(),
        })
    }

    fn terminator_kind(term: &Value) -> Result<String, String> {
        str_field(object_value(term, "terminator")?, "kind", "terminator")
    }
}

fn instruction_uses(instr: &Value) -> Result<Vec<String>, String> {
    let kind = kind_of(instr, "instruction")?;
    let mut out = Vec::new();
    match kind.as_str() {
        "const"
        | "const_ref"
        | "region_alloc"
        | "unsupported_construct"
        | "scope_join"
        | "task_spawn"
        | "task_join"
        | "capability_grant"
        | "capability_revoke"
        | "none" => {}
        "ok" | "err" | "some" => out.push(str_field(instr, "value", "carrier instruction")?),
        "convert" | "propagate" | "panic" => {
            out.push(str_field(instr, "operand", "carrier instruction")?)
        }
        "capability_derive" => {
            out.push(str_field(instr, "parent", "capability_derive instruction")?)
        }
        "cancel" => {}
        "alloc" => {}
        "let" => out.push(str_field(instr, "value", "let instruction")?),
        "binop" => {
            for operand in array_field(instr, "operands", "binop instruction")? {
                out.push(
                    operand
                        .as_str()
                        .ok_or_else(|| "binop operand must be a value id".to_string())?
                        .to_string(),
                );
            }
        }
        "call" | "dispatch" => {
            for argument in array_field(instr, "arguments", "call instruction")? {
                out.push(
                    argument
                        .as_str()
                        .ok_or_else(|| "call argument must be a value id".to_string())?
                        .to_string(),
                );
            }
        }
        "unary" => out.push(str_field(instr, "operand", "unary instruction")?),
        "tuple" | "array_literal" => {
            for element in array_field(instr, "elements", "aggregate instruction")? {
                out.push(
                    element
                        .as_str()
                        .ok_or_else(|| "aggregate element must be a value id".to_string())?
                        .to_string(),
                );
            }
        }
        "record_literal" => {
            for field in array_field(instr, "fields", "record_literal instruction")? {
                out.push(str_field(field, "value", "record literal field")?);
            }
        }
        "variant" => {
            for payload in array_field(instr, "payload", "variant instruction")? {
                out.push(
                    payload
                        .as_str()
                        .ok_or_else(|| "variant payload element must be a value id".to_string())?
                        .to_string(),
                );
            }
        }
        "field" => out.push(str_field(instr, "base", "field instruction")?),
        "borrow" | "atomic" | "move" => out.push(str_field(instr, "value", "value instruction")?),
        "load_atomic" => out.push(str_field(instr, "place", "load_atomic instruction")?),
        "store_atomic" => {
            out.push(str_field(instr, "place", "store_atomic instruction")?);
            out.push(str_field(instr, "value", "store_atomic instruction")?);
        }
        "cas" => {
            out.push(str_field(instr, "place", "cas instruction")?);
            out.push(str_field(instr, "expected", "cas instruction")?);
            out.push(str_field(instr, "desired", "cas instruction")?);
        }
        "variant_payload" => out.push(str_field(
            instr,
            "scrutinee",
            "variant_payload instruction",
        )?),
        "payload" => out.push(str_field(instr, "scrutinee", "payload instruction")?),
        "scrutinee_field" => out.push(str_field(
            instr,
            "scrutinee",
            "scrutinee_field instruction",
        )?),
        other => return Err(format!("unknown instruction kind {:?}", other)),
    }
    Ok(out)
}

fn value_list(value: &Value, what: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for item in array_value(value, what)? {
        out.push(
            item.as_str()
                .ok_or_else(|| format!("{} entries must be value ids", what))?
                .to_string(),
        );
    }
    Ok(out)
}

fn edge_uses(edge: &Value, what: &str) -> Result<Vec<String>, String> {
    value_list(object_field(edge, "args", what)?, "edge args")
}

fn terminator_uses(term: &Value) -> Result<Vec<String>, String> {
    let kind = FunctionData::terminator_kind(term)?;
    let mut out = Vec::new();
    match kind.as_str() {
        "return" => out.push(str_field(term, "value", "return terminator")?),
        "br" => out.extend(value_list(
            object_field(term, "args", "br terminator")?,
            "br args",
        )?),
        "cond_br" => {
            out.push(str_field(term, "cond", "cond_br terminator")?);
            out.extend(edge_uses(
                object_field(term, "then", "cond_br terminator")?,
                "cond_br then edge",
            )?);
            out.extend(edge_uses(
                object_field(term, "else", "cond_br terminator")?,
                "cond_br else edge",
            )?);
        }
        "switch" => {
            out.push(str_field(term, "scrutinee", "switch terminator")?);
            for arm in array_field(term, "arms", "switch terminator")? {
                out.extend(value_list(
                    object_field(arm, "args", "switch arm")?,
                    "switch arm args",
                )?);
            }
            if let Some(default) = term.get("default") {
                out.extend(edge_uses(default, "switch default edge")?);
            }
        }
        "unreachable" => {}
        other => return Err(format!("unknown terminator kind {:?}", other)),
    }
    Ok(out)
}

#[derive(Clone, Default)]
struct ExprCtx {
    subs: HashMap<String, String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BodyEnd {
    Returned,
    Stopped,
    Ended,
}

struct FunctionPrinter<'a> {
    module: &'a ModuleData,
    function: &'a FunctionData,
    param_names: Vec<String>,
    var_names: HashMap<String, String>,
    scopes: Vec<HashMap<String, Value>>,
    use_counts: HashMap<String, usize>,
    use_regions: HashMap<String, HashSet<usize>>,
    consumed_instrs: HashSet<String>,
    visited_blocks: HashSet<String>,
    #[allow(dead_code)]
    reserved_names: HashSet<String>,
    mut_names: HashSet<String>,
    lines: Vec<String>,
    depth: usize,
}

impl<'a> FunctionPrinter<'a> {
    fn new(module: &'a ModuleData, function: &'a FunctionData) -> Result<Self, String> {
        let mut reserved_names = module.reserved_names.clone();
        let mut param_names = Vec::new();
        for name in &function.argument_names {
            reserved_names.insert(name.clone());
            param_names.push(name.clone());
        }
        let mut var_names = HashMap::new();
        let mut param_scope = HashMap::new();
        let mut let_name_counts: HashMap<String, usize> = HashMap::new();
        for (index, arg_id) in function.argument_ids.iter().enumerate() {
            let name = param_names[index].clone();
            if var_names.insert(arg_id.clone(), name.clone()).is_some() {
                return Err(format!("duplicate argument value id {:?}", arg_id));
            }
            param_scope.insert(name, function.argument_types[index].clone());
        }
        let mut consumed_instrs = HashSet::new();
        let mut grant_entries: Vec<(String, String, Value)> = Vec::new();
        for region in &function.regions {
            for block in &region.blocks {
                for instruction in &block.instructions {
                    if kind_of(instruction, "instruction")? == "capability_grant" {
                        let id = str_field(instruction, "id", "capability_grant instruction")?;
                        let capability =
                            str_field(instruction, "capability", "capability_grant instruction")?;
                        let ty = object_field(instruction, "type", "capability_grant instruction")?
                            .clone();
                        grant_entries.push((id, capability, ty));
                    }
                }
            }
        }
        for (index, modifier) in function.argument_modifiers.iter().enumerate() {
            if modifier.as_deref() != Some("grant") {
                continue;
            }
            let ty = &function.argument_types[index];
            if ty.get("kind").and_then(Value::as_str) != Some("capability") {
                continue;
            }
            let Some(capability) = ty.get("name").and_then(Value::as_str) else {
                continue;
            };
            if let Some(position) = grant_entries
                .iter()
                .position(|(_, cap, grant_ty)| cap == capability && grant_ty == ty)
            {
                let (instr_id, _, _) = grant_entries.remove(position);
                if var_names
                    .insert(instr_id.clone(), param_names[index].clone())
                    .is_some()
                {
                    return Err(format!("duplicate value id {:?}", instr_id));
                }
                consumed_instrs.insert(instr_id);
            }
        }
        for region in &function.regions {
            for block in &region.blocks {
                for instruction in &block.instructions {
                    if kind_of(instruction, "instruction")? == "let" {
                        let id = str_field(instruction, "id", "let instruction")?;
                        let name = str_field(instruction, "name", "let instruction")?;
                        require_ident(&name, "let binding")?;
                        reserved_names.insert(name.clone());
                        *let_name_counts.entry(name.clone()).or_insert(0) += 1;
                        var_names.insert(id, name);
                    }
                }
            }
        }
        for region in &function.regions {
            for block in &region.blocks {
                if kind_of(&block.terminator, "terminator")? == "switch" {
                    for arm in array_field(&block.terminator, "arms", "switch terminator")? {
                        if arm.get("pattern_kind").and_then(Value::as_str) == Some("ident") {
                            if let Some(name) = arm.get("value").and_then(Value::as_str) {
                                if require_ident(name, "match arm binder").is_ok() {
                                    reserved_names.insert(name.to_string());
                                }
                            }
                        }
                        if let Some(binding) = arm.get("binding").and_then(Value::as_str) {
                            if require_ident(binding, "match arm binder").is_ok() {
                                reserved_names.insert(binding.to_string());
                            }
                        }
                    }
                }
            }
        }
        let mut use_counts = HashMap::new();
        let mut use_regions: HashMap<String, HashSet<usize>> = HashMap::new();
        for (region_index, region) in function.regions.iter().enumerate() {
            for block in &region.blocks {
                for instruction in &block.instructions {
                    for used in instruction_uses(instruction)? {
                        *use_counts.entry(used.clone()).or_insert(0) += 1;
                        use_regions.entry(used).or_default().insert(region_index);
                    }
                }
                for used in terminator_uses(&block.terminator)? {
                    *use_counts.entry(used.clone()).or_insert(0) += 1;
                    use_regions.entry(used).or_default().insert(region_index);
                }
            }
        }
        let mut_names: HashSet<String> = let_name_counts
            .into_iter()
            .filter(|(_, count)| *count > 1)
            .map(|(name, _)| name)
            .collect();
        Ok(FunctionPrinter {
            module,
            function,
            param_names,
            var_names,
            scopes: vec![param_scope],
            use_counts,
            use_regions,
            consumed_instrs,
            visited_blocks: HashSet::new(),
            reserved_names,
            mut_names,
            lines: Vec::new(),
            depth: 0,
        })
    }

    fn header(&self) -> Result<String, String> {
        let generic = render_generic_params(&self.function.generic_params)?;
        let lifetime = render_lifetime_params(&self.function.lifetime_params)?;
        let mut params = Vec::new();
        for (index, name) in self.param_names.iter().enumerate() {
            let ty = render_type(&self.function.argument_types[index])?;
            let modifier = match &self.function.argument_modifiers[index] {
                Some(modifier) => format!("{} ", modifier),
                None => String::new(),
            };
            params.push(format!("{}{}: {}", modifier, name, ty));
        }
        let result = object_field(&self.function.signature, "result", "function signature")?;
        let ret = render_type(result)?;
        Ok(format!(
            "fn {}{}{} ({}) -> {} effects {} do",
            self.function.display_name,
            generic,
            lifetime,
            params.join(", "),
            ret,
            render_effects(&self.function.effects)
        ))
    }

    fn print_body(&mut self) -> Result<Vec<String>, String> {
        let entry = self
            .function
            .regions
            .first()
            .and_then(|region| region.blocks.first())
            .map(|block| block.id.clone())
            .ok_or_else(|| "function body region has no blocks".to_string())?;
        let mut ctx = ExprCtx::default();
        self.scopes.push(HashMap::new());
        let end = self.emit_body_sequence(0, &entry, None, &mut ctx, 0)?;
        self.scopes.pop();
        if !matches!(end, BodyEnd::Returned | BodyEnd::Ended) {
            return Err(format!(
                "function {} body did not end with return",
                self.function.id
            ));
        }
        self.check_complete()?;
        Ok(std::mem::take(&mut self.lines))
    }

    fn check_complete(&self) -> Result<(), String> {
        for region in &self.function.regions {
            for block in &region.blocks {
                if !self.visited_blocks.contains(&block.id) {
                    return Err(format!(
                        "function {} block {} is unreachable or not reconstructed",
                        self.function.id, block.id
                    ));
                }
            }
        }
        for instruction in self.function.instrs.keys() {
            if !self.consumed_instrs.contains(instruction) {
                return Err(format!(
                    "function {} instruction {} was not reconstructed",
                    self.function.id, instruction
                ));
            }
        }
        Ok(())
    }

    fn push_line(&mut self, line: String) {
        let prefix = "  ".repeat(self.depth);
        self.lines.push(format!("{}{}", prefix, line));
    }

    fn mark_consumed(&mut self, id: &str) -> Result<(), String> {
        if !self.consumed_instrs.insert(id.to_string()) {
            return Err(format!(
                "function {} instruction {} is used more than once",
                self.function.id, id
            ));
        }
        Ok(())
    }

    fn visit_block(&mut self, id: &str) -> Result<(), String> {
        if !self.visited_blocks.insert(id.to_string()) {
            return Err(format!(
                "function {} block {} is visited more than once",
                self.function.id, id
            ));
        }
        Ok(())
    }

    fn emit_body_sequence(
        &mut self,
        region_idx: usize,
        start_block: &str,
        stop: Option<&str>,
        ctx: &mut ExprCtx,
        outer_region: usize,
    ) -> Result<BodyEnd, String> {
        let mut current = start_block.to_string();
        let mut steps = 0usize;
        loop {
            steps += 1;
            if steps > 100_000 {
                return Err(format!(
                    "function {} control flow did not terminate while printing",
                    self.function.id
                ));
            }
            let snap = self.function.block_snapshot(&current)?;
            if snap.region_idx != region_idx {
                return Err(format!(
                    "function {} block {} is outside the expected region",
                    self.function.id, current
                ));
            }
            self.visit_block(&current)?;
            // A task-local `ret` lowers to an `unreachable` terminator in the
            // task region (and in a scope region nested inside that task),
            // because TIR `return` requires the function result type. The ret
            // value instruction (last non-join instruction) prints as
            // `ret <expr>`.
            let region_kind = self.function.region(region_idx)?.kind.clone();
            let unreachable = FunctionData::terminator_kind(&snap.terminator)? == "unreachable";
            let ret_value_index = if unreachable {
                match region_kind.as_str() {
                    "task" => snap.instructions.len().checked_sub(1),
                    "scope" => snap.instructions.iter().rposition(|instr| {
                        !matches!(
                            instr.get("kind").and_then(Value::as_str),
                            Some("task_join" | "scope_join")
                        )
                    }),
                    _ => None,
                }
            } else {
                None
            };
            let ret_value = ret_value_index
                .and_then(|index| snap.instructions[index].get("id"))
                .and_then(Value::as_str)
                .map(str::to_string);
            for (index, instruction) in snap.instructions.iter().enumerate() {
                if ret_value_index == Some(index) {
                    continue;
                }
                self.process_instruction(instruction, ctx, outer_region)?;
            }
            let term = &snap.terminator;
            let kind = FunctionData::terminator_kind(term)?;
            match kind.as_str() {
                "return" => {
                    let value_id = str_field(term, "value", "return terminator")?;
                    let expr = self.expr_for_value(&value_id, ctx)?;
                    self.push_line(format!("ret {}", expr));
                    return Ok(BodyEnd::Returned);
                }
                "unreachable" => {
                    // A task-local `ret unit` lowers to an `unreachable`
                    // terminator in the task region (TIR `return` requires
                    // the enclosing function result type).
                    if region_kind == "task" {
                        if let Some(value_id) = &ret_value {
                            let expr = self.expr_for_value(value_id, ctx)?;
                            self.push_line(format!("ret {}", expr));
                        } else {
                            self.push_line("ret unit".to_string());
                        }
                        return Ok(BodyEnd::Returned);
                    }
                    if region_kind == "scope" {
                        // A scope nested inside a task inherits the same
                        // task-local `ret` lowering.
                        if let Some(value_id) = &ret_value {
                            let expr = self.expr_for_value(value_id, ctx)?;
                            self.push_line(format!("ret {}", expr));
                            return Ok(BodyEnd::Returned);
                        }
                    }
                    if snap.instructions.is_empty() {
                        return Ok(BodyEnd::Ended);
                    }
                    return Err(format!(
                        "block {} ends with unreachable control flow",
                        current
                    ));
                }
                "br" => {
                    let target = str_field(term, "target", "br terminator")?;
                    let args = value_list(object_field(term, "args", "br terminator")?, "br args")?;
                    if let Some(stop_id) = stop {
                        if target == stop_id {
                            if !args.is_empty() {
                                return Err(format!(
                                    "block {} passes arguments to a scope continuation",
                                    current
                                ));
                            }
                            return Ok(BodyEnd::Stopped);
                        }
                    }
                    let target_snap = self.function.block_snapshot(&target)?;
                    if target_snap.region_idx != region_idx {
                        let target_region_idx = target_snap.region_idx;
                        let (
                            target_kind,
                            target_name,
                            target_allocator,
                            target_first,
                            target_policy,
                            target_timeout,
                            target_cancel,
                            target_parent_scope,
                        ) = {
                            let region = self.function.region(target_region_idx)?;
                            (
                                region.kind.clone(),
                                region.name.clone(),
                                region.allocator.clone(),
                                region.blocks[0].id.clone(),
                                region.policy.clone(),
                                region.timeout.clone(),
                                region.cancel_token.clone(),
                                region.parent_scope.clone(),
                            )
                        };
                        if target != target_first {
                            return Err(format!(
                                "block {} branches to a non-entry block {} of another region",
                                current, target
                            ));
                        }
                        if !args.is_empty() {
                            return Err(format!(
                                "block {} passes arguments into a {:?} region",
                                current, target_kind
                            ));
                        }
                        let continuation_id = {
                            let region = self.function.region(region_idx)?;
                            let ids: Vec<String> =
                                region.blocks.iter().map(|block| block.id.clone()).collect();
                            ids.iter()
                                .skip(snap.block_idx + 1)
                                .find(|id| !self.visited_blocks.contains(*id))
                                .cloned()
                                .ok_or_else(|| {
                                    format!("block {} has no following continuation block", current)
                                })?
                        };
                        match target_kind.as_str() {
                            "scope" => {
                                let scope_name =
                                    target_snap.scope_name.clone().ok_or_else(|| {
                                        format!(
                                            "scope region {} first block has no scope_name",
                                            target_region_idx
                                        )
                                    })?;
                                require_ident(&scope_name, "scope name")?;
                                let join_id = self.scope_join_id(&scope_name)?;
                                let is_legacy = target_policy.as_deref() == Some("fail_fast")
                                    && target_timeout == Some((1, "milliseconds".to_string()))
                                    && target_cancel.as_deref() == Some(scope_name.as_str())
                                    && join_id.is_none();
                                if is_legacy {
                                    self.push_line(format!("scope {} do", scope_name));
                                } else {
                                    let policy = target_policy.ok_or_else(|| {
                                        format!("scope region {} has no policy", target_region_idx)
                                    })?;
                                    let (timeout_value, timeout_unit) =
                                        target_timeout.ok_or_else(|| {
                                            format!(
                                                "scope region {} has no timeout",
                                                target_region_idx
                                            )
                                        })?;
                                    let cancel = target_cancel.ok_or_else(|| {
                                        format!(
                                            "scope region {} has no cancel_token",
                                            target_region_idx
                                        )
                                    })?;
                                    require_ident(&cancel, "scope cancel token")?;
                                    self.push_line(format!(
                                        "scope {} {} timeout {} {} cancel {} do",
                                        scope_name, policy, timeout_value, timeout_unit, cancel
                                    ));
                                }
                                self.depth += 1;
                                self.scopes.push(HashMap::new());
                                let mut body_ctx = ctx.clone();
                                self.emit_body_sequence(
                                    target_region_idx,
                                    &target,
                                    Some(&continuation_id),
                                    &mut body_ctx,
                                    region_idx,
                                )?;
                                self.scopes.pop();
                                if !is_legacy {
                                    if let Some(join_id) = join_id {
                                        if !self.consumed_instrs.contains(&join_id) {
                                            self.mark_consumed(&join_id)?;
                                        }
                                        self.push_line("join".to_string());
                                    }
                                }
                                self.depth -= 1;
                                self.push_line("end".to_string());
                                current = continuation_id;
                                continue;
                            }
                            "region_alloc" | "arena" => {
                                let name = target_name.ok_or_else(|| {
                                    format!(
                                        "{} region {} has no name",
                                        target_kind, target_region_idx
                                    )
                                })?;
                                require_ident(&name, "region name")?;
                                let allocator = target_allocator.ok_or_else(|| {
                                    format!(
                                        "{} region {} has no allocator",
                                        target_kind, target_region_idx
                                    )
                                })?;
                                require_ident(&allocator, "region allocator")?;
                                let mut alloc_ids = Vec::new();
                                for instruction in &snap.instructions {
                                    if kind_of(instruction, "instruction")? == "region_alloc" {
                                        let region_name = str_field(
                                            instruction,
                                            "region",
                                            "region_alloc instruction",
                                        )?;
                                        let alloc_name = str_field(
                                            instruction,
                                            "allocator",
                                            "region_alloc instruction",
                                        )?;
                                        if region_name == name && alloc_name == allocator {
                                            alloc_ids.push(str_field(
                                                instruction,
                                                "id",
                                                "region_alloc instruction",
                                            )?);
                                        }
                                    }
                                }
                                if target_kind == "region_alloc" {
                                    if alloc_ids.len() != 1 {
                                        return Err(format!(
                                            "block {} has {} matching region_alloc instructions for region {}",
                                            current,
                                            alloc_ids.len(),
                                            name
                                        ));
                                    }
                                    self.mark_consumed(&alloc_ids[0])?;
                                } else if !alloc_ids.is_empty() {
                                    return Err(format!(
                                        "arena region {} has unexpected region_alloc instructions",
                                        name
                                    ));
                                }
                                let keyword = if target_kind == "arena" {
                                    "arena"
                                } else {
                                    "region"
                                };
                                self.push_line(format!(
                                    "{} {} alloc {} do",
                                    keyword, name, allocator
                                ));
                                self.depth += 1;
                                self.scopes.push(HashMap::new());
                                let mut body_ctx = ctx.clone();
                                self.emit_body_sequence(
                                    target_region_idx,
                                    &target,
                                    Some(&continuation_id),
                                    &mut body_ctx,
                                    region_idx,
                                )?;
                                self.scopes.pop();
                                self.depth -= 1;
                                self.push_line("end".to_string());
                                current = continuation_id;
                                continue;
                            }
                            "task" => {
                                let name = target_name.ok_or_else(|| {
                                    format!("task region {} has no name", target_region_idx)
                                })?;
                                require_ident(&name, "task name")?;
                                if let Some(parent) = &target_parent_scope {
                                    require_ident(parent, "task parent_scope")?;
                                }
                                self.push_line(format!("task {} do", name));
                                self.depth += 1;
                                self.scopes.push(HashMap::new());
                                let mut body_ctx = ctx.clone();
                                self.emit_body_sequence(
                                    target_region_idx,
                                    &target,
                                    Some(&continuation_id),
                                    &mut body_ctx,
                                    region_idx,
                                )?;
                                self.scopes.pop();
                                self.depth -= 1;
                                self.push_line("end".to_string());
                                current = continuation_id;
                                continue;
                            }
                            other => {
                                return Err(format!(
                                    "block {} branches into unsupported region kind {:?}",
                                    current, other
                                ));
                            }
                        }
                    }
                    return Err(format!(
                        "block {} has an unexpected branch to same-region block {}",
                        current, target
                    ));
                }
                "cond_br" => {
                    let (expr, join_id, param_id) =
                        self.build_if_expression(term, ctx, region_idx)?;
                    if self.use_counts.get(&param_id).copied().unwrap_or(0) > 0 {
                        ctx.subs.insert(param_id, expr);
                    } else {
                        self.push_line(expr);
                    }
                    current = join_id;
                    continue;
                }
                "switch" => {
                    let (expr, join_id, param_id) =
                        self.build_match_expression(term, ctx, region_idx)?;
                    if self.use_counts.get(&param_id).copied().unwrap_or(0) > 0 {
                        ctx.subs.insert(param_id, expr);
                    } else {
                        self.push_line(expr);
                    }
                    current = join_id;
                    continue;
                }
                other => {
                    return Err(format!(
                        "block {} has unknown terminator kind {:?}",
                        current, other
                    ));
                }
            }
        }
    }

    fn scope_join_id(&self, scope_name: &str) -> Result<Option<String>, String> {
        let mut found: Option<String> = None;
        for (id, instruction) in &self.function.instrs {
            if kind_of(instruction, "instruction")? != "scope_join" {
                continue;
            }
            if str_field(instruction, "scope", "scope_join instruction")? != scope_name {
                continue;
            }
            if found.is_some() {
                return Err(format!(
                    "scope {} has multiple scope_join instructions",
                    scope_name
                ));
            }
            found = Some(id.clone());
        }
        Ok(found)
    }

    fn process_instruction(
        &mut self,
        instruction: &Value,
        ctx: &mut ExprCtx,
        outer_region: usize,
    ) -> Result<(), String> {
        let id = str_field(instruction, "id", "instruction")?;
        let kind = kind_of(instruction, "instruction")?;
        match kind.as_str() {
            "let" => self.emit_let(instruction, ctx, outer_region),
            "region_alloc" => Ok(()),
            "cancel" => {
                self.mark_consumed(&id)?;
                let token = str_field(instruction, "token", "cancel instruction")?;
                require_ident(&token, "cancel token")?;
                self.push_line(format!("checkpoint {}", token));
                Ok(())
            }
            "scope_join" | "task_spawn" | "task_join" | "capability_grant"
            | "capability_revoke" => {
                if !self.consumed_instrs.contains(&id) {
                    self.mark_consumed(&id)?;
                }
                Ok(())
            }
            "unsupported_construct" => {
                self.mark_consumed(&id)?;
                let source_text = str_field(instruction, "source_text", "unsupported_construct")?;
                self.push_line(source_text);
                Ok(())
            }
            _ => {
                let uses = self.use_counts.get(&id).copied().unwrap_or(0);
                if uses == 0 {
                    let expr = self.expr_for_value(&id, ctx)?;
                    self.push_line(expr);
                }
                Ok(())
            }
        }
    }

    fn emit_let(
        &mut self,
        instruction: &Value,
        ctx: &mut ExprCtx,
        outer_region: usize,
    ) -> Result<(), String> {
        let id = str_field(instruction, "id", "let instruction")?;
        let name = str_field(instruction, "name", "let instruction")?;
        require_ident(&name, "let binding")?;
        let ty = object_field(instruction, "type", "let instruction")?.clone();
        let value_id = str_field(instruction, "value", "let instruction")?;
        let scope_len = self.scopes.len();
        let current_has = self.scopes[scope_len - 1].get(&name).cloned();
        let mut assignment = false;
        if let Some(previous) = current_has {
            if previous != ty {
                return Err(format!(
                    "let binding {:?} changes type in the same scope; field-path assignment cannot be reconstructed",
                    name
                ));
            }
            assignment = true;
        } else if let Some(previous) = self.scopes[..scope_len - 1]
            .iter()
            .rev()
            .find_map(|scope| scope.get(&name).cloned())
        {
            if previous == ty
                && self
                    .use_regions
                    .get(&id)
                    .map(|regions| regions.contains(&outer_region))
                    .unwrap_or(false)
            {
                assignment = true;
            }
        }
        let value_expr = self.expr_for_value(&value_id, ctx)?;
        if assignment {
            self.push_line(format!("{} = {}", name, value_expr));
        } else {
            let ty_text = render_type(&ty)?;
            let mut_text = if self.mut_names.contains(&name) {
                "mut "
            } else {
                ""
            };
            self.push_line(format!(
                "let {}{}: {} = {}",
                mut_text, name, ty_text, value_expr
            ));
            self.scopes
                .last_mut()
                .expect("scope exists")
                .insert(name, ty);
        }
        self.mark_consumed(&id)?;
        Ok(())
    }

    fn root_prec(&self, id: &str, ctx: &ExprCtx) -> u8 {
        if let Some(sub) = ctx.subs.get(id) {
            return if is_plain_ident(sub) { 8 } else { 0 };
        }
        if self.var_names.contains_key(id) {
            return 8;
        }
        let Some(instruction) = self.function.instrs.get(id) else {
            return 0;
        };
        match instruction.get("kind").and_then(Value::as_str) {
            Some("binop") => match instruction.get("op").and_then(Value::as_str) {
                Some(op) => op_prec(op),
                None => 0,
            },
            Some("unary") | Some("move") | Some("borrow") => 6,
            Some("field") => 7,
            Some("propagate") => 7,
            Some("const")
            | Some("tuple")
            | Some("record_literal")
            | Some("array_literal")
            | Some("variant")
            | Some("ok")
            | Some("err")
            | Some("some")
            | Some("none")
            | Some("call")
            | Some("const_ref")
            | Some("load_atomic")
            | Some("store_atomic")
            | Some("cas")
            | Some("dispatch")
            | Some("convert")
            | Some("capability_derive")
            | Some("alloc")
            | Some("atomic") => 8,
            Some("panic") => 6,
            _ => 0,
        }
    }

    fn parens_for_lower(&self, id: &str, ctx: &ExprCtx, text: String, min: u8) -> String {
        if self.root_prec(id, ctx) < min {
            format!("({})", text)
        } else {
            text
        }
    }

    fn parens_for_at_most(&self, id: &str, ctx: &ExprCtx, text: String, max: u8) -> String {
        if self.root_prec(id, ctx) <= max {
            format!("({})", text)
        } else {
            text
        }
    }

    fn expr_for_value(&mut self, id: &str, ctx: &ExprCtx) -> Result<String, String> {
        if let Some(sub) = ctx.subs.get(id) {
            return Ok(sub.clone());
        }
        if let Some(name) = self.var_names.get(id) {
            return Ok(name.clone());
        }
        let instruction = self
            .function
            .instrs
            .get(id)
            .cloned()
            .ok_or_else(|| format!("value {:?} has no definition", id))?;
        let uses = self.use_counts.get(id).copied().unwrap_or(0);
        if uses > 1 {
            return Err(format!(
                "value {:?} is used more than once and cannot be inlined",
                id
            ));
        }
        self.mark_consumed(id)?;
        let kind = kind_of(&instruction, "instruction")?;
        match kind.as_str() {
            "const" => self.render_const_instruction(&instruction),
            "binop" => {
                let op = str_field(&instruction, "op", "binop instruction")?;
                if !matches!(
                    op.as_str(),
                    "add"
                        | "sub"
                        | "mul"
                        | "div"
                        | "rem"
                        | "eq"
                        | "ne"
                        | "lt"
                        | "le"
                        | "gt"
                        | "ge"
                        | "and"
                        | "or"
                ) {
                    return Err(format!("unknown binop operator {:?}", op));
                }
                let operands = array_field(&instruction, "operands", "binop instruction")?;
                if operands.len() != 2 {
                    return Err("binop instruction does not have two operands".to_string());
                }
                let left = value_id_str(&operands[0], "binop operand")?;
                let right = value_id_str(&operands[1], "binop operand")?;
                let precedence = op_prec(&op).max(1);
                let left_expr = self.expr_for_value(&left, ctx)?;
                let left_expr = self.parens_for_lower(&left, ctx, left_expr, precedence);
                let right_expr = self.expr_for_value(&right, ctx)?;
                let right_expr = self.parens_for_at_most(&right, ctx, right_expr, precedence);
                Ok(format!("{} {} {}", left_expr, op, right_expr))
            }
            "unary" => {
                let op = str_field(&instruction, "op", "unary instruction")?;
                if op != "not" {
                    return Err(format!("unknown unary operator {:?}", op));
                }
                let operand = str_field(&instruction, "operand", "unary instruction")?;
                let expr = self.expr_for_value(&operand, ctx)?;
                let expr = self.parens_for_lower(&operand, ctx, expr, 6);
                Ok(format!("not {}", expr))
            }
            "move" => {
                let value = str_field(&instruction, "value", "move instruction")?;
                let expr = self.expr_for_value(&value, ctx)?;
                let expr = self.parens_for_lower(&value, ctx, expr, 6);
                Ok(format!("move {}", expr))
            }
            "borrow" => {
                let region = str_field(&instruction, "region", "borrow instruction")?;
                let mutable = bool_field(&instruction, "mutable", "borrow instruction")?;
                let value = str_field(&instruction, "value", "borrow instruction")?;
                let expr = self.expr_for_value(&value, ctx)?;
                let expr = self.parens_for_lower(&value, ctx, expr, 6);
                let mutable_text = if mutable { " mut" } else { "" };
                Ok(format!("borrow {}{} {}", region, mutable_text, expr))
            }
            "tuple" => {
                let elements = array_field(&instruction, "elements", "tuple instruction")?;
                if elements.len() < 2 {
                    return Err("tuple expression needs at least two elements".to_string());
                }
                let mut parts = Vec::new();
                for element in elements {
                    let element_id = value_id_str(element, "tuple element")?;
                    parts.push(self.expr_for_value(&element_id, ctx)?);
                }
                Ok(format!("({})", parts.join(", ")))
            }
            "record_literal" => {
                let fields = array_field(&instruction, "fields", "record_literal instruction")?;
                let mut ordered = Vec::new();
                for (index, field) in fields.iter().enumerate() {
                    let name = str_field(field, "name", "record literal field")?;
                    let value_id = str_field(field, "value", "record literal field")?;
                    let order = self.expr_creation_order(&value_id, ctx).unwrap_or(0);
                    ordered.push((order, index, name, value_id));
                }
                ordered.sort_by_key(|(order, index, _, _)| (*order, *index));
                let mut parts = Vec::new();
                for (_, _, name, value_id) in ordered {
                    let value_expr = self.expr_for_value(&value_id, ctx)?;
                    parts.push(format!("{}: {}", name, value_expr));
                }
                Ok(format!("{{ {} }}", parts.join(", ")))
            }
            "array_literal" => {
                let elements = array_field(&instruction, "elements", "array_literal instruction")?;
                let size = int_field(&instruction, "size", "array_literal instruction")?;
                if size < 0 || size as usize != elements.len() {
                    return Err("array_literal size does not match its elements".to_string());
                }
                let mut parts = Vec::new();
                for element in elements {
                    let element_id = value_id_str(element, "array element")?;
                    parts.push(self.expr_for_value(&element_id, ctx)?);
                }
                Ok(format!("array({})", parts.join(", ")))
            }
            "field" => {
                let base = str_field(&instruction, "base", "field instruction")?;
                let field = str_field(&instruction, "field", "field instruction")?;
                let base_expr = self.expr_for_value(&base, ctx)?;
                let base_expr = self.parens_for_lower(&base, ctx, base_expr, 7);
                Ok(format!("{}.{}", base_expr, field))
            }
            "variant" => {
                let variant = str_field(&instruction, "variant", "variant instruction")?;
                let payload = array_field(&instruction, "payload", "variant instruction")?;
                if payload.is_empty() {
                    return Ok(variant);
                }
                let mut parts = Vec::new();
                for element in payload {
                    let element_id = value_id_str(element, "variant payload")?;
                    parts.push(self.expr_for_value(&element_id, ctx)?);
                }
                Ok(format!("{}({})", variant, parts.join(", ")))
            }
            "call" => {
                let callee = str_field(&instruction, "callee", "call instruction")?;
                let name = self.resolve_callee_name(&callee)?;
                let callee_index = self.resolve_callee_index(&callee)?;
                let arguments = array_field(&instruction, "arguments", "call instruction")?;
                let arguments = self.drop_grant_arguments(callee_index, arguments);
                let mut parts = Vec::new();
                for argument in &arguments {
                    let argument_id = value_id_str(argument, "call argument")?;
                    parts.push(self.expr_for_value(&argument_id, ctx)?);
                }
                Ok(format!("{}({})", name, parts.join(", ")))
            }
            "const_ref" => {
                let symbol = str_field(&instruction, "symbol", "const_ref instruction")?;
                self.module
                    .const_names
                    .get(&symbol)
                    .cloned()
                    .ok_or_else(|| {
                        format!("const_ref symbol {:?} has no const declaration", symbol)
                    })
            }
            "atomic" => {
                let value = str_field(&instruction, "value", "atomic instruction")?;
                let expr = self.expr_for_value(&value, ctx)?;
                Ok(format!("atomic({})", expr))
            }
            "load_atomic" => {
                let tier = str_field(&instruction, "tier", "load_atomic instruction")?;
                self.check_tier(&tier)?;
                let place = str_field(&instruction, "place", "load_atomic instruction")?;
                let path = self.place_path(&place, ctx)?;
                Ok(format!("load {} {}", tier, path))
            }
            "store_atomic" => {
                let tier = str_field(&instruction, "tier", "store_atomic instruction")?;
                self.check_tier(&tier)?;
                let place = str_field(&instruction, "place", "store_atomic instruction")?;
                let path = self.place_path(&place, ctx)?;
                let value = str_field(&instruction, "value", "store_atomic instruction")?;
                let expr = self.expr_for_value(&value, ctx)?;
                Ok(format!("store {} {} {}", tier, path, expr))
            }
            "cas" => {
                let tier = str_field(&instruction, "tier", "cas instruction")?;
                self.check_tier(&tier)?;
                let place = str_field(&instruction, "place", "cas instruction")?;
                let path = self.place_path(&place, ctx)?;
                let expected = str_field(&instruction, "expected", "cas instruction")?;
                let desired = str_field(&instruction, "desired", "cas instruction")?;
                let expected_expr = self.expr_for_value(&expected, ctx)?;
                let desired_expr = self.expr_for_value(&desired, ctx)?;
                Ok(format!(
                    "cas {} {} {} {}",
                    tier, path, expected_expr, desired_expr
                ))
            }
            "dispatch" => {
                let callee = str_field(&instruction, "callee", "dispatch instruction")?;
                let raw_arguments = array_field(&instruction, "arguments", "dispatch instruction")?;
                let arguments = if let Some(export) = self
                    .module
                    .exports
                    .iter()
                    .find(|export| export.export_name == callee)
                {
                    if let Some(index) = self.module.fn_by_symbol.get(&export.symbol_id) {
                        self.drop_grant_arguments(*index, raw_arguments)
                    } else {
                        raw_arguments.clone()
                    }
                } else {
                    raw_arguments.clone()
                };
                let mut parts = Vec::new();
                for argument in &arguments {
                    let argument_id = value_id_str(argument, "dispatch argument")?;
                    parts.push(self.expr_for_value(&argument_id, ctx)?);
                }
                Ok(format!("dispatch {}({})", callee, parts.join(", ")))
            }
            "ok" | "err" | "some" => {
                let value = str_field(&instruction, "value", "carrier instruction")?;
                let payload = self.expr_for_value(&value, ctx)?;
                Ok(format!("{}({})", kind, payload))
            }
            "none" => Ok("none".to_string()),
            "convert" => {
                let operand = str_field(&instruction, "operand", "convert instruction")?;
                let operand_expr = self.expr_for_value(&operand, ctx)?;
                let target = object_field(&instruction, "type", "convert instruction")?;
                Ok(format!(
                    "convert_to {} ({})",
                    render_type(target)?,
                    operand_expr
                ))
            }
            "propagate" => {
                let operand = str_field(&instruction, "operand", "propagate instruction")?;
                let operand_expr = self.expr_for_value(&operand, ctx)?;
                let operand_expr = self.parens_for_lower(&operand, ctx, operand_expr, 8);
                Ok(format!("{} propagate", operand_expr))
            }
            "panic" => {
                let class = str_field(&instruction, "class", "panic instruction")?;
                let operand = str_field(&instruction, "operand", "panic instruction")?;
                let operand_expr = self.expr_for_value(&operand, ctx)?;
                Ok(format!("panic {} {}", class, operand_expr))
            }
            "capability_derive" => {
                let parent = str_field(&instruction, "parent", "capability_derive instruction")?;
                let rights = string_array_field(&instruction, "rights", "capability_derive")?;
                let parent_expr = self.expr_for_value(&parent, ctx)?;
                Ok(format!(
                    "attenuate {} {{ {} }}",
                    parent_expr,
                    rights.join(", ")
                ))
            }
            "alloc" => {
                let allocator = str_field(&instruction, "allocator", "alloc instruction")?;
                let ty = object_field(&instruction, "type", "alloc instruction")?;
                Ok(format!("alloc {} {}", allocator, render_type(ty)?))
            }
            "cancel" | "task_spawn" | "task_join" | "capability_grant" | "capability_revoke" => {
                Err(format!(
                    "instruction {} of kind {:?} is not an expression",
                    id, kind
                ))
            }
            "let" => Err(format!(
                "let instruction {} was not bound as a statement",
                id
            )),
            "variant_payload" => Err(format!(
                "variant_payload instruction {} cannot be inlined outside a match arm",
                id
            )),
            "payload" => Err(format!(
                "payload instruction {} cannot be inlined outside a match arm",
                id
            )),
            "scrutinee_field" => Err(format!(
                "scrutinee_field instruction {} cannot be inlined outside a match arm",
                id
            )),
            "region_alloc" | "unsupported_construct" => Err(format!(
                "instruction {} of kind {:?} is not an expression",
                id, kind
            )),
            other => Err(format!("unknown instruction kind {:?}", other)),
        }
    }

    fn expr_creation_order(&self, id: &str, ctx: &ExprCtx) -> Option<u64> {
        if let Some(sub) = ctx.subs.get(id) {
            if is_plain_ident(sub) {
                return None;
            }
        }
        if self.var_names.contains_key(id) {
            return None;
        }
        value_id_number(id)
    }

    fn render_const_instruction(&self, instruction: &Value) -> Result<String, String> {
        let ty = object_field(instruction, "type", "const instruction")?;
        let kind = kind_of(ty, "const instruction type")?;
        let value = object_field(instruction, "value", "const instruction")?;
        match kind.as_str() {
            "i64" => match value {
                Value::Int(number) if *number >= 0 => Ok(number.to_string()),
                Value::Int(_) => Err(
                    "negative integer const instruction has no ANS literal spelling".to_string(),
                ),
                _ => Err("i64 const instruction value must be an integer".to_string()),
            },
            "bool" => match value {
                Value::Bool(flag) => Ok(flag.to_string()),
                _ => Err("bool const instruction value must be a boolean".to_string()),
            },
            "unit" => match value {
                Value::Null => Ok("unit".to_string()),
                _ => Err("unit const instruction value must be null".to_string()),
            },
            "text" => match value {
                Value::String(text) => Ok(render_string_literal(text)),
                _ => Err("text const instruction value must be a string".to_string()),
            },
            "f64" => match value {
                Value::String(text) => render_float_literal(text),
                _ => Err(
                    "f64 const instruction value must be a canonical decimal string".to_string(),
                ),
            },
            other => Err(format!(
                "const instruction of type kind {:?} has no ANS literal",
                other
            )),
        }
    }

    fn check_tier(&self, tier: &str) -> Result<(), String> {
        if tier == "seq" || tier == "relaxed" {
            Ok(())
        } else {
            Err(format!("unknown atomic tier {:?}", tier))
        }
    }

    fn drop_grant_arguments(&self, function_index: usize, arguments: &[Value]) -> Vec<Value> {
        let function = &self.module.functions[function_index];
        let mut out = Vec::new();
        for (index, argument) in arguments.iter().enumerate() {
            let is_grant_capability = function
                .argument_modifiers
                .get(index)
                .and_then(|m| m.as_deref())
                == Some("grant")
                && function
                    .argument_types
                    .get(index)
                    .and_then(|t| t.get("kind"))
                    .and_then(Value::as_str)
                    == Some("capability");
            if !is_grant_capability {
                out.push(argument.clone());
            }
        }
        out
    }

    fn resolve_callee_index(&self, callee: &str) -> Result<usize, String> {
        if let Some(index) = self.module.fn_by_id.get(callee) {
            return Ok(*index);
        }
        if let Some(position) = callee.find('[') {
            if !callee.ends_with(']') {
                return Err(format!("malformed specialization identity {:?}", callee));
            }
            let symbol = &callee[..position];
            if let Some(index) = self.module.fn_by_symbol.get(symbol) {
                return Ok(*index);
            }
        }
        Err(format!(
            "call target {:?} has no function declaration",
            callee
        ))
    }

    fn resolve_callee_name(&self, callee: &str) -> Result<String, String> {
        let index = self.resolve_callee_index(callee)?;
        Ok(self.module.functions[index].display_name.clone())
    }

    fn place_path(&mut self, id: &str, ctx: &ExprCtx) -> Result<String, String> {
        if let Some(sub) = ctx.subs.get(id) {
            if is_plain_ident(sub) {
                return Ok(sub.clone());
            }
            return Err(format!("place value {:?} is not a local binding", id));
        }
        if let Some(name) = self.var_names.get(id) {
            return Ok(name.clone());
        }
        let instruction = self
            .function
            .instrs
            .get(id)
            .cloned()
            .ok_or_else(|| format!("place value {:?} has no definition", id))?;
        if kind_of(&instruction, "instruction")? == "field" {
            let base = str_field(&instruction, "base", "field instruction")?;
            let field = str_field(&instruction, "field", "field instruction")?;
            let base_path = self.place_path(&base, ctx)?;
            self.mark_consumed(id)?;
            Ok(format!("{}.{}", base_path, field))
        } else {
            Err(format!(
                "place value {:?} is not a local binding or field path",
                id
            ))
        }
    }

    fn final_br_target(&self, block_id: &str) -> Result<String, String> {
        self.final_br_target_inner(block_id, &mut HashSet::new(), 0)
    }

    fn final_br_target_inner(
        &self,
        block_id: &str,
        seen: &mut HashSet<String>,
        depth: usize,
    ) -> Result<String, String> {
        if depth > 10_000 {
            return Err("control-flow reconstruction exceeded its depth limit".to_string());
        }
        if !seen.insert(block_id.to_string()) {
            return Err(format!("control-flow cycle through block {}", block_id));
        }
        let snap = self.function.block_snapshot(block_id)?;
        let term = &snap.terminator;
        let kind = FunctionData::terminator_kind(term)?;
        let result = match kind.as_str() {
            "br" => str_field(term, "target", "br terminator")?,
            "cond_br" => {
                let then_target = edge_target(
                    object_field(term, "then", "cond_br terminator")?,
                    "cond_br then edge",
                )?;
                let else_target = edge_target(
                    object_field(term, "else", "cond_br terminator")?,
                    "cond_br else edge",
                )?;
                let mut then_seen = seen.clone();
                let then_join =
                    self.final_br_target_inner(&then_target, &mut then_seen, depth + 1)?;
                let mut else_seen = seen.clone();
                let else_join =
                    self.final_br_target_inner(&else_target, &mut else_seen, depth + 1)?;
                if then_join != else_join {
                    return Err(format!(
                        "cond_br branches of block {} join different blocks {} and {}",
                        block_id, then_join, else_join
                    ));
                }
                let mut join_seen = seen.clone();
                self.final_br_target_inner(&then_join, &mut join_seen, depth + 1)?
            }
            "switch" => {
                let arms = array_field(term, "arms", "switch terminator")?;
                if arms.is_empty() {
                    return Err(format!("switch of block {} has no arms", block_id));
                }
                let mut join: Option<String> = None;
                for arm in arms {
                    let target = str_field(arm, "target", "switch arm")?;
                    let mut arm_seen = seen.clone();
                    let arm_join = self.final_br_target_inner(&target, &mut arm_seen, depth + 1)?;
                    match &join {
                        None => join = Some(arm_join),
                        Some(previous) => {
                            if previous != &arm_join {
                                return Err(format!(
                                    "switch arms of block {} join different blocks",
                                    block_id
                                ));
                            }
                        }
                    }
                }
                let join = join.expect("arms are non-empty");
                let mut join_seen = seen.clone();
                self.final_br_target_inner(&join, &mut join_seen, depth + 1)?
            }
            "return" | "unreachable" => {
                return Err(format!(
                    "block {} terminator {} does not end in a br",
                    block_id, kind
                ));
            }
            other => {
                return Err(format!("unknown terminator kind {:?}", other));
            }
        };
        seen.remove(block_id);
        Ok(result)
    }

    fn build_if_expression(
        &mut self,
        term: &Value,
        ctx: &ExprCtx,
        region_idx: usize,
    ) -> Result<(String, String, String), String> {
        let cond_id = str_field(term, "cond", "cond_br terminator")?;
        let then_edge = object_field(term, "then", "cond_br terminator")?;
        let else_edge = object_field(term, "else", "cond_br terminator")?;
        let then_target = edge_target(then_edge, "cond_br then edge")?;
        let else_target = edge_target(else_edge, "cond_br else edge")?;
        if !value_list(
            object_field(then_edge, "args", "cond_br then edge")?,
            "cond_br then args",
        )?
        .is_empty()
            || !value_list(
                object_field(else_edge, "args", "cond_br else edge")?,
                "cond_br else args",
            )?
            .is_empty()
        {
            return Err("cond_br branch edges with arguments cannot be reconstructed".to_string());
        }
        let join_id = self.final_br_target(&then_target)?;
        let else_join = self.final_br_target(&else_target)?;
        if join_id != else_join {
            return Err(format!(
                "if branches join different blocks {} and {}",
                join_id, else_join
            ));
        }
        let mut then_ctx = ctx.clone();
        let then_expr = self.expr_from_block(region_idx, &then_target, &join_id, &mut then_ctx)?;
        let mut else_ctx = ctx.clone();
        let else_expr = self.expr_from_block(region_idx, &else_target, &join_id, &mut else_ctx)?;
        let cond_expr = self.expr_for_value(&cond_id, ctx)?;
        let join_snap = self.function.block_snapshot(&join_id)?;
        if join_snap.params.len() != 1 {
            return Err(format!(
                "if join block {} has {} parameters instead of one",
                join_id,
                join_snap.params.len()
            ));
        }
        let param_id = join_snap.params[0].0.clone();
        Ok((
            format!("if {} then {} else {}", cond_expr, then_expr, else_expr),
            join_id,
            param_id,
        ))
    }

    fn expr_from_block(
        &mut self,
        region_idx: usize,
        start_block: &str,
        expected_join: &str,
        ctx: &mut ExprCtx,
    ) -> Result<String, String> {
        let mut current = start_block.to_string();
        let mut steps = 0usize;
        loop {
            steps += 1;
            if steps > 100_000 {
                return Err("expression control flow did not terminate".to_string());
            }
            let snap = self.function.block_snapshot(&current)?;
            if snap.region_idx != region_idx {
                return Err(format!(
                    "expression block {} is outside its region",
                    current
                ));
            }
            self.visit_block(&current)?;
            let term = &snap.terminator;
            let kind = FunctionData::terminator_kind(term)?;
            match kind.as_str() {
                "br" => {
                    let target = str_field(term, "target", "br terminator")?;
                    if target != expected_join {
                        return Err(format!(
                            "expression block {} branches to {} instead of {}",
                            current, target, expected_join
                        ));
                    }
                    let args = value_list(object_field(term, "args", "br terminator")?, "br args")?;
                    if args.len() != 1 {
                        return Err(format!(
                            "expression branch from block {} passes {} values instead of one",
                            current,
                            args.len()
                        ));
                    }
                    return self.expr_for_value(&args[0], ctx);
                }
                "cond_br" => {
                    let (expr, join_id, param_id) =
                        self.build_if_expression(term, ctx, region_idx)?;
                    ctx.subs.insert(param_id, expr);
                    current = join_id;
                    continue;
                }
                "switch" => {
                    let (expr, join_id, param_id) =
                        self.build_match_expression(term, ctx, region_idx)?;
                    ctx.subs.insert(param_id, expr);
                    current = join_id;
                    continue;
                }
                "return" | "unreachable" => {
                    return Err(format!("expression block {} ends with {}", current, kind));
                }
                other => {
                    return Err(format!(
                        "expression block {} has unknown terminator kind {:?}",
                        current, other
                    ));
                }
            }
        }
    }

    fn build_match_expression(
        &mut self,
        term: &Value,
        ctx: &ExprCtx,
        region_idx: usize,
    ) -> Result<(String, String, String), String> {
        let scrutinee_id = str_field(term, "scrutinee", "switch terminator")?;
        let scrutinee_expr = self.expr_for_value(&scrutinee_id, ctx)?;
        let arms = array_field(term, "arms", "switch terminator")?;
        if arms.is_empty() {
            return Err("switch terminator has no arms".to_string());
        }
        let mut join_id: Option<String> = None;
        let mut catch_all = false;
        for arm in arms {
            let target = str_field(arm, "target", "switch arm")?;
            let join = self.final_br_target(&target)?;
            match &join_id {
                None => join_id = Some(join),
                Some(previous) => {
                    if previous != &join {
                        return Err("match arms join different blocks".to_string());
                    }
                }
            }
            let pattern_kind = str_field(arm, "pattern_kind", "switch arm")?;
            let catch = match pattern_kind.as_str() {
                "wildcard" | "ident" => true,
                "record" => {
                    let fields = array_field(arm, "fields", "record arm")?;
                    let mut irrefutable = true;
                    for field in fields {
                        let sub = object_field(field, "pattern", "record pattern field")?;
                        if !nested_pattern_irrefutable(sub)? {
                            irrefutable = false;
                            break;
                        }
                    }
                    irrefutable
                }
                _ => false,
            };
            if catch {
                catch_all = true;
            }
        }
        let join_id = join_id.expect("arms are non-empty");
        let join_snap = self.function.block_snapshot(&join_id)?;
        if join_snap.params.len() != 1 {
            return Err(format!(
                "match join block {} has {} parameters instead of one",
                join_id,
                join_snap.params.len()
            ));
        }
        let param_id = join_snap.params[0].0.clone();
        let mut arm_strings = Vec::new();
        for arm in arms {
            let target = str_field(arm, "target", "switch arm")?;
            let mut arm_ctx = ctx.clone();
            let pattern = self.render_arm_pattern(arm, &scrutinee_id, &target, &mut arm_ctx)?;
            let target_snap = self.function.block_snapshot(&target)?;
            if target_snap.region_idx != region_idx {
                return Err(format!("match arm block {} is outside its region", target));
            }
            let body = self.expr_from_block(region_idx, &target, &join_id, &mut arm_ctx)?;
            if let Some(failure_path) = arm.get("failure_path") {
                if let Some(node) = failure_path.get("node").and_then(Value::as_str) {
                    if self.use_counts.get(node).copied().unwrap_or(0) == 0
                        && !self.consumed_instrs.contains(node)
                    {
                        self.mark_consumed(node)?;
                    }
                }
            }
            arm_strings.push(format!("{} -> {}", pattern, body));
        }
        if let Some(default) = term.get("default") {
            if catch_all {
                return Err(
                    "switch default together with a catch-all arm cannot be reconstructed"
                        .to_string(),
                );
            }
            let target = str_field(default, "target", "switch default edge")?;
            let args = value_list(
                object_field(default, "args", "switch default edge")?,
                "switch default args",
            )?;
            let body = if target == join_id {
                if args.len() != 1 {
                    return Err("switch default edge to join does not pass one value".to_string());
                }
                self.expr_for_value(&args[0], ctx)?
            } else {
                let mut default_ctx = ctx.clone();
                let target_snap = self.function.block_snapshot(&target)?;
                if target_snap.region_idx != region_idx {
                    return Err("switch default target is outside its region".to_string());
                }
                if !args.is_empty() {
                    if target_snap.params.len() != args.len() {
                        return Err(
                            "switch default edge arguments do not match target parameters"
                                .to_string(),
                        );
                    }
                    for (param, argument) in target_snap.params.iter().zip(args.iter()) {
                        let value = self.expr_for_value(argument, ctx)?;
                        default_ctx.subs.insert(param.0.clone(), value);
                    }
                }
                self.expr_from_block(region_idx, &target, &join_id, &mut default_ctx)?
            };
            arm_strings.push(format!("_ -> {}", body));
        }
        Ok((
            format!("match {} {{ {} }}", scrutinee_expr, arm_strings.join(", ")),
            join_id,
            param_id,
        ))
    }

    fn render_arm_pattern(
        &mut self,
        arm: &Value,
        scrutinee_id: &str,
        target_block: &str,
        ctx: &mut ExprCtx,
    ) -> Result<String, String> {
        let pattern_kind = str_field(arm, "pattern_kind", "switch arm")?;
        match pattern_kind.as_str() {
            "variant" => {
                let variant = str_field(arm, "variant", "variant arm")?;
                require_ident(&variant, "variant arm")?;
                let payload_count = int_field(arm, "payload_count", "variant arm")?;
                if payload_count < 0 {
                    return Err(format!(
                        "variant arm {:?} has negative payload_count",
                        variant
                    ));
                }
                let target_snap = self.function.block_snapshot(target_block)?;
                let mut payloads: HashMap<i64, Value> = HashMap::new();
                for instruction in &target_snap.instructions {
                    let kind = kind_of(instruction, "instruction")?;
                    if kind == "scrutinee_field" {
                        return Err(format!(
                            "nested record pattern in variant arm {:?} cannot be reconstructed",
                            variant
                        ));
                    }
                    if kind != "variant_payload" {
                        continue;
                    }
                    let instruction_id = str_field(instruction, "id", "variant_payload")?;
                    let scrutinee =
                        str_field(instruction, "scrutinee", "variant_payload instruction")?;
                    if scrutinee != scrutinee_id {
                        return Err(format!(
                            "nested variant payload pattern in arm {:?} cannot be reconstructed",
                            variant
                        ));
                    }
                    let instruction_variant =
                        str_field(instruction, "variant", "variant_payload instruction")?;
                    if instruction_variant != variant {
                        return Err(format!(
                            "variant_payload variant {:?} does not match arm variant {:?}",
                            instruction_variant, variant
                        ));
                    }
                    let index = int_field(instruction, "index", "variant_payload instruction")?;
                    if index < 0 || index >= payload_count {
                        return Err(format!(
                            "variant_payload index {} is out of range for arm {:?}",
                            index, variant
                        ));
                    }
                    if payloads.insert(index, instruction.clone()).is_some() {
                        return Err(format!(
                            "duplicate variant_payload index {} in arm {:?}",
                            index, variant
                        ));
                    }
                    let _ = instruction_id;
                }
                let mut parts = Vec::new();
                let mut seen_names: HashSet<String> = HashSet::new();
                for index in 0..payload_count {
                    if let Some(instruction) = payloads.remove(&index) {
                        let id = str_field(&instruction, "id", "variant_payload")?;
                        if let Some(name_value) = instruction.get("name") {
                            let binder = name_value
                                .as_str()
                                .ok_or_else(|| "variant_payload name must be a string".to_string())?
                                .to_string();
                            require_ident(&binder, "variant_payload binder")?;
                            if !seen_names.insert(binder.clone()) {
                                return Err(format!(
                                    "duplicate variant payload binder {:?} in arm {:?}",
                                    binder, variant
                                ));
                            }
                            self.mark_consumed(&id)?;
                            ctx.subs.insert(id, binder.clone());
                            parts.push(binder);
                        } else {
                            self.mark_consumed(&id)?;
                            parts.push("_".to_string());
                        }
                    } else {
                        parts.push("_".to_string());
                    }
                }
                if payload_count == 0 {
                    Ok(variant)
                } else {
                    Ok(format!("{}({})", variant, parts.join(", ")))
                }
            }
            "int" => {
                let value = int_field(arm, "value", "int arm")?;
                if value < 0 {
                    return Err(
                        "negative integer match pattern has no ANS literal spelling".to_string()
                    );
                }
                Ok(value.to_string())
            }
            "text" => {
                let value = str_field(arm, "value", "text arm")?;
                Ok(render_string_literal(&value))
            }
            "bool" => {
                let value = bool_field(arm, "value", "bool arm")?;
                Ok(if value { "true" } else { "false" }.to_string())
            }
            "wildcard" => Ok("_".to_string()),
            "ident" => {
                let name = str_field(arm, "value", "ident arm")?;
                require_ident(&name, "match arm binder")?;
                ctx.subs.insert(scrutinee_id.to_string(), name.clone());
                Ok(name)
            }
            "record" => self.render_record_arm_pattern(arm, scrutinee_id, target_block, ctx),
            "ok" | "err" | "some" => {
                let binding = arm.get("binding").and_then(Value::as_str);
                if let Some(binding) = binding {
                    require_ident(binding, "match arm binder")?;
                }
                let target_snap = self.function.block_snapshot(target_block)?;
                let mut matched: Option<String> = None;
                for instruction in &target_snap.instructions {
                    if kind_of(instruction, "instruction")? != "payload" {
                        continue;
                    }
                    let scrutinee = str_field(instruction, "scrutinee", "payload instruction")?;
                    let case = str_field(instruction, "case", "payload instruction")?;
                    if scrutinee != scrutinee_id || case != pattern_kind {
                        continue;
                    }
                    let instruction_name = instruction.get("name").and_then(Value::as_str);
                    if instruction_name != binding {
                        continue;
                    }
                    if matched.is_some() {
                        return Err(format!(
                            "duplicate payload instruction for match arm {:?}",
                            pattern_kind
                        ));
                    }
                    let id = str_field(instruction, "id", "payload instruction")?;
                    matched = Some(id);
                }
                match (binding, matched) {
                    (Some(binding), Some(id)) => {
                        self.mark_consumed(&id)?;
                        ctx.subs.insert(id, binding.to_string());
                        Ok(format!("{}({})", pattern_kind, binding))
                    }
                    (None, Some(id)) => {
                        self.mark_consumed(&id)?;
                        Ok(format!("{}(_)", pattern_kind))
                    }
                    (Some(_), None) => Err(format!(
                        "missing payload instruction for {} binding",
                        pattern_kind
                    )),
                    (None, None) => Ok(format!("{}(_)", pattern_kind)),
                }
            }
            "none" => {
                let target_snap = self.function.block_snapshot(target_block)?;
                let mut matched: Option<String> = None;
                for instruction in &target_snap.instructions {
                    if kind_of(instruction, "instruction")? != "payload" {
                        continue;
                    }
                    let scrutinee = str_field(instruction, "scrutinee", "payload instruction")?;
                    let case = str_field(instruction, "case", "payload instruction")?;
                    if scrutinee == scrutinee_id && case == "none" {
                        matched = Some(str_field(instruction, "id", "payload instruction")?);
                    }
                }
                if let Some(id) = matched {
                    self.mark_consumed(&id)?;
                }
                Ok("none".to_string())
            }
            other => Err(format!("unknown switch pattern kind {:?}", other)),
        }
    }

    fn render_record_arm_pattern(
        &mut self,
        arm: &Value,
        scrutinee_id: &str,
        target_block: &str,
        ctx: &mut ExprCtx,
    ) -> Result<String, String> {
        let record_name = str_field(arm, "record_name", "record arm")?;
        require_ident(&record_name, "record arm")?;
        let fields = array_field(arm, "fields", "record arm")?;
        if fields.is_empty() {
            return Err("record arm has no fields".to_string());
        }
        let target_snap = self.function.block_snapshot(target_block)?;
        let mut pool = BindingPool::from_block(&target_snap.instructions)?;
        let mut parts = Vec::new();
        for field in fields {
            let field_name = str_field(field, "name", "record pattern field")?;
            require_ident(&field_name, "record pattern field")?;
            let sub = object_field(field, "pattern", "record pattern field")?;
            let site = PatternSite::Field {
                root: scrutinee_id.to_string(),
                path: vec![field_name.clone()],
            };
            let text = self.render_nested_pattern(sub, &site, &mut pool, ctx)?;
            parts.push(format!("{}: {}", field_name, text));
        }
        pool.ensure_empty(target_block)?;
        Ok(format!("{} {{ {} }}", record_name, parts.join(", ")))
    }

    fn render_nested_pattern(
        &mut self,
        pattern: &Value,
        site: &PatternSite,
        pool: &mut BindingPool,
        ctx: &mut ExprCtx,
    ) -> Result<String, String> {
        object_value(pattern, "nested pattern")?;
        let kind = str_field(pattern, "kind", "nested pattern")?;
        match kind.as_str() {
            "wildcard" => {
                self.consume_payload_instruction(site, pool)?;
                Ok("_".to_string())
            }
            "ident" => {
                let name = str_field(pattern, "name", "ident pattern")?;
                require_ident(&name, "match arm binder")?;
                let instruction = match site {
                    PatternSite::Field { root, path } => pool.take_scrutinee_field(root, path)?,
                    PatternSite::Payload {
                        enum_value,
                        variant,
                        index,
                    } => pool.take_variant_payload(enum_value, variant, *index)?,
                }
                .ok_or_else(|| {
                    format!("missing binding instruction for pattern binder {:?}", name)
                })?;
                let id = str_field(&instruction, "id", "binding instruction")?;
                if let Some(name_value) = instruction.get("name") {
                    let instruction_name = name_value
                        .as_str()
                        .ok_or_else(|| "variant_payload name must be a string".to_string())?;
                    if instruction_name != name {
                        return Err(format!(
                            "binding instruction {} name {:?} does not match pattern binder {:?}",
                            id, instruction_name, name
                        ));
                    }
                }
                self.mark_consumed(&id)?;
                ctx.subs.insert(id, name.clone());
                Ok(name)
            }
            "int" => {
                let value = int_field(pattern, "value", "int pattern")?;
                if value < 0 {
                    return Err(
                        "negative integer match pattern has no ANS literal spelling".to_string()
                    );
                }
                self.consume_payload_instruction(site, pool)?;
                Ok(value.to_string())
            }
            "text" => {
                let value = str_field(pattern, "value", "text pattern")?;
                self.consume_payload_instruction(site, pool)?;
                Ok(render_string_literal(&value))
            }
            "bool" => {
                let value = bool_field(pattern, "value", "bool pattern")?;
                self.consume_payload_instruction(site, pool)?;
                Ok(if value { "true" } else { "false" }.to_string())
            }
            "variant" => {
                let variant = str_field(pattern, "variant", "variant pattern")?;
                require_ident(&variant, "variant pattern")?;
                let payload_count = int_field(pattern, "payload_count", "variant pattern")?;
                if payload_count < 0 {
                    return Err(format!(
                        "variant pattern {:?} has negative payload_count",
                        variant
                    ));
                }
                let payload = array_field(pattern, "payload", "variant pattern")?;
                if payload.len() as i64 != payload_count {
                    return Err(format!(
                        "variant pattern {:?} payload length {} does not match payload_count {}",
                        variant,
                        payload.len(),
                        payload_count
                    ));
                }
                if payload_count == 0 {
                    self.consume_payload_instruction(site, pool)?;
                    return Ok(variant);
                }
                let enum_value = match site {
                    PatternSite::Field { root, path } => {
                        let instruction =
                            pool.take_scrutinee_field(root, path)?.ok_or_else(|| {
                                format!(
                                    "missing scrutinee_field instruction for variant pattern {:?}",
                                    variant
                                )
                            })?;
                        let id = str_field(&instruction, "id", "scrutinee_field")?;
                        self.mark_consumed(&id)?;
                        id
                    }
                    PatternSite::Payload {
                        enum_value,
                        variant: outer_variant,
                        index,
                    } => {
                        let instruction = pool
                            .take_variant_payload(enum_value, outer_variant, *index)?
                            .ok_or_else(|| {
                                format!(
                                    "missing variant_payload instruction for nested variant pattern {:?}",
                                    variant
                                )
                            })?;
                        let id = str_field(&instruction, "id", "variant_payload")?;
                        self.mark_consumed(&id)?;
                        id
                    }
                };
                let mut parts = Vec::new();
                for (index, sub) in payload.iter().enumerate() {
                    let child_site = PatternSite::Payload {
                        enum_value: enum_value.clone(),
                        variant: variant.clone(),
                        index: index as i64,
                    };
                    parts.push(self.render_nested_pattern(sub, &child_site, pool, ctx)?);
                }
                Ok(format!("{}({})", variant, parts.join(", ")))
            }
            "record" => {
                let record_name = str_field(pattern, "record_name", "record pattern")?;
                require_ident(&record_name, "record pattern")?;
                let fields = array_field(pattern, "fields", "record pattern")?;
                if fields.is_empty() {
                    return Err("record pattern has no fields".to_string());
                }
                let (root, base_path) = match site {
                    PatternSite::Field { root, path } => (root.clone(), path.clone()),
                    PatternSite::Payload {
                        enum_value,
                        variant,
                        index,
                    } => {
                        let instruction = pool
                            .take_variant_payload(enum_value, variant, *index)?
                            .ok_or_else(|| {
                            "missing variant_payload instruction for nested record pattern"
                                .to_string()
                        })?;
                        let id = str_field(&instruction, "id", "variant_payload")?;
                        self.mark_consumed(&id)?;
                        (id, Vec::new())
                    }
                };
                let mut parts = Vec::new();
                for field in fields {
                    let field_name = str_field(field, "name", "record pattern field")?;
                    require_ident(&field_name, "record pattern field")?;
                    let sub = object_field(field, "pattern", "record pattern field")?;
                    let mut path = base_path.clone();
                    path.push(field_name.clone());
                    let child_site = PatternSite::Field {
                        root: root.clone(),
                        path,
                    };
                    let text = self.render_nested_pattern(sub, &child_site, pool, ctx)?;
                    parts.push(format!("{}: {}", field_name, text));
                }
                Ok(format!("{} {{ {} }}", record_name, parts.join(", ")))
            }
            other => Err(format!("unknown nested pattern kind {:?}", other)),
        }
    }

    fn consume_payload_instruction(
        &mut self,
        site: &PatternSite,
        pool: &mut BindingPool,
    ) -> Result<(), String> {
        if let PatternSite::Payload {
            enum_value,
            variant,
            index,
        } = site
        {
            if let Some(instruction) = pool.take_variant_payload(enum_value, variant, *index)? {
                let id = str_field(&instruction, "id", "variant_payload")?;
                self.mark_consumed(&id)?;
            }
        }
        Ok(())
    }
}

enum PatternSite {
    Field {
        root: String,
        path: Vec<String>,
    },
    Payload {
        enum_value: String,
        variant: String,
        index: i64,
    },
}

struct BindingPool {
    entries: Vec<Value>,
    used: HashSet<String>,
}

impl BindingPool {
    fn from_block(instructions: &[Value]) -> Result<Self, String> {
        let mut entries = Vec::new();
        for instruction in instructions {
            let kind = kind_of(instruction, "instruction")?;
            if kind == "scrutinee_field" || kind == "variant_payload" {
                entries.push(instruction.clone());
            }
        }
        Ok(BindingPool {
            entries,
            used: HashSet::new(),
        })
    }

    fn take_matching<F>(&mut self, mut predicate: F) -> Result<Option<Value>, String>
    where
        F: FnMut(&Value) -> Result<bool, String>,
    {
        let mut matches: Vec<usize> = Vec::new();
        for (index, instruction) in self.entries.iter().enumerate() {
            let id = str_field(instruction, "id", "binding instruction")?;
            if self.used.contains(&id) {
                continue;
            }
            if predicate(instruction)? {
                matches.push(index);
            }
        }
        if matches.len() > 1 {
            let first = str_field(&self.entries[matches[0]], "id", "binding instruction")?;
            return Err(format!(
                "duplicate binding instructions match one pattern position (first {})",
                first
            ));
        }
        if let Some(index) = matches.first() {
            let instruction = self.entries[*index].clone();
            let id = str_field(&instruction, "id", "binding instruction")?;
            self.used.insert(id);
            Ok(Some(instruction))
        } else {
            Ok(None)
        }
    }

    fn take_scrutinee_field(
        &mut self,
        scrutinee: &str,
        path: &[String],
    ) -> Result<Option<Value>, String> {
        self.take_matching(|instruction| {
            if kind_of(instruction, "instruction")? != "scrutinee_field" {
                return Ok(false);
            }
            if str_field(instruction, "scrutinee", "scrutinee_field")? != scrutinee {
                return Ok(false);
            }
            let instruction_path = string_array_field(instruction, "path", "scrutinee_field")?;
            Ok(instruction_path.as_slice() == path)
        })
    }

    fn take_variant_payload(
        &mut self,
        scrutinee: &str,
        variant: &str,
        index: i64,
    ) -> Result<Option<Value>, String> {
        self.take_matching(|instruction| {
            if kind_of(instruction, "instruction")? != "variant_payload" {
                return Ok(false);
            }
            if str_field(instruction, "scrutinee", "variant_payload")? != scrutinee {
                return Ok(false);
            }
            if str_field(instruction, "variant", "variant_payload")? != variant {
                return Ok(false);
            }
            Ok(int_field(instruction, "index", "variant_payload")? == index)
        })
    }

    fn ensure_empty(&self, target: &str) -> Result<(), String> {
        for instruction in &self.entries {
            let id = str_field(instruction, "id", "binding instruction")?;
            if !self.used.contains(&id) {
                return Err(format!(
                    "leftover binding instruction {} in match arm block {}",
                    id, target
                ));
            }
        }
        Ok(())
    }
}

fn nested_pattern_irrefutable(pattern: &Value) -> Result<bool, String> {
    let kind = str_field(
        object_value(pattern, "nested pattern")?,
        "kind",
        "nested pattern",
    )?;
    match kind.as_str() {
        "wildcard" | "ident" => Ok(true),
        "int" | "text" | "bool" | "variant" => Ok(false),
        "record" => {
            let fields = array_field(pattern, "fields", "record pattern")?;
            for field in fields {
                let sub = object_field(field, "pattern", "record pattern field")?;
                if !nested_pattern_irrefutable(sub)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        other => Err(format!("unknown nested pattern kind {:?}", other)),
    }
}

fn op_prec(op: &str) -> u8 {
    match op {
        "or" => 1,
        "and" => 2,
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => 3,
        "add" | "sub" => 4,
        "mul" | "div" | "rem" => 5,
        _ => 0,
    }
}

fn edge_target(edge: &Value, what: &str) -> Result<String, String> {
    str_field(edge, "target", what)
}

fn value_id_str(value: &Value, what: &str) -> Result<String, String> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{} must be a value id string", what))
}

fn value_id_number(id: &str) -> Option<u64> {
    let digits = id.strip_prefix('v')?;
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn is_plain_ident(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

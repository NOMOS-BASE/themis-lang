// SPDX-License-Identifier: Apache-2.0

//! Deterministic ANS (typed model) to TIR v0.0.2 lowering.
//!
//! See README.md for the full lowering contract and the CFG-shape table.

use std::collections::{BTreeMap, HashMap};

use themis_tir::Value;
use themis_typeck::{
    CompileTimeBudgets, ConstValue, Limit, MonomorphizationCaps, Prim, SpecializationEntry, Ty,
    TypedArm, TypedDeclarationKind, TypedExpr, TypedExprKind, TypedFunction, TypedGenericParam,
    TypedIdentTarget, TypedModule, TypedPattern, TypedPatternKind, TypedPlace, TypedStmt,
    TypedStmtKind,
};

use crate::types::{parse_type_text, render_tir_type, ty_to_tir};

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

fn coverage_value() -> Value {
    object(vec![
        ("effects", string("incomplete")),
        ("capabilities", string("incomplete")),
    ])
}

fn generic_params_value(params: &[TypedGenericParam]) -> Value {
    let mut out = Vec::new();
    for param in params {
        let mut pairs = vec![("name", string(&param.name))];
        if let Some(bound) = &param.bound {
            pairs.push(("bound", string(bound)));
        }
        out.push(object(pairs));
    }
    Value::Array(out)
}

fn effects_value(effects: &[String]) -> Value {
    Value::Array(effects.iter().map(|effect| string(effect)).collect())
}

fn signature_value(function: &TypedFunction) -> Result<Value, String> {
    let mut params = Vec::new();
    for param in &function.params {
        params.push(ty_to_tir(&param.ty)?);
    }
    Ok(object(vec![
        ("params", Value::Array(params)),
        ("result", ty_to_tir(&function.ret)?),
    ]))
}

fn limit_value(limit: Limit) -> Result<Value, String> {
    let value = i64::try_from(limit.value)
        .map_err(|_| format!("limit {} exceeds the TIR i64 range", limit.value))?;
    Ok(object(vec![
        ("limit", Value::Int(value)),
        ("source", string(limit.source.as_str())),
    ]))
}

fn const_value(value: &Option<ConstValue>) -> Result<Value, String> {
    match value {
        Some(ConstValue::Int(number)) => Ok(Value::Int(*number)),
        Some(ConstValue::Bool(flag)) => Ok(Value::Bool(*flag)),
        Some(ConstValue::Text(text)) => Ok(string(text)),
        Some(ConstValue::Unit) => Ok(Value::Null),
        None => Err("const declaration has no evaluated value".to_string()),
    }
}

fn parse_budget(text: &str) -> Result<Value, String> {
    let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
    let budget: u64 = cleaned
        .parse()
        .map_err(|_| format!("const budget {:?} is not an unsigned integer", text))?;
    let budget = i64::try_from(budget)
        .map_err(|_| format!("const budget {} exceeds the TIR i64 range", budget))?;
    Ok(Value::Int(budget))
}

fn parse_version(text: &str) -> Result<Value, String> {
    let version: i64 = text
        .parse()
        .map_err(|_| format!("export version {:?} is not an integer", text))?;
    if version < 1 {
        return Err(format!("export version {} is below 1", version));
    }
    Ok(Value::Int(version))
}

fn declarations_and_exports(
    typed: &TypedModule,
    fn_ids: &HashMap<String, String>,
    signatures: &HashMap<String, Value>,
) -> Result<(Vec<Value>, Vec<Value>), String> {
    let functions_by_symbol: HashMap<String, &TypedFunction> = typed
        .functions
        .iter()
        .map(|function| (function.symbol_id.clone(), function))
        .collect();
    let mut declarations: Vec<Value> = Vec::new();
    let mut exports: Vec<Value> = Vec::new();

    for decl in &typed.declarations {
        let symbol_id = decl.symbol_id.clone();
        let name = decl.name.clone();
        match &decl.kind {
            TypedDeclarationKind::Record {
                generic_params,
                fields,
            } => {
                let mut out_fields = Vec::new();
                for (field_name, field_ty) in fields {
                    out_fields.push(object(vec![
                        ("name", string(field_name)),
                        ("type", ty_to_tir(field_ty)?),
                    ]));
                }
                declarations.push(object(vec![
                    ("kind", string("record")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("generic_params", generic_params_value(generic_params)),
                    ("fields", Value::Array(out_fields)),
                ]));
            }
            TypedDeclarationKind::Enum {
                generic_params,
                variants,
            } => {
                let mut out_variants = Vec::new();
                for (variant_name, payload) in variants {
                    let mut payload_values = Vec::new();
                    for payload_ty in payload {
                        payload_values.push(ty_to_tir(payload_ty)?);
                    }
                    out_variants.push(object(vec![
                        ("name", string(variant_name)),
                        ("payload", Value::Array(payload_values)),
                    ]));
                }
                declarations.push(object(vec![
                    ("kind", string("enum")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("generic_params", generic_params_value(generic_params)),
                    ("variants", Value::Array(out_variants)),
                ]));
            }
            TypedDeclarationKind::Trait {
                generic_params,
                methods,
            } => {
                let mut out_methods = Vec::new();
                for method in methods {
                    let mut params = Vec::new();
                    for param in &method.params {
                        params.push(ty_to_tir(&param.ty)?);
                    }
                    out_methods.push(object(vec![
                        ("name", string(&method.name)),
                        (
                            "signature",
                            object(vec![
                                ("params", Value::Array(params)),
                                ("result", ty_to_tir(&method.ret)?),
                            ]),
                        ),
                        ("effects", effects_value(&method.effects)),
                    ]));
                }
                declarations.push(object(vec![
                    ("kind", string("trait")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("generic_params", generic_params_value(generic_params)),
                    ("methods", Value::Array(out_methods)),
                ]));
            }
            TypedDeclarationKind::Impl {
                generic_params,
                trait_name,
                for_type,
                method_fn_ids,
            } => {
                let mut method_ids = Vec::new();
                for method_symbol in method_fn_ids {
                    let function_id = fn_ids.get(method_symbol).ok_or_else(|| {
                        format!("impl method symbol {:?} has no function", method_symbol)
                    })?;
                    method_ids.push(string(function_id));
                }
                declarations.push(object(vec![
                    ("kind", string("impl")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("generic_params", generic_params_value(generic_params)),
                    ("trait_name", string(trait_name)),
                    ("for_type", ty_to_tir(for_type)?),
                    ("methods", Value::Array(method_ids)),
                ]));
                for method_symbol in method_fn_ids {
                    let function_id = fn_ids.get(method_symbol).ok_or_else(|| {
                        format!("impl method symbol {:?} has no function", method_symbol)
                    })?;
                    let function = functions_by_symbol.get(method_symbol).ok_or_else(|| {
                        format!("impl method symbol {:?} has no header", method_symbol)
                    })?;
                    declarations.push(object(vec![
                        ("kind", string("fn")),
                        ("symbol_id", string(method_symbol)),
                        ("name", string(&function.name)),
                        ("function_id", string(function_id)),
                    ]));
                }
            }
            TypedDeclarationKind::Capability => {
                declarations.push(object(vec![
                    ("kind", string("capability")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                ]));
            }
            TypedDeclarationKind::Grant {
                capability,
                boundary,
            } => {
                declarations.push(object(vec![
                    ("kind", string("grant")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("capability", string(capability)),
                    ("boundary", string(boundary)),
                ]));
            }
            TypedDeclarationKind::Const {
                ty, value, budget, ..
            } => {
                declarations.push(object(vec![
                    ("kind", string("const")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("type", ty_to_tir(ty)?),
                    ("value", const_value(value)?),
                    ("budget", parse_budget(budget)?),
                ]));
            }
            TypedDeclarationKind::Fn { function_index } => {
                let function_id = format!("f{}", function_index);
                let function = typed.functions.get(*function_index).ok_or_else(|| {
                    format!("fn declaration refers to missing function {}", function_id)
                })?;
                if function.symbol_id != symbol_id {
                    return Err(format!(
                        "fn declaration symbol {:?} does not match function {} symbol {:?}",
                        symbol_id, function_id, function.symbol_id
                    ));
                }
                declarations.push(object(vec![
                    ("kind", string("fn")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("function_id", string(&function_id)),
                ]));
            }
            TypedDeclarationKind::Export {
                version,
                kind,
                symbol_id: export_symbol,
                name: export_name,
                function_index,
                inner,
            } => {
                let version_value = parse_version(version)?;
                match inner.as_ref() {
                    TypedDeclarationKind::Fn { .. } => {
                        let index = function_index.ok_or_else(|| {
                            format!("exported fn {:?} has no function index", export_name)
                        })?;
                        let function_id = format!("f{}", index);
                        if fn_ids.get(export_symbol).map(String::as_str)
                            != Some(function_id.as_str())
                        {
                            return Err(format!(
                                "exported fn {:?} symbol mismatch with {}",
                                export_name, function_id
                            ));
                        }
                        let signature = signatures
                            .get(export_symbol)
                            .cloned()
                            .ok_or_else(|| format!("missing signature for {:?}", export_symbol))?;
                        declarations.push(object(vec![
                            ("kind", string("fn")),
                            ("symbol_id", string(export_symbol)),
                            ("name", string(export_name)),
                            ("function_id", string(&function_id)),
                        ]));
                        exports.push(object(vec![
                            ("version", version_value),
                            ("kind", string("fn")),
                            ("symbol_id", string(export_symbol)),
                            ("export_name", string(export_name)),
                            ("signature", signature),
                        ]));
                    }
                    TypedDeclarationKind::Capability => {
                        if kind != "capability" {
                            return Err(format!(
                                "exported capability {:?} has kind {:?}",
                                export_name, kind
                            ));
                        }
                        declarations.push(object(vec![
                            ("kind", string("capability")),
                            ("symbol_id", string(export_symbol)),
                            ("name", string(export_name)),
                        ]));
                        exports.push(object(vec![
                            ("version", version_value),
                            ("kind", string("capability")),
                            ("symbol_id", string(export_symbol)),
                            ("export_name", string(export_name)),
                        ]));
                    }
                    TypedDeclarationKind::Const {
                        ty, value, budget, ..
                    } => {
                        if kind != "const" {
                            return Err(format!(
                                "exported const {:?} has kind {:?}",
                                export_name, kind
                            ));
                        }
                        declarations.push(object(vec![
                            ("kind", string("const")),
                            ("symbol_id", string(export_symbol)),
                            ("name", string(export_name)),
                            ("type", ty_to_tir(ty)?),
                            ("value", const_value(value)?),
                            ("budget", parse_budget(budget)?),
                        ]));
                        exports.push(object(vec![
                            ("version", version_value),
                            ("kind", string("const")),
                            ("symbol_id", string(export_symbol)),
                            ("export_name", string(export_name)),
                        ]));
                    }
                    _ => {
                        return Err(format!(
                            "unsupported export inner declaration for {:?}",
                            export_name
                        ));
                    }
                }
            }
        }
    }
    Ok((declarations, exports))
}

fn specializations_value(entries: &[SpecializationEntry]) -> Result<Value, String> {
    let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
    for entry in entries {
        if entry.type_args.is_empty() {
            return Err(format!(
                "specialization {:?} has no type arguments",
                entry.identity
            ));
        }
        let mut types = Vec::new();
        for arg in &entry.type_args {
            types.push(parse_type_text(arg)?);
        }
        let mut type_args = Vec::new();
        let mut rendered = Vec::new();
        for ty in &types {
            type_args.push(ty_to_tir(ty)?);
            rendered.push(render_tir_type(ty)?);
        }
        let identity = format!("{}[{}]", entry.symbol, rendered.join(","));
        sorted.insert(
            identity.clone(),
            object(vec![
                ("identity", string(&identity)),
                ("symbol_id", string(&entry.symbol)),
                ("type_args", Value::Array(type_args)),
            ]),
        );
    }
    Ok(Value::Array(sorted.into_values().collect()))
}

pub(crate) fn lower_typed(
    typed: &TypedModule,
    source_revision: &str,
    budgets: CompileTimeBudgets,
    caps: MonomorphizationCaps,
    specializations: &[SpecializationEntry],
) -> Result<Value, String> {
    let mut fn_ids: HashMap<String, String> = HashMap::new();
    for (index, function) in typed.functions.iter().enumerate() {
        fn_ids.insert(function.symbol_id.clone(), format!("f{}", index));
    }
    if typed.functions.is_empty() {
        return Err("TIR schema requires at least one function in module.functions".to_string());
    }

    let mut signatures: HashMap<String, Value> = HashMap::new();
    for function in &typed.functions {
        signatures.insert(function.symbol_id.clone(), signature_value(function)?);
    }

    let mut functions = Vec::new();
    for (index, function) in typed.functions.iter().enumerate() {
        let function_id = format!("f{}", index);
        functions.push(lower_function(function, &function_id, &fn_ids)?);
    }

    let (declarations, exports) = declarations_and_exports(typed, &fn_ids, &signatures)?;

    let metadata = object(vec![
        (
            "compile_time_budgets",
            object(vec![
                ("recursion_depth", limit_value(budgets.recursion_depth)?),
                ("type_length", limit_value(budgets.type_length)?),
                ("const_eval_fuel", limit_value(budgets.const_eval_fuel)?),
            ]),
        ),
        (
            "monomorphization_caps",
            object(vec![
                (
                    "instantiation_depth",
                    limit_value(caps.instantiation_depth)?,
                ),
                (
                    "specializations_per_item",
                    limit_value(caps.specializations_per_item)?,
                ),
                ("code_size_bytes", limit_value(caps.code_size_bytes)?),
                ("build_time_seconds", limit_value(caps.build_time_seconds)?),
            ]),
        ),
        ("specializations", specializations_value(specializations)?),
    ]);

    let module = object(vec![
        ("module_id", string(&typed.module_id)),
        ("generation_id", string(&typed.generation_id)),
        ("module_name", string(&typed.module_name)),
        ("aliasing", string(&typed.aliasing)),
        (
            "export_table",
            object(vec![
                ("schema_version", string("0.0.2")),
                ("exports", Value::Array(exports)),
            ]),
        ),
        ("declarations", Value::Array(declarations)),
        ("metadata", metadata),
        ("functions", Value::Array(functions)),
    ]);

    Ok(object(vec![
        ("tir_schema_version", string("0.0.2")),
        ("canonical_form_version", string("0.0.2")),
        ("source_revision", string(source_revision)),
        ("module", module),
    ]))
}

struct BlockBuild {
    id: String,
    params: Vec<Value>,
    scope_name: Option<String>,
    instructions: Vec<Value>,
    terminator: Option<Value>,
}

struct RegionBuild {
    id: String,
    kind: &'static str,
    name: Option<String>,
    allocator: Option<String>,
    blocks: Vec<BlockBuild>,
}

impl RegionBuild {
    fn to_value(self) -> Value {
        let mut blocks = Vec::new();
        for block in self.blocks {
            let mut pairs = vec![
                ("id", string(&block.id)),
                ("params", Value::Array(block.params)),
                ("instructions", Value::Array(block.instructions)),
                (
                    "terminator",
                    block
                        .terminator
                        .unwrap_or_else(|| object(vec![("kind", string("unreachable"))])),
                ),
            ];
            if let Some(scope_name) = block.scope_name {
                pairs.push(("scope_name", string(&scope_name)));
            }
            blocks.push(object(pairs));
        }
        let mut pairs = vec![
            ("id", string(&self.id)),
            ("kind", string(self.kind)),
            ("blocks", Value::Array(blocks)),
            ("coverage", coverage_value()),
        ];
        if let Some(name) = self.name {
            pairs.push(("name", string(&name)));
        }
        if let Some(allocator) = self.allocator {
            pairs.push(("allocator", string(&allocator)));
        }
        object(pairs)
    }
}

struct Lowerer<'a> {
    function: &'a TypedFunction,
    fn_ids: &'a HashMap<String, String>,
    next_value: u64,
    next_block: u64,
    next_region: u64,
    regions: Vec<RegionBuild>,
    current: (usize, usize),
    env: Vec<HashMap<String, String>>,
    arguments: Vec<Value>,
}

impl<'a> Lowerer<'a> {
    fn new(function: &'a TypedFunction, fn_ids: &'a HashMap<String, String>) -> Self {
        Lowerer {
            function,
            fn_ids,
            next_value: 0,
            next_block: 0,
            next_region: 0,
            regions: Vec::new(),
            current: (0, 0),
            env: vec![HashMap::new()],
            arguments: Vec::new(),
        }
    }

    fn new_value(&mut self) -> String {
        let id = format!("v{}", self.next_value);
        self.next_value += 1;
        id
    }

    fn new_block(&mut self, region: usize) -> usize {
        let id = format!("b{}", self.next_block);
        self.next_block += 1;
        self.regions[region].blocks.push(BlockBuild {
            id,
            params: Vec::new(),
            scope_name: None,
            instructions: Vec::new(),
            terminator: None,
        });
        self.regions[region].blocks.len() - 1
    }

    fn new_region(
        &mut self,
        kind: &'static str,
        name: Option<String>,
        allocator: Option<String>,
    ) -> usize {
        let id = format!("r{}", self.next_region);
        self.next_region += 1;
        self.regions.push(RegionBuild {
            id,
            kind,
            name,
            allocator,
            blocks: Vec::new(),
        });
        self.regions.len() - 1
    }

    fn block_id(&self, region: usize, block: usize) -> String {
        self.regions[region].blocks[block].id.clone()
    }

    fn current_block(&self) -> &BlockBuild {
        let (region, block) = self.current;
        &self.regions[region].blocks[block]
    }

    fn current_block_mut(&mut self) -> &mut BlockBuild {
        let (region, block) = self.current;
        &mut self.regions[region].blocks[block]
    }

    fn block_terminated(&self) -> bool {
        self.current_block().terminator.is_some()
    }

    fn set_terminator(&mut self, terminator: Value) -> Result<(), String> {
        if self.current_block().terminator.is_some() {
            return Err("internal lowering error: block already has a terminator".to_string());
        }
        self.current_block_mut().terminator = Some(terminator);
        Ok(())
    }

    fn terminate_br(&mut self, target: String, args: Vec<String>) -> Result<(), String> {
        let terminator = object(vec![
            ("kind", string("br")),
            ("target", string(&target)),
            (
                "args",
                Value::Array(args.into_iter().map(Value::String).collect()),
            ),
        ]);
        self.set_terminator(terminator)
    }

    fn ensure_open_block(&mut self) {
        if self.block_terminated() {
            let region = self.current.0;
            let block = self.new_block(region);
            self.current = (region, block);
        }
    }

    fn emit_instr(&mut self, kind: &str, extra: Vec<(&str, Value)>, ty: Value) -> String {
        let id = self.new_value();
        let mut pairs = vec![("kind", string(kind)), ("id", string(&id)), ("type", ty)];
        pairs.extend(extra);
        let instruction = object(pairs);
        self.current_block_mut().instructions.push(instruction);
        id
    }

    fn unit_type() -> Value {
        object(vec![("kind", string("unit"))])
    }

    fn env_lookup(&self, name: &str) -> Option<String> {
        for scope in self.env.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value.clone());
            }
        }
        None
    }

    fn env_bind(&mut self, name: &str, value: String) {
        self.env
            .last_mut()
            .expect("env scope")
            .insert(name.to_string(), value);
    }

    fn env_assign(&mut self, name: &str, value: String) {
        for scope in self.env.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return;
            }
        }
        self.env_bind(name, value);
    }

    fn lower_stmts(&mut self, stmts: &[TypedStmt]) -> Result<(), String> {
        self.env.push(HashMap::new());
        for stmt in stmts {
            self.lower_stmt(stmt)?;
        }
        self.env.pop();
        Ok(())
    }

    fn lower_stmt(&mut self, stmt: &TypedStmt) -> Result<(), String> {
        self.ensure_open_block();
        match &stmt.kind {
            TypedStmtKind::Let {
                name, ty, value, ..
            } => {
                let value_id = self.lower_expr(value)?;
                let instruction_id = self.emit_instr(
                    "let",
                    vec![("name", string(name)), ("value", string(&value_id))],
                    ty_to_tir(ty)?,
                );
                self.env_bind(name, instruction_id);
                Ok(())
            }
            TypedStmtKind::Assign { target, value } => {
                let value_id = self.lower_expr(value)?;
                let ty = ty_to_tir(&value.ty)?;
                let instruction_id = self.emit_instr(
                    "let",
                    vec![
                        ("name", string(&target.binding.name)),
                        ("value", string(&value_id)),
                    ],
                    ty,
                );
                self.env_assign(&target.binding.name, instruction_id);
                Ok(())
            }
            TypedStmtKind::Ret { value } => {
                let value_id = self.lower_expr(value)?;
                let terminator = object(vec![
                    ("kind", string("return")),
                    ("value", string(&value_id)),
                ]);
                self.set_terminator(terminator)
            }
            TypedStmtKind::Scope { name, body } => self.lower_scope(name, body),
            TypedStmtKind::Region { name, alloc, body } => self.lower_region(name, alloc, body),
            TypedStmtKind::Load { module_id, .. } => {
                if module_id.is_empty() || module_id.contains('"') || module_id.contains('\n') {
                    return Err(format!(
                        "load path {:?} cannot be rendered as canonical unsupported_construct source_text",
                        module_id
                    ));
                }
                let source_text = format!("load \"{}\"", module_id);
                self.emit_instr(
                    "unsupported_construct",
                    vec![
                        ("construct", string("load")),
                        ("source_text", string(&source_text)),
                    ],
                    Self::unit_type(),
                );
                Ok(())
            }
            TypedStmtKind::Unload { name } => {
                let source_text = format!("unload {}", name);
                self.emit_instr(
                    "unsupported_construct",
                    vec![
                        ("construct", string("unload")),
                        ("source_text", string(&source_text)),
                    ],
                    Self::unit_type(),
                );
                Ok(())
            }
            TypedStmtKind::Expr { expr } => {
                let _ = self.lower_expr(expr)?;
                Ok(())
            }
        }
    }

    fn lower_scope(&mut self, name: &str, body: &[TypedStmt]) -> Result<(), String> {
        let enclosing = self.current.0;
        let region = self.new_region("scope", None, None);
        let block = self.new_block(region);
        self.regions[region].blocks[block].scope_name = Some(name.to_string());
        let entry_id = self.block_id(region, block);
        self.terminate_br(entry_id, Vec::new())?;
        self.current = (region, block);
        self.lower_stmts(body)?;
        let continuation = self.new_block(enclosing);
        let continuation_id = self.block_id(enclosing, continuation);
        if !self.block_terminated() {
            self.terminate_br(continuation_id, Vec::new())?;
        }
        self.current = (enclosing, continuation);
        Ok(())
    }

    fn lower_region(
        &mut self,
        name: &str,
        allocator: &str,
        body: &[TypedStmt],
    ) -> Result<(), String> {
        let enclosing = self.current.0;
        self.emit_instr(
            "region_alloc",
            vec![("region", string(name)), ("allocator", string(allocator))],
            Self::unit_type(),
        );
        let region = self.new_region(
            "region_alloc",
            Some(name.to_string()),
            Some(allocator.to_string()),
        );
        let block = self.new_block(region);
        let entry_id = self.block_id(region, block);
        self.terminate_br(entry_id, Vec::new())?;
        self.current = (region, block);
        self.lower_stmts(body)?;
        let continuation = self.new_block(enclosing);
        let continuation_id = self.block_id(enclosing, continuation);
        if !self.block_terminated() {
            self.terminate_br(continuation_id, Vec::new())?;
        }
        self.current = (enclosing, continuation);
        Ok(())
    }

    fn lower_place(&mut self, place: &TypedPlace) -> Result<String, String> {
        let mut value_id = self
            .env_lookup(&place.binding.name)
            .ok_or_else(|| format!("local place base {:?} is not bound", place.binding.name))?;
        for step in &place.steps {
            value_id = self.emit_instr(
                "field",
                vec![("base", string(&value_id)), ("field", string(&step.field))],
                ty_to_tir(&step.ty)?,
            );
        }
        Ok(value_id)
    }

    fn lower_expr(&mut self, expr: &TypedExpr) -> Result<String, String> {
        match &expr.kind {
            TypedExprKind::Int { text } => {
                let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
                let value: i64 = cleaned
                    .parse()
                    .map_err(|_| format!("integer literal {:?} is out of i64 range", text))?;
                Ok(self.emit_instr(
                    "const",
                    vec![("value", Value::Int(value))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Float { text } => {
                let canonical = normalize_float_text(text)?;
                Ok(self.emit_instr(
                    "const",
                    vec![("value", string(&canonical))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::String { text } => {
                let decoded = themis_parser::string_literal_value(text);
                Ok(self.emit_instr(
                    "const",
                    vec![("value", string(&decoded))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Bool(value) => Ok(self.emit_instr(
                "const",
                vec![("value", Value::Bool(*value))],
                ty_to_tir(&expr.ty)?,
            )),
            TypedExprKind::Unit => {
                Ok(self.emit_instr("const", vec![("value", Value::Null)], ty_to_tir(&expr.ty)?))
            }
            TypedExprKind::Ident { name, target } => self.lower_ident(name, target, &expr.ty),
            TypedExprKind::BinOp { op, lhs, rhs } => {
                let left = self.lower_expr(lhs)?;
                let right = self.lower_expr(rhs)?;
                Ok(self.emit_instr(
                    "binop",
                    vec![
                        ("op", string(op.as_str())),
                        (
                            "operands",
                            Value::Array(vec![string(&left), string(&right)]),
                        ),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Not { expr: inner } => {
                let operand = self.lower_expr(inner)?;
                Ok(self.emit_instr(
                    "unary",
                    vec![("op", string("not")), ("operand", string(&operand))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Move { expr: inner } => {
                let value = self.lower_expr(inner)?;
                Ok(self.emit_instr(
                    "move",
                    vec![("value", string(&value))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Borrow {
                region,
                mutable,
                target,
            } => {
                let value = self.lower_expr(target)?;
                Ok(self.emit_instr(
                    "borrow",
                    vec![
                        ("region", string(region)),
                        ("mutable", Value::Bool(*mutable)),
                        ("value", string(&value)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Paren { inner } => self.lower_expr(inner),
            TypedExprKind::Tuple(elements) => {
                let mut values = Vec::new();
                for element in elements {
                    values.push(string(&self.lower_expr(element)?));
                }
                Ok(self.emit_instr(
                    "tuple",
                    vec![("elements", Value::Array(values))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::RecordLit { fields } => {
                let type_fields = match &expr.ty {
                    Ty::Record(fields) => fields.clone(),
                    other => return Err(format!("record literal has non-record type {:?}", other)),
                };
                let mut lowered: HashMap<String, String> = HashMap::new();
                for field in fields {
                    let value = self.lower_expr(&field.value)?;
                    lowered.insert(field.name.clone(), value);
                }
                if lowered.len() != fields.len() {
                    return Err("record literal has duplicate field names".to_string());
                }
                let mut out_fields = Vec::new();
                for (name, field_ty) in &type_fields {
                    let value = lowered
                        .get(name)
                        .ok_or_else(|| format!("record literal is missing field {:?}", name))?;
                    let _ = ty_to_tir(field_ty)?;
                    out_fields.push(object(vec![
                        ("name", string(name)),
                        ("value", string(value)),
                    ]));
                }
                if out_fields.len() != lowered.len() {
                    return Err("record literal has fields outside the record type".to_string());
                }
                Ok(self.emit_instr(
                    "record_literal",
                    vec![("fields", Value::Array(out_fields))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::ArrayLit(elements) => {
                let element_ty = match &expr.ty {
                    Ty::Array(element, _) => (**element).clone(),
                    other => return Err(format!("array literal has non-array type {:?}", other)),
                };
                let mut values = Vec::new();
                for element in elements {
                    values.push(string(&self.lower_expr(element)?));
                }
                let size = i64::try_from(values.len())
                    .map_err(|_| "array literal is too long".to_string())?;
                Ok(self.emit_instr(
                    "array_literal",
                    vec![
                        ("elements", Value::Array(values)),
                        ("element_type", ty_to_tir(&element_ty)?),
                        ("size", Value::Int(size)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.lower_if(cond, then_branch, else_branch, &expr.ty),
            TypedExprKind::Match { scrutinee, arms } => self.lower_match(scrutinee, arms, &expr.ty),
            TypedExprKind::Atomic { inner } => {
                let value = self.lower_expr(inner)?;
                Ok(self.emit_instr(
                    "atomic",
                    vec![("value", string(&value))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Load { tier, place } => {
                let place_value = self.lower_place(place)?;
                Ok(self.emit_instr(
                    "load_atomic",
                    vec![
                        ("tier", string(tier.as_str())),
                        ("place", string(&place_value)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Store { tier, place, value } => {
                let place_value = self.lower_place(place)?;
                let value_id = self.lower_expr(value)?;
                Ok(self.emit_instr(
                    "store_atomic",
                    vec![
                        ("tier", string(tier.as_str())),
                        ("place", string(&place_value)),
                        ("value", string(&value_id)),
                    ],
                    Self::unit_type(),
                ))
            }
            TypedExprKind::Cas {
                tier,
                place,
                expected,
                desired,
            } => {
                let place_value = self.lower_place(place)?;
                let expected_id = self.lower_expr(expected)?;
                let desired_id = self.lower_expr(desired)?;
                Ok(self.emit_instr(
                    "cas",
                    vec![
                        ("tier", string(tier.as_str())),
                        ("place", string(&place_value)),
                        ("expected", string(&expected_id)),
                        ("desired", string(&desired_id)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Dispatch { name, args, .. } => {
                let mut arguments = Vec::new();
                for arg in args {
                    arguments.push(string(&self.lower_expr(arg)?));
                }
                Ok(self.emit_instr(
                    "dispatch",
                    vec![
                        ("callee", string(name)),
                        ("arguments", Value::Array(arguments)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Field { base, field, .. } => {
                let base_id = self.lower_expr(base)?;
                Ok(self.emit_instr(
                    "field",
                    vec![("base", string(&base_id)), ("field", string(field))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Call { args, target, .. } => match target {
                themis_typeck::TypedCallTarget::Fn {
                    symbol_id,
                    type_args,
                    ..
                } => {
                    let mut arguments = Vec::new();
                    for arg in args {
                        arguments.push(string(&self.lower_expr(arg)?));
                    }
                    let callee = if type_args.is_empty() {
                        self.fn_ids.get(symbol_id).cloned().ok_or_else(|| {
                            format!("call target symbol {:?} has no function", symbol_id)
                        })?
                    } else {
                        let mut rendered = Vec::new();
                        for ty in type_args {
                            rendered.push(render_tir_type(ty)?);
                        }
                        format!("{}[{}]", symbol_id, rendered.join(","))
                    };
                    Ok(self.emit_instr(
                        "call",
                        vec![
                            ("callee", string(&callee)),
                            ("arguments", Value::Array(arguments)),
                        ],
                        ty_to_tir(&expr.ty)?,
                    ))
                }
                themis_typeck::TypedCallTarget::Variant {
                    enum_name,
                    variant_name,
                    ..
                } => {
                    let mut payload = Vec::new();
                    for arg in args {
                        payload.push(string(&self.lower_expr(arg)?));
                    }
                    Ok(self.emit_instr(
                        "variant",
                        vec![
                            ("enum", string(enum_name)),
                            ("variant", string(variant_name)),
                            ("payload", Value::Array(payload)),
                        ],
                        ty_to_tir(&expr.ty)?,
                    ))
                }
                themis_typeck::TypedCallTarget::Indirect { .. } => Err(
                    "indirect call through a function value is not representable in TIR v0.0.2"
                        .to_string(),
                ),
            },
        }
    }

    fn lower_ident(
        &mut self,
        name: &str,
        target: &TypedIdentTarget,
        ty: &Ty,
    ) -> Result<String, String> {
        match target {
            TypedIdentTarget::Local { .. } => self
                .env_lookup(name)
                .ok_or_else(|| format!("local variable {:?} is not bound during lowering", name)),
            TypedIdentTarget::Const { symbol_id, .. } => Ok(self.emit_instr(
                "const_ref",
                vec![("symbol", string(symbol_id))],
                ty_to_tir(ty)?,
            )),
            TypedIdentTarget::Fn { symbol_id, .. } => Err(format!(
                "first-class reference to function {:?} ({}) is not representable in TIR v0.0.2",
                name, symbol_id
            )),
            TypedIdentTarget::Variant {
                enum_name,
                variant_name,
                ..
            } => Ok(self.emit_instr(
                "variant",
                vec![
                    ("enum", string(enum_name)),
                    ("variant", string(variant_name)),
                    ("payload", Value::Array(Vec::new())),
                ],
                ty_to_tir(ty)?,
            )),
            TypedIdentTarget::Unresolved => Err(format!(
                "unresolved identifier {:?} reached TIR lowering",
                name
            )),
        }
    }

    fn lower_if(
        &mut self,
        cond: &TypedExpr,
        then_branch: &TypedExpr,
        else_branch: &TypedExpr,
        result_ty: &Ty,
    ) -> Result<String, String> {
        let cond_id = self.lower_expr(cond)?;
        let region = self.current.0;
        let then_block = self.new_block(region);
        let else_block = self.new_block(region);
        let join_block = self.new_block(region);
        let then_id = self.block_id(region, then_block);
        let else_id = self.block_id(region, else_block);
        let join_id = self.block_id(region, join_block);
        let terminator = object(vec![
            ("kind", string("cond_br")),
            ("cond", string(&cond_id)),
            (
                "then",
                object(vec![
                    ("target", string(&then_id)),
                    ("args", Value::Array(Vec::new())),
                ]),
            ),
            (
                "else",
                object(vec![
                    ("target", string(&else_id)),
                    ("args", Value::Array(Vec::new())),
                ]),
            ),
        ]);
        self.set_terminator(terminator)?;

        self.current = (region, then_block);
        let then_value = self.lower_expr(then_branch)?;
        self.terminate_br(join_id.clone(), vec![then_value])?;

        self.current = (region, else_block);
        let else_value = self.lower_expr(else_branch)?;
        self.terminate_br(join_id, vec![else_value])?;

        let param_id = self.new_value();
        self.regions[region].blocks[join_block]
            .params
            .push(object(vec![
                ("id", string(&param_id)),
                ("type", ty_to_tir(result_ty)?),
            ]));
        self.current = (region, join_block);
        Ok(param_id)
    }

    fn switch_pattern_entry(&self, pattern: &TypedPattern, target: &str) -> Result<Value, String> {
        let edge_target = string(target);
        match &pattern.kind {
            TypedPatternKind::Wildcard => Ok(object(vec![
                ("pattern_kind", string("wildcard")),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
            TypedPatternKind::Ident { name, target, .. } => match target {
                TypedIdentTarget::Variant { variant_name, .. } => Ok(object(vec![
                    ("pattern_kind", string("variant")),
                    ("variant", string(variant_name)),
                    ("payload_count", Value::Int(0)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ])),
                _ => Ok(object(vec![
                    ("pattern_kind", string("ident")),
                    ("value", string(name)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ])),
            },
            TypedPatternKind::Int { text } => {
                let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
                let value: i64 = cleaned
                    .parse()
                    .map_err(|_| format!("integer pattern {:?} is out of i64 range", text))?;
                Ok(object(vec![
                    ("pattern_kind", string("int")),
                    ("value", Value::Int(value)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ]))
            }
            TypedPatternKind::String { text } => Ok(object(vec![
                ("pattern_kind", string("text")),
                ("value", string(&themis_parser::string_literal_value(text))),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
            TypedPatternKind::Bool(value) => Ok(object(vec![
                ("pattern_kind", string("bool")),
                ("value", Value::Bool(*value)),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
            TypedPatternKind::Variant {
                name,
                payload_types,
                ..
            } => Ok(object(vec![
                ("pattern_kind", string("variant")),
                ("variant", string(name)),
                ("payload_count", Value::Int(payload_types.len() as i64)),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
            TypedPatternKind::Record { .. } => Ok(object(vec![
                ("pattern_kind", string("wildcard")),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
        }
    }

    fn bind_pattern(&mut self, pattern: &TypedPattern, value_id: &str) -> Result<(), String> {
        match &pattern.kind {
            TypedPatternKind::Wildcard => Ok(()),
            TypedPatternKind::Ident { name, target, .. } => match target {
                TypedIdentTarget::Variant { .. } => Ok(()),
                TypedIdentTarget::Local { .. } => {
                    self.env_bind(name, value_id.to_string());
                    Ok(())
                }
                _ => Ok(()),
            },
            TypedPatternKind::Int { .. }
            | TypedPatternKind::String { .. }
            | TypedPatternKind::Bool(_) => Ok(()),
            TypedPatternKind::Variant {
                name,
                payload,
                payload_types,
                ..
            } => {
                for (index, subpattern) in payload.iter().enumerate() {
                    let payload_ty = payload_types.get(index).ok_or_else(|| {
                        format!(
                            "variant pattern {:?} payload index {} has no recorded type",
                            name, index
                        )
                    })?;
                    let payload_id = self.emit_instr(
                        "variant_payload",
                        vec![
                            ("scrutinee", string(value_id)),
                            ("variant", string(name)),
                            ("index", Value::Int(index as i64)),
                        ],
                        ty_to_tir(payload_ty)?,
                    );
                    self.bind_pattern(subpattern, &payload_id)?;
                }
                Ok(())
            }
            TypedPatternKind::Record { fields, .. } => {
                for field in fields {
                    let field_id = self.emit_instr(
                        "field",
                        vec![("base", string(value_id)), ("field", string(&field.name))],
                        ty_to_tir(&field.ty)?,
                    );
                    self.bind_pattern(&field.pattern, &field_id)?;
                }
                Ok(())
            }
        }
    }

    fn lower_match(
        &mut self,
        scrutinee: &TypedExpr,
        arms: &[TypedArm],
        result_ty: &Ty,
    ) -> Result<String, String> {
        let scrutinee_id = self.lower_expr(scrutinee)?;
        let region = self.current.0;
        let mut arm_blocks = Vec::new();
        for _ in arms {
            arm_blocks.push(self.new_block(region));
        }
        let join_block = self.new_block(region);
        let join_id = self.block_id(region, join_block);

        let mut entries = Vec::new();
        let mut catch_all = false;
        for (index, arm) in arms.iter().enumerate() {
            let block_id = self.block_id(region, arm_blocks[index]);
            entries.push(self.switch_pattern_entry(&arm.pattern, &block_id)?);
            match &arm.pattern.kind {
                TypedPatternKind::Wildcard | TypedPatternKind::Record { .. } => catch_all = true,
                TypedPatternKind::Ident { target, .. } => {
                    if !matches!(target, TypedIdentTarget::Variant { .. }) {
                        catch_all = true;
                    }
                }
                _ => {}
            }
        }
        let exhaustive = catch_all
            || matches!(scrutinee.ty, Ty::Enum { .. })
            || matches!(scrutinee.ty, Ty::Prim(Prim::Bool));
        if !exhaustive {
            return Err(
                "non-exhaustive match reached TIR lowering without a catch-all arm".to_string(),
            );
        }
        let terminator = object(vec![
            ("kind", string("switch")),
            ("scrutinee", string(&scrutinee_id)),
            ("arms", Value::Array(entries)),
        ]);
        self.set_terminator(terminator)?;

        for (index, arm) in arms.iter().enumerate() {
            self.current = (region, arm_blocks[index]);
            self.env.push(HashMap::new());
            self.bind_pattern(&arm.pattern, &scrutinee_id)?;
            let value = self.lower_expr(&arm.body)?;
            self.env.pop();
            self.terminate_br(join_id.clone(), vec![value])?;
        }

        let param_id = self.new_value();
        self.regions[region].blocks[join_block]
            .params
            .push(object(vec![
                ("id", string(&param_id)),
                ("type", ty_to_tir(result_ty)?),
            ]));
        self.current = (region, join_block);
        Ok(param_id)
    }

    fn finish(mut self, function_id: &str) -> Result<Value, String> {
        for region in &mut self.regions {
            for block in &mut region.blocks {
                if block.terminator.is_none() {
                    block.terminator = Some(object(vec![("kind", string("unreachable"))]));
                }
            }
        }
        let regions: Vec<Value> = self
            .regions
            .into_iter()
            .map(RegionBuild::to_value)
            .collect();
        let signature = signature_value(self.function)?;
        let generic_params = generic_params_value(&self.function.generic_params);
        let effects = effects_value(&self.function.effects);
        Ok(object(vec![
            ("id", string(function_id)),
            ("symbol_id", string(&self.function.symbol_id)),
            ("display_name", string(&self.function.name)),
            ("visibility", string(&self.function.visibility)),
            ("signature", signature),
            ("arguments", Value::Array(self.arguments)),
            ("entry_block", string("b0")),
            ("regions", Value::Array(regions)),
            ("coverage", coverage_value()),
            ("effects", effects),
            ("generic_params", generic_params),
        ]))
    }

    fn run(mut self, function_id: &str) -> Result<Value, String> {
        let body_region = self.new_region("function_body", None, None);
        let entry_block = self.new_block(body_region);
        self.current = (body_region, entry_block);
        for param in &self.function.params {
            let value_id = self.new_value();
            self.arguments.push(object(vec![
                ("id", string(&value_id)),
                ("type", ty_to_tir(&param.ty)?),
            ]));
            self.env_bind(&param.name, value_id);
        }
        for stmt in &self.function.body.stmts {
            self.lower_stmt(stmt)?;
        }
        self.finish(function_id)
    }
}

fn lower_function(
    function: &TypedFunction,
    function_id: &str,
    fn_ids: &HashMap<String, String>,
) -> Result<Value, String> {
    Lowerer::new(function, fn_ids).run(function_id)
}

fn normalize_float_text(text: &str) -> Result<String, String> {
    let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
    let mut parts = cleaned.splitn(2, '.');
    let int_part = parts.next().unwrap_or("");
    let frac_part = parts.next();
    if int_part.is_empty() || !int_part.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(format!(
            "float literal {:?} has an invalid integer part",
            text
        ));
    }
    let trimmed = int_part.trim_start_matches('0');
    let normalized_int = if trimmed.is_empty() { "0" } else { trimmed };
    match frac_part {
        Some(frac) => {
            if frac.is_empty() || !frac.chars().all(|ch| ch.is_ascii_digit()) {
                return Err(format!("float literal {:?} has an invalid fraction", text));
            }
            Ok(format!("{}.{}", normalized_int, frac))
        }
        None => Ok(normalized_int.to_string()),
    }
}

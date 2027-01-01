// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Per-document symbol analysis for completion and navigation.
//!
//! Two origins produce the same `DocumentAnalysis` shape:
//!
//! - **Compiler origin** (`Origin::Compiler`, `parsed == true`): the document
//!   parses cleanly. The symbol list is exactly `themis_parser::collect_symbols`
//!   (same ids, kinds, names, spans, parent links, order), extended with the
//!   declaration extent, a normalized signature, and declared type heads. When
//!   the document also type checks, `themis_typeck::check_module_typed` supplies
//!   inferred types for unannotated `let` bindings, typed pattern bindings and
//!   structural record fields.
//! - **Tolerant origin** (`Origin::Tolerant`, `parsed == false`): the parser
//!   failed (incomplete source, missing `end`, lexical diagnostics, ...). A
//!   token scanner in `tolerant.rs` recovers the declaration structure from the
//!   lexer stream so document symbols, completion, hover and navigation keep
//!   working. Tolerant symbols carry no compiler symbol id.
//!
//! Name resolution for definition/references is lexical over the recovered
//! symbols plus pattern bindings: nearest preceding local in the enclosing
//! function, pattern bindings scoped to their match arm, generic parameters of
//! the enclosing declaration, member access resolved through the declared type
//! head of the base, then a priority-ordered module-level lookup. It is not a
//! type-directed resolver; see `docs/design/lsp-symbols.md` for the rules and
//! limits.

use std::collections::BTreeMap;

use themis_lexer::{Span, TokenKind};
use themis_parser::{
    collect_symbols, Exportable, Expr, ExprKind, FnDecl, GenericParam, Item, Module, Pattern, Prim,
    Stmt, TraitSig, Type,
};
use themis_typeck::typed::{
    TypedExpr, TypedExprKind, TypedModule, TypedPattern, TypedPatternKind, TypedStmt, TypedStmtKind,
};
use themis_typeck::{type_text, Ty};

use crate::features::completion_kind;
use crate::position::{ByteRange, LineIndex};
use crate::tokens::{self, Tok};
use crate::tolerant;

pub type Target = TargetId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetId {
    Symbol(usize),
    Binding(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Compiler,
    Tolerant,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Compiler => "compiler",
            Origin::Tolerant => "tolerant",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SymbolEntry {
    /// Unqualified name.
    pub name: String,
    /// Compiler symbol kind string (`fn`, `record`, `local`, ...).
    pub kind: String,
    /// Normalized declaration/signature text shown by hover and completion.
    pub detail: String,
    /// Name-token byte range; also the `selectionRange` of a document symbol.
    pub name_range: ByteRange,
    /// Declaration byte range; also the `range` of a document symbol.
    pub full_range: ByteRange,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Compiler symbol id when the document parsed cleanly.
    pub symbol_id: Option<String>,
    /// Declared type head (`point`, `Int`, ...) used to resolve member access.
    pub type_name: Option<String>,
    /// Structural record fields from the typed model, when known.
    pub record_fields: Option<Vec<(String, String)>>,
}

#[derive(Debug, Clone)]
pub struct BindingEntry {
    pub name: String,
    pub name_range: ByteRange,
    /// Match-arm range in which the binding is visible.
    pub scope_range: ByteRange,
    pub detail: String,
    pub type_name: Option<String>,
    pub record_fields: Option<Vec<(String, String)>>,
}

#[derive(Debug, Clone)]
pub struct DocumentAnalysis {
    pub uri: String,
    pub file: String,
    pub text: String,
    pub lines: LineIndex,
    pub origin: Origin,
    pub parsed: bool,
    pub module_id: Option<String>,
    pub symbols: Vec<SymbolEntry>,
    pub roots: Vec<usize>,
    pub bindings: Vec<BindingEntry>,
    pub tokens: Vec<Tok>,
    pub(crate) decl_by_range: BTreeMap<ByteRange, usize>,
}

impl DocumentAnalysis {
    pub fn build(uri: &str, file: &str, text: &str, with_types: bool) -> Self {
        let tokens = tokens::collect_tokens(text, file);
        let lines = LineIndex::new(text);
        let parsed = themis_parser::parse_module(text.as_bytes(), file);
        if parsed.ok {
            if let Some(module) = parsed.module.as_ref() {
                let symbols = collect_symbols(module);
                let mut analysis = Self::from_ast(uri, file, text, lines, tokens, module, &symbols);
                if with_types {
                    if let Some(typed) = themis_typeck::check_module_typed(module).typed {
                        analysis.apply_typed(&typed);
                    }
                }
                analysis.finish();
                return analysis;
            }
        }
        let mut analysis = tolerant::build(uri, file, text, lines, tokens);
        analysis.finish();
        analysis
    }

    fn finish(&mut self) {
        for symbol in self.symbols.iter_mut() {
            symbol.children.clear();
        }
        let mut roots = Vec::new();
        for index in 0..self.symbols.len() {
            let parent = self.symbols[index].parent;
            match parent {
                Some(p) if p < self.symbols.len() && p != index => {
                    self.symbols[p].children.push(index);
                }
                _ => roots.push(index),
            }
        }
        self.roots = roots;
        self.decl_by_range = self
            .symbols
            .iter()
            .enumerate()
            .map(|(index, symbol)| (symbol.name_range, index))
            .collect();
        if self.module_id.is_none() {
            self.module_id = self.roots.first().and_then(|&root| {
                if self.symbols[root].kind == "module" {
                    self.symbols[root].symbol_id.clone()
                } else {
                    None
                }
            });
        }
    }

    fn from_ast(
        uri: &str,
        file: &str,
        text: &str,
        lines: LineIndex,
        tokens: Vec<Tok>,
        module: &Module,
        compiler_symbols: &[themis_parser::Symbol],
    ) -> Self {
        let mut symbols: Vec<SymbolEntry> = compiler_symbols
            .iter()
            .map(|symbol| SymbolEntry {
                name: symbol.name.clone(),
                kind: symbol.kind.as_str().to_string(),
                detail: String::new(),
                name_range: span_range(&symbol.span),
                full_range: span_range(&symbol.span),
                parent: None,
                children: Vec::new(),
                symbol_id: Some(symbol.id.clone()),
                type_name: None,
                record_fields: None,
            })
            .collect();
        let id_to_index: BTreeMap<String, usize> = compiler_symbols
            .iter()
            .enumerate()
            .map(|(index, symbol)| (symbol.id.clone(), index))
            .collect();
        for (index, symbol) in compiler_symbols.iter().enumerate() {
            symbols[index].parent = symbol
                .parent
                .as_ref()
                .and_then(|id| id_to_index.get(id).copied());
        }
        let index: BTreeMap<ByteRange, usize> = symbols
            .iter()
            .enumerate()
            .map(|(i, symbol)| (symbol.name_range, i))
            .collect();
        {
            let mut fill = AstFill {
                text,
                tokens: &tokens,
                index: &index,
                symbols: &mut symbols,
            };
            fill.fill_module(module);
        }
        // A bare identifier in a pattern (`red` in `match c { red -> 1 }`) is
        // syntactically a `Pattern::Ident`; the checker classifies it as a
        // unit variant when a variant of that name exists. Mirror that here so
        // unit variants are not mistaken for match-arm bindings.
        let variant_names: std::collections::BTreeSet<&str> = compiler_symbols
            .iter()
            .filter(|symbol| symbol.kind.as_str() == "variant")
            .map(|symbol| symbol.name.as_str())
            .collect();
        let bindings = collect_ast_bindings(module)
            .into_iter()
            .filter(|binding| !variant_names.contains(binding.name.as_str()))
            .map(|binding| BindingEntry {
                detail: format!("let {}", binding.name),
                name: binding.name,
                name_range: binding.name_range,
                scope_range: binding.scope,
                type_name: None,
                record_fields: None,
            })
            .collect();
        let module_id = compiler_symbols
            .first()
            .filter(|symbol| symbol.kind == themis_parser::SymbolKind::Module)
            .map(|symbol| symbol.id.clone());
        DocumentAnalysis {
            uri: uri.to_string(),
            file: file.to_string(),
            text: text.to_string(),
            lines,
            origin: Origin::Compiler,
            parsed: true,
            module_id,
            symbols,
            roots: Vec::new(),
            bindings,
            tokens,
            decl_by_range: index,
        }
    }

    /// Overlay inferred types from the public typed model onto the AST-derived
    /// entries: unannotated `let` bindings, typed pattern bindings, and the
    /// structural field lists of records.
    fn apply_typed(&mut self, typed: &TypedModule) {
        let id_to_index: BTreeMap<String, usize> = self
            .symbols
            .iter()
            .enumerate()
            .filter_map(|(index, symbol)| symbol.symbol_id.clone().map(|id| (id, index)))
            .collect();
        for function in &typed.functions {
            let Some(&fn_index) = id_to_index.get(&function.symbol_id) else {
                continue;
            };
            let children = self.symbols[fn_index].children.clone();
            let param_children: Vec<usize> = children
                .iter()
                .copied()
                .filter(|&child| self.symbols[child].kind == "param")
                .collect();
            for (position, param) in function.params.iter().enumerate() {
                if let Some(&param_index) = param_children.get(position) {
                    self.apply_ty_members(param_index, &param.ty);
                }
            }
            self.walk_typed_stmts(&function.body.stmts, fn_index);
        }
    }

    fn apply_ty_members(&mut self, index: usize, ty: &Ty) {
        match ty {
            Ty::Record(fields) => {
                self.symbols[index].record_fields = Some(
                    fields
                        .iter()
                        .map(|(name, field_ty)| (name.clone(), type_text(field_ty)))
                        .collect(),
                );
            }
            Ty::Enum { name, .. } if !name.starts_with("capability ") => {
                if self.symbols[index].type_name.is_none() {
                    self.symbols[index].type_name = Some(name.clone());
                }
            }
            _ => {}
        }
    }

    fn walk_typed_stmts(&mut self, stmts: &[TypedStmt], fn_index: usize) {
        for stmt in stmts {
            match &stmt.kind {
                TypedStmtKind::Let {
                    mutable,
                    name,
                    ty,
                    value,
                    ..
                } => {
                    let span = span_range(&stmt.span);
                    let children = self.symbols[fn_index].children.clone();
                    let chosen = children.into_iter().find(|&child| {
                        let symbol = &self.symbols[child];
                        symbol.kind == "local"
                            && &symbol.name == name
                            && symbol.name_range.0 >= span.0
                            && symbol.name_range.1 <= span.1
                    });
                    if let Some(local) = chosen {
                        let has_annotation = self.symbols[local].detail.contains(':');
                        if !has_annotation && *ty != Ty::Error {
                            let mutable_prefix = if *mutable { "mut " } else { "" };
                            self.symbols[local].detail =
                                format!("let {}{}: {}", mutable_prefix, name, type_text(ty));
                        }
                        self.apply_ty_members(local, ty);
                    }
                    self.walk_typed_expr(value, fn_index);
                }
                TypedStmtKind::Assign { value, .. } => self.walk_typed_expr(value, fn_index),
                TypedStmtKind::Ret { value } => self.walk_typed_expr(value, fn_index),
                TypedStmtKind::Scope { body, .. }
                | TypedStmtKind::Task { body, .. }
                | TypedStmtKind::Region { body, .. } => self.walk_typed_stmts(body, fn_index),
                TypedStmtKind::Expr { expr } => self.walk_typed_expr(expr, fn_index),
                _ => {}
            }
        }
    }

    fn walk_typed_expr(&mut self, expr: &TypedExpr, fn_index: usize) {
        match &expr.kind {
            TypedExprKind::Match { scrutinee, arms } => {
                self.walk_typed_expr(scrutinee, fn_index);
                for arm in arms {
                    let scope = span_range(&arm.span);
                    self.apply_typed_pattern(&arm.pattern, scope);
                    self.walk_typed_expr(&arm.body, fn_index);
                }
            }
            TypedExprKind::BinOp { lhs, rhs, .. } => {
                self.walk_typed_expr(lhs, fn_index);
                self.walk_typed_expr(rhs, fn_index);
            }
            TypedExprKind::Not { expr }
            | TypedExprKind::Move { expr }
            | TypedExprKind::Paren { inner: expr }
            | TypedExprKind::Atomic { inner: expr } => self.walk_typed_expr(expr, fn_index),
            TypedExprKind::Borrow { target, .. } => self.walk_typed_expr(target, fn_index),
            TypedExprKind::Tuple(items) | TypedExprKind::ArrayLit(items) => {
                for item in items {
                    self.walk_typed_expr(item, fn_index);
                }
            }
            TypedExprKind::RecordLit { fields } => {
                for field in fields {
                    self.walk_typed_expr(&field.value, fn_index);
                }
            }
            TypedExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_typed_expr(cond, fn_index);
                self.walk_typed_expr(then_branch, fn_index);
                self.walk_typed_expr(else_branch, fn_index);
            }
            TypedExprKind::Store { value, .. } => self.walk_typed_expr(value, fn_index),
            TypedExprKind::Cas {
                expected, desired, ..
            } => {
                self.walk_typed_expr(expected, fn_index);
                self.walk_typed_expr(desired, fn_index);
            }
            TypedExprKind::Dispatch { args, .. } => {
                for arg in args {
                    self.walk_typed_expr(arg, fn_index);
                }
            }
            TypedExprKind::Field { base, .. } => self.walk_typed_expr(base, fn_index),
            TypedExprKind::Call { callee, args, .. } => {
                self.walk_typed_expr(callee, fn_index);
                for arg in args {
                    self.walk_typed_expr(arg, fn_index);
                }
            }
            _ => {}
        }
    }

    fn apply_typed_pattern(&mut self, pattern: &TypedPattern, scope: ByteRange) {
        match &pattern.kind {
            TypedPatternKind::Ident { name, .. } => {
                let ty = &pattern.ty;
                let range = span_range(&pattern.span);
                if let Some(binding) = self
                    .bindings
                    .iter_mut()
                    .find(|binding| binding.name_range == range)
                {
                    if *ty != Ty::Error {
                        binding.detail = format!("let {}: {}", name, type_text(ty));
                    }
                    match ty {
                        Ty::Record(fields) => {
                            binding.record_fields = Some(
                                fields
                                    .iter()
                                    .map(|(n, t)| (n.clone(), type_text(t)))
                                    .collect(),
                            );
                        }
                        Ty::Enum { name, .. } if !name.starts_with("capability ") => {
                            binding.type_name = Some(name.clone());
                        }
                        _ => {}
                    }
                }
            }
            TypedPatternKind::Variant { payload, .. } => {
                for inner in payload {
                    self.apply_typed_pattern(inner, scope);
                }
            }
            TypedPatternKind::Record { fields, .. } => {
                for field in fields {
                    self.apply_typed_pattern(&field.pattern, scope);
                }
            }
            _ => {}
        }
    }

    // ----- queries -------------------------------------------------------

    /// Identifier-like token under (or ending at) the byte offset.
    pub fn token_index_at(&self, offset: usize) -> Option<usize> {
        let mut boundary = None;
        for (index, token) in self.tokens.iter().enumerate() {
            if !tokens::name_like(token) {
                continue;
            }
            if token.start <= offset && offset < token.end {
                return Some(index);
            }
            if offset == token.end && boundary.is_none() {
                boundary = Some(index);
            }
        }
        boundary
    }

    pub fn target_name_range(&self, target: Target) -> Option<ByteRange> {
        match target {
            Target::Symbol(index) => self.symbols.get(index).map(|symbol| symbol.name_range),
            Target::Binding(index) => self.bindings.get(index).map(|binding| binding.name_range),
        }
    }

    pub fn target_detail(&self, target: Target) -> Option<String> {
        match target {
            Target::Symbol(index) => self.symbols.get(index).map(|symbol| symbol.detail.clone()),
            Target::Binding(index) => self
                .bindings
                .get(index)
                .map(|binding| binding.detail.clone()),
        }
    }

    pub fn target_kind(&self, target: Target) -> &str {
        match target {
            Target::Symbol(index) => self
                .symbols
                .get(index)
                .map(|symbol| symbol.kind.as_str())
                .unwrap_or(""),
            Target::Binding(_) => "local",
        }
    }

    pub fn target_symbol_id(&self, target: Target) -> Option<&str> {
        match target {
            Target::Symbol(index) => self
                .symbols
                .get(index)
                .and_then(|symbol| symbol.symbol_id.as_deref()),
            Target::Binding(_) => None,
        }
    }

    fn target_fields(&self, target: Target) -> (Option<String>, Option<Vec<(String, String)>>) {
        match target {
            Target::Symbol(index) => {
                let symbol = &self.symbols[index];
                (symbol.type_name.clone(), symbol.record_fields.clone())
            }
            Target::Binding(index) => {
                let binding = &self.bindings[index];
                (binding.type_name.clone(), binding.record_fields.clone())
            }
        }
    }

    fn find_symbol_by_name(&self, kind: &str, name: &str) -> Option<usize> {
        self.symbols
            .iter()
            .position(|symbol| symbol.kind == kind && symbol.name == name)
    }

    fn parent_kind(&self, index: usize) -> Option<&str> {
        self.symbols
            .get(index)
            .and_then(|symbol| symbol.parent)
            .and_then(|parent| self.symbols.get(parent))
            .map(|symbol| symbol.kind.as_str())
    }

    fn is_module_level_fn(&self, index: usize) -> bool {
        if self.symbols[index].kind != "fn" {
            return false;
        }
        match self.parent_kind(index) {
            None | Some("module") => true,
            _ => false,
        }
    }

    /// Resolve the identifier token at `tok_index` to its declaration target.
    pub fn resolve_token(&self, tok_index: usize) -> Option<Target> {
        self.resolve_inner(tok_index, 0)
    }

    fn resolve_inner(&self, tok_index: usize, depth: usize) -> Option<Target> {
        if depth > 8 {
            return None;
        }
        let token = self.tokens.get(tok_index)?;
        if !tokens::name_like(token) {
            return None;
        }
        let range = (token.start, token.end);
        // 1. Declaration name.
        if let Some(&index) = self.decl_by_range.get(&range) {
            let symbol = &self.symbols[index];
            // The trait name in `impl TRAIT for T` is both the impl symbol's
            // name and a reference to the trait declaration. The capability
            // in `grant CAP at ...` likewise points at its capability.
            if symbol.kind == "impl" {
                if let Some(trait_index) = self.find_symbol_by_name("trait", &symbol.name) {
                    return Some(Target::Symbol(trait_index));
                }
                return Some(Target::Symbol(index));
            }
            if symbol.kind == "grant" {
                if let Some(capability) = self.find_symbol_by_name("capability", &symbol.name) {
                    return Some(Target::Symbol(capability));
                }
                return Some(Target::Symbol(index));
            }
            return Some(Target::Symbol(index));
        }
        // 2. Pattern binding declaration or use within its match arm.
        for (index, binding) in self.bindings.iter().enumerate() {
            if binding.name_range == range {
                return Some(Target::Binding(index));
            }
        }
        let mut binding_hit: Option<(usize, usize)> = None;
        for (index, binding) in self.bindings.iter().enumerate() {
            if binding.name == token.text
                && binding.scope_range.0 <= token.start
                && token.end <= binding.scope_range.1
            {
                let width = binding.scope_range.1 - binding.scope_range.0;
                if binding_hit.map_or(true, |(best, _)| width < best) {
                    binding_hit = Some((width, index));
                }
            }
        }
        if let Some((_, index)) = binding_hit {
            return Some(Target::Binding(index));
        }
        // 3. Member access after `.`.
        if tok_index >= 2
            && self.tokens[tok_index - 1].kind == TokenKind::Dot
            && tokens::name_like(&self.tokens[tok_index - 2])
        {
            if let Some(field) = self.resolve_field_chain(tok_index, depth) {
                return Some(Target::Symbol(field));
            }
        }
        // 4. Local, parameter or generic parameter of the enclosing function.
        if let Some(fn_index) = self.enclosing_fn(token.start) {
            let children = self.symbols[fn_index].children.clone();
            let mut best: Option<(usize, usize)> = None;
            for child in children {
                let symbol = &self.symbols[child];
                if symbol.name == token.text
                    && matches!(symbol.kind.as_str(), "local" | "param" | "generic_param")
                    && symbol.name_range.0 <= token.start
                {
                    if best.map_or(true, |(start, _)| symbol.name_range.0 > start) {
                        best = Some((symbol.name_range.0, child));
                    }
                }
            }
            if let Some((_, child)) = best {
                return Some(Target::Symbol(child));
            }
        }
        // 5. Generic parameters of the enclosing impl/trait/record/enum.
        if let Some(owner) =
            self.enclosing_of_kinds(token.start, &["impl", "trait", "record", "enum"])
        {
            let children = self.symbols[owner].children.clone();
            for child in children {
                let symbol = &self.symbols[child];
                if symbol.kind == "generic_param" && symbol.name == token.text {
                    return Some(Target::Symbol(child));
                }
            }
        }
        // 6. Module-level lookup.
        self.global_lookup(&token.text).map(Target::Symbol)
    }

    fn enclosing_fn(&self, offset: usize) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (index, symbol) in self.symbols.iter().enumerate() {
            if symbol.kind != "fn" {
                continue;
            }
            if symbol.full_range.0 <= offset && offset <= symbol.full_range.1 {
                let width = symbol.full_range.1 - symbol.full_range.0;
                if best.map_or(true, |(best_width, _)| width < best_width) {
                    best = Some((width, index));
                }
            }
        }
        best.map(|(_, index)| index)
    }

    fn enclosing_of_kinds(&self, offset: usize, kinds: &[&str]) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (index, symbol) in self.symbols.iter().enumerate() {
            if !kinds.contains(&symbol.kind.as_str()) {
                continue;
            }
            if symbol.full_range.0 <= offset && offset <= symbol.full_range.1 {
                let width = symbol.full_range.1 - symbol.full_range.0;
                if best.map_or(true, |(best_width, _)| width < best_width) {
                    best = Some((width, index));
                }
            }
        }
        best.map(|(_, index)| index)
    }

    fn global_lookup(&self, name: &str) -> Option<usize> {
        // Module-level functions first.
        for (index, symbol) in self.symbols.iter().enumerate() {
            if symbol.name == name && self.is_module_level_fn(index) {
                return Some(index);
            }
        }
        for kind in ["const", "variant", "capability", "record", "enum", "trait"] {
            for (index, symbol) in self.symbols.iter().enumerate() {
                if symbol.name == name && symbol.kind == kind {
                    return Some(index);
                }
            }
        }
        // Impl methods, then trait signatures.
        for parent in ["impl", "trait"] {
            for (index, symbol) in self.symbols.iter().enumerate() {
                if symbol.name == name
                    && symbol.kind == "fn"
                    && self.parent_kind(index) == Some(parent)
                {
                    return Some(index);
                }
            }
        }
        for (index, symbol) in self.symbols.iter().enumerate() {
            if symbol.name == name && symbol.kind == "module" {
                return Some(index);
            }
        }
        None
    }

    fn resolve_field_chain(&self, tok_index: usize, depth: usize) -> Option<usize> {
        let member_name = self.tokens[tok_index].text.clone();
        let mut chain = vec![tok_index - 2];
        let mut cursor = tok_index - 2;
        while cursor >= 2
            && self.tokens[cursor - 1].kind == TokenKind::Dot
            && tokens::name_like(&self.tokens[cursor - 2])
        {
            cursor -= 2;
            chain.push(cursor);
        }
        chain.reverse();
        let mut target = self.resolve_inner(chain[0], depth + 1)?;
        for &step in &chain[1..] {
            let field = self.field_on_target(target, &self.tokens[step].text)?;
            target = Target::Symbol(field);
        }
        self.field_on_target(target, &member_name)
    }

    fn field_on_target(&self, target: Target, name: &str) -> Option<usize> {
        let (type_name, record_fields) = self.target_fields(target);
        if let Some(type_name) = type_name.as_deref() {
            if let Some(record) = self.find_symbol_by_name("record", type_name) {
                for &child in &self.symbols[record].children {
                    let symbol = &self.symbols[child];
                    if symbol.kind == "field" && symbol.name == name {
                        return Some(child);
                    }
                }
            }
            if let Some(enum_index) = self.find_symbol_by_name("enum", type_name) {
                for &child in &self.symbols[enum_index].children {
                    let symbol = &self.symbols[child];
                    if symbol.kind == "variant" && symbol.name == name {
                        return Some(child);
                    }
                }
            }
        }
        if let Some(fields) = record_fields {
            for (record_index, symbol) in self.symbols.iter().enumerate() {
                if symbol.kind != "record" {
                    continue;
                }
                let names: Vec<&str> = symbol
                    .children
                    .iter()
                    .filter_map(|&child| {
                        let field = &self.symbols[child];
                        if field.kind == "field" {
                            Some(field.name.as_str())
                        } else {
                            None
                        }
                    })
                    .collect();
                if names.len() == fields.len()
                    && names
                        .iter()
                        .zip(fields.iter())
                        .all(|(left, (right, _))| *left == right.as_str())
                {
                    for &child in &self.symbols[record_index].children {
                        let field = &self.symbols[child];
                        if field.kind == "field" && field.name == name {
                            return Some(child);
                        }
                    }
                }
            }
        }
        // Unique field-name fallback across the document.
        let mut hit = None;
        let mut count = 0usize;
        for (index, symbol) in self.symbols.iter().enumerate() {
            if symbol.kind == "field" && symbol.name == name {
                count += 1;
                hit = Some(index);
            }
        }
        if count == 1 {
            hit
        } else {
            None
        }
    }

    /// Record fields (or enum variants) visible after `.` on a base target.
    pub fn declared_members(&self, target: Target) -> Vec<(String, String)> {
        let (type_name, record_fields) = self.target_fields(target);
        if let Some(fields) = record_fields {
            return fields
                .into_iter()
                .map(|(name, ty)| {
                    let detail = format!("{}: {}", name, ty);
                    (name, detail)
                })
                .collect();
        }
        if let Some(type_name) = type_name.as_deref() {
            if let Some(record) = self.find_symbol_by_name("record", type_name) {
                return self.symbols[record]
                    .children
                    .iter()
                    .filter_map(|&child| {
                        let field = &self.symbols[child];
                        if field.kind == "field" {
                            Some((field.name.clone(), field.detail.clone()))
                        } else {
                            None
                        }
                    })
                    .collect();
            }
        }
        Vec::new()
    }

    /// Resolve the base expression before a `.` (a possibly dotted chain of
    /// identifiers) for member completion.
    pub fn member_base_target(&self, base_end: usize) -> Option<Target> {
        if base_end == 0 {
            return None;
        }
        let bytes = self.text.as_bytes();
        let mut end = base_end.min(self.text.len());
        while end > 0 && bytes[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        let mut start = end;
        while start > 0 && is_ident_byte(bytes[start - 1]) {
            start -= 1;
        }
        if start == end {
            return None;
        }
        let base_index = self
            .tokens
            .iter()
            .position(|token| token.start == start && token.end == end)?;
        let mut chain = vec![base_index];
        let mut cursor = base_index;
        while cursor >= 2
            && self.tokens[cursor - 1].kind == TokenKind::Dot
            && tokens::name_like(&self.tokens[cursor - 2])
        {
            cursor -= 2;
            chain.push(cursor);
        }
        chain.reverse();
        let mut target = self.resolve_token(chain[0])?;
        for &step in &chain[1..] {
            let field = self.field_on_target(target, &self.tokens[step].text)?;
            target = Target::Symbol(field);
        }
        Some(target)
    }

    /// All name-token ranges that resolve to `target`, in source order.
    pub fn occurrences(&self, target: Target, include_declaration: bool) -> Vec<ByteRange> {
        let declaration = self.target_name_range(target);
        let mut out = Vec::new();
        for (index, token) in self.tokens.iter().enumerate() {
            if !tokens::name_like(token) {
                continue;
            }
            if self.resolve_token(index) != Some(target) {
                continue;
            }
            let is_declaration = declaration == Some((token.start, token.end));
            if is_declaration && !include_declaration {
                continue;
            }
            out.push((token.start, token.end));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Resolve the token at a byte offset, returning the token index as well.
    pub fn resolve_at(&self, offset: usize) -> Option<(usize, Target)> {
        let token_index = self.token_index_at(offset)?;
        let target = self.resolve_token(token_index)?;
        Some((token_index, target))
    }

    /// Completion candidates in priority order: 0 = locals, parameters,
    /// generic parameters and in-scope pattern bindings, 1 = module-level
    /// declarations and enum variants, 2 = builtin functions, 3 = keywords.
    /// Labels are unique; the lowest priority number wins.
    pub fn completion_candidates(&self, offset: usize) -> Vec<(u8, String, i64, String)> {
        let mut out: Vec<(u8, String, i64, String)> = Vec::new();
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut add = |priority: u8, label: String, kind: i64, detail: String| {
            if seen.insert(label.clone()) {
                out.push((priority, label, kind, detail));
            }
        };
        if let Some(fn_index) = self.enclosing_fn(offset) {
            for &child in &self.symbols[fn_index].children {
                let symbol = &self.symbols[child];
                if matches!(symbol.kind.as_str(), "param" | "generic_param" | "local") {
                    if symbol.kind == "local" && symbol.name_range.0 > offset {
                        continue;
                    }
                    add(
                        0,
                        symbol.name.clone(),
                        completion_kind(&symbol.kind),
                        symbol.detail.clone(),
                    );
                }
            }
        }
        for binding in &self.bindings {
            if binding.scope_range.0 <= offset && offset <= binding.scope_range.1 {
                add(0, binding.name.clone(), 6, binding.detail.clone());
            }
        }
        for (index, symbol) in self.symbols.iter().enumerate() {
            let include = match symbol.kind.as_str() {
                "fn" => self.is_module_level_fn(index),
                "record" | "enum" | "trait" | "capability" | "const" | "variant" | "module" => true,
                _ => false,
            };
            if include {
                add(
                    1,
                    symbol.name.clone(),
                    completion_kind(&symbol.kind),
                    symbol.detail.clone(),
                );
            }
        }
        for (name, signature) in tokens::BUILTINS {
            add(2, name.to_string(), 3, signature.to_string());
        }
        for keyword in tokens::KEYWORDS {
            add(3, keyword.to_string(), 14, "keyword".to_string());
        }
        out
    }
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn span_range(span: &Span) -> ByteRange {
    (span.start_byte as usize, span.end_byte as usize)
}

fn type_head(ty: &Type) -> Option<String> {
    match ty {
        Type::Prim { kind, .. } => Some(prim_name(kind).to_string()),
        Type::Named { name, .. } => Some(name.name.clone()),
        Type::Borrow { target, .. } => type_head(target),
        Type::Linear { inner, .. } | Type::Atomic { inner, .. } => type_head(inner),
        Type::Array { elem, .. } | Type::Slice { elem, .. } => type_head(elem),
        _ => None,
    }
}

fn prim_name(kind: &Prim) -> &'static str {
    match kind {
        Prim::Int => "Int",
        Prim::Float => "Float",
        Prim::Bool => "Bool",
        Prim::Text => "Text",
        Prim::Bytes => "Bytes",
        Prim::Unit => "Unit",
        Prim::Allocator => "Allocator",
    }
}

fn first_eq(tokens: &[Tok], start: usize, end: usize) -> Option<usize> {
    tokens
        .iter()
        .find(|token| token.kind == TokenKind::Eq && token.start >= start && token.end <= end)
        .map(|token| token.start)
}

fn first_do(tokens: &[Tok], start: usize, end: usize) -> Option<usize> {
    tokens
        .iter()
        .find(|token| token.is_keyword("do") && token.start >= start && token.end <= end)
        .map(|token| token.start)
}

fn header_detail(text: &str, tokens: &[Tok], start: usize, end: usize) -> String {
    match first_do(tokens, start, end) {
        Some(do_start) => tokens::normalized(text, start, do_start),
        None => tokens::normalized(text, start, end),
    }
}

struct AstFill<'a> {
    text: &'a str,
    tokens: &'a [Tok],
    index: &'a BTreeMap<ByteRange, usize>,
    symbols: &'a mut Vec<SymbolEntry>,
}

impl<'a> AstFill<'a> {
    fn set(
        &mut self,
        name_span: &Span,
        full: ByteRange,
        detail: String,
        type_name: Option<String>,
    ) {
        let range = span_range(name_span);
        if let Some(&index) = self.index.get(&range) {
            let symbol = &mut self.symbols[index];
            symbol.full_range = full;
            if !detail.is_empty() {
                symbol.detail = detail;
            }
            if type_name.is_some() {
                symbol.type_name = type_name;
            }
        }
    }

    fn set_generic(&mut self, param: &GenericParam) {
        let full = span_range(&param.span);
        self.set(
            &param.name.span,
            full,
            tokens::normalized(self.text, full.0, full.1),
            None,
        );
    }

    fn fill_module(&mut self, module: &Module) {
        let full = span_range(&module.span);
        self.set(
            &module.name.span,
            full,
            header_detail(self.text, self.tokens, full.0, full.1),
            None,
        );
        self.walk_items(&module.items);
    }

    #[allow(unreachable_patterns)]
    fn walk_items(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::Fn(function) => self.walk_fn(function),
                Item::Record(record) => {
                    let full = span_range(&record.span);
                    self.set(
                        &record.name.span,
                        full,
                        tokens::normalized(self.text, full.0, full.1),
                        None,
                    );
                    for param in &record.generic_params {
                        self.set_generic(param);
                    }
                    for field in &record.fields {
                        let field_full = span_range(&field.span);
                        self.set(
                            &field.name.span,
                            field_full,
                            tokens::normalized(self.text, field_full.0, field_full.1),
                            type_head(&field.ty),
                        );
                    }
                }
                Item::Enum(enumeration) => {
                    let full = span_range(&enumeration.span);
                    self.set(
                        &enumeration.name.span,
                        full,
                        tokens::normalized(self.text, full.0, full.1),
                        None,
                    );
                    for param in &enumeration.generic_params {
                        self.set_generic(param);
                    }
                    for variant in &enumeration.variants {
                        let variant_full = span_range(&variant.span);
                        self.set(
                            &variant.name.span,
                            variant_full,
                            tokens::normalized(self.text, variant_full.0, variant_full.1),
                            None,
                        );
                    }
                }
                Item::Trait(declaration) => {
                    let full = span_range(&declaration.span);
                    self.set(
                        &declaration.name.span,
                        full,
                        header_detail(self.text, self.tokens, full.0, full.1),
                        None,
                    );
                    for param in &declaration.generic_params {
                        self.set_generic(param);
                    }
                    for signature in &declaration.sigs {
                        self.walk_sig(signature);
                    }
                }
                Item::Impl(declaration) => {
                    let full = span_range(&declaration.span);
                    self.set(
                        &declaration.trait_name.span,
                        full,
                        header_detail(self.text, self.tokens, full.0, full.1),
                        None,
                    );
                    for param in &declaration.generic_params {
                        self.set_generic(param);
                    }
                    for method in &declaration.items {
                        self.walk_fn(method);
                    }
                }
                Item::Capability(declaration) => {
                    let full = span_range(&declaration.span);
                    self.set(
                        &declaration.name.span,
                        full,
                        tokens::normalized(self.text, full.0, full.1),
                        None,
                    );
                }
                Item::Grant(declaration) => {
                    let full = span_range(&declaration.span);
                    self.set(
                        &declaration.capability.span,
                        full,
                        tokens::normalized(self.text, full.0, full.1),
                        None,
                    );
                }
                Item::Const(declaration) => {
                    let full = span_range(&declaration.span);
                    let end = first_eq(self.tokens, full.0, full.1).unwrap_or(full.1);
                    self.set(
                        &declaration.name.span,
                        full,
                        tokens::normalized(self.text, full.0, end),
                        type_head(&declaration.ty),
                    );
                }
                Item::Export(export) => match &export.declaration {
                    Exportable::Fn(function) => self.walk_fn(function),
                    Exportable::Capability(declaration) => {
                        let full = span_range(&declaration.span);
                        self.set(
                            &declaration.name.span,
                            full,
                            tokens::normalized(self.text, full.0, full.1),
                            None,
                        );
                    }
                    Exportable::Const(declaration) => {
                        let full = span_range(&declaration.span);
                        let end = first_eq(self.tokens, full.0, full.1).unwrap_or(full.1);
                        self.set(
                            &declaration.name.span,
                            full,
                            tokens::normalized(self.text, full.0, end),
                            type_head(&declaration.ty),
                        );
                    }
                    _ => {}
                },
                Item::LowLevel { items, .. } => self.walk_items(items),
                _ => {}
            }
        }
    }

    fn walk_fn(&mut self, function: &FnDecl) {
        let full = span_range(&function.span);
        self.set(
            &function.name.span,
            full,
            header_detail(self.text, self.tokens, full.0, full.1),
            None,
        );
        for param in &function.generic_params {
            self.set_generic(param);
        }
        for param in &function.params {
            let param_full = span_range(&param.span);
            self.set(
                &param.name.span,
                param_full,
                tokens::normalized(self.text, param_full.0, param_full.1),
                type_head(&param.ty),
            );
        }
        self.walk_stmts(&function.body);
    }

    fn walk_sig(&mut self, signature: &TraitSig) {
        let full = span_range(&signature.span);
        self.set(
            &signature.name.span,
            full,
            tokens::normalized(self.text, full.0, full.1),
            None,
        );
        for param in &signature.generic_params {
            self.set_generic(param);
        }
        for param in &signature.params {
            let param_full = span_range(&param.span);
            self.set(
                &param.name.span,
                param_full,
                tokens::normalized(self.text, param_full.0, param_full.1),
                type_head(&param.ty),
            );
        }
    }

    fn walk_stmts(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            match stmt {
                Stmt::Let { name, ty, span, .. } => {
                    let full = span_range(span);
                    let end = first_eq(self.tokens, full.0, full.1).unwrap_or(full.1);
                    self.set(
                        &name.span,
                        full,
                        tokens::normalized(self.text, full.0, end),
                        ty.as_ref().and_then(type_head),
                    );
                }
                Stmt::Scope { body, .. } | Stmt::Task { body, .. } | Stmt::Region { body, .. } => {
                    self.walk_stmts(body);
                }
                _ => {}
            }
        }
    }
}

struct AstBinding {
    name: String,
    name_range: ByteRange,
    scope: ByteRange,
}

fn collect_ast_bindings(module: &Module) -> Vec<AstBinding> {
    let mut out = Vec::new();
    walk_binding_items(&module.items, &mut out);
    out
}

fn walk_binding_items(items: &[Item], out: &mut Vec<AstBinding>) {
    for item in items {
        match item {
            Item::Fn(function) => walk_binding_stmts(&function.body, out),
            Item::Impl(declaration) => {
                for method in &declaration.items {
                    walk_binding_stmts(&method.body, out);
                }
            }
            Item::Export(export) => {
                if let Exportable::Fn(function) = &export.declaration {
                    walk_binding_stmts(&function.body, out);
                }
            }
            Item::LowLevel { items, .. } => walk_binding_items(items, out),
            _ => {}
        }
    }
}

fn walk_binding_stmts(stmts: &[Stmt], out: &mut Vec<AstBinding>) {
    for stmt in stmts {
        match stmt {
            Stmt::Let { value, .. } => walk_binding_expr(value, out),
            Stmt::Assign { value, .. } => walk_binding_expr(value, out),
            Stmt::Ret { value, .. } => walk_binding_expr(value, out),
            Stmt::Scope { body, .. } | Stmt::Task { body, .. } | Stmt::Region { body, .. } => {
                walk_binding_stmts(body, out);
            }
            Stmt::Expr { expr, .. } => walk_binding_expr(expr, out),
            _ => {}
        }
    }
}

fn walk_binding_expr(expr: &Expr, out: &mut Vec<AstBinding>) {
    match &expr.kind {
        ExprKind::Match { scrutinee, arms } => {
            walk_binding_expr(scrutinee, out);
            for arm in arms {
                collect_pattern_bindings(&arm.pattern, span_range(&arm.span), out);
                walk_binding_expr(&arm.body, out);
            }
        }
        ExprKind::BinOp { lhs, rhs, .. } => {
            walk_binding_expr(lhs, out);
            walk_binding_expr(rhs, out);
        }
        ExprKind::Not { expr }
        | ExprKind::Move { expr }
        | ExprKind::Paren { inner: expr }
        | ExprKind::Atomic { inner: expr } => walk_binding_expr(expr, out),
        ExprKind::Borrow { target, .. } => walk_binding_expr(target, out),
        ExprKind::Tuple(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                walk_binding_expr(item, out);
            }
        }
        ExprKind::RecordLit(fields) => {
            for field in fields {
                walk_binding_expr(&field.value, out);
            }
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_binding_expr(cond, out);
            walk_binding_expr(then_branch, out);
            walk_binding_expr(else_branch, out);
        }
        ExprKind::Dispatch { args, .. } => {
            for arg in args {
                walk_binding_expr(arg, out);
            }
        }
        ExprKind::Field { base, .. } => walk_binding_expr(base, out),
        ExprKind::Call { callee, args } => {
            walk_binding_expr(callee, out);
            for arg in args {
                walk_binding_expr(arg, out);
            }
        }
        ExprKind::Store { value, .. } => walk_binding_expr(value, out),
        ExprKind::Cas {
            expected, desired, ..
        } => {
            walk_binding_expr(expected, out);
            walk_binding_expr(desired, out);
        }
        _ => {}
    }
}

fn collect_pattern_bindings(pattern: &Pattern, scope: ByteRange, out: &mut Vec<AstBinding>) {
    match pattern {
        Pattern::Ident { name } => out.push(AstBinding {
            name: name.name.clone(),
            name_range: span_range(&name.span),
            scope,
        }),
        Pattern::Variant { payload, .. } => {
            for inner in payload {
                collect_pattern_bindings(inner, scope, out);
            }
        }
        Pattern::Record { fields, .. } => {
            for field in fields {
                collect_pattern_bindings(&field.pattern, scope, out);
            }
        }
        _ => {}
    }
}

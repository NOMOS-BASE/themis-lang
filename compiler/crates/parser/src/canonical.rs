// SPDX-License-Identifier: Apache-2.0

//! Canonical printer for the C2 `kw-record-delimited` parse tree
//! (`spec/grammar/canonical-format.md` v0.0.23 sections 2, 3 and 5).
//!
//! The printer is a total function from `Module` to canonical text: two-space
//! indentation, one space between tokens except the documented glue rules
//! (no space after `(`, `[`, `<`; no space before `)`, `]`, `>`, `,`, `.`,
//! `:`; no space around `.`; `(` attaches to a non-keyword name, as in `f(x)`
//! and `a.b(x)`, but `fn NAME (` and `fn (T) -> T` keep one space), record
//! literal `{ f: e }` / empty `{ }`, every block header ends in `do`, `end`
//! alone on its own line at the block indent, one LF after every line and
//! exactly one LF at end of file.
//!
//! Goldens are the byte-level oracle: `golden_canonical_text.C2` of the 96
//! full and 12 pilot tasks equals what this printer emits. The published C2
//! goldens differ from two prose lines of canonical-format.md, and the goldens
//! win because section 1 makes the accepted text the oracle and the card
//! requires exact golden equality:
//!
//! - No blank line is emitted between top-level items (spec section 2 line 44
//!   asks for one); every golden has zero blank lines.
//! - Generic arguments keep one space before `<` and generic parameters keep
//!   one space before `[` (`packet <t>`, `fn f [t] (`), matching the token glue
//!   rule ("no space after `<`/`[`", not "no space before"); spec section 2
//!   line 38 says `Map<Text, Int>`.
//!
//! Deliberate ponytail omissions (documented, not accidental):
//! - Literals keep their raw token spelling (INT/FLOAT underscores, STRING
//!   `u{HEX}` text). String re-encoding per section 3 is NOT done because the
//!   card requires lexer token identity across the round trip and every golden
//!   literal is already in canonical spelling; the printer cannot distinguish a
//!   literal `.` from `u{2E}` without decoding, and decoding would break the
//!   token-identity property the same card asks for.
//! - Comments are not preserved (the parser discards them and the canonical
//!   text has no comment construct).
//! - Identifier spelling is never changed (canonical-format.md section 3: the
//!   printer preserves token spelling and never renames).

use crate::ast::*;

/// The formatter spacer: `tokens` are kept as strings so the glue rule can
/// look at the last two tokens exactly as the reference canonical formatter
/// does.
struct Line {
    tokens: Vec<String>,
}

impl Line {
    fn new() -> Line {
        Line { tokens: Vec::new() }
    }

    fn tok(&mut self, text: &str) -> &mut Line {
        self.tokens.push(text.to_string());
        self
    }

    fn ident(&mut self, ident: &Ident) -> &mut Line {
        self.tok(&ident.name)
    }

    fn render(&self) -> String {
        let mut out = String::new();
        for (index, tok) in self.tokens.iter().enumerate() {
            if index == 0 {
                out.push_str(tok);
                continue;
            }
            let prev = &self.tokens[index - 1];
            let prev2 = if index >= 2 {
                Some(self.tokens[index - 2].as_str())
            } else {
                None
            };
            if space_between(prev, tok, prev2) {
                out.push(' ');
            }
            out.push_str(tok);
        }
        out
    }
}

/// C2 reserved words from `themis-grammar-v1.ebnf` (the IDENT exclusion list).
fn is_keyword(token: &str) -> bool {
    matches!(
        token,
        "module"
            | "id"
            | "generation"
            | "aliasing"
            | "tree_borrows"
            | "low_level"
            | "end"
            | "export"
            | "version"
            | "fn"
            | "record"
            | "enum"
            | "trait"
            | "impl"
            | "for"
            | "capability"
            | "grant"
            | "at"
            | "boundary"
            | "requires"
            | "attenuate"
            | "audit"
            | "read"
            | "write"
            | "call"
            | "ffi"
            | "const"
            | "budget"
            | "region"
            | "arena"
            | "alloc"
            | "allocator"
            | "let"
            | "mut"
            | "if"
            | "then"
            | "else"
            | "match"
            | "ret"
            | "scope"
            | "task"
            | "join"
            | "cancel"
            | "checkpoint"
            | "timeout"
            | "milliseconds"
            | "seconds"
            | "fail_fast"
            | "collect_all"
            | "move"
            | "borrow"
            | "static"
            | "linear"
            | "atomic"
            | "seq"
            | "relaxed"
            | "load"
            | "store"
            | "cas"
            | "dispatch"
            | "unload"
            | "propagate"
            | "convert_to"
            | "panic"
            | "invariant_violation"
            | "resource_exhaustion"
            | "explicit_abort"
            | "termination"
            | "abort"
            | "unwind"
            | "effects"
            | "none"
            | "memory_mutate"
            | "filesystem"
            | "network"
            | "process_control"
            | "clock"
            | "random"
            | "logging"
            | "device"
            | "environment"
            | "task_control"
            | "do"
            | "true"
            | "false"
            | "unit"
            | "not"
            | "and"
            | "or"
            | "add"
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
            | "array"
            | "slice"
            | "Int"
            | "Float"
            | "Bool"
            | "Text"
            | "Bytes"
            | "Unit"
            | "Allocator"
            | "Region"
            | "Result"
            | "Option"
            | "refine"
            | "where"
            | "secret"
            | "dependent"
            | "special"
            | "detached"
            | "handler"
            | "declassify"
            | "effect"
            | "with"
            | "perform"
            | "resume"
            | "return"
    )
}

fn is_word(token: &str) -> bool {
    let mut chars = token.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Whitespace between `prev` (with optional `prev2` before it) and `tok`.
/// This is the token glue rule of canonical-format.md section 2.
fn space_between(prev: &str, tok: &str, prev2: Option<&str>) -> bool {
    if prev == "(" || prev == "[" || prev == "<" {
        return false;
    }
    if matches!(tok, ")" | "]" | ">" | "," | "." | ":" | ";") {
        return false;
    }
    if prev == "." {
        return false;
    }
    // Post-V1 `resume(EXPR)` keeps the call-like spelling without a space
    // between the keyword and its mandatory operand parenthesis.
    if prev == "resume" && tok == "(" {
        return false;
    }
    if tok == "(" {
        // "fn NAME (" keeps one space; calls and generic applications stay
        // attached to a non-keyword name.
        let prev_is_name = is_word(prev) && !is_keyword(prev);
        if !prev_is_name {
            return true;
        }
        if let Some(p2) = prev2 {
            if p2 == "fn"
                || p2 == "borrow"
                || p2 == "seq"
                || p2 == "relaxed"
                || p2 == "convert_to"
                || p2 == "capability"
            {
                return true;
            }
        }
        return false;
    }
    if prev == "{" || tok == "}" {
        return true;
    }
    true
}

struct Printer {
    out: String,
}

impl Printer {
    fn emit(&mut self, depth: usize, line: &Line) {
        for _ in 0..depth {
            self.out.push_str("  ");
        }
        self.out.push_str(&line.render());
        self.out.push('\n');
    }

    fn module(&mut self, module: &Module) {
        let mut line = Line::new();
        line.tok("module")
            .ident(&module.name)
            .tok("id")
            .ident(&module.id)
            .tok("generation")
            .ident(&module.generation)
            .tok("aliasing")
            .tok("tree_borrows");
        if let Some(termination) = &module.termination {
            line.tok("termination").tok(termination.as_str());
        }
        line.tok("do");
        self.emit(0, &line);
        for import in &module.imports {
            let mut line = Line::new();
            line.tok("import").ident(&import.module_id).tok("as").ident(&import.alias);
            self.emit(1, &line);
        }
        for item in &module.items {
            self.item(1, item);
        }
        let mut line = Line::new();
        line.tok("end");
        self.emit(0, &line);
    }

    fn item(&mut self, depth: usize, item: &Item) {
        match item {
            Item::Fn(function) => self.fn_decl(depth, function),
            Item::Record(record) => self.record_decl(depth, record),
            Item::Enum(enumeration) => self.enum_decl(depth, enumeration),
            Item::Trait(trait_decl) => self.trait_decl(depth, trait_decl),
            Item::Impl(impl_decl) => self.impl_decl(depth, impl_decl),
            Item::LowLevel { items, .. } => {
                let mut line = Line::new();
                line.tok("low_level").tok("do");
                self.emit(depth, &line);
                for inner in items {
                    self.item(depth + 1, inner);
                }
                let mut line = Line::new();
                line.tok("end");
                self.emit(depth, &line);
            }
            Item::Capability(capability) => {
                let mut line = Line::new();
                self.capability_decl(&mut line, capability);
                self.emit(depth, &line);
            }
            Item::Grant(grant) => {
                let mut line = Line::new();
                line.tok("grant")
                    .ident(&grant.capability)
                    .tok("at")
                    .tok("boundary")
                    .ident(&grant.boundary);
                if grant.audit {
                    line.tok("audit");
                }
                self.emit(depth, &line);
            }
            Item::Const(konst) => self.const_decl(depth, konst),
            Item::Effect(effect) => self.effect_decl(depth, effect),
            Item::Export(export) => {
                let mut line = Line::new();
                line.tok("export").tok("version").ident(&export.version);
                match &export.declaration {
                    Exportable::Capability(capability) => {
                        self.capability_decl(&mut line, capability);
                    }
                    Exportable::Const(konst) => self.const_body(&mut line, konst),
                    Exportable::Fn(function) => {
                        self.fn_header(&mut line, function, true);
                        self.emit(depth, &line);
                        self.fn_rest(depth, function);
                        return;
                    }
                    Exportable::Record(record) => {
                        line.tok("record").ident(&record.name);
                        self.generic_params(&mut line, &record.generic_params);
                        self.lifetime_params(&mut line, &record.lifetime_params);
                        self.fields_block(&mut line, &record.fields);
                    }
                    Exportable::Enum(enumeration) => {
                        line.tok("enum").ident(&enumeration.name);
                        self.generic_params(&mut line, &enumeration.generic_params);
                        self.lifetime_params(&mut line, &enumeration.lifetime_params);
                        line.tok("{");
                        for (index, variant) in enumeration.variants.iter().enumerate() {
                            if index > 0 {
                                line.tok(",");
                            }
                            line.ident(&variant.name);
                            if !variant.payload.is_empty() {
                                line.tok("(");
                                for (position, ty) in variant.payload.iter().enumerate() {
                                    if position > 0 {
                                        line.tok(",");
                                    }
                                    self.ty(&mut line, ty);
                                }
                                line.tok(")");
                            }
                        }
                        line.tok("}");
                    }
                }
                self.emit(depth, &line);
            }
        }
    }

    fn capability_decl(&self, line: &mut Line, capability: &CapabilityDecl) {
        line.tok("capability").ident(&capability.name);
        if let Some(class) = &capability.class {
            line.tok(class.as_str());
        }
    }

    fn generic_params(&self, line: &mut Line, params: &[GenericParam]) {
        if params.is_empty() {
            return;
        }
        line.tok("[");
        for (index, param) in params.iter().enumerate() {
            if index > 0 {
                line.tok(",");
            }
            line.ident(&param.name);
            if let Some(bound) = &param.bound {
                line.tok(":").ident(bound);
            }
        }
        line.tok("]");
    }

    fn lifetime_params(&self, line: &mut Line, params: &[LifetimeParam]) {
        if params.is_empty() {
            return;
        }
        line.tok("[");
        for (index, param) in params.iter().enumerate() {
            if index > 0 {
                line.tok(",");
            }
            line.tok("region").ident(&param.name);
        }
        line.tok("]");
    }

    fn params(&self, line: &mut Line, params: &[Param]) {
        line.tok("(");
        for (index, param) in params.iter().enumerate() {
            if index > 0 {
                line.tok(",");
            }
            match &param.modifier {
                Some(ParamMod::Move) => line.tok("move"),
                Some(ParamMod::Allocator) => line.tok("allocator"),
                Some(ParamMod::Grant) => line.tok("grant"),
                Some(ParamMod::Region) => line.tok("region"),
                Some(ParamMod::Cancel) => line.tok("cancel"),
                None => line,
            };
            line.ident(&param.name).tok(":");
            self.ty(line, &param.ty);
            if !param.requires.is_empty() {
                line.tok("requires");
                for (index, right) in param.requires.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    line.tok(right.as_str());
                }
            }
        }
        line.tok(")");
    }

    fn effects(&self, line: &mut Line, effects: &Effects) {
        line.tok("effects");
        match effects {
            Effects::None { .. } => {
                line.tok("none");
            }
            Effects::Set { refs, .. } => {
                for (index, effect) in refs.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    line.ident(effect);
                }
            }
        }
    }

    /// Shared `fn NAME [gen] (params) -> Type effects ...` header. `with_do`
    /// is true for a function declaration and false for a trait signature.
    fn fn_header(&self, line: &mut Line, function: &FnDecl, with_do: bool) {
        if function.dependent {
            line.tok("dependent");
        }
        line.tok("fn").ident(&function.name);
        self.generic_params(line, &function.generic_params);
        self.lifetime_params(line, &function.lifetime_params);
        self.params(line, &function.params);
        line.tok("->");
        self.ty(line, &function.ret);
        self.effects(line, &function.effects);
        if with_do {
            line.tok("do");
        }
    }

    fn fn_decl(&mut self, depth: usize, function: &FnDecl) {
        let mut line = Line::new();
        self.fn_header(&mut line, function, true);
        self.emit(depth, &line);
        self.fn_rest(depth, function);
    }

    fn fn_rest(&mut self, depth: usize, function: &FnDecl) {
        for statement in &function.body {
            self.stmt(depth + 1, statement);
        }
        let mut line = Line::new();
        line.tok("end");
        self.emit(depth, &line);
    }

    fn record_decl(&mut self, depth: usize, record: &RecordDecl) {
        let mut line = Line::new();
        line.tok("record").ident(&record.name);
        self.generic_params(&mut line, &record.generic_params);
        self.lifetime_params(&mut line, &record.lifetime_params);
        self.fields_block(&mut line, &record.fields);
        self.emit(depth, &line);
    }

    fn fields_block(&self, line: &mut Line, fields: &[FieldDecl]) {
        line.tok("{");
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                line.tok(",");
            }
            line.ident(&field.name).tok(":");
            self.ty(line, &field.ty);
        }
        line.tok("}");
    }

    fn enum_decl(&mut self, depth: usize, enumeration: &EnumDecl) {
        let mut line = Line::new();
        line.tok("enum").ident(&enumeration.name);
        self.generic_params(&mut line, &enumeration.generic_params);
        self.lifetime_params(&mut line, &enumeration.lifetime_params);
        line.tok("{");
        for (index, variant) in enumeration.variants.iter().enumerate() {
            if index > 0 {
                line.tok(",");
            }
            line.ident(&variant.name);
            if !variant.payload.is_empty() {
                line.tok("(");
                for (position, ty) in variant.payload.iter().enumerate() {
                    if position > 0 {
                        line.tok(",");
                    }
                    self.ty(&mut line, ty);
                }
                line.tok(")");
            }
        }
        line.tok("}");
        self.emit(depth, &line);
    }

    fn trait_decl(&mut self, depth: usize, trait_decl: &TraitDecl) {
        let mut line = Line::new();
        line.tok("trait").ident(&trait_decl.name);
        self.generic_params(&mut line, &trait_decl.generic_params);
        self.lifetime_params(&mut line, &trait_decl.lifetime_params);
        line.tok("do");
        self.emit(depth, &line);
        for sig in &trait_decl.sigs {
            let mut line = Line::new();
            self.trait_sig(&mut line, sig);
            self.emit(depth + 1, &line);
        }
        let mut line = Line::new();
        line.tok("end");
        self.emit(depth, &line);
    }

    fn trait_sig(&self, line: &mut Line, sig: &TraitSig) {
        if sig.dependent {
            line.tok("dependent");
        }
        line.tok("fn").ident(&sig.name);
        self.generic_params(line, &sig.generic_params);
        self.lifetime_params(line, &sig.lifetime_params);
        self.params(line, &sig.params);
        line.tok("->");
        self.ty(line, &sig.ret);
        self.effects(line, &sig.effects);
    }

    fn effect_decl(&mut self, depth: usize, effect: &EffectDecl) {
        let mut line = Line::new();
        line.tok("effect").ident(&effect.name).tok("do");
        self.emit(depth, &line);
        for op in &effect.ops {
            let mut line = Line::new();
            self.trait_sig(&mut line, op);
            self.emit(depth + 1, &line);
        }
        let mut line = Line::new();
        line.tok("end");
        self.emit(depth, &line);
    }

    fn impl_decl(&mut self, depth: usize, impl_decl: &ImplDecl) {
        let mut line = Line::new();
        line.tok("impl");
        if impl_decl.special {
            line.tok("special");
        }
        self.generic_params(&mut line, &impl_decl.generic_params);
        self.lifetime_params(&mut line, &impl_decl.lifetime_params);
        line.ident(&impl_decl.trait_name).tok("for");
        self.ty(&mut line, &impl_decl.for_type);
        line.tok("do");
        self.emit(depth, &line);
        for function in &impl_decl.items {
            self.fn_decl(depth + 1, function);
        }
        let mut line = Line::new();
        line.tok("end");
        self.emit(depth, &line);
    }

    fn const_decl(&mut self, depth: usize, konst: &ConstDecl) {
        let mut line = Line::new();
        self.const_body(&mut line, konst);
        self.emit(depth, &line);
    }

    fn const_body(&self, line: &mut Line, konst: &ConstDecl) {
        line.tok("const").ident(&konst.name).tok(":");
        self.ty(line, &konst.ty);
        line.tok("=");
        self.expr(line, &konst.value);
        line.tok("budget").ident(&konst.budget);
    }

    fn ty(&self, line: &mut Line, ty: &Type) {
        match ty {
            Type::Prim { kind, .. } => {
                line.tok(match kind {
                    Prim::Int => "Int",
                    Prim::Float => "Float",
                    Prim::Bool => "Bool",
                    Prim::Text => "Text",
                    Prim::Bytes => "Bytes",
                    Prim::Unit => "Unit",
                    Prim::Allocator => "Allocator",
                });
            }
            Type::Named { name, args, .. } => {
                if name.name == "capability" && args.len() == 1 {
                    line.tok("capability");
                    self.ty(line, &args[0]);
                } else {
                    line.ident(name);
                    if !args.is_empty() {
                        line.tok("<");
                        for (index, arg) in args.iter().enumerate() {
                            if index > 0 {
                                line.tok(",");
                            }
                            self.ty(line, arg);
                        }
                        line.tok(">");
                    }
                }
            }
            Type::Tuple { elems, .. } => {
                line.tok("(");
                for (index, elem) in elems.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.ty(line, elem);
                }
                line.tok(")");
            }
            Type::Record { fields, .. } => {
                line.tok("record");
                self.fields_block(line, fields);
            }
            Type::Array { elem, size, .. } => {
                line.tok("array");
                self.ty(line, elem);
                line.ident(size);
            }
            Type::Slice { elem, .. } => {
                line.tok("slice");
                self.ty(line, elem);
            }
            Type::Linear { inner, .. } => {
                line.tok("linear");
                self.ty(line, inner);
            }
            Type::Atomic { inner, .. } => {
                line.tok("atomic");
                self.ty(line, inner);
            }
            Type::Borrow {
                region,
                mutable,
                target,
                ..
            } => {
                line.tok("borrow").ident(region);
                if *mutable {
                    line.tok("mut");
                }
                self.ty(line, target);
            }
            Type::Fn {
                params,
                ret,
                dependent,
                ..
            } => {
                if *dependent {
                    line.tok("dependent");
                }
                line.tok("fn").tok("(");
                for (index, param) in params.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.ty(line, param);
                }
                line.tok(")").tok("->");
                self.ty(line, ret);
            }
            Type::Secret { inner, .. } => {
                line.tok("secret");
                self.ty(line, inner);
            }
            Type::Refined {
                base, predicate, ..
            } => {
                line.tok("refine");
                self.ty(line, base);
                line.tok("where");
                self.expr(line, predicate);
            }
        }
    }

    fn stmt(&mut self, depth: usize, statement: &Stmt) {
        match statement {
            Stmt::Let {
                mutable,
                name,
                ty,
                value,
                ..
            } => {
                let mut line = Line::new();
                line.tok("let");
                if *mutable {
                    line.tok("mut");
                }
                line.ident(name);
                if let Some(ty) = ty {
                    line.tok(":");
                    self.ty(&mut line, ty);
                }
                line.tok("=");
                self.expr(&mut line, value);
                self.emit(depth, &line);
            }
            Stmt::Assign { target, value, .. } => {
                let mut line = Line::new();
                for (index, part) in target.parts.iter().enumerate() {
                    if index > 0 {
                        line.tok(".");
                    }
                    line.ident(part);
                }
                line.tok("=");
                self.expr(&mut line, value);
                self.emit(depth, &line);
            }
            Stmt::Ret { value, .. } => {
                let mut line = Line::new();
                line.tok("ret");
                self.expr(&mut line, value);
                self.emit(depth, &line);
            }
            Stmt::Scope {
                name,
                policy,
                timeout,
                cancel,
                body,
                ..
            } => {
                let mut line = Line::new();
                line.tok("scope").ident(name);
                if let Some(policy) = policy {
                    line.tok(policy.as_str());
                    if let Some(timeout) = timeout {
                        line.tok("timeout")
                            .ident(&timeout.value)
                            .tok(timeout.unit.as_str());
                    }
                    if let Some(cancel) = cancel {
                        line.tok("cancel").ident(cancel);
                    }
                }
                line.tok("do");
                self.emit(depth, &line);
                for statement in body {
                    self.stmt(depth + 1, statement);
                }
                if policy.is_some() {
                    let mut join = Line::new();
                    join.tok("join");
                    self.emit(depth + 1, &join);
                }
                let mut line = Line::new();
                line.tok("end");
                self.emit(depth, &line);
            }
            Stmt::Task { name, body, .. } => {
                let mut line = Line::new();
                line.tok("task").ident(name).tok("do");
                self.emit(depth, &line);
                for statement in body {
                    self.stmt(depth + 1, statement);
                }
                let mut line = Line::new();
                line.tok("end");
                self.emit(depth, &line);
            }
            Stmt::Region {
                name,
                alloc,
                arena,
                body,
                ..
            } => {
                let mut line = Line::new();
                line.tok(if *arena { "arena" } else { "region" })
                    .ident(name)
                    .tok("alloc")
                    .ident(alloc)
                    .tok("do");
                self.emit(depth, &line);
                for statement in body {
                    self.stmt(depth + 1, statement);
                }
                let mut line = Line::new();
                line.tok("end");
                self.emit(depth, &line);
            }
            Stmt::Checkpoint { token, .. } => {
                let mut line = Line::new();
                line.tok("checkpoint").ident(token);
                self.emit(depth, &line);
            }
            Stmt::Load { path, .. } => {
                let mut line = Line::new();
                line.tok("load").ident(path);
                self.emit(depth, &line);
            }
            Stmt::Unload { name, .. } => {
                let mut line = Line::new();
                line.tok("unload").ident(name);
                self.emit(depth, &line);
            }
            Stmt::Expr { expr, .. } => {
                let mut line = Line::new();
                self.expr(&mut line, expr);
                self.emit(depth, &line);
            }
            Stmt::DetachedTask { name, body, .. } => {
                let mut line = Line::new();
                line.tok("detached").tok("task").ident(name).tok("do");
                self.emit(depth, &line);
                for statement in body {
                    self.stmt(depth + 1, statement);
                }
                let mut line = Line::new();
                line.tok("end");
                self.emit(depth, &line);
            }
        }
    }

    fn place(&self, line: &mut Line, place: &Place) {
        for (index, part) in place.parts.iter().enumerate() {
            if index > 0 {
                line.tok(".");
            }
            line.ident(part);
        }
    }

    fn expr(&self, line: &mut Line, expr: &Expr) {
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Propagate { operand } => {
                    self.expr(line, operand);
                    line.tok("propagate");
                }
                ExprExt::Attenuate { capability, rights } => {
                    line.tok("attenuate").ident(capability).tok("{");
                    for (index, right) in rights.iter().enumerate() {
                        if index > 0 {
                            line.tok(",");
                        }
                        line.tok(right.as_str());
                    }
                    line.tok("}");
                }
                ExprExt::ConvertTo { target, operand } => {
                    line.tok("convert_to");
                    self.ty(line, target);
                    line.tok("(");
                    self.expr(line, operand);
                    line.tok(")");
                }
                ExprExt::Panic { class, operand } => {
                    line.tok("panic");
                    line.tok(class.as_str());
                    self.expr(line, operand);
                }
            }
            return;
        }
        match &expr.kind {
            ExprKind::Int { text } | ExprKind::Float { text } | ExprKind::String { text } => {
                line.tok(text);
            }
            ExprKind::Bool(value) => {
                line.tok(if *value { "true" } else { "false" });
            }
            ExprKind::Unit => {
                line.tok("unit");
            }
            ExprKind::Ident(ident) => {
                line.ident(ident);
            }
            ExprKind::BinOp { op, lhs, rhs } => {
                self.expr(line, lhs);
                line.tok(op.as_str());
                self.expr(line, rhs);
            }
            ExprKind::Not { expr } => {
                line.tok("not");
                self.expr(line, expr);
            }
            ExprKind::Move { expr } => {
                line.tok("move");
                self.expr(line, expr);
            }
            ExprKind::Borrow {
                region,
                mutable,
                target,
            } => {
                line.tok("borrow").ident(region);
                if *mutable {
                    line.tok("mut");
                }
                self.expr(line, target);
            }
            ExprKind::Paren { inner } => {
                line.tok("(");
                self.expr(line, inner);
                line.tok(")");
            }
            ExprKind::Tuple(elems) => {
                line.tok("(");
                for (index, elem) in elems.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.expr(line, elem);
                }
                line.tok(")");
            }
            ExprKind::RecordLit(fields) => {
                line.tok("{");
                for (index, field) in fields.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    line.ident(&field.name).tok(":");
                    self.expr(line, &field.value);
                }
                line.tok("}");
            }
            ExprKind::ArrayLit(elems) => {
                line.tok("array").tok("(");
                for (index, elem) in elems.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.expr(line, elem);
                }
                line.tok(")");
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                line.tok("if");
                self.expr(line, cond);
                line.tok("then");
                self.expr(line, then_branch);
                line.tok("else");
                self.expr(line, else_branch);
            }
            ExprKind::Match { scrutinee, arms } => {
                line.tok("match");
                self.expr(line, scrutinee);
                line.tok("{");
                for (index, arm) in arms.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.pattern(line, &arm.pattern);
                    line.tok("->");
                    self.expr(line, &arm.body);
                }
                line.tok("}");
            }
            ExprKind::Atomic { inner } => {
                line.tok("atomic").tok("(");
                self.expr(line, inner);
                line.tok(")");
            }
            ExprKind::Alloc { allocator, ty } => {
                line.tok("alloc").ident(allocator);
                self.ty(line, ty);
            }
            ExprKind::Load {
                tier,
                place,
                atomic_prefix,
                ..
            } => {
                if *atomic_prefix {
                    line.tok("atomic").tok(tier.as_str()).tok("load");
                } else {
                    line.tok("load").tok(tier.as_str());
                }
                self.place(line, place);
            }
            ExprKind::Store {
                tier,
                place,
                value,
                atomic_prefix,
                ..
            } => {
                if *atomic_prefix {
                    line.tok("atomic").tok(tier.as_str()).tok("store");
                    self.place(line, place);
                    line.tok("=");
                    self.expr(line, value);
                } else {
                    line.tok("store").tok(tier.as_str());
                    self.place(line, place);
                    self.expr(line, value);
                }
            }
            ExprKind::Cas {
                tier,
                place,
                expected,
                desired,
                atomic_prefix,
                ..
            } => {
                if *atomic_prefix {
                    line.tok("atomic").tok(tier.as_str()).tok("cas");
                } else {
                    line.tok("cas").tok(tier.as_str());
                }
                self.place(line, place);
                self.expr(line, expected);
                self.expr(line, desired);
            }
            ExprKind::Dispatch { name, args } => {
                line.tok("dispatch").ident(name).tok("(");
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.expr(line, arg);
                }
                line.tok(")");
            }
            ExprKind::Field { base, field } => {
                self.expr(line, base);
                line.tok(".").ident(field);
            }
            ExprKind::Call { callee, args } => {
                self.expr(line, callee);
                line.tok("(");
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.expr(line, arg);
                }
                line.tok(")");
            }
            ExprKind::Declassify { expr } => {
                line.tok("declassify");
                self.expr(line, expr);
            }
            ExprKind::Handler { body, clauses } => {
                line.tok("handler");
                self.expr(line, body);
                line.tok("with").tok("{");
                for (index, clause) in clauses.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.handler_clause(line, clause);
                }
                line.tok("}");
            }
            ExprKind::Perform { effect, op, args } => {
                line.tok("perform");
                if let Some(effect) = effect {
                    line.ident(effect).tok(".");
                }
                line.ident(op).tok("(");
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    self.expr(line, arg);
                }
                line.tok(")");
            }
            ExprKind::Resume { value } => {
                line.tok("resume").tok("(");
                self.expr(line, value);
                line.tok(")");
            }
        }
    }

    fn handler_clause(&self, line: &mut Line, clause: &HandlerClause) {
        match clause {
            HandlerClause::Return { binding, body, .. } => {
                line.tok("return").ident(binding).tok("->");
                self.expr(line, body);
            }
            HandlerClause::Op {
                op, params, body, ..
            } => {
                line.ident(op).tok("(");
                for (index, param) in params.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    line.ident(param);
                }
                line.tok(")").tok("->");
                self.expr(line, body);
            }
        }
    }

    fn pattern(&self, line: &mut Line, pattern: &Pattern) {
        match pattern {
            Pattern::Wildcard { .. } => {
                line.tok("_");
            }
            Pattern::Ident { name } => {
                line.ident(name);
            }
            Pattern::Int { text, .. } | Pattern::String { text, .. } => {
                line.tok(text);
            }
            Pattern::Bool { value, .. } => {
                line.tok(if *value { "true" } else { "false" });
            }
            Pattern::Variant { name, payload, .. } => {
                line.ident(name);
                if !payload.is_empty() {
                    line.tok("(");
                    for (index, item) in payload.iter().enumerate() {
                        if index > 0 {
                            line.tok(",");
                        }
                        self.pattern(line, item);
                    }
                    line.tok(")");
                } else {
                    // A `Variant` node with an empty payload came from `Name()`
                    // in the parse tree (plain `Name` is `Pattern::Ident`).
                    line.tok("(").tok(")");
                }
            }
            Pattern::Record { name, fields, .. } => {
                line.ident(name).tok("{");
                for (index, field) in fields.iter().enumerate() {
                    if index > 0 {
                        line.tok(",");
                    }
                    line.ident(&field.name).tok(":");
                    self.pattern(line, &field.pattern);
                }
                line.tok("}");
            }
        }
    }
}

/// Print one module to canonical C2 text. The result ends with exactly one LF.
pub fn canonical_text(module: &Module) -> String {
    let mut printer = Printer { out: String::new() };
    printer.module(module);
    printer.out
}

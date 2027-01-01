// SPDX-License-Identifier: Apache-2.0

//! Conversion between the type checker `Ty` model and TIR v0.0.7 type objects,
//! plus the canonical type-text rendering of TIR schema section 1.10 and a
//! parser for the `themis-typeck::type_text` grammar used to recover concrete
//! specialization type arguments from the T4 specialization records.

use std::collections::{BTreeMap, HashMap};

use themis_tir::Value;
use themis_typeck::{Prim, Ty};

/// Record type alias recorded by the type checker at a source type span.
#[derive(Debug, Clone)]
pub struct RecordAlias {
    pub name: String,
    pub type_args: Vec<Ty>,
}

/// Source-span index of concrete record alias instantiations.
pub type InstIndex = HashMap<(u64, u64), RecordAlias>;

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

pub fn ty_to_tir(ty: &Ty) -> Result<Value, String> {
    match ty {
        Ty::Prim(Prim::Int) => Ok(object(vec![("kind", string("i64"))])),
        Ty::Prim(Prim::Float) => Ok(object(vec![("kind", string("f64"))])),
        Ty::Prim(Prim::Bool) => Ok(object(vec![("kind", string("bool"))])),
        Ty::Prim(Prim::Text) => Ok(object(vec![("kind", string("text"))])),
        Ty::Prim(Prim::Bytes) => Ok(object(vec![("kind", string("bytes"))])),
        Ty::Prim(Prim::Unit) => Ok(object(vec![("kind", string("unit"))])),
        Ty::Prim(Prim::Allocator) => Ok(object(vec![("kind", string("allocator"))])),
        Ty::Record(fields) => {
            let mut out = Vec::new();
            for (name, field_ty) in fields {
                out.push(object(vec![
                    ("name", string(name)),
                    ("type", ty_to_tir(field_ty)?),
                ]));
            }
            Ok(object(vec![
                ("kind", string("record")),
                ("fields", Value::Array(out)),
            ]))
        }
        Ty::Enum { name, args } => {
            // Stage B encodes three nominal TIR kinds as marker enums in the
            // type checker model: `Region`, `Arena` and `capability NAME`.
            if name == "Region" && args.is_empty() {
                return Ok(object(vec![("kind", string("region"))]));
            }
            if name == "Arena" && args.is_empty() {
                return Ok(object(vec![("kind", string("arena"))]));
            }
            if let Some(capability) = name.strip_prefix("capability ") {
                if args.is_empty() {
                    return Ok(object(vec![
                        ("kind", string("capability")),
                        ("name", string(capability)),
                    ]));
                }
            }
            let mut out = Vec::new();
            for arg in args {
                out.push(ty_to_tir(arg)?);
            }
            Ok(object(vec![
                ("kind", string("enum")),
                ("name", string(name)),
                ("args", Value::Array(out)),
            ]))
        }
        // Blocker fix for B8: Ty gained Result and Option variants; encode the
        // TIR 0.0.7 builtin type kinds so the workspace keeps compiling. Full
        // lowering of Stage B error expressions stays in and outside this card.
        Ty::Result { ok, error } => Ok(object(vec![
            ("kind", string("result")),
            ("ok", ty_to_tir(ok)?),
            ("error", ty_to_tir(error)?),
        ])),
        Ty::Option { element } => Ok(object(vec![
            ("kind", string("option")),
            ("element", ty_to_tir(element)?),
        ])),
        Ty::Tuple(elements) => {
            let mut out = Vec::new();
            for element in elements {
                out.push(ty_to_tir(element)?);
            }
            Ok(object(vec![
                ("kind", string("tuple")),
                ("elements", Value::Array(out)),
            ]))
        }
        Ty::Array(element, size) => {
            let size = i64::try_from(*size)
                .map_err(|_| "array size exceeds the TIR i64 range".to_string())?;
            Ok(object(vec![
                ("kind", string("array")),
                ("element", ty_to_tir(element)?),
                ("size", Value::Int(size)),
            ]))
        }
        Ty::Slice(element) => Ok(object(vec![
            ("kind", string("slice")),
            ("element", ty_to_tir(element)?),
        ])),
        Ty::Linear(element) => Ok(object(vec![
            ("kind", string("linear")),
            ("element", ty_to_tir(element)?),
        ])),
        Ty::Atomic(element) => Ok(object(vec![
            ("kind", string("atomic")),
            ("element", ty_to_tir(element)?),
        ])),
        Ty::Borrow {
            region,
            mutable,
            target,
        } => Ok(object(vec![
            ("kind", string("borrow")),
            ("region", string(region)),
            ("mutable", Value::Bool(*mutable)),
            ("target", ty_to_tir(target)?),
        ])),
        Ty::Fn { params, ret } => {
            let mut out = Vec::new();
            for param in params {
                out.push(ty_to_tir(param)?);
            }
            Ok(object(vec![
                ("kind", string("fn")),
                ("params", Value::Array(out)),
                ("result", ty_to_tir(ret)?),
            ]))
        }
        Ty::Param(name) => Ok(object(vec![
            ("kind", string("param")),
            ("name", string(name)),
        ])),
        Ty::Var(_) => Err("unresolved fresh type variable reached TIR lowering".to_string()),
        Ty::Error => Err("type-checker error type reached TIR lowering".to_string()),
    }
}

/// Convert `ty` to a TIR type object, preserving record aliases (and nested
/// aliases) from the paired AST type annotation. Inferred or unpaired
/// positions fall back to the structural `ty_to_tir`.
pub fn ty_to_tir_annotated(
    ty: &Ty,
    ast: &themis_parser::Type,
    insts: &InstIndex,
) -> Result<Value, String> {
    use themis_parser::Type as Ast;
    match ast {
        Ast::Named { name, args, span } => match ty {
            Ty::Record(fields) => {
                if let Some(alias) = insts.get(&(span.start_byte, span.end_byte)) {
                    if alias.name == name.name {
                        let mut out_args = Vec::new();
                        for (index, arg_ty) in alias.type_args.iter().enumerate() {
                            let converted = match args.get(index) {
                                Some(ast_arg) => ty_to_tir_annotated(arg_ty, ast_arg, insts)?,
                                None => ty_to_tir(arg_ty)?,
                            };
                            out_args.push(converted);
                        }
                        let mut out_fields = Vec::new();
                        for (field_name, field_ty) in fields {
                            out_fields.push(object(vec![
                                ("name", string(field_name)),
                                ("type", ty_to_tir(field_ty)?),
                            ]));
                        }
                        return Ok(object(vec![
                            ("kind", string("record")),
                            ("name", string(&name.name)),
                            ("args", Value::Array(out_args)),
                            ("fields", Value::Array(out_fields)),
                        ]));
                    }
                }
                ty_to_tir(ty)
            }
            Ty::Enum {
                name: ty_name,
                args: ty_args,
            } if ty_name == "Region"
                || ty_name == "Arena"
                || ty_name.starts_with("capability ") =>
            {
                ty_to_tir(ty)
            }
            Ty::Enum {
                name: ty_name,
                args: ty_args,
            } if ty_name == &name.name => {
                let mut out_args = Vec::new();
                for (index, ty_arg) in ty_args.iter().enumerate() {
                    let converted = match args.get(index) {
                        Some(ast_arg) => ty_to_tir_annotated(ty_arg, ast_arg, insts)?,
                        None => ty_to_tir(ty_arg)?,
                    };
                    out_args.push(converted);
                }
                Ok(object(vec![
                    ("kind", string("enum")),
                    ("name", string(ty_name)),
                    ("args", Value::Array(out_args)),
                ]))
            }
            _ => ty_to_tir(ty),
        },
        Ast::Record {
            fields: ast_fields, ..
        } => match ty {
            Ty::Record(fields) => {
                let mut out_fields = Vec::new();
                for (field_name, field_ty) in fields {
                    let converted = match ast_fields
                        .iter()
                        .find(|candidate| candidate.name.name == *field_name)
                    {
                        Some(ast_field) => ty_to_tir_annotated(field_ty, &ast_field.ty, insts)?,
                        None => ty_to_tir(field_ty)?,
                    };
                    out_fields.push(object(vec![
                        ("name", string(field_name)),
                        ("type", converted),
                    ]));
                }
                Ok(object(vec![
                    ("kind", string("record")),
                    ("fields", Value::Array(out_fields)),
                ]))
            }
            _ => ty_to_tir(ty),
        },
        Ast::Tuple { elems, .. } => match ty {
            Ty::Tuple(elements) if elements.len() == elems.len() => {
                let mut out = Vec::new();
                for (element, ast_element) in elements.iter().zip(elems.iter()) {
                    out.push(ty_to_tir_annotated(element, ast_element, insts)?);
                }
                Ok(object(vec![
                    ("kind", string("tuple")),
                    ("elements", Value::Array(out)),
                ]))
            }
            _ => ty_to_tir(ty),
        },
        Ast::Array { elem, .. } => match ty {
            Ty::Array(element, size) => {
                let size = i64::try_from(*size)
                    .map_err(|_| "array size exceeds the TIR i64 range".to_string())?;
                Ok(object(vec![
                    ("kind", string("array")),
                    ("element", ty_to_tir_annotated(element, elem, insts)?),
                    ("size", Value::Int(size)),
                ]))
            }
            _ => ty_to_tir(ty),
        },
        Ast::Slice { elem, .. } => match ty {
            Ty::Slice(element) => Ok(object(vec![
                ("kind", string("slice")),
                ("element", ty_to_tir_annotated(element, elem, insts)?),
            ])),
            _ => ty_to_tir(ty),
        },
        Ast::Linear { inner, .. } => match ty {
            Ty::Linear(element) => Ok(object(vec![
                ("kind", string("linear")),
                ("element", ty_to_tir_annotated(element, inner, insts)?),
            ])),
            _ => ty_to_tir(ty),
        },
        Ast::Atomic { inner, .. } => match ty {
            Ty::Atomic(element) => Ok(object(vec![
                ("kind", string("atomic")),
                ("element", ty_to_tir_annotated(element, inner, insts)?),
            ])),
            _ => ty_to_tir(ty),
        },
        Ast::Borrow { target, .. } => match ty {
            Ty::Borrow {
                region,
                mutable,
                target: ty_target,
            } => Ok(object(vec![
                ("kind", string("borrow")),
                ("region", string(region)),
                ("mutable", Value::Bool(*mutable)),
                ("target", ty_to_tir_annotated(ty_target, target, insts)?),
            ])),
            _ => ty_to_tir(ty),
        },
        Ast::Fn { params, ret, .. } => match ty {
            Ty::Fn {
                params: ty_params,
                ret: ty_ret,
            } if ty_params.len() == params.len() => {
                let mut out = Vec::new();
                for (param, ast_param) in ty_params.iter().zip(params.iter()) {
                    out.push(ty_to_tir_annotated(param, ast_param, insts)?);
                }
                Ok(object(vec![
                    ("kind", string("fn")),
                    ("params", Value::Array(out)),
                    ("result", ty_to_tir_annotated(ty_ret, ret, insts)?),
                ]))
            }
            _ => ty_to_tir(ty),
        },
        // Post-V1 `secret T` and `refine T where ...` both erase to their base
        // type in V1 TIR (the V1 resolver unwraps them); the refinement
        // predicate is not represented in TIR.
        Ast::Secret { inner, .. } => ty_to_tir_annotated(ty, inner, insts),
        Ast::Refined { base, .. } => ty_to_tir_annotated(ty, base, insts),
        Ast::Prim { .. } => ty_to_tir(ty),
    }
}

/// Canonical type text of TIR schema section 1.10 (same rendering as the
/// closed-world validator). Used for specialization identities and for the
/// `metadata.specializations` identity strings required by the schema.
pub fn render_tir_type(ty: &Ty) -> Result<String, String> {
    match ty {
        Ty::Prim(Prim::Int) => Ok("i64".to_string()),
        Ty::Prim(Prim::Float) => Ok("f64".to_string()),
        Ty::Prim(Prim::Bool) => Ok("bool".to_string()),
        Ty::Prim(Prim::Text) => Ok("text".to_string()),
        Ty::Prim(Prim::Bytes) => Ok("bytes".to_string()),
        Ty::Prim(Prim::Unit) => Ok("unit".to_string()),
        Ty::Prim(Prim::Allocator) => Ok("allocator".to_string()),
        Ty::Record(fields) => {
            let mut parts = Vec::new();
            for (name, field_ty) in fields {
                parts.push(format!("{}:{}", name, render_tir_type(field_ty)?));
            }
            Ok(format!("record{{{}}}", parts.join(",")))
        }
        Ty::Enum { name, args } => {
            if let Some(capability) = name.strip_prefix("capability ") {
                if args.is_empty() {
                    return Ok(format!("capability<{}>", capability));
                }
            }
            if args.is_empty() {
                Ok(name.clone())
            } else {
                let mut parts = Vec::new();
                for arg in args {
                    parts.push(render_tir_type(arg)?);
                }
                Ok(format!("{}<{}>", name, parts.join(",")))
            }
        }
        Ty::Result { ok, error } => Ok(format!(
            "Result<{},{}>",
            render_tir_type(ok)?,
            render_tir_type(error)?
        )),
        Ty::Option { element } => Ok(format!("Option<{}>", render_tir_type(element)?)),
        Ty::Tuple(elements) => {
            let mut parts = Vec::new();
            for element in elements {
                parts.push(render_tir_type(element)?);
            }
            Ok(format!("({})", parts.join(",")))
        }
        Ty::Array(element, size) => Ok(format!("[{};{}]", render_tir_type(element)?, size)),
        Ty::Slice(element) => Ok(format!("[{}]", render_tir_type(element)?)),
        Ty::Linear(element) => Ok(format!("linear<{}>", render_tir_type(element)?)),
        Ty::Atomic(element) => Ok(format!("atomic<{}>", render_tir_type(element)?)),
        Ty::Borrow {
            region,
            mutable,
            target,
        } => {
            let prefix = if *mutable { "&mut " } else { "&" };
            Ok(format!("{}{} {}", prefix, region, render_tir_type(target)?))
        }
        Ty::Fn { params, ret } => {
            let mut parts = Vec::new();
            for param in params {
                parts.push(render_tir_type(param)?);
            }
            Ok(format!(
                "fn({})->{}",
                parts.join(","),
                render_tir_type(ret)?
            ))
        }
        Ty::Param(name) => Ok(name.clone()),
        Ty::Var(_) => Err("unresolved fresh type variable has no canonical type text".to_string()),
        Ty::Error => Err("error type has no canonical type text".to_string()),
    }
}

/// Parse the concrete `themis-typeck::type_text` rendering back into a `Ty`.
/// Specialization records from the typed model carry type arguments as that
/// language-level text; TIR needs type objects and schema 1.10 identities.
pub fn parse_type_text(text: &str) -> Result<Ty, String> {
    let mut parser = TypeParser { text, pos: 0 };
    let ty = parser.parse_type()?;
    parser.skip_spaces();
    if parser.pos != parser.text.len() {
        return Err(format!(
            "trailing characters in type text {:?} at byte {}",
            text, parser.pos
        ));
    }
    Ok(ty)
}

struct TypeParser<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> TypeParser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.pos..]
    }

    fn skip_spaces(&mut self) {
        while self.rest().starts_with(' ') {
            self.pos += 1;
        }
    }

    fn eat_word(&mut self, word: &str) -> bool {
        let rest = self.rest();
        if !rest.starts_with(word) {
            return false;
        }
        let next = rest[word.len()..].chars().next();
        let boundary = match next {
            None => true,
            Some(ch) => !(ch.is_ascii_alphanumeric() || ch == '_'),
        };
        if boundary {
            self.pos += word.len();
            true
        } else {
            false
        }
    }

    fn expect_char(&mut self, expected: char) -> Result<(), String> {
        if self.rest().starts_with(expected) {
            self.pos += expected.len_utf8();
            Ok(())
        } else {
            Err(format!(
                "expected '{}' in type text {:?} at byte {}",
                expected, self.text, self.pos
            ))
        }
    }

    fn read_ident(&mut self) -> Result<String, String> {
        let rest = self.rest();
        let mut len = 0;
        for ch in rest.chars() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                len += ch.len_utf8();
            } else {
                break;
            }
        }
        if len == 0 {
            return Err(format!(
                "expected identifier in type text {:?} at byte {}",
                self.text, self.pos
            ));
        }
        let out = rest[..len].to_string();
        self.pos += len;
        Ok(out)
    }

    fn parse_type(&mut self) -> Result<Ty, String> {
        self.skip_spaces();
        if self.rest().starts_with('(') {
            self.pos += 1;
            let mut elements = Vec::new();
            loop {
                self.skip_spaces();
                if self.rest().starts_with(')') {
                    self.pos += 1;
                    break;
                }
                elements.push(self.parse_type()?);
                self.skip_spaces();
                if self.rest().starts_with(',') {
                    self.pos += 1;
                } else {
                    self.expect_char(')')?;
                    break;
                }
            }
            if elements.is_empty() {
                return Err("empty tuple in type text".to_string());
            }
            return Ok(Ty::Tuple(elements));
        }
        if self.eat_word("record") {
            self.skip_spaces();
            self.expect_char('{')?;
            let mut fields = Vec::new();
            loop {
                self.skip_spaces();
                if self.rest().starts_with('}') {
                    self.pos += 1;
                    break;
                }
                let name = self.read_ident()?;
                self.skip_spaces();
                self.expect_char(':')?;
                let field_ty = self.parse_type()?;
                fields.push((name, field_ty));
                self.skip_spaces();
                if self.rest().starts_with(',') {
                    self.pos += 1;
                } else {
                    self.expect_char('}')?;
                    break;
                }
            }
            if fields.is_empty() {
                return Err("empty record type in type text".to_string());
            }
            return Ok(Ty::Record(fields));
        }
        if self.eat_word("array") {
            self.skip_spaces();
            let element = self.parse_type()?;
            self.skip_spaces();
            let digits = self.take_digits()?;
            let size: u64 = digits
                .parse()
                .map_err(|_| format!("invalid array size {:?}", digits))?;
            return Ok(Ty::Array(Box::new(element), size));
        }
        if self.eat_word("slice") {
            self.skip_spaces();
            return Ok(Ty::Slice(Box::new(self.parse_type()?)));
        }
        if self.eat_word("linear") {
            self.skip_spaces();
            return Ok(Ty::Linear(Box::new(self.parse_type()?)));
        }
        if self.eat_word("atomic") {
            self.skip_spaces();
            return Ok(Ty::Atomic(Box::new(self.parse_type()?)));
        }
        if self.eat_word("borrow") {
            self.skip_spaces();
            let region = self.read_ident()?;
            self.skip_spaces();
            let mutable = self.eat_word("mut");
            if mutable {
                self.skip_spaces();
            }
            let target = self.parse_type()?;
            return Ok(Ty::Borrow {
                region,
                mutable,
                target: Box::new(target),
            });
        }
        if self.eat_word("fn") {
            self.skip_spaces();
            self.expect_char('(')?;
            let mut params = Vec::new();
            loop {
                self.skip_spaces();
                if self.rest().starts_with(')') {
                    self.pos += 1;
                    break;
                }
                params.push(self.parse_type()?);
                self.skip_spaces();
                if self.rest().starts_with(',') {
                    self.pos += 1;
                } else {
                    self.expect_char(')')?;
                    break;
                }
            }
            self.skip_spaces();
            if !self.rest().starts_with("->") {
                return Err(format!(
                    "expected '->' in fn type text {:?} at byte {}",
                    self.text, self.pos
                ));
            }
            self.pos += 2;
            let ret = self.parse_type()?;
            return Ok(Ty::Fn {
                params,
                ret: Box::new(ret),
            });
        }
        let name = self.read_ident()?;
        match name.as_str() {
            "Int" => return Ok(Ty::Prim(Prim::Int)),
            "Float" => return Ok(Ty::Prim(Prim::Float)),
            "Bool" => return Ok(Ty::Prim(Prim::Bool)),
            "Text" => return Ok(Ty::Prim(Prim::Text)),
            "Bytes" => return Ok(Ty::Prim(Prim::Bytes)),
            "Unit" => return Ok(Ty::Prim(Prim::Unit)),
            "Allocator" => return Ok(Ty::Prim(Prim::Allocator)),
            _ => {}
        }
        if self.rest().starts_with('<') {
            self.pos += 1;
            let mut args = Vec::new();
            loop {
                self.skip_spaces();
                args.push(self.parse_type()?);
                self.skip_spaces();
                if self.rest().starts_with(',') {
                    self.pos += 1;
                } else {
                    self.expect_char('>')?;
                    break;
                }
            }
            return Ok(Ty::Enum { name, args });
        }
        Ok(Ty::Enum {
            name,
            args: Vec::new(),
        })
    }

    fn take_digits(&mut self) -> Result<&'a str, String> {
        let rest = self.rest();
        let mut len = 0;
        for ch in rest.chars() {
            if ch.is_ascii_digit() {
                len += ch.len_utf8();
            } else {
                break;
            }
        }
        if len == 0 {
            return Err(format!(
                "expected digits in type text {:?} at byte {}",
                self.text, self.pos
            ));
        }
        let out = &rest[..len];
        self.pos += len;
        Ok(out)
    }
}

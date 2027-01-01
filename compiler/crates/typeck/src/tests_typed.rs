// SPDX-License-Identifier: Apache-2.0

use themis_parser::{
    collect_symbols, parse_module, Exportable, Item, Module, Span, SymbolKind, Tier,
};

use crate::{
    check_module, check_module_typed, document_json, ConstValue, Prim, Ty, TypedBindingKind,
    TypedCallTarget, TypedDeclarationKind, TypedExpr, TypedExprKind, TypedFunction,
    TypedIdentTarget, TypedModule, TypedPattern, TypedPatternKind, TypedStmt, TypedStmtKind,
};

fn module(items: &str) -> String {
    format!(
        "module t id \"themis.test.m\" generation 1 aliasing tree_borrows do\n{}\nend\n",
        items
    )
}

fn parsed(items: &str) -> Module {
    let src = module(items);
    let p = parse_module(src.as_bytes(), "test.themis");
    assert!(p.ok, "parse diagnostics: {:?}", p.diagnostics);
    p.module.expect("module")
}

fn typed_ok(items: &str) -> (Module, TypedModule) {
    let ast = parsed(items);
    let checked = check_module_typed(&ast);
    assert!(
        checked.result.ok,
        "expected ok, diagnostics: {:?}",
        checked
            .result
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let typed = checked.typed.expect("typed module");
    (ast, typed)
}

fn walk_pattern<'a>(pattern: &'a TypedPattern, on_pattern: &mut impl FnMut(&'a TypedPattern)) {
    on_pattern(pattern);
    match &pattern.kind {
        TypedPatternKind::Wildcard
        | TypedPatternKind::Ident { .. }
        | TypedPatternKind::Int { .. }
        | TypedPatternKind::String { .. }
        | TypedPatternKind::Bool(_) => {}
        TypedPatternKind::Variant { payload, .. } => {
            for sub in payload {
                walk_pattern(sub, on_pattern);
            }
        }
        TypedPatternKind::Record { fields, .. } => {
            for field in fields {
                walk_pattern(&field.pattern, on_pattern);
            }
        }
    }
}

fn walk_expr<'a, F: FnMut(&'a TypedExpr), P: FnMut(&'a TypedPattern)>(
    expr: &'a TypedExpr,
    on_expr: &mut F,
    on_pattern: &mut P,
) {
    on_expr(expr);
    match &expr.kind {
        TypedExprKind::Int { .. }
        | TypedExprKind::Float { .. }
        | TypedExprKind::String { .. }
        | TypedExprKind::Bool(_)
        | TypedExprKind::Unit
        | TypedExprKind::Ident { .. } => {}
        TypedExprKind::BinOp { lhs, rhs, .. } => {
            walk_expr(lhs, on_expr, on_pattern);
            walk_expr(rhs, on_expr, on_pattern);
        }
        TypedExprKind::Not { expr: inner }
        | TypedExprKind::Move { expr: inner }
        | TypedExprKind::Paren { inner }
        | TypedExprKind::Atomic { inner } => walk_expr(inner, on_expr, on_pattern),
        TypedExprKind::Borrow { target, .. } => walk_expr(target, on_expr, on_pattern),
        TypedExprKind::Tuple(elems) | TypedExprKind::ArrayLit(elems) => {
            for elem in elems {
                walk_expr(elem, on_expr, on_pattern);
            }
        }
        TypedExprKind::RecordLit { fields } => {
            for field in fields {
                walk_expr(&field.value, on_expr, on_pattern);
            }
        }
        TypedExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, on_expr, on_pattern);
            walk_expr(then_branch, on_expr, on_pattern);
            walk_expr(else_branch, on_expr, on_pattern);
        }
        TypedExprKind::Match { scrutinee, arms } => {
            walk_expr(scrutinee, on_expr, on_pattern);
            for arm in arms {
                walk_pattern(&arm.pattern, on_pattern);
                walk_expr(&arm.body, on_expr, on_pattern);
            }
        }
        TypedExprKind::Alloc { .. } | TypedExprKind::Load { .. } => {}
        TypedExprKind::Store { value, .. } => walk_expr(value, on_expr, on_pattern),
        TypedExprKind::Cas {
            expected, desired, ..
        } => {
            walk_expr(expected, on_expr, on_pattern);
            walk_expr(desired, on_expr, on_pattern);
        }
        TypedExprKind::Dispatch { args, .. } => {
            for arg in args {
                walk_expr(arg, on_expr, on_pattern);
            }
        }
        TypedExprKind::Field { base, .. } => walk_expr(base, on_expr, on_pattern),
        TypedExprKind::Call { callee, args, .. } => {
            walk_expr(callee, on_expr, on_pattern);
            for arg in args {
                walk_expr(arg, on_expr, on_pattern);
            }
        }
    }
}

fn walk_stmts<'a, F: FnMut(&'a TypedExpr), P: FnMut(&'a TypedPattern)>(
    stmts: &'a [TypedStmt],
    on_expr: &mut F,
    on_pattern: &mut P,
) {
    for stmt in stmts {
        match &stmt.kind {
            TypedStmtKind::Let { value, .. } => walk_expr(value, on_expr, on_pattern),
            TypedStmtKind::Assign { value, .. } => walk_expr(value, on_expr, on_pattern),
            TypedStmtKind::Ret { value } => walk_expr(value, on_expr, on_pattern),
            TypedStmtKind::Scope { body, .. }
            | TypedStmtKind::Task { body, .. }
            | TypedStmtKind::Region { body, .. } => walk_stmts(body, on_expr, on_pattern),
            TypedStmtKind::Load { .. }
            | TypedStmtKind::Unload { .. }
            | TypedStmtKind::Checkpoint { .. } => {}
            TypedStmtKind::Expr { expr } => walk_expr(expr, on_expr, on_pattern),
        }
    }
}

fn all_exprs<'a>(typed: &'a TypedModule) -> Vec<&'a TypedExpr> {
    let mut out = Vec::new();
    for function in &typed.functions {
        let mut on_expr = |expr: &'a TypedExpr| out.push(expr);
        let mut on_pattern = |_: &TypedPattern| {};
        walk_stmts(&function.body.stmts, &mut on_expr, &mut on_pattern);
    }
    out
}

fn all_patterns<'a>(typed: &'a TypedModule) -> Vec<&'a TypedPattern> {
    let mut out = Vec::new();
    for function in &typed.functions {
        let mut on_expr = |_: &TypedExpr| {};
        let mut on_pattern = |pattern: &'a TypedPattern| out.push(pattern);
        walk_stmts(&function.body.stmts, &mut on_expr, &mut on_pattern);
    }
    out
}

fn typed_fn<'a>(typed: &'a TypedModule, name: &str) -> &'a TypedFunction {
    typed
        .functions
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("missing function {}", name))
}

fn fn_symbol_id(ast: &Module, name: &str) -> String {
    let span = ast
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fn(f) if f.name.name == name => Some(f.name.span.clone()),
            Item::Export(exp) => match &exp.declaration {
                Exportable::Fn(f) if f.name.name == name => Some(f.name.span.clone()),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing fn {}", name));
    collect_symbols(ast)
        .into_iter()
        .find(|s| s.kind == SymbolKind::Fn && s.span == span)
        .map(|s| s.id)
        .expect("fn symbol")
}

fn span_key(kind: &str, span: &Span) -> (String, u64, u64) {
    (kind.to_string(), span.start_byte, span.end_byte)
}

#[test]
fn typed_rich_module_all_nodes_typed() {
    let (_, typed) = typed_ok(
        r#"  record pt { x: Int, y: Int }
  enum err { ok, bad(Int) }
  trait stamp do
    fn mark (item: Int) -> Int effects none
  end
  impl stamp for Int do
    fn mark (item: Int) -> Int effects none do
      ret item add 1
    end
  end
  capability cap_a
  grant cap_a at boundary edge
  const base: Int = 10 budget 20
  fn plain (p: Int) -> Int effects none do
    ret p add base
  end
  fn apply (f: fn (Int) -> Int, x: Int) -> Int effects none do
    ret f(x)
  end
  export version 2 fn pub_fn (n: Int) -> Int effects none do
    ret n
  end
  fn echo[t] (x: t) -> t effects none do
    ret x
  end
  fn rich (cell: atomic Int, allocator heap: Allocator, e: err) -> Int effects memory_mutate do
    let mut m: Int = 1
    m = m add 1
    let a: Int = echo(2)
    let ap: Int = apply(plain, a)
    let v: Int = match e { ok -> 0, bad(n) -> n }
    let b: Bool = true
    let t: (Int, Bool) = (a, b)
    let f: Float = 1.5 add 0.5
    let s: Text = "hi"
    let arr: array Int 2 = array(1, 2)
    let atv: atomic Int = atomic(a)
    let nested: Int = if b then a else v
    let u: Unit = unit
    let nn: Bool = not b
    let par: Int = (a)
    store seq cell 1
    let old: Int = load seq cell
    let cas_ok: Bool = cas seq cell old 2
    load "themis.ext.mod"
    unload ext_mod
    scope sc do
      let z: Int = 3
    end
    region rr alloc heap do
      let p: pt = { x: 1, y: 2 }
      let q: pt = move p
      let bf: borrow rr pt = borrow rr q
      let fld: Int = q.x
      let rv: Int = match q { pt { x: rx, y: ry } -> rx add ry }
      let vv: Int = dispatch pub_fn(1)
      let e2: err = bad(1)
      let okv: err = ok
      let bm: Int = match b { true -> 1, false -> 0 }
      let im: Int = match a { 0 -> 1, _ -> 2 }
      let sm: Int = match s { "hi" -> 1, _ -> 0 }
      ret vv add v
    end
  end"#,
    );

    assert_eq!(typed.module_id, "themis.test.m");
    assert_eq!(typed.module_name, "t");
    assert_eq!(typed.generation_id, "1");
    assert_eq!(typed.aliasing, "tree_borrows");
    assert!(!typed.declarations.is_empty());
    assert!(!typed.functions.is_empty());
    for decl in &typed.declarations {
        assert!(
            !decl.symbol_id.is_empty(),
            "empty symbol id for {}",
            decl.name
        );
    }
    for function in &typed.functions {
        assert!(
            !function.symbol_id.is_empty(),
            "empty symbol id for {}",
            function.name
        );
    }

    let mut expr_count = 0usize;
    let mut pattern_count = 0usize;
    for function in &typed.functions {
        let mut on_expr = |expr: &TypedExpr| {
            expr_count += 1;
            assert_ne!(expr.ty, Ty::Error, "untyped expression {:?}", expr.kind);
            match &expr.kind {
                TypedExprKind::Ident { target, .. } => {
                    assert!(
                        !matches!(target, TypedIdentTarget::Unresolved),
                        "unresolved ident at {:?}",
                        expr.span
                    );
                }
                TypedExprKind::Call { target, .. } | TypedExprKind::Dispatch { target, .. } => {
                    match target {
                        TypedCallTarget::Fn { symbol_id, .. } => assert!(!symbol_id.is_empty()),
                        TypedCallTarget::Variant {
                            enum_symbol_id,
                            variant_symbol_id,
                            ..
                        } => {
                            assert!(!enum_symbol_id.is_empty());
                            assert!(!variant_symbol_id.is_empty());
                        }
                        TypedCallTarget::Indirect { .. } => {}
                        TypedCallTarget::Builtin { name, .. } => assert!(!name.is_empty()),
                    }
                }
                _ => {}
            }
        };
        let mut on_pattern = |pattern: &TypedPattern| {
            pattern_count += 1;
            assert_ne!(pattern.ty, Ty::Error, "untyped pattern {:?}", pattern.kind);
            match &pattern.kind {
                TypedPatternKind::Ident { target, .. } => {
                    assert!(
                        !matches!(target, TypedIdentTarget::Unresolved),
                        "unresolved pattern ident at {:?}",
                        pattern.span
                    );
                }
                TypedPatternKind::Variant {
                    enum_symbol_id,
                    variant_symbol_id,
                    ..
                } => {
                    assert!(!enum_symbol_id.is_empty());
                    assert!(!variant_symbol_id.is_empty());
                }
                _ => {}
            }
        };
        walk_stmts(&function.body.stmts, &mut on_expr, &mut on_pattern);
    }
    assert!(
        expr_count > 40,
        "expression walker covered only {}",
        expr_count
    );
    assert!(
        pattern_count > 8,
        "pattern walker covered only {}",
        pattern_count
    );
}

#[test]
fn typed_let_binding_kinds() {
    let (_, typed) = typed_ok(
        r#"  fn f (p: Int) -> Int effects none do
    let x: Int = 1
    let mut m: Int = 2
    ret p
  end"#,
    );
    let f = typed_fn(&typed, "f");
    match &f.body.stmts[0].kind {
        TypedStmtKind::Let {
            mutable,
            binding_kind,
            name,
            ty,
            value,
        } => {
            assert!(!*mutable);
            assert_eq!(name, "x");
            assert_eq!(ty, &Ty::Prim(Prim::Int));
            assert_eq!(binding_kind, &TypedBindingKind::Let { mutable: false });
            assert_eq!(value.ty, Ty::Prim(Prim::Int));
            assert_eq!(
                value.kind,
                TypedExprKind::Int {
                    text: "1".to_string()
                }
            );
        }
        other => panic!("expected let, got {:?}", other),
    }
    match &f.body.stmts[1].kind {
        TypedStmtKind::Let {
            mutable,
            binding_kind,
            name,
            ty,
            ..
        } => {
            assert!(*mutable);
            assert_eq!(name, "m");
            assert_eq!(ty, &Ty::Prim(Prim::Int));
            assert_eq!(binding_kind, &TypedBindingKind::Let { mutable: true });
        }
        other => panic!("expected let, got {:?}", other),
    }
    let ret_value = match &f.body.stmts[2].kind {
        TypedStmtKind::Ret { value } => value,
        other => panic!("expected ret, got {:?}", other),
    };
    assert_eq!(ret_value.ty, Ty::Prim(Prim::Int));
    match &ret_value.kind {
        TypedExprKind::Ident { name, target } => {
            assert_eq!(name, "p");
            assert_eq!(
                target,
                &TypedIdentTarget::Local {
                    name: "p".to_string(),
                    ty: Ty::Prim(Prim::Int),
                    binding_kind: TypedBindingKind::Param,
                }
            );
        }
        other => panic!("expected ident, got {:?}", other),
    }
}

#[test]
fn typed_generic_call_target() {
    let (ast, typed) = typed_ok(
        r#"  fn echo[t] (x: t) -> t effects none do
    ret x
  end
  fn caller () -> Int effects none do
    ret echo(1)
  end"#,
    );
    let echo_id = fn_symbol_id(&ast, "echo");
    let call = all_exprs(&typed)
        .into_iter()
        .find(|expr| match &expr.kind {
            TypedExprKind::Call { callee, .. } => {
                matches!(&callee.kind, TypedExprKind::Ident { name, .. } if name == "echo")
            }
            _ => false,
        })
        .expect("echo call");
    assert_eq!(call.ty, Ty::Prim(Prim::Int));
    match &call.kind {
        TypedExprKind::Call { callee, target, .. } => {
            assert_eq!(
                target,
                &TypedCallTarget::Fn {
                    symbol_id: echo_id.clone(),
                    name: "echo".to_string(),
                    type_args: vec![Ty::Prim(Prim::Int)],
                    param_types: vec![Ty::Prim(Prim::Int)],
                    ret: Ty::Prim(Prim::Int),
                }
            );
            match &callee.kind {
                TypedExprKind::Ident { name, target } => {
                    assert_eq!(name, "echo");
                    assert_eq!(
                        target,
                        &TypedIdentTarget::Fn {
                            name: "echo".to_string(),
                            symbol_id: echo_id,
                            ty: Ty::Fn {
                                params: vec![Ty::Prim(Prim::Int)],
                                ret: Box::new(Ty::Prim(Prim::Int)),
                            },
                        }
                    );
                }
                other => panic!("expected ident callee, got {:?}", other),
            }
        }
        other => panic!("expected call, got {:?}", other),
    }
}

#[test]
fn typed_dispatch_target() {
    let (ast, typed) = typed_ok(
        r#"  export version 1 fn target (n: Int) -> Int effects none do
    ret n add 1
  end
  export version 2 fn g[t] (x: t) -> t effects none do
    ret x
  end
  fn f () -> Int effects none do
    let a: Int = dispatch target(1)
    ret a add dispatch g(2)
  end"#,
    );
    let target_id = fn_symbol_id(&ast, "target");
    let g_id = fn_symbol_id(&ast, "g");
    let dispatches: Vec<&TypedExpr> = all_exprs(&typed)
        .into_iter()
        .filter(|expr| matches!(expr.kind, TypedExprKind::Dispatch { .. }))
        .collect();
    assert_eq!(dispatches.len(), 2);

    let target = dispatches
        .iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Dispatch { name, .. } if name == "target"))
        .expect("target dispatch");
    assert_eq!(target.ty, Ty::Prim(Prim::Int));
    match &target.kind {
        TypedExprKind::Dispatch { name, target, args } => {
            assert_eq!(name, "target");
            assert_eq!(args.len(), 1);
            assert_eq!(args[0].ty, Ty::Prim(Prim::Int));
            assert_eq!(
                target,
                &TypedCallTarget::Fn {
                    symbol_id: target_id,
                    name: "target".to_string(),
                    type_args: Vec::new(),
                    param_types: vec![Ty::Prim(Prim::Int)],
                    ret: Ty::Prim(Prim::Int),
                }
            );
        }
        other => panic!("expected dispatch, got {:?}", other),
    }

    let generic = dispatches
        .iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Dispatch { name, .. } if name == "g"))
        .expect("generic dispatch");
    assert_eq!(generic.ty, Ty::Prim(Prim::Int));
    match &generic.kind {
        TypedExprKind::Dispatch { name, target, .. } => {
            assert_eq!(name, "g");
            assert_eq!(
                target,
                &TypedCallTarget::Fn {
                    symbol_id: g_id,
                    name: "g".to_string(),
                    type_args: vec![Ty::Prim(Prim::Int)],
                    param_types: vec![Ty::Prim(Prim::Int)],
                    ret: Ty::Prim(Prim::Int),
                }
            );
        }
        other => panic!("expected dispatch, got {:?}", other),
    }
}

#[test]
fn typed_variant_constructor_and_pattern() {
    let (ast, typed) = typed_ok(
        r#"  enum err { ok, bad(Int) }
  fn f () -> Int effects none do
    let e: err = bad(1)
    ret match e { ok -> 0, bad(n) -> n }
  end"#,
    );
    let symbols = collect_symbols(&ast);
    let enum_decl = ast
        .items
        .iter()
        .find_map(|item| match item {
            Item::Enum(e) if e.name.name == "err" => Some(e),
            _ => None,
        })
        .expect("enum err");
    let enum_symbol_id = symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Enum && s.span == enum_decl.name.span)
        .map(|s| s.id.clone())
        .expect("enum symbol");
    let bad = enum_decl
        .variants
        .iter()
        .find(|v| v.name.name == "bad")
        .expect("variant bad");
    let variant_symbol_id = symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Variant && s.span == bad.name.span)
        .map(|s| s.id.clone())
        .expect("variant symbol");

    let call = all_exprs(&typed)
        .into_iter()
        .find(|expr| match &expr.kind {
            TypedExprKind::Call { callee, .. } => {
                matches!(&callee.kind, TypedExprKind::Ident { name, .. } if name == "bad")
            }
            _ => false,
        })
        .expect("bad call");
    assert_eq!(
        call.ty,
        Ty::Enum {
            name: "err".to_string(),
            args: Vec::new(),
        }
    );
    match &call.kind {
        TypedExprKind::Call { target, args, .. } => {
            assert_eq!(args.len(), 1);
            assert_eq!(args[0].ty, Ty::Prim(Prim::Int));
            match target {
                TypedCallTarget::Variant {
                    enum_symbol_id: call_enum_id,
                    enum_name,
                    variant_symbol_id: call_variant_id,
                    variant_name,
                    enum_type_args,
                    payload_types,
                    ret,
                } => {
                    assert_eq!(enum_name, "err");
                    assert_eq!(variant_name, "bad");
                    assert_eq!(payload_types, &vec![Ty::Prim(Prim::Int)]);
                    assert_eq!(enum_type_args, &Vec::new());
                    assert_eq!(call_enum_id, &enum_symbol_id);
                    assert_eq!(call_variant_id, &variant_symbol_id);
                    assert_eq!(
                        ret,
                        &Ty::Enum {
                            name: "err".to_string(),
                            args: Vec::new(),
                        }
                    );
                }
                other => panic!("expected variant target, got {:?}", other),
            }
        }
        other => panic!("expected call, got {:?}", other),
    }

    let pattern = all_patterns(&typed)
        .into_iter()
        .find(|p| matches!(&p.kind, TypedPatternKind::Variant { name, .. } if name == "bad"))
        .expect("bad pattern");
    assert_eq!(
        pattern.ty,
        Ty::Enum {
            name: "err".to_string(),
            args: Vec::new(),
        }
    );
    match &pattern.kind {
        TypedPatternKind::Variant {
            name,
            enum_name,
            enum_symbol_id: pat_enum_id,
            variant_symbol_id: pat_variant_id,
            payload,
            payload_types,
        } => {
            assert_eq!(name, "bad");
            assert_eq!(enum_name, "err");
            assert_eq!(pat_enum_id, &enum_symbol_id);
            assert_eq!(pat_variant_id, &variant_symbol_id);
            assert_eq!(payload_types, &vec![Ty::Prim(Prim::Int)]);
            assert_eq!(payload.len(), 1);
            assert_eq!(payload[0].ty, Ty::Prim(Prim::Int));
            match &payload[0].kind {
                TypedPatternKind::Ident {
                    name,
                    target,
                    binding_kind,
                } => {
                    assert_eq!(name, "n");
                    assert_eq!(binding_kind, &TypedBindingKind::Let { mutable: false });
                    assert_eq!(
                        target,
                        &TypedIdentTarget::Local {
                            name: "n".to_string(),
                            ty: Ty::Prim(Prim::Int),
                            binding_kind: TypedBindingKind::Let { mutable: false },
                        }
                    );
                }
                other => panic!("expected ident payload pattern, got {:?}", other),
            }
        }
        other => panic!("expected variant pattern, got {:?}", other),
    }
}

#[test]
fn typed_atomic_places() {
    let (_, typed) = typed_ok(
        r#"  record cell { v: atomic Int }
  fn f (cell: atomic Int) -> Int effects memory_mutate do
    store seq cell 1
    let old: Int = load seq cell
    let cas_ok: Bool = cas seq cell old 2
    ret old
  end
  fn g (c: cell) -> Int effects memory_mutate do
    store seq c.v 1
    let old: Int = load seq c.v
    let cas_ok: Bool = cas seq c.v old 2
    ret old
  end"#,
    );
    let atomic_int = Ty::Atomic(Box::new(Ty::Prim(Prim::Int)));

    let load_cell = all_exprs(&typed)
        .into_iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Load { place, .. } if place.binding.name == "cell"))
        .expect("load cell");
    match &load_cell.kind {
        TypedExprKind::Load { tier, place } => {
            assert_eq!(tier, &Tier::Seq);
            assert_eq!(place.binding.name, "cell");
            assert_eq!(place.binding.binding_kind, TypedBindingKind::Param);
            assert_eq!(place.parts, vec!["cell".to_string()]);
            assert!(place.steps.is_empty());
            assert_eq!(place.ty, atomic_int);
        }
        other => panic!("expected load, got {:?}", other),
    }
    assert_eq!(load_cell.ty, Ty::Prim(Prim::Int));

    let store_cell = all_exprs(&typed)
        .into_iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Store { place, .. } if place.binding.name == "cell"))
        .expect("store cell");
    match &store_cell.kind {
        TypedExprKind::Store { tier, place, value } => {
            assert_eq!(tier, &Tier::Seq);
            assert_eq!(place.binding.binding_kind, TypedBindingKind::Param);
            assert_eq!(place.parts, vec!["cell".to_string()]);
            assert!(place.steps.is_empty());
            assert_eq!(place.ty, atomic_int);
            assert_eq!(value.ty, Ty::Prim(Prim::Int));
            assert_eq!(
                value.kind,
                TypedExprKind::Int {
                    text: "1".to_string()
                }
            );
        }
        other => panic!("expected store, got {:?}", other),
    }
    assert_eq!(store_cell.ty, Ty::Prim(Prim::Unit));

    let cas_cell = all_exprs(&typed)
        .into_iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Cas { place, .. } if place.binding.name == "cell"))
        .expect("cas cell");
    match &cas_cell.kind {
        TypedExprKind::Cas {
            tier,
            place,
            expected,
            desired,
        } => {
            assert_eq!(tier, &Tier::Seq);
            assert_eq!(place.binding.name, "cell");
            assert_eq!(place.binding.binding_kind, TypedBindingKind::Param);
            assert_eq!(place.parts, vec!["cell".to_string()]);
            assert!(place.steps.is_empty());
            assert_eq!(place.ty, atomic_int);
            assert_eq!(expected.ty, Ty::Prim(Prim::Int));
            assert!(matches!(
                &expected.kind,
                TypedExprKind::Ident { name, .. } if name == "old"
            ));
            assert_eq!(desired.ty, Ty::Prim(Prim::Int));
            assert_eq!(
                desired.kind,
                TypedExprKind::Int {
                    text: "2".to_string()
                }
            );
        }
        other => panic!("expected cas, got {:?}", other),
    }
    assert_eq!(cas_cell.ty, Ty::Prim(Prim::Bool));

    let field_store = all_exprs(&typed)
        .into_iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Store { place, .. } if place.binding.name == "c"))
        .expect("store c.v");
    match &field_store.kind {
        TypedExprKind::Store { place, .. } => {
            assert_eq!(place.binding.name, "c");
            assert_eq!(place.binding.binding_kind, TypedBindingKind::Param);
            assert_eq!(place.parts, vec!["c".to_string(), "v".to_string()]);
            assert_eq!(place.steps.len(), 1);
            assert_eq!(place.steps[0].field, "v");
            assert_eq!(place.steps[0].ty, atomic_int);
            assert_eq!(place.ty, atomic_int);
        }
        other => panic!("expected store, got {:?}", other),
    }

    let field_load = all_exprs(&typed)
        .into_iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Load { place, .. } if place.binding.name == "c"))
        .expect("load c.v");
    match &field_load.kind {
        TypedExprKind::Load { place, .. } => {
            assert_eq!(place.parts, vec!["c".to_string(), "v".to_string()]);
            assert_eq!(place.steps.len(), 1);
            assert_eq!(place.steps[0].field, "v");
            assert_eq!(place.steps[0].ty, atomic_int);
            assert_eq!(place.ty, atomic_int);
        }
        other => panic!("expected load, got {:?}", other),
    }

    let field_cas = all_exprs(&typed)
        .into_iter()
        .find(|expr| matches!(&expr.kind, TypedExprKind::Cas { place, .. } if place.binding.name == "c"))
        .expect("cas c.v");
    match &field_cas.kind {
        TypedExprKind::Cas { place, .. } => {
            assert_eq!(place.parts, vec!["c".to_string(), "v".to_string()]);
            assert_eq!(place.steps.len(), 1);
            assert_eq!(place.steps[0].field, "v");
            assert_eq!(place.steps[0].ty, atomic_int);
            assert_eq!(place.ty, atomic_int);
        }
        other => panic!("expected cas, got {:?}", other),
    }
}

#[test]
fn typed_region_scope_borrow() {
    let (_, typed) = typed_ok(
        r#"  record pt { x: Int, y: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    scope s do
      let z: Int = 0
    end
    region rr alloc heap do
      let p: pt = { x: 1, y: 2 }
      let b: borrow rr pt = borrow rr p
      let bm: borrow rr mut pt = borrow rr mut p
      ret 1
    end
  end"#,
    );
    let f = typed_fn(&typed, "f");
    let mut saw_scope = false;
    let mut saw_region = false;
    let mut saw_shared = false;
    let mut saw_mut = false;
    for stmt in &f.body.stmts {
        match &stmt.kind {
            TypedStmtKind::Scope { name, body, .. } => {
                assert_eq!(name, "s");
                saw_scope = true;
                match &body[0].kind {
                    TypedStmtKind::Let { name, ty, .. } => {
                        assert_eq!(name, "z");
                        assert_eq!(ty, &Ty::Prim(Prim::Int));
                    }
                    other => panic!("expected let in scope, got {:?}", other),
                }
            }
            TypedStmtKind::Region {
                name, alloc, body, ..
            } => {
                assert_eq!(name, "rr");
                assert_eq!(alloc, "heap");
                saw_region = true;
                for inner in body {
                    let TypedStmtKind::Let { name, value, .. } = &inner.kind else {
                        continue;
                    };
                    let expected_mutable = match name.as_str() {
                        "b" => Some(false),
                        "bm" => Some(true),
                        _ => None,
                    };
                    let Some(expected_mutable) = expected_mutable else {
                        continue;
                    };
                    match &value.kind {
                        TypedExprKind::Borrow {
                            region,
                            mutable,
                            target,
                        } => {
                            assert_eq!(region, "rr");
                            assert_eq!(*mutable, expected_mutable);
                            assert_ne!(target.ty, Ty::Error);
                            match &target.kind {
                                TypedExprKind::Ident { name, target } => {
                                    assert_eq!(name, "p");
                                    assert!(matches!(target, TypedIdentTarget::Local { .. }));
                                }
                                other => panic!("expected ident target, got {:?}", other),
                            }
                            assert_eq!(
                                value.ty,
                                Ty::Borrow {
                                    region: "rr".to_string(),
                                    mutable: expected_mutable,
                                    target: Box::new(target.ty.clone()),
                                }
                            );
                            if expected_mutable {
                                saw_mut = true;
                            } else {
                                saw_shared = true;
                            }
                        }
                        other => panic!("expected borrow, got {:?}", other),
                    }
                }
            }
            _ => {}
        }
    }
    assert!(saw_scope && saw_region && saw_shared && saw_mut);
}

#[test]
fn typed_const_declaration_and_reference() {
    let (_, typed) = typed_ok(
        r#"  const base: Int = 10 budget 20
  const flag: Bool = true budget 5
  const msg: Text = "hi" budget 5
  fn f () -> Int effects none do
    ret base
  end"#,
    );
    let base_decl = typed
        .declarations
        .iter()
        .find(|d| d.name == "base")
        .expect("base decl");
    match &base_decl.kind {
        TypedDeclarationKind::Const {
            name,
            ty,
            value,
            budget,
        } => {
            assert_eq!(name, "base");
            assert_eq!(ty, &Ty::Prim(Prim::Int));
            assert_eq!(value, &Some(ConstValue::Int(10)));
            assert_eq!(budget, "20");
        }
        other => panic!("expected const, got {:?}", other),
    }
    let flag_decl = typed
        .declarations
        .iter()
        .find(|d| d.name == "flag")
        .expect("flag decl");
    match &flag_decl.kind {
        TypedDeclarationKind::Const {
            ty, value, budget, ..
        } => {
            assert_eq!(ty, &Ty::Prim(Prim::Bool));
            assert_eq!(value, &Some(ConstValue::Bool(true)));
            assert_eq!(budget, "5");
        }
        other => panic!("expected const, got {:?}", other),
    }
    let msg_decl = typed
        .declarations
        .iter()
        .find(|d| d.name == "msg")
        .expect("msg decl");
    match &msg_decl.kind {
        TypedDeclarationKind::Const {
            ty, value, budget, ..
        } => {
            assert_eq!(ty, &Ty::Prim(Prim::Text));
            assert_eq!(value, &Some(ConstValue::Text("hi".to_string())));
            assert_eq!(budget, "5");
        }
        other => panic!("expected const, got {:?}", other),
    }

    let f = typed_fn(&typed, "f");
    let ret_value = match &f.body.stmts[0].kind {
        TypedStmtKind::Ret { value } => value,
        other => panic!("expected ret, got {:?}", other),
    };
    assert_eq!(ret_value.ty, Ty::Prim(Prim::Int));
    match &ret_value.kind {
        TypedExprKind::Ident { name, target } => {
            assert_eq!(name, "base");
            assert_eq!(
                target,
                &TypedIdentTarget::Const {
                    name: "base".to_string(),
                    symbol_id: base_decl.symbol_id.clone(),
                    ty: Ty::Prim(Prim::Int),
                }
            );
        }
        other => panic!("expected ident, got {:?}", other),
    }
}

#[test]
fn typed_declarations_exports_impls() {
    let (ast, typed) = typed_ok(
        r#"  record pt { x: Int }
  enum err { ok, bad(Int) }
  trait stamp do
    fn mark (item: Int) -> Int effects none
    fn other () -> Int effects none
  end
  impl stamp for Int do
    fn mark (item: Int) -> Int effects none do
      ret item
    end
    fn other () -> Int effects none do
      ret 2
    end
  end
  capability cap_a
  grant cap_a at boundary edge
  const base: Int = 10 budget 20
  fn plain (p: Int) -> Int effects none do
    ret p
  end
  export version 2 fn pub_fn (n: Int) -> Int effects none do
    ret n
  end"#,
    );
    assert_eq!(typed.declarations.len(), ast.items.len());
    let mut saw_export = false;
    for (decl, item) in typed.declarations.iter().zip(ast.items.iter()) {
        match item {
            Item::Record(_) => {
                assert!(matches!(decl.kind, TypedDeclarationKind::Record { .. }));
            }
            Item::Enum(_) => {
                assert!(matches!(decl.kind, TypedDeclarationKind::Enum { .. }));
            }
            Item::Trait(_) => {
                assert!(matches!(decl.kind, TypedDeclarationKind::Trait { .. }));
            }
            Item::Impl(_) => {
                assert!(matches!(decl.kind, TypedDeclarationKind::Impl { .. }));
            }
            Item::Capability(_) => {
                assert_eq!(decl.kind, TypedDeclarationKind::Capability);
            }
            Item::Grant(_) => {
                assert!(matches!(decl.kind, TypedDeclarationKind::Grant { .. }));
            }
            Item::Const(_) => {
                assert!(matches!(decl.kind, TypedDeclarationKind::Const { .. }));
            }
            Item::Fn(_) => {
                assert!(matches!(decl.kind, TypedDeclarationKind::Fn { .. }));
            }
            Item::LowLevel { .. } => {}
            Item::Effect(_) => {}
            Item::Export(_) => {
                saw_export = true;
                match &decl.kind {
                    TypedDeclarationKind::Export {
                        version,
                        kind,
                        symbol_id,
                        name,
                        function_index,
                        inner,
                    } => {
                        assert_eq!(version, "2");
                        assert_eq!(kind, "fn");
                        assert!(!symbol_id.is_empty());
                        assert_eq!(name, "pub_fn");
                        let index = function_index.expect("export fn index");
                        assert_eq!(typed.functions[index].name, "pub_fn");
                        assert!(matches!(
                            **inner,
                            TypedDeclarationKind::Fn { function_index: inner_index }
                                if inner_index == index
                        ));
                    }
                    other => panic!("expected export, got {:?}", other),
                }
            }
        }
    }
    assert!(saw_export);

    let plain = typed_fn(&typed, "plain");
    assert_eq!(plain.visibility, "private");
    let pub_fn = typed_fn(&typed, "pub_fn");
    assert_eq!(pub_fn.visibility, "public");

    let impl_decl = typed
        .declarations
        .iter()
        .find(|d| matches!(d.kind, TypedDeclarationKind::Impl { .. }))
        .expect("impl decl");
    match &impl_decl.kind {
        TypedDeclarationKind::Impl {
            trait_name,
            for_type,
            method_fn_ids,
            ..
        } => {
            assert_eq!(trait_name, "stamp");
            assert_eq!(for_type, &Ty::Prim(Prim::Int));
            let mark = typed_fn(&typed, "mark");
            let other = typed_fn(&typed, "other");
            assert_eq!(
                method_fn_ids,
                &vec![mark.symbol_id.clone(), other.symbol_id.clone()]
            );
        }
        other => panic!("expected impl, got {:?}", other),
    }
}

#[test]
fn typed_symbol_ids_match_collect_symbols() {
    let (ast, typed) = typed_ok(
        r#"  record pt { x: Int }
  enum err { ok, bad(Int) }
  trait stamp do
    fn mark (item: Int) -> Int effects none
  end
  impl stamp for Int do
    fn mark (item: Int) -> Int effects none do
      ret item
    end
  end
  capability cap_a
  grant cap_a at boundary edge
  const base: Int = 10 budget 20
  fn plain (p: Int) -> Int effects none do
    ret p
  end
  export version 2 fn pub_fn (n: Int) -> Int effects none do
    ret n
  end
  export version 1 capability cap_b
  export version 3 const k: Int = 7 budget 10"#,
    );
    let symbols = collect_symbols(&ast);
    let by_span: std::collections::HashMap<(String, u64, u64), String> = symbols
        .iter()
        .map(|symbol| {
            (
                span_key(symbol.kind.as_str(), &symbol.span),
                symbol.id.clone(),
            )
        })
        .collect();
    let all_ids: std::collections::HashSet<&str> =
        symbols.iter().map(|symbol| symbol.id.as_str()).collect();

    assert_eq!(typed.declarations.len(), ast.items.len());
    for (decl, item) in typed.declarations.iter().zip(ast.items.iter()) {
        let (kind, span) = match item {
            Item::Record(r) => ("record", &r.name.span),
            Item::Enum(e) => ("enum", &e.name.span),
            Item::Trait(t) => ("trait", &t.name.span),
            Item::Impl(d) => ("impl", &d.trait_name.span),
            Item::Capability(c) => ("capability", &c.name.span),
            Item::Grant(g) => ("grant", &g.capability.span),
            Item::Const(c) => ("const", &c.name.span),
            Item::Fn(f) => ("fn", &f.name.span),
            Item::LowLevel { span, .. } => ("low_level", span),
            Item::Effect(e) => ("effect", &e.name.span),
            Item::Export(e) => match &e.declaration {
                Exportable::Fn(f) => ("fn", &f.name.span),
                Exportable::Capability(c) => ("capability", &c.name.span),
                Exportable::Const(c) => ("const", &c.name.span),
                Exportable::Record(r) => ("record", &r.name.span),
                Exportable::Enum(e) => ("enum", &e.name.span),
            },
        };
        let expected = by_span
            .get(&span_key(kind, span))
            .unwrap_or_else(|| panic!("missing symbol {} at {:?}", kind, span));
        assert_eq!(&decl.symbol_id, expected);
        assert!(!decl.symbol_id.is_empty());
        assert!(all_ids.contains(decl.symbol_id.as_str()));
    }

    let decl_ids: std::collections::HashSet<&str> = typed
        .declarations
        .iter()
        .map(|d| d.symbol_id.as_str())
        .collect();
    assert_eq!(decl_ids.len(), typed.declarations.len());

    let fn_by_id: std::collections::HashMap<&str, &themis_parser::Symbol> = symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Fn)
        .map(|s| (s.id.as_str(), s))
        .collect();
    let mut fn_ids = std::collections::HashSet::new();
    for function in &typed.functions {
        assert!(!function.symbol_id.is_empty());
        assert!(fn_ids.insert(function.symbol_id.as_str()));
        assert!(all_ids.contains(function.symbol_id.as_str()));
        let symbol = fn_by_id
            .get(function.symbol_id.as_str())
            .unwrap_or_else(|| panic!("no fn symbol for {}", function.name));
        assert_eq!(symbol.name, function.name);
    }
}

#[test]
fn typed_budgets_caps_specializations_impl_selection_match_result() {
    let items = r#"  trait stamp do
  end
  impl stamp for Int do
  end
  fn echo[t] (x: t) -> t effects none do
    ret x
  end
  fn use_stamp[t: stamp] (x: t) -> Int effects none do
    ret 1
  end
  fn f () -> Int effects none do
    let a: Int = echo(1)
    ret use_stamp(a)
  end"#;
    let ast = parsed(items);
    let checked = check_module_typed(&ast);
    assert!(
        checked.result.ok,
        "diagnostics: {:?}",
        checked.result.diagnostics
    );
    let typed = checked.typed.expect("typed module");
    assert_eq!(
        typed.compile_time_budgets,
        checked.result.compile_time_budgets
    );
    assert_eq!(
        typed.monomorphization_caps,
        checked.result.monomorphization_caps
    );
    assert_eq!(typed.specializations, checked.result.specializations);
    assert!(!typed.specializations.is_empty());
    assert_eq!(typed.impl_selection, checked.result.impl_selection);
    assert!(!typed.impl_selection.is_empty());
    assert!(typed
        .impl_selection
        .iter()
        .any(|entry| entry.trait_name == "stamp" && entry.for_type == "Int"));
}

#[test]
fn typed_determinism() {
    let ast = parsed(
        r#"  const k: Int = 1 budget 10
  fn echo[t] (x: t) -> t effects none do
    ret x
  end
  fn f () -> Int effects none do
    ret echo(k)
  end"#,
    );
    let a = check_module_typed(&ast);
    let b = check_module_typed(&ast);
    assert!(a.result.ok);
    assert!(a.typed.is_some());
    assert_eq!(a.typed, b.typed);
    assert_eq!(a.result, b.result);
}

#[test]
fn typed_failure_returns_none() {
    let ast = parsed(
        r#"  fn f () -> Int effects none do
    ret true
  end"#,
    );
    let checked = check_module_typed(&ast);
    assert!(!checked.result.ok);
    assert!(checked.typed.is_none());
    assert!(!checked.result.diagnostics.is_empty());
}

#[test]
fn typed_does_not_change_document_json() {
    let ast = parsed(
        r#"  const k: Int = 1 budget 10
  fn echo[t] (x: t) -> t effects none do
    ret x
  end
  export version 2 fn f () -> Int effects none do
    ret echo(k)
  end"#,
    );
    let typed_result = check_module_typed(&ast).result;
    let plain_result = check_module(&ast);
    assert!(typed_result.ok);
    assert_eq!(document_json(&typed_result), document_json(&plain_result));
}

#[test]
fn typed_type_instantiations_record_box() {
    let (ast, typed) = typed_ok(
        r#"  record box[t] { v: t, tag: Text }
  fn f (b: box<Int>) -> Int effects none do
    let c: box<Int> = { v: b.v add 1, tag: "x" }
    ret c.v
  end"#,
    );
    let symbols = collect_symbols(&ast);
    let box_decl = ast
        .items
        .iter()
        .find_map(|item| match item {
            Item::Record(r) if r.name.name == "box" => Some(r),
            _ => None,
        })
        .expect("record box");
    let box_symbol = symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Record && s.span == box_decl.name.span)
        .map(|s| s.id.clone())
        .expect("box symbol");
    let entry = typed
        .type_instantiations
        .iter()
        .find(|inst| inst.kind == "record" && inst.name == "box")
        .expect("box instantiation");
    assert_eq!(entry.symbol_id, box_symbol);
    assert_eq!(entry.type_args, vec![Ty::Prim(Prim::Int)]);
    assert!(entry.span.start_byte < entry.span.end_byte);
    assert_eq!(entry.span.file, "test.themis");
}

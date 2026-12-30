// SPDX-License-Identifier: Apache-2.0

use crate::tests::{assert_code, assert_ok, module};

#[test]
fn positive_primitives_and_binops() {
    assert_ok(&module(
        r#"  fn f (a: Int, b: Float, c: Bool, t: Text, raw: Bytes) -> Bool effects none do
    let x: Int = a add 2
    let y: Int = x mul 3
    let z: Int = y div 4
    let r: Int = z sub 1
    let m: Int = r rem 2
    let fl: Float = b add 1.5
    let ok: Bool = c and (a lt m)
    let same: Bool = t eq "x"
    let bs: Bool = raw ne raw
    let u: Bool = unit eq unit
    ret ok and (fl gt 0.5) and same and bs and u and not false
  end"#,
    ));
}

#[test]
fn positive_tuple_types() {
    assert_ok(&module(
        r#"  fn f (p: (Int, Bool)) -> (Int, Bool) effects none do
    let q: (Int, Bool) = (1, true)
    ret q
  end"#,
    ));
}

#[test]
fn positive_record_literal_and_field_access() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let q: pt = { x: 1, y: p.y }
    ret q.x add p.x
  end"#,
    ));
}

#[test]
fn positive_enum_match() {
    assert_ok(&module(
        r#"  enum err { ok, bad(Int), worse(Int, Int) }
  enum top { wrap(err), other }
  fn f (e: err) -> Int effects none do
    ret match e { ok -> 0, bad(n) -> n, worse(a, b) -> a add b }
  end
  fn g (e: top) -> Int effects none do
    ret match e { wrap(x) -> f(x), other -> 1 }
  end
  fn h () -> top effects none do
    ret wrap(ok)
  end"#,
    ));
}

#[test]
fn positive_array_and_slice() {
    assert_ok(&module(
        r#"  fn f (xs: array Int 3, s: slice Int) -> Int effects none do
    let ys: array Int 3 = array(1, 2, 3)
    let zs = array(4, 5)
    ret 1
  end"#,
    ));
}

#[test]
fn positive_fn_type_and_fn_value_argument() {
    assert_ok(&module(
        r#"  fn inc (n: Int) -> Int effects none do
    ret n add 1
  end
  fn apply (f: fn (Int) -> Int, x: Int) -> Int effects none do
    ret f(x)
  end
  fn g () -> Int effects none do
    ret apply(inc, 5)
  end"#,
    ));
}

#[test]
fn positive_generic_fn_call() {
    assert_ok(&module(
        r#"  fn same[t] (x: t) -> t effects none do
    ret x
  end
  fn pair[t] (a: t, b: t) -> t effects none do
    ret a
  end
  fn f () -> Int effects none do
    let a: Int = same(1)
    ret pair(a, 2)
  end"#,
    ));
}

#[test]
fn positive_generic_record() {
    assert_ok(&module(
        r#"  record box[t] { v: t, tag: Text }
  fn f (b: box<Int>) -> Int effects none do
    let c: box<Int> = { v: b.v add 1, tag: "x" }
    ret c.v
  end"#,
    ));
}

#[test]
fn positive_trait_and_impl() {
    assert_ok(&module(
        r#"  record card { n: Int }
  trait stamp [t] do
    fn stamp (item: t) -> Int effects none
    fn describe () -> Text effects none
  end
  impl [t] stamp for t do
    fn stamp (item: t) -> Int effects none do
      ret 1
    end
    fn describe () -> Text effects none do
      ret "x"
    end
  end"#,
    ));
}

#[test]
fn positive_const_reference() {
    assert_ok(&module(
        r#"  const base: Int = 10 budget 20
  fn f (n: Int) -> Int effects none do
    ret n add base
  end"#,
    ));
}

#[test]
fn positive_borrow_atomic_linear() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn f (cell: atomic Int, allocator heap: Allocator) -> Int effects memory_mutate do
    store seq cell 1
    let old: Int = load seq cell
    let ok: Bool = cas seq cell old 2
    let a: atomic Int = atomic(old add 1)
    region rr alloc heap do
      let p: pt = { x: 1, y: 2 }
      let b: borrow rr pt = borrow rr p
      let bm: borrow rr mut pt = borrow rr mut p
      ret 1
    end
  end
  fn consume (mut_tok: linear Int) -> linear Int effects none do
    ret mut_tok
  end"#,
    ));
}

#[test]
fn positive_scope_region_load_unload() {
    assert_ok(&module(
        r#"  fn f () -> Unit effects filesystem do
    scope s do
      let x: Int = 1
    end
    load "themis.ext.mod"
    unload ext_mod
    ret unit
  end"#,
    ));
}

#[test]
fn positive_export_grant_capability() {
    assert_ok(&module(
        r#"  capability cap_a
  capability cap_b
  grant cap_a at boundary edge
  const lim: Int = 5 budget 10
  export version 2 fn f (n: Int) -> Int effects none do
    ret n add lim
  end
  export version 1 capability cap_c
  export version 3 const k: Int = 7 budget 10"#,
    ));
}

#[test]
fn positive_let_mut_assign_param_mutable_and_shadowing() {
    assert_ok(&module(
        r#"  fn f (p: Int) -> Int effects none do
    p = p add 1
    let mut x: Int = 1
    x = x add p
    let y = x add 2
    let z: Int = 0
    ret y
  end
  fn outer () -> Int effects none do
    let a: Int = 1
    scope s do
      let a: Bool = true
      let b: Int = 2
    end
    ret a
  end"#,
    ));
}

#[test]
fn positive_local_hm_inference() {
    assert_ok(&module(
        r#"  fn f () -> Int effects none do
    let a = 1
    let b = a add 1
    let xs = array(1, 2, 3)
    ret b
  end"#,
    ));
}

#[test]
fn positive_generic_fn_bool_inference() {
    assert_ok(&module(
        r#"  fn same[t] (x: t) -> t effects none do
    ret x
  end
  fn f (r: Bool) -> Bool effects none do
    let a: Bool = same(r)
    ret a
  end"#,
    ));
}

#[test]
fn positive_dispatch_exported_fn() {
    assert_ok(&module(
        r#"  export version 1 fn target (n: Int) -> Int effects none do
    ret n add 1
  end
  fn f () -> Int effects none do
    ret dispatch target(1)
  end"#,
    ));
}

#[test]
fn negative_dispatch_non_exported_fn() {
    assert_code(
        r#"  fn target (n: Int) -> Int effects none do
    ret n add 1
  end
  fn f () -> Int effects none do
    ret dispatch target(1)
  end"#,
        "TYP-UNKNOWN-NAME",
    );
}

#[test]
fn negative_dispatch_exported_capability() {
    assert_code(
        r#"  export version 1 capability target
  fn f () -> Int effects none do
    ret dispatch target(1)
  end"#,
        "TYP-UNKNOWN-NAME",
    );
}

#[test]
fn negative_dispatch_exported_fn_arity_mismatch() {
    assert_code(
        r#"  export version 1 fn target (n: Int) -> Int effects none do
    ret n add 1
  end
  fn f () -> Int effects none do
    ret dispatch target(1, 2)
  end"#,
        "TYP-ARITY-MISMATCH",
    );
}

// SPDX-License-Identifier: Apache-2.0

//! Ownership / move / linear and borrow / lifetime tests (Stage B WP-07a).
//!
//! Every negative test asserts the exact registry code and registry category
//! (schema 1.2): `OWN-*` in category `ownership`, `BRW-*` in category `borrow`.

use crate::tests::{assert_ok, check, module};

/// Asserts that a module is rejected with `code` in the registry `category`
/// and that every reported diagnostic carries the D-12 schema fields.
pub(crate) fn assert_code_in(items: &str, code: &str, category: &str) {
    let src = module(items);
    let r = check(&src);
    assert!(!r.ok);
    let found = r.diagnostics.iter().find(|d| d.code == code);
    assert!(
        found.is_some(),
        "expected {} got {:?}",
        code,
        r.diagnostic_codes
    );
    let d = found.expect("diagnostic");
    assert_eq!(d.category, category);
    for diag in &r.diagnostics {
        assert_eq!(diag.schema_version, "1.2");
        assert_eq!(diag.severity, "error");
        assert!(
            !diag.expected.is_empty() && !diag.actual.is_empty() && !diag.constraints.is_empty()
        );
        assert!(diag.rendered.starts_with("line ") && diag.rendered.is_ascii());
        assert!(
            diag.category == "type" || diag.category == "ownership" || diag.category == "borrow",
            "unexpected category {} for {}",
            diag.category,
            diag.code
        );
    }
    assert!(r.diagnostic_codes.contains(&code.to_string()));
    assert!(r.diagnostic_codes.windows(2).all(|w| w[0] < w[1]));
}

const OWN: &str = "ownership";
const BRW: &str = "borrow";

// ---------------------------------------------------------------------------
// Positive cases
// ---------------------------------------------------------------------------

#[test]
fn positive_borrow_in_region_block() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let p: pt = { x: 1, y: 2 }
      let b: borrow rr pt = borrow rr p
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_elision_single_input_reference() {
    // Case 1: exactly one input reference lifetime and one output reference.
    assert_ok(&module(
        r#"  fn one (x: borrow a Int) -> borrow a Int effects none do
    ret x
  end"#,
    ));
}

#[test]
fn positive_elision_receiver_reference() {
    // Case 2: receiver-only input lifetime binds the output, even with a
    // second (declared) input reference lifetime present.
    assert_ok(&module(
        r#"  record card { n: Int }
  trait picker [region b] do
    fn pick (self: borrow a card, other: borrow b Int) -> borrow a card effects none
  end
  impl [region b] picker for card do
    fn pick (self: borrow a card, other: borrow b Int) -> borrow a card effects none do
      ret self
    end
  end"#,
    ));
}

#[test]
fn positive_elision_static_region() {
    // Case 3: the module/`static` region needs no lifetime parameter.
    assert_ok(&module(
        r#"  fn tag (x: borrow static Int) -> borrow static Int effects none do
    ret x
  end"#,
    ));
}

#[test]
fn positive_region_param_borrow_forward() {
    assert_ok(&module(
        r#"  fn keep [region a] (x: borrow a Int) -> borrow a Int effects none do
    ret x
  end
  fn read_at [region a] (x: Int) -> Int effects none do
    let b: borrow a Int = borrow a x
    ret 1
  end"#,
    ));
}

#[test]
fn positive_move_and_reassign() {
    assert_ok(&module(
        r#"  record pt { x: Int }
  fn f (p: pt) -> Int effects none do
    let q: pt = move p
    p = q
    let r: pt = move p
    ret r.x
  end"#,
    ));
}

#[test]
fn positive_field_move_then_other_field() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let a: Int = move p.x
    let b: Int = p.y
    ret a add b
  end"#,
    ));
}

#[test]
fn positive_field_move_then_reassign_field() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let a: Int = move p.x
    p.x = 7
    let b: Int = p.x
    ret a add b
  end"#,
    ));
}

#[test]
fn positive_linear_consumed_by_return() {
    assert_ok(&module(
        r#"  fn take (t: linear Int) -> linear Int effects none do
    ret t
  end"#,
    ));
}

#[test]
fn positive_linear_moved_and_returned() {
    assert_ok(&module(
        r#"  fn pass (t: linear Int) -> linear Int effects none do
    let a: linear Int = move t
    ret a
  end"#,
    ));
}

#[test]
fn positive_linear_passed_to_move_param() {
    assert_ok(&module(
        r#"  fn sink (move t: linear Int) -> linear Int effects none do
    ret t
  end
  fn f (t: linear Int) -> linear Int effects none do
    ret sink(t)
  end"#,
    ));
}

#[test]
fn positive_shared_borrow_overlap() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn take_s (b: borrow static pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let b1: borrow static pt = borrow static p
    let b2: borrow static pt = borrow static p
    let n: Int = take_s(b1)
    let m: Int = take_s(b2)
    ret n add m
  end"#,
    ));
}

#[test]
fn positive_mutable_borrow_dead_after_last_use() {
    // The shared borrow is never used again, so it is dead before the mutable
    // borrow is created (last-use liveness).
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn take_m (b: borrow static mut pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let b: borrow static pt = borrow static p
    let bm: borrow static mut pt = borrow static mut p
    let n: Int = take_m(bm)
    ret n
  end"#,
    ));
}

#[test]
fn positive_two_mut_borrow_disjoint_targets() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn take_m (b: borrow static mut pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt, q: pt) -> Int effects none do
    let b1: borrow static mut pt = borrow static mut p
    let b2: borrow static mut pt = borrow static mut q
    let n: Int = take_m(b1)
    let m: Int = take_m(b2)
    ret n add m
  end"#,
    ));
}

#[test]
fn positive_record_and_trait_lifetime_params() {
    assert_ok(&module(
        r#"  record view [region a] { item: borrow a Int }
  trait keeper [region a] do
    fn keep (x: borrow a Int) -> borrow a Int effects none
  end"#,
    ));
}

#[test]
fn positive_move_in_both_if_branches() {
    assert_ok(&module(
        r#"  record pt { x: Int }
  fn take (move p: pt) -> Int effects none do
    ret p.x
  end
  fn f (p: pt, c: Bool) -> Int effects none do
    let n: Int = if c then take(move p) else take(move p)
    ret n
  end"#,
    ));
}

// ---------------------------------------------------------------------------
// Negative cases: ownership / move / linear
// ---------------------------------------------------------------------------

#[test]
fn negative_use_after_move() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let q: pt = move p
    ret p.x
  end"#,
        "OWN-USE-AFTER-MOVE",
        OWN,
    );
}

#[test]
fn negative_double_move() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let q: pt = move p
    let r: pt = move p
    ret r.x
  end"#,
        "OWN-USE-AFTER-MOVE",
        OWN,
    );
}

#[test]
fn negative_use_of_moved_field() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let a: Int = move p.x
    let b: Int = p.x
    ret a add b
  end"#,
        "OWN-USE-AFTER-MOVE",
        OWN,
    );
}

#[test]
fn negative_whole_record_after_partial_move() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let a: Int = move p.x
    let q: pt = p
    ret a add q.y
  end"#,
        "OWN-USE-AFTER-MOVE",
        OWN,
    );
}

#[test]
fn negative_borrow_of_moved_value() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let q: pt = move p
    let b: borrow static pt = borrow static p
    ret 1
  end"#,
        "OWN-USE-AFTER-MOVE",
        OWN,
    );
}

#[test]
fn negative_linear_leak_at_return() {
    assert_code_in(
        r#"  fn f (t: linear Int) -> Int effects none do
    ret 1
  end"#,
        "OWN-LINEAR-LEAK",
        OWN,
    );
}

#[test]
fn negative_linear_leak_at_scope_end() {
    assert_code_in(
        r#"  fn f (t: linear Int) -> Int effects none do
    scope s do
      let a: linear Int = move t
      let x: Int = 1
    end
    ret 1
  end"#,
        "OWN-LINEAR-LEAK",
        OWN,
    );
}

#[test]
fn negative_linear_double_consume() {
    assert_code_in(
        r#"  fn f (t: linear Int) -> linear Int effects none do
    let a: linear Int = move t
    let b: linear Int = move t
    ret a
  end"#,
        "OWN-LINEAR-DUPLICATE",
        OWN,
    );
}

#[test]
fn negative_linear_read_then_move() {
    assert_code_in(
        r#"  fn f (t: linear Int) -> linear Int effects none do
    let a: linear Int = t
    let b: linear Int = move t
    ret a
  end"#,
        "OWN-LINEAR-DUPLICATE",
        OWN,
    );
}

#[test]
fn negative_linear_rebind() {
    assert_code_in(
        r#"  fn f (t: linear Int) -> linear Int effects none do
    t = t
    ret t
  end"#,
        "OWN-LINEAR-LEAK",
        OWN,
    );
}

#[test]
fn negative_move_while_borrowed() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn take_s (b: borrow static pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let b: borrow static pt = borrow static p
    let q: pt = move p
    let n: Int = take_s(b)
    ret n
  end"#,
        "OWN-MOVE-OF-BORROWED",
        OWN,
    );
}

// ---------------------------------------------------------------------------
// Negative cases: borrow / lifetime / aliasing
// ---------------------------------------------------------------------------

#[test]
fn negative_two_mutable_borrows() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn take_m (b: borrow static mut pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let b1: borrow static mut pt = borrow static mut p
    let b2: borrow static mut pt = borrow static mut p
    let n: Int = take_m(b1)
    ret n
  end"#,
        "BRW-MUTABLE-ALIAS",
        BRW,
    );
}

#[test]
fn negative_mutable_borrow_over_shared() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn take_s (b: borrow static pt) -> Int effects none do
    ret 1
  end
  fn take_m (b: borrow static mut pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let b: borrow static pt = borrow static p
    let bm: borrow static mut pt = borrow static mut p
    let n: Int = take_s(b)
    let m: Int = take_m(bm)
    ret n add m
  end"#,
        "BRW-MUTABLE-ALIAS",
        BRW,
    );
}

#[test]
fn negative_shared_borrow_over_mutable() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn take_s (b: borrow static pt) -> Int effects none do
    ret 1
  end
  fn take_m (b: borrow static mut pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let bm: borrow static mut pt = borrow static mut p
    let bs: borrow static pt = borrow static p
    let n: Int = take_m(bm)
    let m: Int = take_s(bs)
    ret n add m
  end"#,
        "BRW-ALIASING-VIOLATION",
        BRW,
    );
}

#[test]
fn negative_read_while_mutable_borrow_live() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn take_m (b: borrow static mut pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let bm: borrow static mut pt = borrow static mut p
    let t: Bool = p.x eq 1
    let n: Int = take_m(bm)
    ret n
  end"#,
        "BRW-ALIASING-VIOLATION",
        BRW,
    );
}

#[test]
fn negative_write_while_borrow_live() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn take_s [region rr] (b: borrow rr pt) -> Int effects none do
    ret 1
  end
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let mut p: pt = { x: 1, y: 2 }
      let b: borrow rr pt = borrow rr p
      p = { x: 3, y: 4 }
      let n: Int = take_s(b)
      ret n
    end
  end"#,
        "BRW-ALIASING-VIOLATION",
        BRW,
    );
}

#[test]
fn negative_return_reference_to_local() {
    assert_code_in(
        r#"  fn f [region a] (p: Int) -> borrow a Int effects none do
    let z: Int = 1
    ret borrow a z
  end"#,
        "BRW-DANGLING-REFERENCE",
        BRW,
    );
}

#[test]
fn negative_invalid_reference_creation_static_local() {
    assert_code_in(
        r#"  fn f (p: Int) -> Int effects none do
    let z: Int = 1
    let b: borrow static Int = borrow static z
    ret p
  end"#,
        "BRW-DANGLING-REFERENCE",
        BRW,
    );
}

#[test]
fn negative_return_short_lifetime() {
    assert_code_in(
        r#"  fn f [region a, region b] (x: borrow a Int, y: borrow b Int) -> borrow a Int effects none do
    ret y
  end"#,
        "BRW-LIFETIME-MISMATCH",
        BRW,
    );
}

#[test]
fn negative_missing_lifetime_param() {
    assert_code_in(
        r#"  fn two [region a, region b] (x: borrow a Int, y: borrow b Int) -> borrow c Int effects none do
    ret x
  end"#,
        "BRW-LIFETIME-MISMATCH",
        BRW,
    );
}

#[test]
fn negative_undeclared_lifetime_two_inputs() {
    assert_code_in(
        r#"  fn two (x: borrow a Int, y: borrow b Int) -> borrow a Int effects none do
    ret x
  end"#,
        "BRW-LIFETIME-MISMATCH",
        BRW,
    );
}

#[test]
fn negative_undeclared_lifetime_in_borrow_expr() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let b: borrow zz pt = borrow zz p
    ret 1
  end"#,
        "BRW-LIFETIME-MISMATCH",
        BRW,
    );
}

#[test]
fn negative_undeclared_lifetime_in_record_field() {
    assert_code_in(
        r#"  record view { item: borrow a Int }"#,
        "BRW-LIFETIME-MISMATCH",
        BRW,
    );
}

#[test]
fn negative_undeclared_lifetime_in_let_annotation() {
    assert_code_in(
        r#"  fn f (p: Int) -> Int effects none do
    let b: borrow zz Int = p
    ret 1
  end"#,
        "BRW-LIFETIME-MISMATCH",
        BRW,
    );
}

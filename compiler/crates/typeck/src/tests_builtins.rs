// SPDX-License-Identifier: Apache-2.0

//! Tests for the fourteen predeclared core functions of THEMIS-LANG-LDS-001
//! section 4.5 (Text/Bytes primitives and Int bitwise operations).

use crate::tests::{assert_code, assert_ok, check, module};

#[test]
fn predeclared_text_and_bytes_signatures_accept_correct_calls() {
    assert_ok(&module(
        r#"  fn text_ops (t: Text) -> Int effects none do
    let n: Int = text_len(t)
    let b: Option<Int> = text_byte_at(t, 0)
    let v: Int = match b { some(x) -> x, none -> 0 }
    ret n add v
  end
  fn bytes_ops (raw: Bytes) -> Int effects none do
    let n: Int = bytes_len(raw)
    let b: Option<Int> = bytes_get(raw, 0)
    let v: Int = match b { some(x) -> x, none -> 0 }
    ret n add v
  end"#,
    ));
}

#[test]
fn predeclared_allocating_signatures_accept_region_calls() {
    assert_ok(&module(
        r#"  fn allocate (t: Text, raw: Bytes, allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let a: Option<Text> = text_slice(t, 0, 1, heap)
      let b: Text = text_concat(t, t, heap)
      let c: Option<Bytes> = bytes_slice(raw, 0, 1, heap)
      let d: Bytes = bytes_concat(raw, raw, heap)
      ret text_len(b)
    end
  end"#,
    ));
}

#[test]
fn predeclared_int_bitwise_signatures_accept_correct_calls() {
    assert_ok(&module(
        r#"  fn bits (a: Int, b: Int) -> Int effects none do
    let x: Int = int_xor(a, b)
    let y: Int = int_and(x, b)
    let z: Int = int_or(y, a)
    let w: Int = int_not(z)
    let s: Int = int_shl(w, b)
    ret int_shr(s, b)
  end"#,
    ));
}

#[test]
fn predeclared_arity_mismatch_is_rejected() {
    assert_code(
        "  fn f (t: Text) -> Int effects none do\n    ret text_len()\n  end",
        "TYP-ARITY-MISMATCH",
    );
    assert_code(
        "  fn f () -> Int effects none do\n    ret int_not(1, 2)\n  end",
        "TYP-ARITY-MISMATCH",
    );
}

#[test]
fn predeclared_argument_type_mismatch_is_rejected() {
    assert_code(
        "  fn f () -> Int effects none do\n    ret text_len(1)\n  end",
        "TYP-MISMATCH",
    );
    assert_code(
        "  fn f (a: Int) -> Option<Int> effects none do\n    ret bytes_get(a, 0)\n  end",
        "TYP-MISMATCH",
    );
    assert_code(
        "  fn f (t: Text) -> Int effects none do\n    let b: Bool = text_len(t)\n    ret 0\n  end",
        "TYP-MISMATCH",
    );
}

#[test]
fn predeclared_bound_return_type_mismatch_is_rejected() {
    // The call result is Option<Int>; returning it as Int is a mismatch.
    assert_code(
        "  fn f (t: Text) -> Int effects none do\n    ret text_byte_at(t, 0)\n  end",
        "TYP-RETURN-MISMATCH",
    );
}

#[test]
fn predeclared_allocating_call_outside_region_is_rejected() {
    let r = check(&module(
        r#"  fn f (t: Text, allocator heap: Allocator) -> Int effects memory_mutate do
    let c: Text = text_concat(t, t, heap)
    ret text_len(c)
  end"#,
    ));
    assert!(!r.ok);
    assert!(
        r.diagnostic_codes
            .contains(&"RGN-ALLOCATOR-MISMATCH".to_string()),
        "expected RGN-ALLOCATOR-MISMATCH got {:?}",
        r.diagnostic_codes
    );
}

#[test]
fn predeclared_allocating_call_with_wrong_allocator_is_rejected() {
    let r = check(&module(
        r#"  fn f (t: Text, allocator a: Allocator, allocator b: Allocator) -> Int effects memory_mutate do
    region rr alloc a do
      let c: Option<Text> = text_slice(t, 0, 1, b)
      ret 0
    end
  end"#,
    ));
    assert!(!r.ok);
    assert!(
        r.diagnostic_codes
            .contains(&"RGN-ALLOCATOR-MISMATCH".to_string()),
        "expected RGN-ALLOCATOR-MISMATCH got {:?}",
        r.diagnostic_codes
    );
}

#[test]
fn predeclared_redeclaration_with_different_signature_is_rejected() {
    assert_code(
        "  fn text_len (x: Int) -> Int effects none do\n    ret x\n  end",
        "TYP-DUPLICATE-DECL",
    );
    assert_code("  const int_not: Int = 1 budget 4", "TYP-DUPLICATE-DECL");
}

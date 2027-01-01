// SPDX-License-Identifier: Apache-2.0

//! WP-27 tests: `requires` on grant capability parameters with the static
//! capability-right check (`CAP-RIGHT-ABSENT`), Bytes conversion primitives
//! (`bytes_from_text`, `text_from_bytes`), `Bytes` equality, and function
//! values / indirect calls.

use crate::tests::{check, module};

fn codes_of(items: &str) -> (bool, Vec<String>) {
    let r = check(&module(items));
    (r.ok, r.diagnostic_codes)
}

#[test]
fn requires_static_right_check_rejects_read_only_write_call() {
    // A `{ read }`-attenuated capability is rejected statically when it reaches
    // an operation whose grant parameter requires `write`.
    let (ok, codes) = codes_of(
        r#"  capability net_cap network
  grant net_cap at boundary main
  export version 1 fn send (grant c: capability net_cap requires write) -> Int effects network do
    ret 0
  end
  export version 1 fn driver (grant c: capability net_cap) -> capability net_cap effects network do
    let d: capability net_cap = attenuate c { read }
    let x: Int = send()
    let e: capability net_cap = attenuate d { read }
    ret e
  end"#,
    );
    assert!(!ok, "read-only attenuated write call must be rejected");
    assert!(
        codes.contains(&"CAP-RIGHT-ABSENT".to_string()),
        "expected CAP-RIGHT-ABSENT got {:?}",
        codes
    );
}

#[test]
fn requires_static_right_check_accepts_when_required_right_is_held() {
    // A `{ read }`-attenuated capability may call an operation that requires
    // only `read`; the binding is consumed so no linear leak remains.
    let (ok, codes) = codes_of(
        r#"  capability net_cap network
  grant net_cap at boundary main
  export version 1 fn receive (grant c: capability net_cap requires read) -> Int effects network do
    ret 0
  end
  export version 1 fn driver (grant c: capability net_cap) -> capability net_cap effects network do
    let d: capability net_cap = attenuate c { read }
    let x: Int = receive()
    let e: capability net_cap = attenuate d { read }
    ret e
  end"#,
    );
    assert!(
        ok,
        "read-only attenuated read call must be accepted: {:?}",
        codes
    );
    assert!(!codes.contains(&"CAP-RIGHT-ABSENT".to_string()));
}

#[test]
fn requires_full_grant_holder_satisfies_write_requirement() {
    let (ok, codes) = codes_of(
        r#"  capability net_cap network
  grant net_cap at boundary main
  export version 1 fn send (grant c: capability net_cap requires write) -> Int effects network do
    ret 0
  end
  export version 1 fn driver (grant c: capability net_cap) -> Int effects network do
    ret send()
  end"#,
    );
    assert!(
        ok,
        "root grant holder satisfies requires write: {:?}",
        codes
    );
    assert!(codes.is_empty());
}

#[test]
fn requires_absent_annotation_keeps_legacy_full_rights() {
    // Without `requires` the grant parameter keeps the legacy behaviour: a
    // read-only attenuated binding is not rejected by the right rule.
    let (ok, codes) = codes_of(
        r#"  capability net_cap network
  grant net_cap at boundary main
  export version 1 fn send_legacy (grant c: capability net_cap) -> Int effects network do
    ret 0
  end
  export version 1 fn driver (grant c: capability net_cap) -> capability net_cap effects network do
    let d: capability net_cap = attenuate c { read }
    let x: Int = send_legacy()
    let e: capability net_cap = attenuate d { read }
    ret e
  end"#,
    );
    assert!(
        ok,
        "unannotated grant parameter keeps legacy behaviour: {:?}",
        codes
    );
    assert!(!codes.contains(&"CAP-RIGHT-ABSENT".to_string()));
}

#[test]
fn bytes_conversion_primitives_and_bytes_equality_type_check() {
    let (ok, codes) = codes_of(
        r#"  fn roundtrip_check (t: Text, raw: Bytes, allocator heap: Allocator) -> Bool effects memory_mutate do
    region rr alloc heap do
      let b: Bytes = bytes_from_text(t, heap)
      let s: Text = text_from_bytes(raw, heap)
      let c: Bytes = bytes_concat(b, bytes_from_text(s, heap), heap)
      let same: Bool = b eq b
      let diff: Bool = b ne c
      ret same and diff
    end
  end"#,
    );
    assert!(
        ok,
        "bytes conversions and equality must type-check: {:?}",
        codes
    );
}

#[test]
fn bytes_conversion_wrong_operand_type_is_rejected() {
    let (ok, codes) = codes_of(
        r#"  fn bad (raw: Bytes, allocator heap: Allocator) -> Bytes effects memory_mutate do
    region rr alloc heap do
      ret bytes_from_text(raw, heap)
    end
  end"#,
    );
    assert!(!ok);
    assert!(
        codes.iter().any(|c| c.starts_with("TYP-")),
        "expected a TYP-* mismatch, got {:?}",
        codes
    );
}

#[test]
fn bytes_ordering_comparison_stays_rejected() {
    let (ok, codes) = codes_of(
        r#"  fn bad (a: Bytes, b: Bytes) -> Bool effects none do
    ret a lt b
  end"#,
    );
    assert!(!ok);
    assert!(
        codes.iter().any(|c| c.starts_with("TYP-")),
        "bytes ordering must be rejected by typeck, got {:?}",
        codes
    );
}

#[test]
fn function_values_and_indirect_calls_type_check() {
    let (ok, codes) = codes_of(
        r#"  fn double (x: Int) -> Int effects none do
    ret x add x
  end
  fn apply (g: fn (Int) -> Int, x: Int) -> Int effects none do
    ret g(x)
  end
  fn driver (x: Int) -> Int effects none do
    let h: fn (Int) -> Int = double
    let a: Int = apply(h, x)
    let b: Int = h(x)
    ret a add b
  end"#,
    );
    assert!(
        ok,
        "function values and indirect calls must type-check: {:?}",
        codes
    );
    assert!(codes.is_empty());
}

#[test]
fn indirect_call_with_wrong_argument_type_is_rejected() {
    let (ok, codes) = codes_of(
        r#"  fn double (x: Int) -> Int effects none do
    ret x add x
  end
  fn bad (g: fn (Int) -> Int) -> Int effects none do
    ret g(true)
  end"#,
    );
    assert!(!ok);
    assert!(
        codes.iter().any(|c| c.starts_with("TYP-")),
        "expected a TYP-* mismatch, got {:?}",
        codes
    );
}

#[test]
fn byte_text_accepts_in_region_and_returns_option_text() {
    let (ok, codes) = codes_of(
        r#"  fn makes (n: Int, allocator heap: Allocator) -> Bool effects memory_mutate do
    region rr alloc heap do
      let t: Option<Text> = byte_text(n, heap)
      ret match t { some(x) -> text_len(x) eq 1, none -> true }
    end
  end"#,
    );
    assert!(ok, "byte_text must type-check in a region: {:?}", codes);
}

#[test]
fn byte_text_outside_region_is_rejected() {
    let (ok, codes) = codes_of(
        r#"  fn bad (n: Int, allocator heap: Allocator) -> Option<Text> effects memory_mutate do
    ret byte_text(n, heap)
  end"#,
    );
    assert!(!ok);
    assert!(
        codes.iter().any(|c| c.starts_with("RGN-")),
        "byte_text outside a region must be rejected by the region pass, got {:?}",
        codes
    );
}

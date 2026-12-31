// SPDX-License-Identifier: Apache-2.0

//! Stage B WP-08 (B7) tests: explicit effect sets (`EFX-*`, category
//! `effect`), linear capabilities and attenuation (`CAP-*`, category
//! `capability`), and typed-model coverage capability metadata.

use themis_parser::parse_module;

use crate::tests::{assert_ok, check, module};
use crate::{check_module_typed, TypedModule};

pub(crate) fn assert_code_in(items: &str, code: &str, category: &str) {
    let src = module(items);
    let r = check(&src);
    assert!(!r.ok, "expected rejection with {}", code);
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
            matches!(
                diag.category.as_str(),
                "type"
                    | "ownership"
                    | "borrow"
                    | "region"
                    | "scope"
                    | "syntax"
                    | "capability"
                    | "effect"
            ),
            "unexpected category {} for {}",
            diag.category,
            diag.code
        );
    }
    assert!(r.diagnostic_codes.contains(&code.to_string()));
    assert!(r.diagnostic_codes.windows(2).all(|w| w[0] < w[1]));
}

fn parsed(items: &str) -> themis_parser::Module {
    let src = module(items);
    let p = parse_module(src.as_bytes(), "test.themis");
    assert!(p.ok, "parse diagnostics: {:?}", p.diagnostics);
    p.module.expect("module")
}

fn typed_ok(items: &str) -> TypedModule {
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
    checked.typed.expect("typed module")
}

// ---------------------------------------------------------------------------
// Positive cases
// ---------------------------------------------------------------------------

#[test]
fn positive_effect_subset_call() {
    assert_ok(&module(
        r#"  fn inner () -> Int effects logging do
    ret 1
  end
  fn outer () -> Int effects logging, clock do
    ret inner()
  end"#,
    ));
}

#[test]
fn positive_effect_none_empty_set() {
    assert_ok(&module(
        r#"  fn inner () -> Int effects none do
    ret 1
  end
  fn outer () -> Int effects none do
    ret inner()
  end"#,
    ));
}

#[test]
fn positive_effect_trait_impl_match() {
    assert_ok(&module(
        r#"  trait logger do
    fn log_it () -> Int effects logging
  end
  impl logger for Int do
    fn log_it () -> Int effects logging do
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_capability_consumed_by_return() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn keep (c: capability fs) -> capability fs effects none do
    ret c
  end"#,
    ));
}

#[test]
fn positive_capability_grant_at_entry_boundary() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  export version 1 fn entry (grant c: capability fs) -> capability fs effects none do
    ret c
  end"#,
    ));
}

#[test]
fn positive_capability_moved_between_bindings() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects none do
    let d: capability fs = move c
    ret d
  end"#,
    ));
}

#[test]
fn positive_attenuation_rights_subset() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn narrow (c: capability fs) -> capability fs effects filesystem do
    let d: capability fs = attenuate c { read, call }
    ret d
  end"#,
    ));
}

#[test]
fn positive_attenuation_full_rights() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects filesystem do
    let d: capability fs = attenuate c { read, write, call, attenuate }
    ret d
  end"#,
    ));
}

#[test]
fn positive_attenuation_inferred_type() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects filesystem do
    let d = attenuate c { read }
    ret d
  end"#,
    ));
}

#[test]
fn positive_use_before_scope_exit() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects filesystem do
    scope s do
      let e: capability fs = attenuate c { read }
      ret e
    end
  end"#,
    ));
}

#[test]
fn positive_effect_class_call_with_capability() {
    assert_ok(&module(
        r#"  capability net network
  grant net at boundary main
  fn fetch (move c: capability net) -> capability net effects network do
    ret c
  end
  export version 1 fn entry (grant c: capability net) -> capability net effects network do
    ret fetch(move c)
  end"#,
    ));
}

#[test]
fn positive_two_capabilities_independent() {
    assert_ok(&module(
        r#"  capability fs filesystem
  capability net network
  grant fs at boundary main
  grant net at boundary main
  fn f (a: capability fs) -> capability fs effects filesystem do
    ret a
  end
  fn g (b: capability net) -> capability net effects network do
    ret b
  end"#,
    ));
}

#[test]
fn positive_typed_capability_metadata_and_coverage() {
    let typed = typed_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn narrow (c: capability fs) -> capability fs effects filesystem do
    let d: capability fs = attenuate c { read, call }
    ret d
  end
  export version 1 fn entry (grant c: capability fs) -> capability fs effects none do
    ret c
  end"#,
    );
    let decl = typed
        .capability_decls
        .iter()
        .find(|d| d.name == "fs")
        .expect("fs decl");
    assert_eq!(decl.class.as_deref(), Some("filesystem"));
    let grant = typed
        .capability_grants
        .iter()
        .find(|g| !g.is_param && g.capability == "fs")
        .expect("module grant");
    assert_eq!(grant.boundary, "main");
    let d = typed
        .capability_values
        .iter()
        .find(|v| v.name == "d")
        .expect("d value");
    assert_eq!(d.parent.as_deref(), Some("c"));
    assert_eq!(d.chain, vec!["c".to_string(), "d".to_string()]);
    assert_eq!(d.root_boundary, "main");
    let att = typed
        .attenuations
        .iter()
        .find(|a| a.parent == "c")
        .expect("attenuation");
    assert_eq!(att.capability, "fs");
    assert_eq!(att.rights, vec!["read".to_string(), "call".to_string()]);
    let narrow = typed
        .functions
        .iter()
        .find(|f| f.name == "narrow")
        .expect("narrow fn");
    assert_eq!(narrow.coverage.capabilities, "present");
    assert_eq!(narrow.coverage.effects, "present");
    assert_eq!(narrow.coverage.obligations.as_deref(), Some("proven"));
}

#[test]
fn positive_typed_coverage_absent_markers() {
    let typed = typed_ok(
        r#"  fn plain () -> Int effects none do
    ret 1
  end"#,
    );
    let plain = typed
        .functions
        .iter()
        .find(|f| f.name == "plain")
        .expect("plain fn");
    assert_eq!(plain.coverage.effects, "absent");
    assert_eq!(plain.coverage.capabilities, "absent");
    assert_eq!(plain.coverage.obligations.as_deref(), Some("absent"));
}

#[test]
fn positive_typed_coverage_partial_marker() {
    let typed = typed_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn call_fn (g: fn (capability fs) -> Int, c: capability fs) -> Int effects none do
    ret g(move c)
  end"#,
    );
    let call_fn = typed
        .functions
        .iter()
        .find(|f| f.name == "call_fn")
        .expect("call_fn");
    assert_eq!(call_fn.coverage.capabilities, "incomplete");
    assert_eq!(call_fn.coverage.obligations.as_deref(), Some("partial"));
}

// ---------------------------------------------------------------------------
// Negative cases
// ---------------------------------------------------------------------------

#[test]
fn negative_effect_outside_set() {
    let items = r#"  capability fs filesystem
  grant fs at boundary main
  fn callee (move c: capability fs) -> capability fs effects filesystem do
    ret c
  end
  fn caller (c: capability fs) -> capability fs effects none do
    ret callee(move c)
  end"#;
    assert_code_in(items, "EFX-OUTSIDE-SET", "effect");
    let r = check(&module(items));
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "EFX-OUTSIDE-SET")
        .expect("effect diagnostic");
    for text in ["filesystem", "callee", "caller"] {
        assert!(
            d.actual.contains(text),
            "actual `{}` missing {}",
            d.actual,
            text
        );
    }
}

#[test]
fn negative_effect_outside_set_dispatch() {
    assert_code_in(
        r#"  export version 1 fn logger () -> Int effects logging do
    ret 1
  end
  fn caller () -> Int effects none do
    ret dispatch logger()
  end"#,
        "EFX-OUTSIDE-SET",
        "effect",
    );
}

#[test]
fn negative_ambient_privileged_op_missing_capability() {
    assert_code_in(
        r#"  capability net network
  grant net at boundary main
  fn fetch (move c: capability net) -> capability net effects network do
    ret c
  end
  fn caller () -> Int effects network do
    ret 0
  end"#,
        "CAP-ABSENT",
        "capability",
    );
}

#[test]
fn negative_callee_signature_missing_capability() {
    assert_code_in(
        r#"  capability net network
  grant net at boundary main
  fn fetch () -> Int effects network do
    ret 1
  end"#,
        "CAP-ABSENT",
        "capability",
    );
}

#[test]
fn negative_capability_double_use() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects filesystem do
    let d: capability fs = attenuate c { read }
    let e: capability fs = attenuate c { read }
    ret e
  end"#,
        "OWN-LINEAR-DUPLICATE",
        "ownership",
    );
}

#[test]
fn negative_capability_copy_without_move() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects none do
    let d: capability fs = c
    ret d
  end"#,
        "OWN-LINEAR-DUPLICATE",
        "ownership",
    );
}

#[test]
fn negative_capability_forge_no_grant() {
    assert_code_in(
        r#"  capability fs filesystem
  fn f (c: capability fs) -> capability fs effects none do
    ret c
  end"#,
        "CAP-UNTRACEABLE-PARENT",
        "capability",
    );
}

#[test]
fn negative_capability_leak_unconsumed() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> Int effects none do
    ret 0
  end"#,
        "OWN-LINEAR-LEAK",
        "ownership",
    );
}

#[test]
fn negative_attenuation_widened_rights() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects filesystem do
    let d = attenuate c { read }
    let e = attenuate d { read, write }
    ret e
  end"#,
        "CAP-RIGHTS-WIDEN",
        "capability",
    );
}

#[test]
fn negative_attenuation_non_attenuable_class() {
    assert_code_in(
        r#"  capability p process_control
  grant p at boundary main audit
  export version 1 fn entry (grant c: capability p) -> capability p effects none do
    let d: capability p = attenuate c { read }
    ret d
  end"#,
        "CAP-DERIVED-NON-ATTENUABLE",
        "capability",
    );
}

#[test]
fn negative_use_after_revoke_scope() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects filesystem do
    let mut d: capability fs = attenuate c { read }
    scope s do
      let e: capability fs = attenuate d { read }
      d = e
    end
    ret d
  end"#,
        "CAP-SCOPE-ESCAPE",
        "capability",
    );
}

#[test]
fn negative_grant_outside_boundary() {
    assert_code_in(
        r#"  capability fs filesystem
  fn helper (grant c: capability fs) -> capability fs effects none do
    ret c
  end"#,
        "CAP-UNTRACEABLE-PARENT",
        "capability",
    );
}

#[test]
fn negative_capability_after_move() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects none do
    let d: capability fs = move c
    ret c
  end"#,
        "OWN-USE-AFTER-MOVE",
        "ownership",
    );
}

#[test]
fn negative_grant_non_attenuable_missing_audit_forward() {
    assert_code_in(
        r#"  grant p at boundary main
  capability p process_control"#,
        "SYN-MISSING-AUDIT-MARKER",
        "syntax",
    );
}

#[test]
fn negative_trait_impl_effect_mismatch() {
    assert_code_in(
        r#"  trait logger do
    fn log_it () -> Int effects none
  end
  impl logger for Int do
    fn log_it () -> Int effects logging do
      ret 1
    end
  end"#,
        "TYP-IMPL-SIGNATURE-MISMATCH",
        "type",
    );
}

#[test]
fn negative_effect_nested_call_outside() {
    assert_code_in(
        r#"  fn a () -> Int effects logging do
    ret 1
  end
  fn b (x: Bool) -> Int effects none do
    let y: Int = if x then a() else 0
    ret y
  end"#,
        "EFX-OUTSIDE-SET",
        "effect",
    );
}

#[test]
fn negative_attenuation_parent_moved() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> capability fs effects filesystem do
    let d: capability fs = move c
    let e = attenuate c { read }
    ret d
  end"#,
        "OWN-USE-AFTER-MOVE",
        "ownership",
    );
}

#[test]
fn positive_grant_parameter_excluded_from_caller_arity() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  export version 1 fn op (grant c: capability fs, path: Text, flags: Int) -> Int effects filesystem do
    ret flags
  end
  export version 1 fn entry (grant c: capability fs) -> Int effects filesystem do
    ret op("p", 1)
  end"#,
    ));
}

#[test]
fn positive_boundary_grant_parameter_discharged_at_exit() {
    assert_ok(&module(
        r#"  capability fs filesystem
  grant fs at boundary main
  export version 1 fn entry (grant c: capability fs) -> Int effects filesystem do
    ret 1
  end"#,
    ));
}

#[test]
fn negative_grant_parameter_caller_supplies_extra_argument() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  export version 1 fn op (grant c: capability fs, n: Int) -> Int effects filesystem do
    ret n
  end
  export version 1 fn entry (grant c: capability fs) -> Int effects filesystem do
    ret op(c, 1)
  end"#,
        "TYP-ARITY-MISMATCH",
        "type",
    );
}

#[test]
fn negative_grant_parameter_caller_missing_argument() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  export version 1 fn op (grant c: capability fs, n: Int) -> Int effects filesystem do
    ret n
  end
  export version 1 fn entry (grant c: capability fs) -> Int effects filesystem do
    ret op()
  end"#,
        "TYP-ARITY-MISMATCH",
        "type",
    );
}

#[test]
fn negative_grant_parameter_derived_escape_scope() {
    assert_code_in(
        r#"  capability fs filesystem
  grant fs at boundary main
  export version 1 fn entry (grant c: capability fs) -> capability fs effects filesystem do
    let mut d: capability fs = attenuate c { read }
    scope s do
      let e: capability fs = attenuate d { read }
      d = e
    end
    ret d
  end"#,
        "CAP-SCOPE-ESCAPE",
        "capability",
    );
}

#[test]
fn negative_grant_parameter_non_attenuable_requires_audit() {
    assert_code_in(
        r#"  capability p process_control
  grant p at boundary main
  export version 1 fn entry (grant c: capability p) -> Int effects process_control do
    ret 0
  end"#,
        "SYN-MISSING-AUDIT-MARKER",
        "syntax",
    );
}

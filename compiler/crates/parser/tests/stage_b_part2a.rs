// SPDX-License-Identifier: Apache-2.0

//! Grammar v1.1 part 2A parser + canonical tests (Stage B branch B3a):
//! explicit closed effect sets, capability declarations/classes, the
//! `capability NAME` type, root grants with the audit marker, and
//! `attenuate NAME { rights }` with the closed rights set.

use themis_parser::{canonical_text, parse_module, Diagnostic};

fn wrapped(body: &str) -> String {
    format!(
        "module m id \"pkg.stageb\" generation 1 aliasing tree_borrows do\n{}end\n",
        body
    )
}

fn parse_ok(source: &str) -> String {
    let result = parse_module(source.as_bytes(), "main");
    assert!(
        result.ok,
        "must parse: {}\ndiagnostics: {:?}",
        source, result.diagnostics
    );
    assert!(result.diagnostics.is_empty());
    let module = result.module.as_ref().expect("module");
    let printed = canonical_text(module);
    assert!(printed.is_ascii());
    assert!(printed.ends_with('\n') && !printed.ends_with("\n\n"));
    assert!(printed.split('\n').all(|line| line == line.trim_end()));
    let second = parse_module(printed.as_bytes(), "main");
    assert!(
        second.ok,
        "canonical text must reparse: {}\ndiagnostics: {:?}",
        printed, second.diagnostics
    );
    let printed2 = canonical_text(second.module.as_ref().unwrap());
    assert_eq!(printed2, printed, "canonical round trip must be idempotent");
    printed
}

fn parse_err(source: &str, code: &str) -> Vec<Diagnostic> {
    let result = parse_module(source.as_bytes(), "main");
    assert!(
        !result.ok,
        "must be rejected: {}\nsource: {}",
        source, source
    );
    let codes: Vec<&str> = result.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(
        codes.contains(&code),
        "expected code {}, got {:?}",
        code,
        codes
    );
    for diagnostic in &result.diagnostics {
        assert_eq!(diagnostic.schema_version, "1.2");
        assert_eq!(diagnostic.category, "syntax");
        assert!(!diagnostic.rendered.is_empty());
    }
    result.diagnostics.clone()
}

#[test]
fn positive_effect_set_multiple_names() {
    let printed = parse_ok(&wrapped(
        "  fn f () -> Int effects memory_mutate, filesystem, network, cancel do\n    ret 1\n  end\n",
    ));
    assert!(
        printed.contains("fn f () -> Int effects memory_mutate, filesystem, network, cancel do")
    );
}

#[test]
fn positive_effect_set_all_closed_names_order_preserved() {
    let printed = parse_ok(&wrapped(
        "  fn f () -> Int effects task_control, environment, device, logging, random, clock, process_control do\n    ret 1\n  end\n",
    ));
    assert!(printed.contains(
        "effects task_control, environment, device, logging, random, clock, process_control do"
    ));
}

#[test]
fn positive_effect_set_on_trait_and_impl() {
    let printed = parse_ok(&wrapped(
        "  trait tr do\n    fn get () -> Int effects filesystem, clock\n  end\n  impl tr for Int do\n    fn get () -> Int effects filesystem, clock do\n      ret 1\n    end\n  end\n",
    ));
    assert!(printed.contains("fn get () -> Int effects filesystem, clock\n"));
    assert!(printed.contains("fn get () -> Int effects filesystem, clock do"));
}

#[test]
fn positive_effect_empty_set_unchanged() {
    let printed = parse_ok(&wrapped(
        "  fn f () -> Int effects none do\n    ret 1\n  end\n",
    ));
    assert!(printed.contains("fn f () -> Int effects none do"));
}

#[test]
fn negative_unknown_effect_name() {
    let diags = parse_err(
        &wrapped("  fn f () -> Int effects teleport do\n    ret 1\n  end\n"),
        "SYN-UNKNOWN-EFFECT",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-UNKNOWN-EFFECT")
        .expect("diagnostic");
    assert_eq!(diag.actual, "teleport");
    assert!(diag.expected.join(", ").contains("memory_mutate"));
}

#[test]
fn negative_legacy_effect_names_rejected() {
    for legacy in ["io", "state", "heap"] {
        let diags = parse_err(
            &wrapped(&format!(
                "  fn f () -> Int effects {legacy} do\n    ret 1\n  end\n"
            )),
            "SYN-UNKNOWN-EFFECT",
        );
        let diag = diags
            .iter()
            .find(|d| d.code == "SYN-UNKNOWN-EFFECT")
            .expect("diagnostic");
        assert_eq!(diag.actual, legacy);
        assert!(diag.expected.join(", ").contains("memory_mutate"));
        assert!(!diag.expected.iter().any(|name| name == legacy));
    }
}

#[test]
fn negative_duplicate_effect_name() {
    let diags = parse_err(
        &wrapped("  fn f () -> Int effects clock, clock do\n    ret 1\n  end\n"),
        "SYN-DUPLICATE-EFFECT",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-DUPLICATE-EFFECT")
        .expect("diagnostic");
    assert_eq!(diag.actual, "clock");
    assert_eq!(diag.related.len(), 1);
}

#[test]
fn negative_missing_effects_clause_still_reported() {
    parse_err(
        &wrapped("  fn f () -> Int\n    ret 1\n  end\n"),
        "SYN-MISSING-EFFECTS",
    );
}

#[test]
fn positive_capability_declarations_with_and_without_class() {
    let printed = parse_ok(&wrapped(
        "  capability fs filesystem\n  capability net network\n  capability pctl process_control\n  capability ext ffi\n  capability dev device\n  capability plain\n",
    ));
    assert!(printed.contains("capability fs filesystem\n"));
    assert!(printed.contains("capability net network\n"));
    assert!(printed.contains("capability pctl process_control\n"));
    assert!(printed.contains("capability ext ffi\n"));
    assert!(printed.contains("capability dev device\n"));
    assert!(printed.contains("capability plain\n"));
}

#[test]
fn negative_invalid_capability_class() {
    let diags = parse_err(
        &wrapped("  capability fs socket\n"),
        "SYN-INVALID-CAPABILITY-CLASS",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-INVALID-CAPABILITY-CLASS")
        .expect("diagnostic");
    assert_eq!(diag.actual, "socket");
    assert!(diag.expected.join(", ").contains("process_control"));
}

#[test]
fn positive_capability_type_in_parameter_and_return() {
    let printed = parse_ok(&wrapped(
        "  capability fs filesystem\n  fn open (c: capability fs) -> capability fs effects filesystem do\n    ret c\n  end\n",
    ));
    assert!(printed.contains("fn open (c: capability fs) -> capability fs effects filesystem do"));
}

#[test]
fn positive_grant_audit_marker_optional_for_attenuable() {
    let printed = parse_ok(&wrapped(
        "  capability fs filesystem\n  grant fs at boundary main\n  capability pctl process_control\n  grant pctl at boundary spawn_guard audit\n",
    ));
    assert!(printed.contains("grant fs at boundary main\n"));
    assert!(printed.contains("grant pctl at boundary spawn_guard audit\n"));
}

#[test]
fn negative_missing_audit_marker_for_non_attenuable_class() {
    let diags = parse_err(
        &wrapped("  capability pctl process_control\n  grant pctl at boundary spawn_guard\n"),
        "SYN-MISSING-AUDIT-MARKER",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-MISSING-AUDIT-MARKER")
        .expect("diagnostic");
    assert!(diag.expected.join(", ").contains("audit"));
}

#[test]
fn negative_missing_audit_marker_for_ffi_class() {
    parse_err(
        &wrapped("  capability ext ffi\n  grant ext at boundary ext_boundary\n"),
        "SYN-MISSING-AUDIT-MARKER",
    );
}

#[test]
fn positive_attenuate_expression_roundtrip() {
    let printed = parse_ok(&wrapped(
        "  capability fs filesystem\n  fn narrow (c: capability fs) -> capability fs effects filesystem do\n    let d = attenuate c { read, call }\n    ret d\n  end\n",
    ));
    assert!(printed.contains("let d = attenuate c { read, call }\n"));
}

#[test]
fn positive_attenuate_all_rights_attached_to_expression() {
    let printed = parse_ok(&wrapped(
        "  capability fs filesystem\n  fn f (c: capability fs) -> Int effects filesystem do\n    let d = attenuate c { read, write, call, attenuate }\n    ret 1\n  end\n",
    ));
    assert!(printed.contains("let d = attenuate c { read, write, call, attenuate }\n"));
}

#[test]
fn negative_invalid_attenuation_right() {
    let diags = parse_err(
        &wrapped(
            "  capability fs filesystem\n  fn f (c: capability fs) -> Int effects none do\n    let d = attenuate c { read, exec }\n    ret 1\n  end\n",
        ),
        "SYN-INVALID-CAPABILITY-RIGHT",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-INVALID-CAPABILITY-RIGHT")
        .expect("diagnostic");
    assert_eq!(diag.actual, "exec");
    assert!(diag.expected.join(", ").contains("attenuate"));
}

#[test]
fn negative_duplicate_attenuation_right() {
    let diags = parse_err(
        &wrapped(
            "  capability fs filesystem\n  fn f (c: capability fs) -> Int effects none do\n    let d = attenuate c { read, read }\n    ret 1\n  end\n",
        ),
        "SYN-DUPLICATE-RIGHT",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-DUPLICATE-RIGHT")
        .expect("diagnostic");
    assert_eq!(diag.actual, "read");
    assert_eq!(diag.related.len(), 1);
}

#[test]
fn negative_attenuation_without_braces() {
    parse_err(
        &wrapped(
            "  capability fs filesystem\n  fn f (c: capability fs) -> Int effects none do\n    let d = attenuate c read\n    ret 1\n  end\n",
        ),
        "SYN-EXPECTED-TOKEN",
    );
}

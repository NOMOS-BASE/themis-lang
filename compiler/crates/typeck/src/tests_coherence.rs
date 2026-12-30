// SPDX-License-Identifier: Apache-2.0

use crate::infer::Infer;
use crate::{
    check_generation_coherence, check_sources, document_json, CheckResult, ImplHead, Prim, Ty,
};

fn module_src(name: &str, id: &str, generation: &str, items: &str) -> String {
    format!(
        "module {} id \"{}\" generation {} aliasing tree_borrows do\n{}\nend\n",
        name, id, generation, items
    )
}

fn check_build_sources(sources: &[(&str, &str)]) -> CheckResult {
    let owned: Vec<(String, String)> = sources
        .iter()
        .map(|(file, source)| (file.to_string(), source.to_string()))
        .collect();
    check_sources(&owned)
}

// Parser grammar C2 requires a newline after every `do` before the block body
// or `end`, so empty blocks are written on two lines.
const EMPTY_STAMP: &str = "  trait stamp do\n  end";

#[test]
fn coherence_orphan_foreign_trait_for_primitive() {
    let a = module_src("a", "themis.a", "1", EMPTY_STAMP);
    let b = module_src("b", "themis.b", "1", "  impl stamp for Int do\n  end");
    let r = check_build_sources(&[("a.themis", &a), ("b.themis", &b)]);
    assert!(!r.ok);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "COH-ORPHAN")
        .expect("COH-ORPHAN diagnostic");
    assert_eq!(d.category, "coherence");
    assert!(!d.expected.is_empty() && !d.actual.is_empty());
    let constraints = d.constraints.join(" ");
    assert!(constraints.contains("orphan rule"));
    assert!(constraints.contains("fundamental-type list is empty"));
}

#[test]
fn coherence_orphan_foreign_trait_and_foreign_type() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  record card { n: Int }",
    );
    let b = module_src("b", "themis.b", "1", "  impl stamp for card do\n  end");
    let r = check_build_sources(&[("a.themis", &a), ("b.themis", &b)]);
    assert!(!r.ok);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "COH-ORPHAN")
        .expect("COH-ORPHAN diagnostic");
    assert!(d.actual.contains("stamp"));
    assert!(d.actual.contains("record { n: Int }"));
}

#[test]
fn coherence_orphan_blanket_impl_not_local() {
    let a = module_src("a", "themis.a", "1", EMPTY_STAMP);
    let b = module_src("b", "themis.b", "1", "  impl [t] stamp for t do\n  end");
    let r = check_build_sources(&[("a.themis", &a), ("b.themis", &b)]);
    assert!(!r.ok);
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == "COH-ORPHAN" && d.category == "coherence"));
}

#[test]
fn coherence_orphan_wrappers_do_not_make_foreign_types_local() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  record card { n: Int }",
    );
    let b = module_src(
        "b",
        "themis.b",
        "1",
        "  impl stamp for array card 2 do\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a), ("b.themis", &b)]);
    assert!(!r.ok);
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == "COH-ORPHAN" && d.category == "coherence"));

    let c = module_src(
        "c",
        "themis.c",
        "1",
        "  impl stamp for linear Int do\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a), ("c.themis", &c)]);
    assert!(!r.ok);
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == "COH-ORPHAN" && d.category == "coherence"));
}

#[test]
fn coherence_accept_local_trait_impl_and_selection() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  impl stamp for Int do\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a)]);
    assert!(r.ok, "expected ok, got {:?}", r.diagnostic_codes);
    assert_eq!(r.impl_selection.len(), 1);
    let entry = &r.impl_selection[0];
    assert_eq!(entry.for_type, "Int");
    assert_eq!(entry.trait_name, "stamp");
    assert_eq!(entry.impl_id, "themis.a/impl#0@1");
    assert_eq!(entry.module_id, "themis.a");
    assert_eq!(entry.generation_id, "1");
}

#[test]
fn coherence_accept_local_type_impl_and_selection() {
    let a = module_src("a", "themis.a", "1", EMPTY_STAMP);
    let b = module_src(
        "b",
        "themis.b",
        "2",
        "  record card { n: Int }\n  impl stamp for card do\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a), ("b.themis", &b)]);
    assert!(r.ok, "expected ok, got {:?}", r.diagnostic_codes);
    assert_eq!(r.impl_selection.len(), 1);
    let entry = &r.impl_selection[0];
    assert!(entry.for_type.starts_with("record {"));
    assert_eq!(entry.for_type, "record { n: Int }");
    assert_eq!(entry.trait_name, "stamp");
    assert_eq!(entry.impl_id, "themis.b/impl#0@2");
    assert_eq!(entry.module_id, "themis.b");
    assert_eq!(entry.generation_id, "2");
}

#[test]
fn coherence_overlap_same_module() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  record card { n: Int }\n  impl stamp for card do\n  end\n  impl stamp for card do\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a)]);
    assert!(!r.ok);
    let overlaps: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code == "COH-OVERLAP")
        .collect();
    assert_eq!(overlaps.len(), 1);
    let d = overlaps[0];
    assert_eq!(d.category, "coherence");
    assert_eq!(d.related.len(), 1);
    assert!(d.span.start_byte > 0);
    assert!(d.related[0].start_byte > d.span.start_byte);
}

#[test]
fn coherence_overlap_blanket_vs_concrete() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  record card { n: Int }\n  impl [t] stamp for t do\n  end\n  impl stamp for card do\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a)]);
    assert!(!r.ok);
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == "COH-OVERLAP" && d.category == "coherence"));
}

#[test]
fn coherence_overlap_cross_module() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  record card { n: Int }\n  impl stamp for card do\n  end",
    );
    let b = module_src(
        "b",
        "themis.b",
        "1",
        "  record card { n: Int }\n  impl stamp for card do\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a), ("b.themis", &b)]);
    assert!(!r.ok);
    let overlaps: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code == "COH-OVERLAP")
        .collect();
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].related.len(), 1);
    assert!(!r.diagnostic_codes.iter().any(|c| c == "COH-ORPHAN"));
}

#[test]
fn coherence_bound_satisfied_by_blanket_impl() {
    let a = module_src(
        "a",
        "themis.a",
        "3",
        "  trait stamp do\n  end\n  impl [t] stamp for t do\n  end\n  fn mark[x: stamp] (v: x) -> Int effects none do\n    ret 1\n  end\n  fn use_it () -> Int effects none do\n    ret mark(1)\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a)]);
    assert!(r.ok, "expected ok, got {:?}", r.diagnostic_codes);
    assert_eq!(r.impl_selection.len(), 1);
    let entry = &r.impl_selection[0];
    assert_eq!(entry.trait_name, "stamp");
    assert_eq!(entry.for_type, "Int");
    assert_eq!(entry.impl_id, "themis.a/impl#0@3");
    assert_eq!(entry.module_id, "themis.a");
    assert_eq!(entry.generation_id, "3");
    let json = document_json(&r);
    assert!(json.contains("\"impl_selection\":["));
    assert!(json.contains(
        "{\"for_type\":\"Int\",\"generation_id\":\"3\",\"impl\":\"themis.a/impl#0@3\",\"module_id\":\"themis.a\",\"trait\":\"stamp\"}"
    ));
}

#[test]
fn coherence_bound_satisfied_two_distinct_types_sorted() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  impl [t] stamp for t do\n  end\n  fn mark[x: stamp] (v: x) -> Int effects none do\n    ret 1\n  end\n  fn use_int () -> Int effects none do\n    ret mark(1)\n  end\n  fn use_bool () -> Int effects none do\n    ret mark(true)\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a)]);
    assert!(r.ok, "expected ok, got {:?}", r.diagnostic_codes);
    assert_eq!(r.impl_selection.len(), 2);
    assert_eq!(r.impl_selection[0].for_type, "Bool");
    assert_eq!(r.impl_selection[1].for_type, "Int");
    assert_eq!(r.impl_selection[0].impl_id, "themis.a/impl#0@1");
    assert_eq!(r.impl_selection[1].impl_id, "themis.a/impl#0@1");
    assert_eq!(r.impl_selection[0].trait_name, "stamp");
    assert_eq!(r.impl_selection[1].trait_name, "stamp");
}

#[test]
fn coherence_bound_not_satisfied() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  trait stamp do\n  end\n  fn mark[x: stamp] (v: x) -> Int effects none do\n    ret 1\n  end\n  fn use_it () -> Int effects none do\n    ret mark(1)\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a)]);
    assert!(!r.ok);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "TYP-TRAIT-BOUND-NOT-SATISFIED")
        .expect("TYP-TRAIT-BOUND-NOT-SATISFIED diagnostic");
    assert_eq!(d.category, "type");
    assert!(r.diagnostic_codes.iter().all(|c| !c.starts_with("COH-")));
}

fn head(
    module_id: &str,
    generation_id: &str,
    trait_name: &str,
    for_type: Ty,
    trait_local: bool,
    local_type_names: &[&str],
) -> ImplHead {
    ImplHead::new(
        module_id.to_string(),
        generation_id.to_string(),
        trait_name.to_string(),
        for_type,
        trait_local,
        local_type_names
            .iter()
            .map(|name| name.to_string())
            .collect(),
    )
}

#[test]
fn generation_coherence_direct_calls() {
    let int = Ty::Prim(Prim::Int);
    let live = vec![head("m1", "1", "stamp", int.clone(), true, &[])];

    let same = vec![head("m1", "1", "stamp", int.clone(), true, &[])];
    assert!(check_generation_coherence(&live, &same).is_empty());

    let next_gen = vec![head("m1", "2", "stamp", int.clone(), true, &[])];
    let diags = check_generation_coherence(&live, &next_gen);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, "COH-GEN-OVERLAP");
    assert_eq!(diags[0].category, "coherence");
    let constraints = diags[0].constraints.join("\n");
    assert!(constraints.contains("stamp"));
    assert!(constraints.contains("Int / Int"));
    assert!(constraints.contains("(m1, 2)"));
    assert!(constraints.contains("(m1, 1)"));

    let blanket = vec![head(
        "m2",
        "1",
        "stamp",
        Ty::Param("t".to_string()),
        true,
        &[],
    )];
    let diags = check_generation_coherence(&live, &blanket);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, "COH-GEN-OVERLAP");

    let orphan = vec![head("m3", "1", "stamp", int, false, &[])];
    let diags = check_generation_coherence(&[], &orphan);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, "COH-ORPHAN");
    assert!(diags[0].related.is_empty());
}

#[test]
fn ambiguous_cross_module_value_declaration() {
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  fn dup () -> Int effects none do\n    ret 1\n  end",
    );
    let b = module_src(
        "b",
        "themis.b",
        "1",
        "  fn dup () -> Int effects none do\n    ret 1\n  end",
    );
    let c = module_src(
        "c",
        "themis.c",
        "1",
        "  fn call_dup () -> Int effects none do\n    ret dup()\n  end",
    );
    let r = check_build_sources(&[("a.themis", &a), ("b.themis", &b), ("c.themis", &c)]);
    assert!(!r.ok);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "TYP-DUPLICATE-DECL")
        .expect("TYP-DUPLICATE-DECL diagnostic");
    assert_eq!(d.related.len(), 2);
    assert!(!r.diagnostic_codes.iter().any(|c| c == "TYP-UNKNOWN-NAME"));
}

#[test]
fn multi_module_determinism_and_sorted_modules() {
    let z = module_src(
        "z",
        "themis.z",
        "1",
        "  trait stamp do\n  end\n  record card { n: Int }\n  impl stamp for card do\n  end\n  impl stamp for card do\n  end",
    );
    let a = module_src(
        "a",
        "themis.a",
        "1",
        "  record other { n: Int }\n  impl stamp for other do\n  end",
    );
    let m = module_src(
        "m",
        "themis.m",
        "1",
        "  fn bad () -> Int effects none do\n    ret true\n  end",
    );
    let forward = check_build_sources(&[("z.themis", &z), ("a.themis", &a), ("m.themis", &m)]);
    let again = check_build_sources(&[("z.themis", &z), ("a.themis", &a), ("m.themis", &m)]);
    assert!(!forward.ok);
    assert!(!forward.diagnostics.is_empty());
    assert_eq!(document_json(&forward), document_json(&again));

    let reversed = check_build_sources(&[("m.themis", &m), ("a.themis", &a), ("z.themis", &z)]);
    let ids: Vec<&str> = reversed
        .modules
        .iter()
        .map(|module| module.module_id.as_str())
        .collect();
    assert_eq!(ids, vec!["themis.a", "themis.m", "themis.z"]);
    assert_eq!(document_json(&forward), document_json(&reversed));
}

#[test]
fn infer_unify_resolves_bound_vars() {
    let mut infer = Infer::new();
    let v = infer.fresh();
    let w = infer.fresh();
    assert!(infer.unify(&v, &Ty::Prim(Prim::Int)).is_ok());
    assert!(infer.unify(&v, &w).is_ok());
    assert_eq!(infer.resolve(&w), Ty::Prim(Prim::Int));
    assert!(infer.unify(&w, &Ty::Prim(Prim::Bool)).is_err());
}

#[test]
fn parse_failure_in_multi_module_build() {
    let valid = module_src(
        "a",
        "themis.a",
        "1",
        "  fn f () -> Int effects none do\n    ret 1\n  end",
    );
    let broken = "module broken\n";
    let r = check_build_sources(&[("a.themis", &valid), ("bad.themis", broken)]);
    assert!(!r.ok);
    assert!(!r.diagnostics.is_empty());
    for d in r.diagnostics.iter() {
        assert!(
            d.code.starts_with("SYN-"),
            "unexpected diagnostic code {}",
            d.code
        );
    }
    assert!(r
        .diagnostic_codes
        .iter()
        .all(|c| !c.starts_with("TYP-") && !c.starts_with("COH-")));
    assert!(r.modules.is_empty());
    assert!(r.impl_selection.is_empty());
}

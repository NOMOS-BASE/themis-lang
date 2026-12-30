// SPDX-License-Identifier: Apache-2.0

use themis_parser::Diagnostic;

use crate::tests::module;
use crate::{check_source, check_source_with_profile, document_json, CheckResult};

const DEFAULT_CAPS_JSON: &str = "\"monomorphization_caps\":{\"build_time_seconds\":{\"limit\":300,\"source\":\"default\"},\"code_size_bytes\":{\"limit\":67108864,\"source\":\"default\"},\"instantiation_depth\":{\"limit\":128,\"source\":\"default\"},\"specializations_per_item\":{\"limit\":1024,\"source\":\"default\"}}";

fn check_profile(items: &str, profile: &str) -> CheckResult {
    let src = module(items);
    check_source_with_profile("test.themis", &src, Some(("build.json", profile)))
}

fn find<'a>(result: &'a CheckResult, code: &str) -> &'a Diagnostic {
    result
        .diagnostics
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("expected {} got {:?}", code, result.diagnostic_codes))
}

fn has_constraint(diag: &Diagnostic, expected: &str) -> bool {
    diag.constraints.iter().any(|c| c == expected)
}

const ID_AND_START: &str = "  fn echo[t] (x: t) -> t effects none do
    ret x
  end
  fn start () -> Int effects none do
    let a: Int = echo(1)
    let b: Bool = echo(true)
    ret a
  end";

const ID_AND_START_THREE: &str = "  fn echo[t] (x: t) -> t effects none do
    ret x
  end
  fn start () -> Int effects none do
    let a: Int = echo(1)
    let b: Bool = echo(true)
    let c: Text = echo(\"hello\")
    ret a
  end";

const DEPTH_CHAIN: &str = "  fn f[t] (x: t) -> t effects none do
    ret g(x)
  end
  fn g[t] (x: t) -> t effects none do
    ret h(x)
  end
  fn h[t] (x: t) -> t effects none do
    ret x
  end
  fn start () -> Int effects none do
    ret f(1)
  end";

#[test]
fn mono_cycle_self_expanding_generic_fn() {
    let source = "  fn again[t] (x: t) -> t effects none do
    ret again(x)
  end
  fn start () -> Int effects none do
    ret again(1)
  end";
    let result = check_profile(source, "{}");
    assert!(!result.ok);
    let diag = find(&result, "MONO-CYCLE");
    assert_eq!(diag.category, "monomorphization");
    let identity = "themis.test.m/fn#0[Int]";
    let cycle_constraint = diag
        .constraints
        .iter()
        .find(|c| c.starts_with("cycle="))
        .expect("cycle constraint");
    assert!(cycle_constraint.starts_with("cycle="));
    assert_eq!(cycle_constraint.matches(identity).count(), 2);
    assert!(cycle_constraint.contains(" -> "));
}

#[test]
fn mono_depth_limit_profile_two_fails_three_passes() {
    let low = check_profile(
        DEPTH_CHAIN,
        "{\"monomorphization_caps\":{\"instantiation_depth\":2}}",
    );
    assert!(!low.ok);
    let diag = find(&low, "MONO-DEPTH-LIMIT");
    assert_eq!(diag.category, "monomorphization");
    assert!(has_constraint(diag, "cap_kind=instantiation_depth"));
    assert!(has_constraint(diag, "limit=2"));
    assert!(has_constraint(diag, "count=3"));
    assert!(has_constraint(diag, "item=themis.test.m/fn#2"));

    let high = check_profile(
        DEPTH_CHAIN,
        "{\"monomorphization_caps\":{\"instantiation_depth\":3}}",
    );
    assert!(
        high.ok,
        "expected depth 3 to pass, got {:?}",
        high.diagnostic_codes
    );
    assert_eq!(high.specializations.len(), 3);

    let default = check_profile(DEPTH_CHAIN, "{}");
    assert!(
        default.ok,
        "expected default depth cap to pass, got {:?}",
        default.diagnostic_codes
    );
}

#[test]
fn mono_spec_limit_three_types_rejects_third_without_fallback() {
    let result = check_profile(
        ID_AND_START_THREE,
        "{\"monomorphization_caps\":{\"specializations_per_item\":2}}",
    );
    assert!(!result.ok);
    let diag = find(&result, "MONO-SPEC-LIMIT");
    assert_eq!(diag.category, "monomorphization");
    assert!(has_constraint(diag, "cap_kind=specializations_per_item"));
    assert!(has_constraint(diag, "limit=2"));
    assert!(has_constraint(diag, "count=3"));
    assert!(has_constraint(diag, "item=themis.test.m/fn#0"));
    assert_eq!(result.specializations.len(), 2);
    let json = document_json(&result);
    assert!(!json.contains("fallback"));
}

#[test]
fn mono_size_limit_rejects_second_specialization() {
    let result = check_profile(
        ID_AND_START,
        "{\"monomorphization_caps\":{\"code_size_bytes\":100}}",
    );
    assert!(!result.ok);
    let diag = find(&result, "MONO-SIZE-LIMIT");
    assert_eq!(diag.category, "monomorphization");
    assert!(has_constraint(diag, "cap_kind=code_size_bytes"));
    assert!(has_constraint(diag, "limit=100"));
    assert!(has_constraint(diag, "count=144"));
    assert_eq!(result.specializations.len(), 1);
}

#[test]
fn mono_override_unbounded_rejected_and_default_caps_in_document() {
    let result = check_profile(
        "  fn f () -> Int effects none do
    ret 1
  end",
        "{\"monomorphization_caps\":{\"instantiation_depth\":null}}",
    );
    assert!(!result.ok);
    let diag = find(&result, "MONO-OVERRIDE-UNBOUNDED");
    assert_eq!(diag.category, "monomorphization");
    let json = document_json(&result);
    assert!(json.contains(DEFAULT_CAPS_JSON));
    assert!(json.contains("\"specializations\":[]"));
}

#[test]
fn mono_generic_fn_two_specializations_sorted() {
    let result = check_profile(ID_AND_START, "{}");
    assert!(result.ok, "expected ok, got {:?}", result.diagnostic_codes);
    assert_eq!(result.specializations.len(), 2);
    assert_eq!(
        result.specializations[0].identity,
        "themis.test.m/fn#0[Bool]"
    );
    assert_eq!(result.specializations[0].symbol, "themis.test.m/fn#0");
    assert_eq!(
        result.specializations[0].type_args,
        vec!["Bool".to_string()]
    );
    assert_eq!(
        result.specializations[1].identity,
        "themis.test.m/fn#0[Int]"
    );
    assert_eq!(result.specializations[1].symbol, "themis.test.m/fn#0");
    assert_eq!(result.specializations[1].type_args, vec!["Int".to_string()]);
}

#[test]
fn mono_generic_record_used_specialization() {
    let result = check_profile(
        "  record box[t] { v: t }
  fn get (b: box<Int>) -> Int effects none do
    ret b.v
  end",
        "{}",
    );
    assert!(result.ok, "expected ok, got {:?}", result.diagnostic_codes);
    assert_eq!(result.specializations.len(), 1);
    assert_eq!(
        result.specializations[0].identity,
        "themis.test.m/record#0[Int]"
    );
    assert_eq!(result.specializations[0].symbol, "themis.test.m/record#0");
    assert_eq!(result.specializations[0].type_args, vec!["Int".to_string()]);
}

#[test]
fn mono_generic_enum_variant_call_specialization() {
    let result = check_profile(
        "  enum opt[t] { nil, just(t) }
  fn make () -> opt<Int> effects none do
    ret just(1)
  end",
        "{}",
    );
    assert!(result.ok, "expected ok, got {:?}", result.diagnostic_codes);
    assert_eq!(result.specializations.len(), 1);
    assert_eq!(
        result.specializations[0].identity,
        "themis.test.m/enum#0[Int]"
    );
    assert_eq!(result.specializations[0].symbol, "themis.test.m/enum#0");
    assert_eq!(result.specializations[0].type_args, vec!["Int".to_string()]);
}

#[test]
fn mono_profile_raise_cap_ok_and_source_build_profile() {
    let low = check_profile(
        DEPTH_CHAIN,
        "{\"monomorphization_caps\":{\"instantiation_depth\":2}}",
    );
    assert!(!low.ok);
    let raised = check_profile(
        DEPTH_CHAIN,
        "{\"monomorphization_caps\":{\"instantiation_depth\":3}}",
    );
    assert!(
        raised.ok,
        "expected raised cap to pass, got {:?}",
        raised.diagnostic_codes
    );
    let json = document_json(&raised);
    assert!(json.contains("\"source\":\"build_profile\""));
    assert!(json.contains("\"instantiation_depth\":{\"limit\":3,\"source\":\"build_profile\"}"));

    let default = check_profile(ID_AND_START, "{}");
    assert!(default.ok);
    let default_json = document_json(&default);
    assert!(default_json.contains(DEFAULT_CAPS_JSON));
}

#[test]
fn mono_document_determinism_with_specializations() {
    let first = check_profile(ID_AND_START, "{}");
    let second = check_profile(ID_AND_START, "{}");
    assert_eq!(document_json(&first), document_json(&second));
    assert_eq!(first.specializations, second.specializations);
    let json = document_json(&first);
    assert!(json.contains(
        "\"specializations\":[{\"identity\":\"themis.test.m/fn#0[Bool]\",\"symbol\":\"themis.test.m/fn#0\",\"type_args\":[\"Bool\"]},{\"identity\":\"themis.test.m/fn#0[Int]\",\"symbol\":\"themis.test.m/fn#0\",\"type_args\":[\"Int\"]}]"
    ));
}

#[test]
fn mono_non_generic_program_empty_specializations_and_default_caps() {
    let source = module(
        "  fn f () -> Int effects none do
    ret 1
  end",
    );
    let result = check_source("test.themis", &source);
    assert!(result.ok);
    let json = document_json(&result);
    assert!(json.contains(DEFAULT_CAPS_JSON));
    assert!(json.ends_with("\"schema_version\":\"1.1\",\"specializations\":[]}"));
    assert!(result.specializations.is_empty());
}

#[test]
fn record_param_two_record_literals_two_specializations() {
    let result = check_profile(
        "  record box[t] { item: t }
  fn get[t] (b: box<t>) -> t effects none do
    ret b.item
  end
  fn main () -> Int effects none do
    let a: Int = get({ item: 1 })
    let b: Text = get({ item: \"s\" })
    ret a
  end",
        "{}",
    );
    assert!(result.ok, "expected ok, got {:?}", result.diagnostic_codes);
    let record_ids: Vec<String> = result
        .specializations
        .iter()
        .filter(|s| s.symbol == "themis.test.m/record#0")
        .map(|s| s.identity.clone())
        .collect();
    assert_eq!(
        record_ids,
        vec![
            "themis.test.m/record#0[Int]".to_string(),
            "themis.test.m/record#0[Text]".to_string()
        ]
    );
}

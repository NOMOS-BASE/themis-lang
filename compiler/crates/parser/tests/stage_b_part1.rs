// SPDX-License-Identifier: Apache-2.0

//! Grammar v1.1 part 1 parser + canonical tests (Stage B branch B2):
//! lifetime/region parameter lists, `borrow r [mut] T` reference types and
//! expressions, region/arena blocks with explicit allocator and `alloc`
//! expression, structured scope with policy/timeout/cancel/task/join,
//! two-tier `atomic seq|relaxed load|store|cas`, and the module-level
//! `low_level` marker.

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
fn positive_fn_lifetime_param_single() {
    let printed = parse_ok(&wrapped(
        "  fn hold [region r] (x: borrow r Int) -> borrow r Int effects none do\n    ret x\n  end\n",
    ));
    assert!(
        printed.contains("fn hold [region r] (x: borrow r Int) -> borrow r Int effects none do")
    );
}

#[test]
fn positive_fn_generic_then_lifetime_order() {
    let printed = parse_ok(&wrapped(
        "  fn keep [t] [region r, region s] (x: borrow r t) -> borrow r t effects none do\n    ret x\n  end\n",
    ));
    assert!(printed.contains("fn keep [t] [region r, region s] (x: borrow r t)"));
}

#[test]
fn positive_trait_sig_lifetime_params() {
    let printed = parse_ok(&wrapped(
        "  trait tr [region r] do\n    fn get [region r] (x: borrow r Int) -> Int effects none\n  end\n",
    ));
    assert!(printed.contains("trait tr [region r] do"));
    assert!(printed.contains("fn get [region r] (x: borrow r Int) -> Int effects none"));
}

#[test]
fn positive_impl_lifetime_params() {
    let printed = parse_ok(&wrapped(
        "  trait tr do\n    fn get () -> Int effects none\n  end\n  impl [region r] tr for Int do\n    fn get () -> Int effects none do\n      ret 1\n    end\n  end\n",
    ));
    assert!(printed.contains("impl [region r] tr for Int do"));
}

#[test]
fn positive_record_lifetime_params() {
    let printed = parse_ok(&wrapped(
        "  record holder [region r] { cell: borrow r Int }\n",
    ));
    assert!(printed.contains("record holder [region r] { cell: borrow r Int }"));
}

#[test]
fn positive_enum_lifetime_params() {
    let printed = parse_ok(&wrapped(
        "  enum holder_e [region r] { some_v(borrow r Int), none_v }\n",
    ));
    assert!(printed.contains("enum holder_e [region r] { some_v(borrow r Int), none_v }"));
}

#[test]
fn positive_borrow_expr_named_and_static() {
    let printed = parse_ok(&wrapped(
        "  fn f [region r] (x: Int) -> Int effects none do\n    let a: borrow r Int = borrow r x\n    let b: borrow r mut Int = borrow r mut x\n    let c: borrow static Int = borrow static x\n    ret x\n  end\n",
    ));
    assert!(printed.contains("let a: borrow r Int = borrow r x"));
    assert!(printed.contains("let b: borrow r mut Int = borrow r mut x"));
    assert!(printed.contains("let c: borrow static Int = borrow static x"));
}

#[test]
fn positive_borrow_static_in_signature() {
    let printed = parse_ok(&wrapped(
        "  fn global (x: borrow static Int) -> borrow static Int effects none do\n    ret x\n  end\n",
    ));
    assert!(
        printed.contains("fn global (x: borrow static Int) -> borrow static Int effects none do")
    );
}

#[test]
fn positive_param_modifiers_region_and_cancel() {
    let printed = parse_ok(&wrapped(
        "  fn f (region rh: Region, cancel tok: CancelToken) -> Int effects none do\n    checkpoint tok\n    ret 1\n  end\n",
    ));
    assert!(printed
        .contains("fn f (region rh: Region, cancel tok: CancelToken) -> Int effects none do"));
    assert!(printed.contains("checkpoint tok"));
}

#[test]
fn positive_region_block_with_allocator_and_alloc() {
    let printed = parse_ok(&wrapped(
        "  record cell { v: Int }\n  fn f (allocator a: Allocator) -> cell effects none do\n    region rg alloc a do\n      let p: cell = alloc a cell\n      ret p\n    end\n    ret alloc a cell\n  end\n",
    ));
    assert!(printed.contains("region rg alloc a do"));
    assert!(printed.contains("let p: cell = alloc a cell"));
    assert!(printed.contains("ret alloc a cell"));
}

#[test]
fn positive_arena_block_with_allocator_and_alloc() {
    let printed = parse_ok(&wrapped(
        "  record cell { v: Int }\n  fn f (allocator a: Allocator) -> cell effects none do\n    arena ar alloc a do\n      let p: cell = alloc a cell\n      ret p\n    end\n    ret alloc a cell\n  end\n",
    ));
    assert!(printed.contains("arena ar alloc a do"));
}

#[test]
fn positive_scope_fail_fast_milliseconds_task_join() {
    let printed = parse_ok(&wrapped(
        "  fn f (cancel tok: CancelToken) -> Unit effects none do\n    scope s fail_fast timeout 100 milliseconds cancel tok do\n      task child do\n        checkpoint tok\n      end\n      join\n    end\n    ret unit\n  end\n",
    ));
    assert!(printed.contains("scope s fail_fast timeout 100 milliseconds cancel tok do"));
    assert!(printed.contains("      task child do"));
    assert!(printed.contains("      join"));
}

#[test]
fn positive_scope_collect_all_seconds() {
    let printed = parse_ok(&wrapped(
        "  fn f (cancel c: CancelToken) -> Unit effects none do\n    scope s collect_all timeout 5 seconds cancel c do\n      task t1 do\n        ret unit\n      end\n      join\n    end\n    ret unit\n  end\n",
    ));
    assert!(printed.contains("scope s collect_all timeout 5 seconds cancel c do"));
}

#[test]
fn positive_scope_two_children_and_stmts() {
    let printed = parse_ok(&wrapped(
        "  fn f (cancel c: CancelToken, x: Int) -> Int effects none do\n    scope s fail_fast timeout 1 seconds cancel c do\n      let y: Int = x add 1\n      task t1 do\n        ret unit\n      end\n      task t2 do\n        ret unit\n      end\n      join\n    end\n    ret x\n  end\n",
    ));
    assert!(printed.contains("      let y: Int = x add 1"));
    assert_eq!(printed.matches("task ").count(), 2);
}

#[test]
fn positive_checkpoint_uses_scope_cancel_token() {
    let printed = parse_ok(&wrapped(
        "  fn f () -> Int effects none do\n    scope s fail_fast timeout 2 seconds cancel scoped do\n      checkpoint scoped\n      join\n    end\n    ret 1\n  end\n",
    ));
    assert!(printed.contains("checkpoint scoped"));
}

#[test]
fn positive_atomic_seq_load_store_cas() {
    let printed = parse_ok(&wrapped(
        "  fn f (c: atomic Int) -> Int effects none do\n    let old: Int = atomic seq load c\n    atomic seq store c = 2\n    let ok: Bool = atomic seq cas c 1 2\n    ret old\n  end\n",
    ));
    assert!(printed.contains("let old: Int = atomic seq load c"));
    assert!(printed.contains("atomic seq store c = 2"));
    assert!(printed.contains("let ok: Bool = atomic seq cas c 1 2"));
}

#[test]
fn positive_atomic_relaxed_load_store_cas() {
    let printed = parse_ok(&wrapped(
        "  record slot { n: atomic Int }\n  fn f (s: slot) -> Int effects none do\n    let old: Int = atomic relaxed load s.n\n    atomic relaxed store s.n = 9\n    let ok: Bool = atomic relaxed cas s.n old 9\n    ret old\n  end\n",
    ));
    assert!(printed.contains("let old: Int = atomic relaxed load s.n"));
    assert!(printed.contains("atomic relaxed store s.n = 9"));
    assert!(printed.contains("let ok: Bool = atomic relaxed cas s.n old 9"));
}

#[test]
fn positive_atomic_parenthesized_form_still_parses() {
    let printed = parse_ok(&wrapped(
        "  fn f (x: Int) -> Int effects none do\n    ret atomic(x add 1)\n  end\n",
    ));
    assert!(printed.contains("ret atomic (x add 1)"));
}

#[test]
fn positive_low_level_block_at_module_top_level() {
    let printed = parse_ok(&wrapped(
        "  low_level do\n    fn raw_op (x: Int) -> Int effects none do\n      ret x\n    end\n    record raw_cell { v: Int }\n  end\n",
    ));
    assert!(printed.contains("low_level do"));
    assert!(printed.contains("    fn raw_op (x: Int) -> Int effects none do"));
    assert!(printed.contains("    record raw_cell { v: Int }"));
}

#[test]
fn positive_low_level_block_with_const_and_export() {
    let printed = parse_ok(&wrapped(
        "  low_level do\n    const raw_n: Int = 3 budget 10\n    export version 1 fn raw_e () -> Int effects none do\n      ret raw_n\n    end\n  end\n",
    ));
    assert!(printed.contains("    const raw_n: Int = 3 budget 10"));
    assert!(printed.contains("    export version 1 fn raw_e () -> Int effects none do"));
}

#[test]
fn positive_combined_program_canonical_idempotent() {
    let source = wrapped(
        "  record cell { v: atomic Int }\n  low_level do\n    fn raw_add (x: Int) -> Int effects none do\n      ret x add 1\n    end\n  end\n  fn keep [t] [region r, region s] (allocator a: Allocator, cancel tok: CancelToken, x: borrow r mut t) -> borrow r t effects none do\n    let c: cell = { v: 1 }\n    checkpoint tok\n    arena ar alloc a do\n      let p: cell = alloc a cell\n    end\n    region rg alloc a do\n      let q: cell = alloc a cell\n    end\n    scope work fail_fast timeout 100 milliseconds cancel tok do\n      task t1 do\n        let z: Int = atomic seq load c.v\n        atomic relaxed store c.v = 2\n        let ok: Bool = atomic seq cas c.v 1 2\n        checkpoint tok\n      end\n      task t2 do\n        ret unit\n      end\n      join\n    end\n    ret x\n  end\n  fn global (x: borrow static Int) -> borrow static Int effects none do\n    ret x\n  end\n",
    );
    let first = parse_ok(&source);
    let again = parse_ok(&first);
    assert_eq!(first, again);
}

#[test]
fn negative_scope_missing_policy_after_timeout() {
    let source = wrapped(
        "  fn f (cancel tok: CancelToken) -> Int effects none do\n    scope s timeout 5 seconds cancel tok do\n      join\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-MISSING-SCOPE-POLICY");
    let diag = &diags[0];
    assert_eq!(
        diag.expected,
        vec!["fail_fast".to_string(), "collect_all".to_string()]
    );
    assert_eq!(diag.actual, "timeout");
    let rem = diag.remediation.as_ref().expect("remediation");
    assert_eq!(rem.replacement, "fail_fast");
    assert_eq!(rem.applicability, "MachineApplicable");
}

#[test]
fn negative_scope_missing_timeout() {
    let source = wrapped(
        "  fn f (cancel tok: CancelToken) -> Int effects none do\n    scope s fail_fast cancel tok do\n      join\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-MISSING-SCOPE-TIMEOUT");
    assert_eq!(diags[0].actual, "cancel");
}

#[test]
fn negative_scope_timeout_invalid_unit() {
    let source = wrapped(
        "  fn f (cancel tok: CancelToken) -> Int effects none do\n    scope s fail_fast timeout 5 minutes cancel tok do\n      join\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-SCOPE-TIMEOUT-INVALID");
    assert_eq!(diags[0].actual, "minutes");
}

#[test]
fn negative_scope_timeout_zero_duration() {
    let source = wrapped(
        "  fn f (cancel tok: CancelToken) -> Int effects none do\n    scope s fail_fast timeout 0 seconds cancel tok do\n      join\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-SCOPE-TIMEOUT-INVALID");
    assert_eq!(diags[0].actual, "0");
}

#[test]
fn negative_scope_missing_join() {
    let source = wrapped(
        "  fn f (cancel tok: CancelToken) -> Int effects none do\n    scope s fail_fast timeout 5 seconds cancel tok do\n      task t1 do\n        ret unit\n      end\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-MISSING-SCOPE-JOIN");
    assert_eq!(
        diags[0].expected,
        vec!["the keyword \"join\" on its own line before \"end\"".to_string()]
    );
    assert_eq!(diags[0].actual, "end");
    let rem = diags[0].remediation.as_ref().expect("remediation");
    assert_eq!(rem.replacement, "join");
    assert_eq!(rem.applicability, "MachineApplicable");
}

#[test]
fn negative_atomic_tier_invalid_acquire() {
    let source = wrapped(
        "  fn f (c: atomic Int) -> Int effects none do\n    let x: Int = atomic acquire load c\n    ret x\n  end\n",
    );
    let diags = parse_err(&source, "SYN-ATOMIC-TIER-INVALID");
    assert_eq!(
        diags[0].expected,
        vec!["seq".to_string(), "relaxed".to_string()]
    );
    assert_eq!(diags[0].actual, "acquire");
}

#[test]
fn negative_atomic_store_requires_equals() {
    let source = wrapped(
        "  fn f (c: atomic Int) -> Unit effects none do\n    atomic seq store c 2\n    ret unit\n  end\n",
    );
    let diags = parse_err(&source, "SYN-EXPECTED-TOKEN");
    assert_eq!(diags[0].expected, vec!["=".to_string()]);
}

#[test]
fn negative_alloc_missing_allocator() {
    let source = wrapped(
        "  record cell { v: Int }\n  fn f () -> cell effects none do\n    ret alloc Int\n  end\n",
    );
    let diags = parse_err(&source, "SYN-MISSING-ALLOCATOR");
    assert_eq!(diags[0].actual, "Int");
    assert!(diags[0]
        .constraints
        .iter()
        .any(|c| c.contains("explicit allocator")));
}

#[test]
fn negative_low_level_inside_function() {
    let source = wrapped(
        "  fn f () -> Int effects none do\n    low_level do\n      ret 1\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-LOW-LEVEL-MISPLACED");
    assert_eq!(diags[0].actual, "low_level");
}

#[test]
fn negative_low_level_nested_in_low_level() {
    let source = wrapped(
        "  low_level do\n    low_level do\n      fn raw () -> Int effects none do\n        ret 1\n      end\n    end\n  end\n",
    );
    let diags = parse_err(&source, "SYN-LOW-LEVEL-MISPLACED");
    assert_eq!(diags[0].actual, "low_level");
}

#[test]
fn negative_task_outside_scope() {
    let source = wrapped(
        "  fn f () -> Int effects none do\n    task orphan do\n      ret unit\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-TASK-OUTSIDE-SCOPE");
    assert_eq!(diags[0].actual, "task");
}

#[test]
fn negative_checkpoint_undeclared_cancel_token() {
    let source = wrapped(
        "  fn f () -> Int effects none do\n    scope s fail_fast timeout 1 seconds cancel tok do\n      checkpoint other\n      join\n    end\n    ret 1\n  end\n",
    );
    let diags = parse_err(&source, "SYN-CANCEL-TOKEN-UNDECLARED");
    assert_eq!(diags[0].actual, "other");
}

#[test]
fn negative_arena_missing_allocator_clause() {
    let source = wrapped(
        "  fn f () -> Int effects none do\n    arena ar do\n      ret 1\n    end\n    ret 1\n  end\n",
    );
    parse_err(&source, "SYN-EXPECTED-TOKEN");
}

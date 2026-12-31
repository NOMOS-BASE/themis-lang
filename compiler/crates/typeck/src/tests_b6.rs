// SPDX-License-Identifier: Apache-2.0

//! Stage B WP-07b tests: region/arena escape (`RGN-*`, category `region`),
//! structured scope policy/timeout/cancel/join (`SCP-*`, category `scope`),
//! sibling-task data races (`SCP-DATA-RACE`, category `scope`), parser-owned
//! syntax diagnostics (`SYN-*`, category `syntax`), and typed-model
//! preservation of the Stage B constructs.

use themis_parser::parse_module;

use crate::tests::{assert_ok, check, module};
use crate::{
    check_module_typed, check_source, Prim, Ty, TypedExprKind, TypedIdentTarget, TypedStmtKind,
    TypedTimeoutClause,
};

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
                "type" | "ownership" | "borrow" | "region" | "scope" | "syntax"
            ),
            "unexpected category {} for {}",
            diag.category,
            diag.code
        );
    }
    assert!(r.diagnostic_codes.contains(&code.to_string()));
    assert!(r.diagnostic_codes.windows(2).all(|w| w[0] < w[1]));
}

fn assert_syntax_code(items: &str, code: &str) {
    let src = module(items);
    let r = check_source("test.themis", &src);
    assert!(!r.ok, "expected syntax rejection with {}", code);
    let found = r.diagnostics.iter().find(|d| d.code == code);
    assert!(
        found.is_some(),
        "expected {} got {:?}",
        code,
        r.diagnostic_codes
    );
    assert_eq!(found.expect("diagnostic").category, "syntax");
    assert_code_in(items, code, "syntax");
}

const RGN: &str = "region";
const SCP: &str = "scope";

// ---------------------------------------------------------------------------
// Positive cases
// ---------------------------------------------------------------------------

#[test]
fn positive_region_block_alloc_borrow_handle() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let p: pt = alloc heap pt
      let b: borrow rr pt = borrow rr p
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_arena_block() {
    assert_ok(&module(
        r#"  record pt { x: Int, y: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    arena ar alloc heap do
      let p: pt = alloc heap pt
      let b: borrow ar pt = borrow ar p
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_borrow_inside_region_shorter_lifetime() {
    assert_ok(&module(
        r#"  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let p: Int = alloc heap Int
      let b: borrow rr Int = borrow rr p
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_region_handle_param_signature() {
    assert_ok(&module(
        r#"  fn keep (region rh: Region, allocator heap: Allocator) -> Int effects none do
    ret 1
  end"#,
    ));
}

#[test]
fn positive_allocator_let_binding() {
    assert_ok(&module(
        r#"  record pt { x: Int }
  fn f (heap: Allocator) -> Int effects memory_mutate do
    let local_heap: Allocator = heap
    region rr alloc local_heap do
      let p: pt = alloc local_heap pt
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_structured_scope_two_tasks_join_fail_fast_ms() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken, x: Int) -> Unit effects cancel do
    scope s fail_fast timeout 100 milliseconds cancel tok do
      let y: Int = x add 1
      task t1 do
        let a: Int = x
        ret unit
      end
      task t2 do
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_scope_collect_all_seconds() {
    assert_ok(&module(
        r#"  fn run (cancel c: CancelToken) -> Unit effects cancel do
    scope s collect_all timeout 5 seconds cancel c do
      task t1 do
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_legacy_scope_compat() {
    assert_ok(&module(
        r#"  fn f () -> Int effects none do
    scope s do
      let x: Int = 1
    end
    ret 2
  end"#,
    ));
}

#[test]
fn positive_atomic_seq_load_store_cas() {
    assert_ok(&module(
        r#"  fn f (cell: atomic Int) -> Int effects memory_mutate do
    atomic seq store cell = 1
    let old: Int = atomic seq load cell
    let ok: Bool = atomic seq cas cell old 2
    ret old
  end"#,
    ));
}

#[test]
fn positive_atomic_relaxed_load_store_cas() {
    assert_ok(&module(
        r#"  record slot { n: atomic Int }
  fn f (s: slot) -> Int effects memory_mutate do
    atomic relaxed store s.n = 9
    let old: Int = atomic relaxed load s.n
    let ok: Bool = atomic relaxed cas s.n old 9
    ret old
  end"#,
    ));
}

#[test]
fn positive_cancel_token_threaded() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope s fail_fast timeout 1 seconds cancel tok do
      task child do
        checkpoint tok
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_data_race_free_siblings_reading_shared_param() {
    assert_ok(&module(
        r#"  fn run (x: Int, cancel tok: CancelToken) -> Unit effects cancel do
    scope s fail_fast timeout 10 milliseconds cancel tok do
      task t1 do
        let a: Int = x
        ret unit
      end
      task t2 do
        let b: Int = x
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_data_race_free_siblings_atomic_stores() {
    assert_ok(&module(
        r#"  fn run (cell: atomic Int, cancel tok: CancelToken) -> Unit effects cancel, memory_mutate do
    scope s fail_fast timeout 10 milliseconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      task t2 do
        atomic relaxed store cell = 2
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_nested_region_blocks() {
    assert_ok(&module(
        r#"  record pt { x: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    region outer alloc heap do
      let p: pt = alloc heap pt
      region inner alloc heap do
        let q: pt = alloc heap pt
        let b: borrow inner pt = borrow inner q
        ret 1
      end
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_alloc_allocator_typed_param_no_modifier() {
    assert_ok(&module(
        r#"  record pt { x: Int }
  fn f (heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let p: pt = alloc heap pt
      ret 1
    end
  end"#,
    ));
}

#[test]
fn positive_typed_model_preserves_stage_b_constructs() {
    let items = r#"  record cell { v: Int }
  fn go (allocator heap: Allocator, cancel tok: CancelToken) -> Unit effects cancel, memory_mutate do
    arena ar alloc heap do
      let p: cell = alloc heap cell
      scope s collect_all timeout 3 seconds cancel tok do
        task child do
          checkpoint tok
        end
        join
      end
      ret unit
    end
  end"#;
    let src = module(items);
    let parsed = parse_module(src.as_bytes(), "test.themis");
    assert!(parsed.ok, "parse diagnostics: {:?}", parsed.diagnostics);
    let ast = parsed.module.expect("module");
    let checked = check_module_typed(&ast);
    assert!(
        checked.result.ok,
        "diagnostics: {:?}",
        checked
            .result
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let typed = checked.typed.expect("typed module");
    let go = typed
        .functions
        .iter()
        .find(|f| f.name == "go")
        .expect("go fn");
    let region = match &go.body.stmts[0].kind {
        TypedStmtKind::Region {
            name,
            alloc,
            arena,
            body,
        } => {
            assert_eq!(name, "ar");
            assert_eq!(alloc, "heap");
            assert!(*arena);
            body
        }
        other => panic!("expected region, got {:?}", other),
    };
    let cell_ty = Ty::Record(vec![("v".to_string(), Ty::Prim(Prim::Int))]);
    match &region[0].kind {
        TypedStmtKind::Let { value, ty, .. } => {
            assert_eq!(ty, &cell_ty);
            assert_eq!(value.ty, cell_ty);
            match &value.kind {
                TypedExprKind::Alloc {
                    allocator,
                    allocator_target,
                    ty,
                } => {
                    assert_eq!(allocator, "heap");
                    assert_eq!(ty, &cell_ty);
                    assert!(matches!(
                        allocator_target,
                        TypedIdentTarget::Local { name, .. } if name == "heap"
                    ));
                }
                other => panic!("expected alloc expr, got {:?}", other),
            }
        }
        other => panic!("expected let, got {:?}", other),
    }
    let scope_body = match &region[1].kind {
        TypedStmtKind::Scope {
            name,
            policy,
            timeout,
            cancel_token,
            body,
        } => {
            assert_eq!(name, "s");
            assert_eq!(policy.as_deref(), Some("collect_all"));
            assert_eq!(
                timeout,
                &Some(TypedTimeoutClause {
                    value: "3".to_string(),
                    unit: "seconds".to_string(),
                })
            );
            assert_eq!(cancel_token.as_deref(), Some("tok"));
            body
        }
        other => panic!("expected scope, got {:?}", other),
    };
    match &scope_body[0].kind {
        TypedStmtKind::Task { name, body } => {
            assert_eq!(name, "child");
            match &body[0].kind {
                TypedStmtKind::Checkpoint { token } => assert_eq!(token, "tok"),
                other => panic!("expected checkpoint, got {:?}", other),
            }
        }
        other => panic!("expected task, got {:?}", other),
    }
}

// ---------------------------------------------------------------------------
// Negative region / arena cases
// ---------------------------------------------------------------------------

#[test]
fn negative_region_escape_let_static_borrow() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let p: pt = alloc heap pt
      let g: borrow static pt = borrow rr p
      ret 1
    end
  end"#,
        "RGN-ESCAPE",
        RGN,
    );
}

#[test]
fn negative_region_escape_assign_static_binding() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn f (p: borrow static pt, allocator heap: Allocator) -> Int effects memory_mutate do
    let mut g: borrow static pt = p
    region rr alloc heap do
      let q: pt = alloc heap pt
      g = borrow rr q
      ret 1
    end
  end"#,
        "RGN-ESCAPE",
        RGN,
    );
}

#[test]
fn negative_region_escape_return_allocated() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn f (allocator heap: Allocator) -> pt effects memory_mutate do
    region rr alloc heap do
      let p: pt = alloc heap pt
      ret p
    end
  end"#,
        "RGN-ESCAPE",
        RGN,
    );
}

#[test]
fn negative_region_escape_call_outer_region() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn take [region a] (b: borrow a pt) -> Int effects none do
    ret 1
  end
  fn f [region a] (allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let p: pt = alloc heap pt
      let b: borrow rr pt = borrow rr p
      let n: Int = take(b)
      ret n
    end
  end"#,
        "RGN-ESCAPE",
        RGN,
    );
}

#[test]
fn negative_region_escape_assign_outer_binding() {
    assert_code_in(
        r#"  record pt { x: Int, y: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    let mut g: pt = { x: 1, y: 2 }
    region rr alloc heap do
      let p: pt = alloc heap pt
      let b: borrow rr pt = borrow rr p
      g = b
      ret 1
    end
  end"#,
        "RGN-ESCAPE",
        RGN,
    );
}

#[test]
fn negative_region_escape_arena_return() {
    assert_code_in(
        r#"  record cell { v: Int }
  fn f (allocator heap: Allocator) -> cell effects memory_mutate do
    arena ar alloc heap do
      let p: cell = alloc heap cell
      ret p
    end
  end"#,
        "RGN-ESCAPE",
        RGN,
    );
}

#[test]
fn negative_region_escape_return_record_of_borrow() {
    assert_code_in(
        r#"  record pt { x: Int }
  record view [region rr] { item: borrow rr pt }
  fn f (allocator heap: Allocator) -> view effects memory_mutate do
    region rr alloc heap do
      let p: pt = alloc heap pt
      let v: view = { item: borrow rr p }
      ret v
    end
  end"#,
        "RGN-ESCAPE",
        RGN,
    );
}

#[test]
fn negative_allocator_mismatched() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn f (allocator a: Allocator, allocator b: Allocator) -> Int effects memory_mutate do
    region rr alloc a do
      let p: pt = alloc b pt
      ret 1
    end
  end"#,
        "RGN-ALLOCATOR-MISMATCH",
        RGN,
    );
}

#[test]
fn negative_allocator_region_undeclared() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn f (allocator heap: Allocator) -> Int effects memory_mutate do
    region rr alloc ghost do
      let p: pt = alloc ghost pt
      ret 1
    end
  end"#,
        "RGN-ALLOCATOR-MISMATCH",
        RGN,
    );
}

#[test]
fn negative_allocator_alloc_outside_block() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn f (allocator heap: Allocator) -> pt effects memory_mutate do
    ret alloc heap pt
  end"#,
        "RGN-ALLOCATOR-MISMATCH",
        RGN,
    );
}

#[test]
fn negative_allocator_non_allocator_local() {
    assert_code_in(
        r#"  record pt { x: Int }
  fn f (n: Int) -> Int effects memory_mutate do
    region rr alloc n do
      let p: pt = alloc n pt
      ret 1
    end
  end"#,
        "RGN-ALLOCATOR-MISMATCH",
        RGN,
    );
}

// ---------------------------------------------------------------------------
// Parser-owned syntax cases (category syntax)
// ---------------------------------------------------------------------------

#[test]
fn syntax_missing_allocator() {
    assert_syntax_code(
        r#"  record cell { v: Int }
  fn f () -> cell effects none do
    let x: cell = alloc Int
    ret x
  end"#,
        "SYN-MISSING-ALLOCATOR",
    );
}

#[test]
fn syntax_missing_scope_policy() {
    assert_syntax_code(
        r#"  fn f (cancel tok: CancelToken) -> Int effects none do
    scope s timeout 5 seconds cancel tok do
      join
    end
    ret 1
  end"#,
        "SYN-MISSING-SCOPE-POLICY",
    );
}

#[test]
fn syntax_missing_scope_timeout() {
    assert_syntax_code(
        r#"  fn f (cancel tok: CancelToken) -> Int effects none do
    scope s fail_fast cancel tok do
      join
    end
    ret 1
  end"#,
        "SYN-MISSING-SCOPE-TIMEOUT",
    );
}

#[test]
fn syntax_missing_scope_join() {
    assert_syntax_code(
        r#"  fn f (cancel tok: CancelToken) -> Int effects none do
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        ret unit
      end
    end
    ret 1
  end"#,
        "SYN-MISSING-SCOPE-JOIN",
    );
}

#[test]
fn syntax_task_outside_scope() {
    assert_syntax_code(
        r#"  fn f () -> Int effects none do
    task orphan do
      ret unit
    end
    ret 1
  end"#,
        "SYN-TASK-OUTSIDE-SCOPE",
    );
}

#[test]
fn syntax_atomic_tier_invalid() {
    assert_syntax_code(
        r#"  fn f (cell: atomic Int) -> Int effects none do
    let old: Int = atomic acquire load cell
    ret old
  end"#,
        "SYN-ATOMIC-TIER-INVALID",
    );
}

#[test]
fn syntax_excluded_construct_spawn() {
    assert_syntax_code(
        r#"  fn f () -> Int effects none do
    spawn worker
    ret 1
  end"#,
        "SYN-EXCLUDED-CONSTRUCT",
    );
}

#[test]
fn syntax_cancel_token_nested_outside_scope() {
    assert_syntax_code(
        r#"  fn f (cancel tok: CancelToken) -> Int effects none do
    scope outer fail_fast timeout 1 seconds cancel tok do
      scope inner fail_fast timeout 1 seconds cancel inner_tok do
        join
      end
      checkpoint inner_tok
      join
    end
    ret 1
  end"#,
        "SYN-CANCEL-TOKEN-UNDECLARED",
    );
}

// ---------------------------------------------------------------------------
// Negative scope / join / cancel cases
// ---------------------------------------------------------------------------

#[test]
fn negative_join_escape_after_scope() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope s fail_fast timeout 1 seconds cancel tok do
      task child do
        ret unit
      end
      join
    end
    let x: Int = child
    ret unit
  end"#,
        "SCP-JOIN-ESCAPE",
        SCP,
    );
}

#[test]
fn negative_join_escape_other_scope() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope s1 fail_fast timeout 1 seconds cancel tok do
      task child do
        ret unit
      end
      join
    end
    scope s2 fail_fast timeout 1 seconds cancel tok do
      let x: Int = child
      join
    end
    ret unit
  end"#,
        "SCP-JOIN-ESCAPE",
        SCP,
    );
}

#[test]
fn negative_cancel_token_not_declared() {
    assert_code_in(
        r#"  fn run () -> Unit effects none do
    scope s fail_fast timeout 1 seconds cancel ghost do
      join
    end
    ret unit
  end"#,
        "SCP-CANCEL-MISUSE",
        SCP,
    );
}

#[test]
fn negative_cancel_param_missing_cancel_effect() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects none do
    scope s fail_fast timeout 1 seconds cancel tok do
      join
    end
    ret unit
  end"#,
        "SCP-CANCEL-MISUSE",
        SCP,
    );
}

#[test]
fn negative_checkpoint_missing_cancel_effect() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects none do
    checkpoint tok
    ret unit
  end"#,
        "SCP-CANCEL-MISUSE",
        SCP,
    );
}

// ---------------------------------------------------------------------------
// Negative data-race cases
// ---------------------------------------------------------------------------

#[test]
fn negative_data_race_two_nonatomic_writes_shared() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared = 1
        ret unit
      end
      task t2 do
        shared = 2
        ret unit
      end
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_write_read_shared() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared = 1
        ret unit
      end
      task t2 do
        let v: Int = shared
        ret unit
      end
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_atomic_store_vs_nonatomic_read() {
    assert_code_in(
        r#"  fn run (cell: atomic Int, cancel tok: CancelToken) -> Unit effects cancel, memory_mutate do
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      task t2 do
        let v: atomic Int = cell
        ret unit
      end
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_both_write_field() {
    assert_code_in(
        r#"  record boxed { n: Int }
  fn run (b: boxed, cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: boxed = b
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared.n = 1
        ret unit
      end
      task t2 do
        shared.n = 2
        ret unit
      end
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_task_vs_parent_two_writes() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared = 1
        ret unit
      end
      shared = 2
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_task_vs_parent_write_read() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared = 1
        ret unit
      end
      let v: Int = shared
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_task_vs_parent_field_write() {
    assert_code_in(
        r#"  record boxed { n: Int }
  fn run (b: boxed, cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: boxed = b
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared.n = 1
        ret unit
      end
      shared.n = 2
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_outer_task_vs_nested_scope_task() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope outer fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared = 1
        ret unit
      end
      scope inner fail_fast timeout 1 seconds cancel tok do
        task t2 do
          shared = 2
          ret unit
        end
        join
      end
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn negative_data_race_outer_task_read_vs_nested_scope_task_write() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope outer fail_fast timeout 1 seconds cancel tok do
      task t1 do
        let v: Int = shared
        ret unit
      end
      scope inner fail_fast timeout 1 seconds cancel tok do
        task t2 do
          shared = 2
          ret unit
        end
        join
      end
      join
    end
    ret unit
  end"#,
        "SCP-DATA-RACE",
        SCP,
    );
}

#[test]
fn positive_nested_scope_atomic_tasks_ok() {
    assert_ok(&module(
        r#"  fn run (cell: atomic Int, cancel tok: CancelToken) -> Unit effects cancel, memory_mutate do
    scope outer fail_fast timeout 1 seconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      scope inner fail_fast timeout 1 seconds cancel tok do
        task t2 do
          atomic relaxed store cell = 2
          ret unit
        end
        join
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_nested_scope_disjoint_places_ok() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut left: Int = 0
    let mut right: Int = 0
    scope outer fail_fast timeout 1 seconds cancel tok do
      task t1 do
        left = 1
        ret unit
      end
      scope inner fail_fast timeout 1 seconds cancel tok do
        task t2 do
          right = 2
          ret unit
        end
        join
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_nested_scope_before_outer_task_is_ordered() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope outer fail_fast timeout 1 seconds cancel tok do
      scope inner fail_fast timeout 1 seconds cancel tok do
        task t2 do
          shared = 2
          ret unit
        end
        join
      end
      task t1 do
        shared = 1
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_parent_write_before_spawn_is_ordered() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope s fail_fast timeout 1 seconds cancel tok do
      shared = 1
      task t1 do
        shared = 2
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_parent_local_let_not_shared() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared = 1
        ret unit
      end
      let tmp: Int = 3
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_siblings_disjoint_places_ok() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut shared: Int = 0
    let mut other: Int = 0
    scope s fail_fast timeout 1 seconds cancel tok do
      task t1 do
        shared = 1
        ret unit
      end
      task t2 do
        other = 2
        ret unit
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn negative_forged_derived_cancel_token_rejected() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope outer fail_fast timeout 1 milliseconds cancel tok do
      scope inner fail_fast timeout 1 milliseconds cancel tok_9 do
        join
      end
      join
    end
    ret unit
  end"#,
        "SCP-CANCEL-MISUSE",
        SCP,
    );
}

#[test]
fn negative_forged_derived_cancel_token_skips_sequence() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope outer fail_fast timeout 1 milliseconds cancel tok do
      scope inner1 fail_fast timeout 1 milliseconds cancel tok_2 do
        scope inner2 fail_fast timeout 1 milliseconds cancel tok_4 do
          join
        end
        join
      end
      join
    end
    ret unit
  end"#,
        "SCP-CANCEL-MISUSE",
        SCP,
    );
}

#[test]
fn positive_canonical_derived_cancel_token_accepted() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope outer fail_fast timeout 1 milliseconds cancel tok do
      scope inner fail_fast timeout 1 milliseconds cancel tok_2 do
        join
      end
      join
    end
    ret unit
  end"#,
    ));
}

#[test]
fn positive_task_body_ret_unit_in_int_fn() {
    assert_ok(&module(
        r#"  fn run (cancel tok: CancelToken) -> Int effects cancel do
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      join
    end
    ret 1
  end"#,
    ));
}

#[test]
fn negative_task_body_ret_wrong_type() {
    assert_code_in(
        r#"  fn run (cancel tok: CancelToken) -> Int effects cancel do
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret true
      end
      join
    end
    ret 1
  end"#,
        "TYP-RETURN-MISMATCH",
        "type",
    );
}

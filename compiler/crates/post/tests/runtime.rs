// SPDX-License-Identifier: Apache-2.0

//! Integration tests for the `themis-post` runtime: effect handlers execute
//! real replay-based multi-shot semantics and detached tasks execute on real
//! threads that are joined with real joins.

use themis_post::{run_source, Limits, Options, Value};

fn run(source: &str) -> themis_post::RunReport {
    run_source(source, &Options::default(), "test")
}

fn module(body: &str) -> String {
    format!(
        "module m id \"themis.post.test\" generation 1 aliasing tree_borrows do\n{}\nend\n",
        body
    )
}

#[test]
fn multishot_handler_replays_with_recorded_returns() {
    let report = run(&module(
        r#"
  effect Choice do
    fn flip() -> Int effects none
  end
  fn main() -> Int effects none do
    let total = handler (perform flip() add perform flip() mul 2) with { return x -> x, flip() -> resume(0) add resume(1) }
    ret total
  end
"#,
    ));
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.result, Some(Value::Int(6)));
    assert_eq!(report.stats.handler_frames, 1);
    assert_eq!(report.stats.handler_dispatches, 3);
    assert_eq!(report.stats.resumes, 6);
    assert_eq!(report.stats.replay_runs, 6);
    assert_eq!(report.stats.replay_recorded_returns, 4);
    assert_eq!(report.stats.handler_aborts, 0);
}

#[test]
fn abortive_clause_returns_its_value_without_return_clause() {
    let report = run(&module(
        r#"
  effect Fail do
    fn fail() -> Int effects none
  end
  fn main() -> Int effects none do
    let answer = handler (10 add perform fail()) with { return x -> x, fail() -> 99 }
    ret answer
  end
"#,
    ));
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.result, Some(Value::Int(99)));
    assert_eq!(report.stats.handler_aborts, 1);
    assert_eq!(report.stats.resumes, 0);
    assert_eq!(report.stats.replay_runs, 0);
}

#[test]
fn nested_handlers_and_outer_dispatch_from_clause() {
    let report = run(&module(
        r#"
  effect Outer do
    fn bump() -> Int effects none
  end
  effect Inner do
    fn ask() -> Int effects none
  end
  fn main() -> Int effects none do
    let answer = handler (handler (perform Inner.ask() add 1) with { return x -> x, ask() -> resume(perform Outer.bump() add 10) }) with { return x -> x, bump() -> resume(5) }
    ret answer
  end
"#,
    ));
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.result, Some(Value::Int(16)));
    assert_eq!(report.stats.handler_frames, 3);
    assert_eq!(report.stats.handler_dispatches, 3);
    assert_eq!(report.stats.resumes, 2);
}

#[test]
fn replay_unsafe_body_is_refused_before_execution() {
    let report = run(&module(
        r#"
  effect Ask do
    fn ask() -> Int effects none
  end
  fn main() -> Int effects none do
    let answer = handler (perform ask() add join_tasks()) with { return x -> x, ask() -> resume(1) }
    ret answer
  end
"#,
    ));
    assert!(!report.ok);
    let error = report.error.expect("runtime error");
    assert_eq!(error.code, "POST-RUN-REPLAY-UNSAFE");
    assert_eq!(report.stats.replay_runs, 0);
}

#[test]
fn effect_structure_is_validated_before_execution() {
    let report = run(&module(
        r#"
  effect A do
    fn op() -> Int effects none
  end
  effect B do
    fn op() -> Int effects none
  end
  fn main() -> Int effects none do
    ret perform op()
  end
"#,
    ));
    assert!(!report.ok);
    assert_eq!(report.phase, "validate");
    assert_eq!(
        report.error.expect("error").code,
        "POST-RUN-AMBIGUOUS-EFFECT-OP"
    );
}

#[test]
fn detached_tasks_run_concurrently_and_are_really_joined() {
    let report = run(&module(
        r#"
  fn main() -> Int effects none do
    let mut a = 0
    let mut b = 0
    detached task t1 do
      sleep_ms(40)
      a = 1
      ret unit
    end
    detached task t2 do
      sleep_ms(40)
      b = 1
      ret unit
    end
    let n = join_tasks()
    ret a add b add n
  end
"#,
    ));
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.result, Some(Value::Int(4)));
    assert_eq!(report.tasks.len(), 2);
    assert_eq!(report.stats.tasks_spawned, 2);
    assert_eq!(report.stats.tasks_joined, 2);
    assert_eq!(report.stats.task_joins_called, 1);
    let mut threads = vec![report.main_thread.clone()];
    for task in &report.tasks {
        assert_eq!(task.state, "completed");
        assert!(task.joined);
        threads.push(task.thread.clone());
    }
    threads.sort();
    threads.dedup();
    assert_eq!(
        threads.len(),
        3,
        "main and both tasks must be distinct threads: {:?}",
        threads
    );
    // Both 40ms tasks were live at the same time: their intervals overlap, so
    // the runtime did not execute them sequentially.
    let first = &report.tasks[0];
    let second = &report.tasks[1];
    assert!(first.started_us < second.finished_us && second.started_us < first.finished_us);
    assert!(first.finished_us - first.started_us >= 25_000);
    assert!(second.finished_us - second.started_us >= 25_000);
}

#[test]
fn failed_task_propagates_through_real_join() {
    let report = run(&module(
        r#"
  fn main() -> Int effects none do
    detached task bad do
      panic invariant_violation 7
    end
    let n = join_tasks()
    ret n
  end
"#,
    ));
    assert!(!report.ok);
    let error = report.error.expect("error");
    assert_eq!(error.code, "POST-RUN-JOIN-FAILED");
    assert!(error.message.contains("bad#1"));
    let task = &report.tasks[0];
    assert_eq!(task.state, "failed");
    assert!(task.joined);
    assert_eq!(task.error_code.as_deref(), Some("POST-RUN-PANIC"));
}

#[test]
fn program_exit_joins_outstanding_tasks() {
    let report = run(&module(
        r#"
  fn main() -> Int effects none do
    detached task slow do
      sleep_ms(30)
      ret unit
    end
    ret 5
  end
"#,
    ));
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.result, Some(Value::Int(5)));
    assert_eq!(report.stats.task_joins_called, 0);
    assert_eq!(report.stats.tasks_joined, 1);
    assert!(report.tasks[0].joined);
    assert!(report.elapsed_us >= 20_000);
}

#[test]
fn forwarded_operation_replay_safety() {
    // A forwarded operation (an operation performed in the handled body that
    // is claimed by an enclosing handler) is re-dispatched on inner replay.
    // With a replay-pure enclosing clause this is harmless and preserves the
    // deep-handler value.
    let pure = run(&module(
        r#"
  effect Outer do
    fn outer_op() -> Int effects none
  end
  effect Inner do
    fn inner_op() -> Int effects none
  end
  fn main() -> Int effects none do
    let result = handler (handler (perform outer_op() add perform inner_op()) with { return x -> x, inner_op() -> resume(10) add resume(20) }) with { return x -> x, outer_op() -> resume(7) }
    ret result
  end
"#,
    ));
    assert!(pure.ok, "error: {:?}", pure.error);
    assert_eq!(pure.result, Some(Value::Int(44)));

    // When the enclosing clause is not replay-pure (it spawns a detached task
    // through a helper), the inner handler is refused before its body runs so
    // the forwarded dispatch cannot repeat the spawn.
    let impure = run(&module(
        r#"
  effect Outer do
    fn outer_op() -> Int effects none
  end
  effect Inner do
    fn inner_op() -> Int effects none
  end
  fn spawn_and_join() -> Int effects none do
    detached task helper do
      sleep_ms(5)
      ret unit
    end
    ret join_tasks()
  end
  fn main() -> Int effects none do
    let result = handler (handler (perform outer_op() add perform inner_op()) with { return x -> x, inner_op() -> resume(1) add resume(2) }) with { return x -> x, outer_op() -> resume(spawn_and_join()) }
    ret result
  end
"#,
    ));
    assert!(!impure.ok);
    let error = impure.error.expect("error");
    assert_eq!(error.code, "POST-RUN-REPLAY-UNSAFE");
    assert!(error.message.contains("outer_op"));
    assert!(
        impure.tasks.is_empty(),
        "the refused handler must not spawn tasks"
    );
    assert_eq!(impure.stats.tasks_spawned, 0);
    assert_eq!(impure.stats.handler_dispatches, 0);
    assert_eq!(impure.stats.resumes, 0);

    // The check is transitive: a replay-pure middle clause that forwards to an
    // impure outer clause does not launder the side effect.
    let chain = run(&module(
        r#"
  effect Outer do
    fn outer_op() -> Int effects none
  end
  effect Mid do
    fn mid_op() -> Int effects none
  end
  effect Inner do
    fn inner_op() -> Int effects none
  end
  fn spawn_and_join() -> Int effects none do
    detached task helper do
      sleep_ms(5)
      ret unit
    end
    ret join_tasks()
  end
  fn main() -> Int effects none do
    let result = handler (handler (handler (perform mid_op() add perform inner_op()) with { return x -> x, inner_op() -> resume(1) }) with { return x -> x, mid_op() -> resume(perform outer_op()) }) with { return x -> x, outer_op() -> resume(spawn_and_join()) }
    ret result
  end
"#,
    ));
    assert!(!chain.ok);
    let error = chain.error.expect("error");
    assert_eq!(error.code, "POST-RUN-REPLAY-UNSAFE");
    assert!(error.message.contains("mid_op"));
    assert!(chain.tasks.is_empty());
    assert_eq!(chain.stats.handler_dispatches, 0);
}

#[test]
fn type_annotations_are_ignored_and_declassify_is_rejected() {
    // The runtime does not interpret type annotations: secret/refine wrappers
    // and refinement predicates are inert and a dependent fn marker has no
    // effect. IFC is enforced by themis-check, not by this execution tier.
    let typed = run(&module(
        r#"
  dependent fn typed(x: secret Int, y: refine Int where it gt 0) -> refine Int where it ge 0 effects none do
    let local: secret Int = x add y
    ret local
  end
  fn main() -> Int effects none do
    let value: refine Int where it gt 0 = typed(4, 5)
    ret value
  end
"#,
    ));
    assert!(typed.ok, "error: {:?}", typed.error);
    assert_eq!(typed.result, Some(Value::Int(9)));

    // declassify is outside the declared subset and fails when reached.
    let declassified = run(&module(
        r#"
  fn main() -> Int effects none do
    let secret_value: secret Int = 3
    ret declassify secret_value
  end
"#,
    ));
    assert!(!declassified.ok);
    assert_eq!(
        declassified.error.expect("error").code,
        "POST-RUN-UNSUPPORTED"
    );
}

#[test]
fn task_body_must_return_unit_like_the_static_tier() {
    let report = run(&module(
        r#"
  fn main() -> Int effects none do
    detached task t do
      ret 7
    end
    let n = join_tasks()
    ret n
  end
"#,
    ));
    assert!(!report.ok);
    assert_eq!(report.error.expect("error").code, "POST-RUN-JOIN-FAILED");
    assert_eq!(report.tasks[0].state, "failed");
    assert_eq!(
        report.tasks[0].error_code.as_deref(),
        Some("POST-RUN-TASK-RET")
    );
}

#[test]
fn same_block_redeclaration_is_refused_but_parameters_are_assignable() {
    // The duplicate-let check is an execution-time block-scope check (the
    // static tier reports TYP-DUPLICATE-DECL for the same program), so the
    // run phase reports POST-RUN-DUPLICATE-DECL.
    let report = run(&module(
        r#"
  fn main() -> Int effects none do
    let x = 1
    let x = 2
    ret x
  end
"#,
    ));
    assert!(!report.ok);
    assert_eq!(report.error.expect("error").code, "POST-RUN-DUPLICATE-DECL");

    let assignable = run(&module(
        r#"
  fn bump(x: Int) -> Int effects none do
    x = x add 1
    ret x
  end
  fn main() -> Int effects none do
    ret bump(4)
  end
"#,
    ));
    assert!(assignable.ok, "error: {:?}", assignable.error);
    assert_eq!(assignable.result, Some(Value::Int(5)));
}

#[test]
fn limits_are_enforced_and_reported() {
    let sentence = module(
        r#"
  effect Flip do
    fn flip() -> Int effects none
  end
  fn main() -> Int effects none do
    let answer = handler (perform flip()) with { return x -> x, flip() -> resume(0) add resume(1) add resume(2) }
    ret answer
  end
"#,
    );
    let mut options = Options::default();
    options.limits.max_resumes = 2;
    let report = run_source(&sentence, &options, "test");
    assert!(!report.ok);
    assert_eq!(report.error.expect("error").code, "POST-RUN-RESUME-LIMIT");
    assert_eq!(report.limits, options.limits);
    assert_eq!(report.limits.max_resumes, 2);
    let limits = Limits::default();
    assert_eq!(limits.max_tasks, 64);
    assert_eq!(limits.max_handler_depth, 64);
}

# Detached-tasks suite feature map

Maps the detached-task requirements of
[`spec/language/themis-post-v1-extensions.md`](../../spec/language/themis-post-v1-extensions.md)
section 7 to the fixtures in `cases/`, the runtime checks in
`compiler/crates/post`, and the crate tests in
`compiler/crates/post/tests/runtime.rs`. Case names match `RESULTS.json` and
`RESULTS.md`; the runner checks that every case name appears in this file.

Runtime semantics and declared limitations are in
[`docs/design/post-v1-runtime-semantics.md`](../../docs/design/post-v1-runtime-semantics.md).

| Requirement | Spec | Suite cases | Rust tests / checks |
|---|---|---|---|
| `detached task NAME do ... end` syntax/AST; every fixture is parse-valid | section 7.1; section 1 | all `d*` cases and all `n*` cases except none (no parse-negative in this suite) | `themis-parse --json --check` on every fixture in the runner |
| Spawn a real OS thread per task; no fake execution | section 7.3 item 1 | `d01_join_tasks_collects_results`, `d02_exit_join_without_explicit_join`, `d03_shared_counter`, `d06_task_runs_on_other_thread`, `d07_nested_tasks`, `d12_join_blocks_until_slow_task`, `d13_eight_tasks`, `d14_resume_in_task_clause` | `detached_tasks_run_concurrently_and_are_really_joined`; runner asserts real `ThreadId`s distinct from `main_thread` and from each other |
| Concurrent execution is real: task intervals overlap and tasks run for the slept duration | section 7.3 item 1; section 7.3 item 6 | `d01_join_tasks_collects_results`, `d03_shared_counter`, `d07_nested_tasks`, `d08_cross_thread_visibility`, `d09_join_twice_returns_zero`, `d13_eight_tasks` | runner `require_overlap`, `min_task_durations_us`; Rust interval-overlap assertion |
| Lexical environment capture at spawn through shared `Arc<Mutex<Value>>` cells | section 7.3 item 2 | `d03_shared_counter`, `d05_task_captures_spawn_environment`, `d06_task_runs_on_other_thread`, `d08_cross_thread_visibility`, `d10_task_uses_handler` | `d05` reads the spawner binding and writes a captured mutable cell; `d03`/`d13` distinct shared cells |
| A binding introduced after the spawn is not in the task's environment (lexical snapshot, not dynamic lookup) | section 7.3 item 2 | `n12_late_binding_unbound_in_task` | task fails `POST-RUN-UNBOUND-IDENT`, propagated as `POST-RUN-JOIN-FAILED` |
| Cross-thread visibility of shared writes while both tasks are live | section 7.3 item 2; section 7.3 memory model | `d08_cross_thread_visibility` | runner asserts overlap and minimum durations; result `seen=1` |
| Task returns `Unit` (non-unit `ret` is `POST-RUN-TASK-RET`); falling off the end yields unit; task record `result` is null for a completed task | section 7.3 item 4 | `d11_task_fallthrough_unit`, `d14_resume_in_task_clause`, `n14_task_non_unit_return` | `task_body_must_return_unit_like_the_static_tier` |
| `join_tasks()` performs a real join of all tasks the calling thread spawned and returns the count; a second call returns 0 | section 7.3 item 3 | `d01_join_tasks_collects_results`, `d07_nested_tasks`, `d09_join_twice_returns_zero`, `d12_join_blocks_until_slow_task` | `detached_tasks_run_concurrently_and_are_really_joined` asserts `tasks_joined`/`task_joins_called`; runner asserts those stats |
| A task joins its own children at task exit | section 7.3 item 3 | `d07_nested_tasks` | parent/child records both joined; two `join_tasks` calls recorded; three distinct real thread identities |
| Program exit joins outstanding tasks (detached lifetime boundary); the run waits for them | section 7.3 item 3 | `d02_exit_join_without_explicit_join`, `n02_task_panic_at_exit`, `n11_task_div_zero_at_exit` | `program_exit_joins_outstanding_tasks` asserts `task_joins_called=0`, `tasks_joined=1` and elapsed time; runner `min_elapsed_us` |
| Failure propagation through the next real join: panic, unhandled `perform`, immutable assignment, step limit, type error, division by zero, resume outside a handler, non-unit return, unbound identifier | section 7.3 item 5 | `n01_task_panic_join_failure`, `n02_task_panic_at_exit`, `n04_unhandled_perform_in_task`, `n07_resume_in_task`, `n08_assign_immutable_in_task`, `n09_task_step_limit`, `n10_task_type_error`, `n11_task_div_zero_at_exit`, `n12_late_binding_unbound_in_task`, `n14_task_non_unit_return` | `failed_task_propagates_through_real_join`; runner asserts task `state`, `error_code`, `joined` and `POST-RUN-JOIN-FAILED` message fragments |
| A failed task is recorded with its error code and is never silently dropped | section 7.3 item 5 | `n01_task_panic_join_failure`, `n02_task_panic_at_exit`, `n04_unhandled_perform_in_task` and the other `n*` task-failure cases | task records include `error.code`; runner `check_tasks` |
| Task budget limit (`--max-tasks`); already-spawned tasks are still joined at exit | section 7.3 limits | `n03_task_limit` | `POST-RUN-TASK-LIMIT`; two completed/joined task records asserted |
| `sleep_ms` limit and bad argument | section 7.3 builtins/limits | `n05_sleep_limit`, `n06_negative_sleep` | `POST-RUN-SLEEP-LIMIT`, `POST-RUN-BAD-ARGUMENT`; `limits_are_enforced_and_reported` |
| Per-thread step budget: a task exhausting its own budget fails while main stays within budget | section 7.3 limits | `n09_task_step_limit` | task error `POST-RUN-STEP-LIMIT`, propagated as `POST-RUN-JOIN-FAILED`; fixture passes `--max-steps 300` |
| Processor: handlers inside a task use the task's own handler stack and resume context | section 7.3 item 1; section 5.3.3 | `d10_task_uses_handler`, `d14_resume_in_task_clause` | handler counters asserted; `resume` in a task without a clause fails (`n07_resume_in_task`) |
| Logical thread id (`thread_id()`) is allocated at spawn time: main is 1, tasks are 2, 3, ... | section 7.3 item 1; section 7.3 builtins | `d01_join_tasks_collects_results`, `d06_task_runs_on_other_thread`, `d07_nested_tasks` | runner/`check_tasks` asserts `logical_thread`; real `ThreadId` asserted separately |
| Same-block duplicate `let` is refused; parameters are assignable | section 7.3 item 2; section 2 of the runtime design | `n13_duplicate_let_same_scope` | `same_block_redeclaration_is_refused_but_parameters_are_assignable` |
| Task body may contain recursive computation and pure helpers | section 7.3 | `d04_task_recursive_compute` | fib(10)=55 stored in shared cell; result 56 |
| Report evidence: `tasks[]` records (`seq`, `name`, `parent`, `logical_thread`, `thread`, `state`, `result`, `error`, `joined`, `started_us`, `finished_us`), `main_thread`, `stats`, `elapsed_us` | section 7.3 item 6; section 7.3 records | every positive case with tasks; runner `check_tasks`; `n03_task_limit` | `cargo test -p themis-post`; runner assertions |

## Not covered by this suite (declared limits)

- **No await/handle/named-join surface**: detached tasks are fire-and-forget;
  joined only by `join_tasks()`, task exit for descendants, or program exit.
- **No structured concurrency**: `scope`/`task`/`join`, cancellation and timeout
  are outside the runtime subset; `scope` statements are `POST-RUN-UNSUPPORTED`.
- **Thread-local effects**: a task has its own handler and resume stacks and
  cannot perform into or resume from a handler on another thread.
- **Per-cell mutex memory model**: no atomics, no Send/Sync/ownership/linearity
  or capability checks across task boundaries; compound read-modify-write
  (`x = x add 1`) is not atomic, and the suite avoids racing compound updates
  (concurrent tasks write distinct cells). User-constructed deadlocks can block
  a real join forever.
- **Static tier**: `themis-check` treats a detached task body as returning Unit
  and does not know the runtime builtins (`TYP-UNKNOWN-NAME`); `themis-lower`
  rejects detached tasks with `unsupported post-V1 construct in V1 TIR
  lowering: ...`. The suite gates on `themis-parse` plus `themis-post-run`, not
  on `themis-check`.
- **TIR lowering, VM/LLVM/native execution, verifier obligations and task
  records persistence**: none; task records are in-memory only.
- **Forwarded-operation replay safety** (effect-handler interaction): covered
  by `tests/effect-handlers` cases `e20_forwarded_outer_pure_clause`,
  `n21_forwarded_outer_impure_clause`, `n22_forwarded_chain_impure_clause`.

# tests/detached-tasks -- run results

## Replay

```
python3 tests/detached-tasks/run_detached_tasks_suite.py
```

## Result

```
ALL 28 CASES PASS
```

- Runtime: `themis-post-run` (package `themis-post`, std-only, `#![forbid(unsafe_code)]`), built release by the runner from `compiler/Cargo.toml` together with `themis-parse`.
- Report schema: `0.1.0` (`themis-post-run --json`). Fixtures: 28 cases (14 positive, 14 negative) under `cases/`.
- `FEATURE-MAP.md` maps the section 7 requirements of `spec/language/themis-post-v1-extensions.md` to cases and crate tests; the runner checks that every case name appears there.
- Every fixture is checked with `themis-parse --json --check` and executed with `themis-post-run --json [--max-* limit ARGS] main.themis`; expected values come from each `cases/<name>/expected.json`.
- Positive cases assert the native-JSON result, task-record facts (name, parent, state, result, joined, logical thread), lower bounds on real task/handler evidence counters, distinct real OS thread identities between `main_thread` and every task (and among tasks), overlapping `[started_us, finished_us]` task intervals for concurrent cases, minimum per-task durations and minimum total elapsed time where recorded.
- Negative cases assert nonzero exit, `ok:false`, the exact `POST-RUN-*` code, message fragments, null result and the failed task records (state, error code, joined) where a task failed.
- Detached semantics: `detached task NAME do ... end` spawns a real OS thread (`std::thread::Builder::spawn`), captures the spawner's environment as shared `Arc<Mutex<Value>>` cells at the spawn point, and is joined only by a real `JoinHandle::join`: through `join_tasks()`, by a task joining its own children at task exit, or by the entry thread joining all outstanding tasks at program exit. A task body returns Unit (`POST-RUN-TASK-RET` otherwise); a late binding is not in the task's captured environment (`POST-RUN-UNBOUND-IDENT`); a same-block redeclaration is `POST-RUN-DUPLICATE-DECL`. Task failures (panic, unhandled perform, type error, limit, immutable assignment, non-unit return, unbound name, resume outside handler) propagate through the next join as `POST-RUN-JOIN-FAILED`; a failed task is never silently dropped.
- Static tier note: `themis-check` has conservative/partial support for the post-V1 forms and reports the runtime builtins as `TYP-UNKNOWN-NAME`; `themis-lower` has no TIR representation for effect declarations. This suite gates on `themis-parse` acceptance and `themis-post-run` behaviour, not on `themis-check` cleanliness (see docs/design/post-v1-runtime-semantics.md section 2.1).

| case | kind | expected | observed | status |
| --- | --- | --- | --- | --- |
| `d01_join_tasks_collects_results` | positive | result=4 | result=4 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 2, "tasks_joined": 2} | pass |
| `d02_exit_join_without_explicit_join` | positive | result=5 | result=5 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `d03_shared_counter` | positive | result=44 | result=44 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 4, "tasks_joined": 4} | pass |
| `d04_task_recursive_compute` | positive | result=56 | result=56 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `d05_task_captures_spawn_environment` | positive | result=11 | result=11 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `d06_task_runs_on_other_thread` | positive | result=1 | result=1 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `d07_nested_tasks` | positive | result=9 | result=9 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 2, "tasks_joined": 2} | pass |
| `d08_cross_thread_visibility` | positive | result=1 | result=1 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 2, "tasks_joined": 2} | pass |
| `d09_join_twice_returns_zero` | positive | result=22 | result=22 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 2, "tasks_joined": 2} | pass |
| `d10_task_uses_handler` | positive | result=11 | result=11 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `d11_task_fallthrough_unit` | positive | result=1 | result=1 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `d12_join_blocks_until_slow_task` | positive | result=2 | result=2 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `d13_eight_tasks` | positive | result=16 | result=16 stats={"handler_frames": 0, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 8, "tasks_joined": 8} | pass |
| `d14_resume_in_task_clause` | positive | result=4 | result=4 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `n01_task_panic_join_failure` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n02_task_panic_at_exit` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n03_task_limit` | negative | POST-RUN-TASK-LIMIT | phase=run error=POST-RUN-TASK-LIMIT | pass |
| `n04_unhandled_perform_in_task` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n05_sleep_limit` | negative | POST-RUN-SLEEP-LIMIT | phase=run error=POST-RUN-SLEEP-LIMIT | pass |
| `n06_negative_sleep` | negative | POST-RUN-BAD-ARGUMENT | phase=run error=POST-RUN-BAD-ARGUMENT | pass |
| `n07_resume_in_task` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n08_assign_immutable_in_task` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n09_task_step_limit` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n10_task_type_error` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n11_task_div_zero_at_exit` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n12_late_binding_unbound_in_task` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |
| `n13_duplicate_let_same_scope` | negative | POST-RUN-DUPLICATE-DECL | phase=run error=POST-RUN-DUPLICATE-DECL | pass |
| `n14_task_non_unit_return` | negative | POST-RUN-JOIN-FAILED | phase=run error=POST-RUN-JOIN-FAILED | pass |

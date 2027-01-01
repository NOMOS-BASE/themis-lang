# tests/effect-handlers -- run results

## Replay

```
python3 tests/effect-handlers/run_effect_handlers_suite.py
```

## Result

```
ALL 42 CASES PASS
```

- Runtime: `themis-post-run` (package `themis-post`, std-only, `#![forbid(unsafe_code)]`), built release by the runner from `compiler/Cargo.toml` together with `themis-parse`.
- Report schema: `0.1.0` (`themis-post-run --json`). Fixtures: 42 cases (20 positive, 22 negative) under `cases/`.
- `FEATURE-MAP.md` maps the section 5 requirements of `spec/language/themis-post-v1-extensions.md` to cases and crate tests; the runner checks that every case name appears there.
- Every fixture is checked with `themis-parse --json --check` and executed with `themis-post-run --json [--max-* limit ARGS] main.themis`; expected values come from each `cases/<name>/expected.json`.
- Positive cases assert the native-JSON result and lower bounds on real handler evidence counters (`handler_frames`, `handler_dispatches`, `handler_aborts`, `resumes`, `replay_runs`, `replay_recorded_returns`); `e17` also asserts the spawned helper task completed, was joined and ran on a distinct real thread identity.
- Negative cases assert nonzero exit, `ok:false`, the exact `POST-RUN-*` code, message fragments, null result and the parser diagnostic for the parse-negative case (`n19`).
- Effect semantics: deep handlers, multi-shot replay-based resumption with a recorded trace, abortive clauses, return clauses, nested handlers, outer-handler dispatch from clauses, and a statically enforced replay-purity precondition (detached task / `join_tasks` / function values in a handled body are refused with `POST-RUN-REPLAY-UNSAFE`).
- Static tier note: `themis-check` has conservative/partial support for the post-V1 forms and reports runtime builtins as `TYP-UNKNOWN-NAME`; `themis-lower` has no TIR representation for effect declarations. This suite gates on `themis-parse` acceptance and `themis-post-run` behaviour, not on `themis-check` cleanliness (see docs/design/post-v1-runtime-semantics.md section 2.1).

| case | kind | expected | observed | status |
| --- | --- | --- | --- | --- |
| `e01_resume_transform` | positive | result=15 | result=15 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e02_multishot_nondeterminism` | positive | result=6 | result=6 stats={"handler_frames": 1, "handler_dispatches": 3, "handler_aborts": 0, "resumes": 6, "replay_runs": 6, "replay_recorded_returns": 4, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e03_abort_clause` | positive | result=99 | result=99 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 1, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e04_return_clause_after_resume` | positive | result=50 | result=50 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e05_nested_handlers` | positive | result=110 | result=110 stats={"handler_frames": 2, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e06_operation_arguments` | positive | result=14 | result=14 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e07_recorded_returns` | positive | result=12 | result=12 stats={"handler_frames": 1, "handler_dispatches": 3, "handler_aborts": 0, "resumes": 6, "replay_runs": 6, "replay_recorded_returns": 4, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e08_clause_capture_and_helper` | positive | result=15 | result=15 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e09_effect_qualified` | positive | result=15 | result=15 stats={"handler_frames": 2, "handler_dispatches": 2, "handler_aborts": 0, "resumes": 2, "replay_runs": 2, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e10_perform_in_helper` | positive | result=21 | result=21 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e11_clause_value_after_resume` | positive | result=12 | result=12 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e12_no_return_clause` | positive | result=7 | result=7 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e13_outer_effect_from_clause` | positive | result=16 | result=16 stats={"handler_frames": 3, "handler_dispatches": 3, "handler_aborts": 0, "resumes": 2, "replay_runs": 2, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e14_repeated_op_trace` | positive | result=32 | result=32 stats={"handler_frames": 1, "handler_dispatches": 2, "handler_aborts": 0, "resumes": 2, "replay_runs": 2, "replay_recorded_returns": 1, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e15_conditional_replay` | positive | result=211 | result=211 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 2, "replay_runs": 2, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e16_return_clause_only` | positive | result=6 | result=6 stats={"handler_frames": 1, "handler_dispatches": 0, "handler_aborts": 0, "resumes": 0, "replay_runs": 0, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e17_clause_spawns_task` | positive | result=6 | result=6 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 1, "tasks_joined": 1} | pass |
| `e18_multishot_two_operations` | positive | result=42 | result=42 stats={"handler_frames": 1, "handler_dispatches": 3, "handler_aborts": 0, "resumes": 4, "replay_runs": 4, "replay_recorded_returns": 2, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e19_resume_in_clause_helper` | positive | result=6 | result=6 stats={"handler_frames": 1, "handler_dispatches": 1, "handler_aborts": 0, "resumes": 1, "replay_runs": 1, "replay_recorded_returns": 0, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `e20_forwarded_outer_pure_clause` | positive | result=44 | result=44 stats={"handler_frames": 5, "handler_dispatches": 6, "handler_aborts": 0, "resumes": 8, "replay_runs": 8, "replay_recorded_returns": 3, "tasks_spawned": 0, "tasks_joined": 0} | pass |
| `n01_unhandled_perform` | negative | POST-RUN-UNHANDLED-PERFORM | phase=run error=POST-RUN-UNHANDLED-PERFORM | pass |
| `n02_replay_unsafe_detached_transitive` | negative | POST-RUN-REPLAY-UNSAFE | phase=run error=POST-RUN-REPLAY-UNSAFE | pass |
| `n03_replay_unsafe_join_tasks` | negative | POST-RUN-REPLAY-UNSAFE | phase=run error=POST-RUN-REPLAY-UNSAFE | pass |
| `n04_replay_unsafe_return_clause` | negative | POST-RUN-REPLAY-UNSAFE | phase=run error=POST-RUN-REPLAY-UNSAFE | pass |
| `n05_replay_unsafe_function_value` | negative | POST-RUN-REPLAY-UNSAFE | phase=run error=POST-RUN-REPLAY-UNSAFE | pass |
| `n06_unknown_effect_op` | negative | POST-RUN-UNKNOWN-EFFECT-OP | phase=validate error=POST-RUN-UNKNOWN-EFFECT-OP | pass |
| `n07_unknown_handler_clause_op` | negative | POST-RUN-UNKNOWN-EFFECT-OP | phase=validate error=POST-RUN-UNKNOWN-EFFECT-OP | pass |
| `n08_ambiguous_effect_op` | negative | POST-RUN-AMBIGUOUS-EFFECT-OP | phase=validate error=POST-RUN-AMBIGUOUS-EFFECT-OP | pass |
| `n09_handler_arity` | negative | POST-RUN-HANDLER-ARITY | phase=validate error=POST-RUN-HANDLER-ARITY | pass |
| `n10_perform_arity` | negative | POST-RUN-EFFECT-ARITY | phase=validate error=POST-RUN-EFFECT-ARITY | pass |
| `n11_duplicate_handler_clause` | negative | POST-RUN-DUPLICATE-HANDLER-CLAUSE | phase=validate error=POST-RUN-DUPLICATE-HANDLER-CLAUSE | pass |
| `n12_resume_outside_handler` | negative | POST-RUN-RESUME-OUTSIDE-HANDLER | phase=run error=POST-RUN-RESUME-OUTSIDE-HANDLER | pass |
| `n13_unknown_effect_qualifier` | negative | POST-RUN-UNKNOWN-EFFECT | phase=validate error=POST-RUN-UNKNOWN-EFFECT | pass |
| `n14_handler_depth_limit` | negative | POST-RUN-HANDLER-DEPTH | phase=run error=POST-RUN-HANDLER-DEPTH | pass |
| `n15_resume_limit` | negative | POST-RUN-RESUME-LIMIT | phase=run error=POST-RUN-RESUME-LIMIT | pass |
| `n16_trace_limit` | negative | POST-RUN-TRACE-LIMIT | phase=run error=POST-RUN-TRACE-LIMIT | pass |
| `n17_resume_in_handler_body` | negative | POST-RUN-RESUME-OUTSIDE-HANDLER | phase=run error=POST-RUN-RESUME-OUTSIDE-HANDLER | pass |
| `n18_type_error_in_handler` | negative | POST-RUN-TYPE | phase=run error=POST-RUN-TYPE | pass |
| `n19_parse_two_return_clauses` | negative | SYN-UNEXPECTED-TOKEN | phase=parse error=None | pass |
| `n20_unhandled_inside_nested_handler` | negative | POST-RUN-UNHANDLED-PERFORM | phase=run error=POST-RUN-UNHANDLED-PERFORM | pass |
| `n21_forwarded_outer_impure_clause` | negative | POST-RUN-REPLAY-UNSAFE | phase=run error=POST-RUN-REPLAY-UNSAFE | pass |
| `n22_forwarded_chain_impure_clause` | negative | POST-RUN-REPLAY-UNSAFE | phase=run error=POST-RUN-REPLAY-UNSAFE | pass |

# Effect-handler suite feature map

Maps the effect-handler requirements of
[`spec/language/themis-post-v1-extensions.md`](../../spec/language/themis-post-v1-extensions.md)
section 5 to the fixtures in `cases/`, the runtime checks in
`compiler/crates/post`, and the crate tests in
`compiler/crates/post/tests/runtime.rs`. Case names match `RESULTS.json` and
`RESULTS.md`; the runner checks that every case name appears in this file.

Runtime semantics and declared limitations are in
[`docs/design/post-v1-runtime-semantics.md`](../../docs/design/post-v1-runtime-semantics.md).

| Requirement | Spec | Suite cases | Rust tests / checks |
|---|---|---|---|
| `effect`, `handler`, `perform`, `resume` syntax and AST mapping; every fixture is parse-valid | section 5.1; section 1 | all `e*` cases; `n19_parse_two_return_clauses` is the parse-negative case | `themis-parse --json --check` on every fixture in the runner |
| Effect-structure validation: declared effect and operation existence, effect qualifier, operation arity, handler clause name, arithmetic-context effect operations | section 5.3.2 | `e06_operation_arguments`, `e09_effect_qualified`, `e14_repeated_op_trace`, `e18_multishot_two_operations`, `n06_unknown_effect_op`, `n07_unknown_handler_clause_op`, `n08_ambiguous_effect_op`, `n09_handler_arity`, `n10_perform_arity`, `n13_unknown_effect_qualifier` | `effect_structure_is_validated_before_execution`; interpreter validation in `eval_handler` / `eval_perform` |
| Duplicate handler clause and handler shape | section 5.3.2 | `n11_duplicate_handler_clause`, `n19_parse_two_return_clauses` | `themis_parser` diagnostic plus interpreter validation |
| Deep handler: `resume(v)` re-runs the handled body and returns the handled result (with the `return` clause applied) | section 5.3.3 items 2 to 3 | `e01_resume_transform`, `e04_return_clause_after_resume`, `e11_clause_value_after_resume`, `e12_no_return_clause`, `e16_return_clause_only` | `multishot_handler_replays_with_recorded_returns`; runner asserts `resumes`, `replay_runs`, `handler_dispatches` lower bounds |
| Multi-shot resumption: a clause resumes more than once; each resumption is an independent replay | section 5.3.3 | `e02_multishot_nondeterminism`, `e07_recorded_returns`, `e14_repeated_op_trace`, `e18_multishot_two_operations`, `e20_forwarded_outer_pure_clause` | `multishot_handler_replays_with_recorded_returns` asserts result 6 and 3 dispatches / 6 resumes / 6 replay runs / 4 recorded returns |
| Recorded-return replay: operations before the resumed index return the recorded result without running the clause | section 5.3.3 | `e02_multishot_nondeterminism`, `e07_recorded_returns`, `e14_repeated_op_trace`, `e18_multishot_two_operations`, `e20_forwarded_outer_pure_clause` | runner asserts `replay_recorded_returns` lower bounds; trace logic in `eval_perform` |
| Replay re-executes control flow, not a cached suffix | section 5.3.3 | `e15_conditional_replay` | `conditional` branch result 211 asserted by fixture |
| Abortive clause: no `resume`, clause value is the handled expression result and the `return` clause is not applied | section 5.3.3 item 4 | `e03_abort_clause`, `n20_unhandled_inside_nested_handler` | `abortive_clause_returns_its_value_without_return_clause` asserts `handler_aborts` |
| Operation arguments bind clause parameters; repeated operations with different arguments | section 5.3.3 | `e06_operation_arguments`, `e14_repeated_op_trace`, `e18_multishot_two_operations` | `e06` result 14, `e14` result 32, `e18` result 42 |
| Nested handlers; an operation performed by a clause is handled by the enclosing handler | section 5.3.3 "Nested handlers" | `e05_nested_handlers`, `e13_outer_effect_from_clause`, `e17_clause_spawns_task` | `nested_handlers_and_outer_dispatch_from_clause` asserts result 16 and dispatch/resume counts |
| Clause lexical capture and pure helper calls; `resume` resolves dynamically inside a helper called by a clause | section 5.3.3 "Nested handlers" | `e08_clause_capture_and_helper`, `e19_resume_in_clause_helper` | `e08` result 15, `e19` result 6 |
| Handler body calling a pure helper that performs | section 5.3.3 | `e10_perform_in_helper`, `e05_nested_handlers` | `e10` result 21 |
| Clause may spawn and join a detached task (clauses are not replayed) | section 5.3.3; section 5.3.4 | `e17_clause_spawns_task` | runner asserts helper task completed, joined, distinct thread; `clauses` exempt from replay-purity |
| Handler inside a detached task has its own handler stack | section 5.3.3; section 7.3 | `e17_clause_spawns_task`; `tests/detached-tasks` `d10_task_uses_handler`, `d14_resume_in_task_clause` | handler counters asserted on the task run |
| Unhandled `perform` is a runtime error (no handler in the dynamic extent) | section 5.3.3; section 5.3.5 | `n01_unhandled_perform`, `n20_unhandled_inside_nested_handler` | `POST-RUN-UNHANDLED-PERFORM`; runner asserts error code/message |
| `resume` outside an operation clause is a runtime error | section 5.3.3 | `n12_resume_outside_handler`, `n17_resume_in_handler_body` | `POST-RUN-RESUME-OUTSIDE-HANDLER` |
| Replay-purity precondition: no detached/structured task, `join_tasks` or function value/indirect call in the handled body (transitively) | section 5.3.4 | `n02_replay_unsafe_detached_transitive`, `n03_replay_unsafe_join_tasks`, `n04_replay_unsafe_return_clause`, `n05_replay_unsafe_function_value` | `replay_unsafe_body_is_refused_before_execution`; `ModuleIndex::replay_safe` / `handler_replay_safe` |
| Forwarded-operation replay safety: an operation forwarded from a handled body to an enclosing handler is accepted only when the enclosing clause is replay-pure (transitively) | section 5.3.4 | `e20_forwarded_outer_pure_clause`, `n21_forwarded_outer_impure_clause`, `n22_forwarded_chain_impure_clause` | `forwarded_operation_replay_safety`; `ModuleIndex::resolve_performs` + `Interp::check_forwarded_perform_replay_safe` / `clause_effect_safe` |
| No enclosing clause side effect is repeated: refusal happens before the body runs (zero tasks, zero dispatches, zero resumes) | section 5.3.4 | `n21_forwarded_outer_impure_clause`, `n22_forwarded_chain_impure_clause` | runner asserts `tasks: []` and zero `tasks_spawned`/`handler_dispatches`/`resumes` lower bounds |
| Handler nesting, trace and resume limits; declared step budget | section 5.3.5 | `n14_handler_depth_limit`, `n15_resume_limit`, `n16_trace_limit` | `limits_are_enforced_and_reported` (`--max-resumes`); fixture `args` lower the limits |
| Dynamic type checks on handler/perform values | section 5.3.5 | `n18_type_error_in_handler` | `POST-RUN-TYPE` |
| Runtime report: result, `POST-RUN-*` error code, handler counters (`handler_frames`, `handler_dispatches`, `handler_aborts`, `resumes`, `replay_runs`, `replay_recorded_returns`), task records and limits | section 5.3.5 | every positive case asserts the result and counter lower bounds; negative cases assert code, message fragments and null result | runner `check_positive` / `check_negative`; `cargo test -p themis-post` |
| Runtime builtins used by the suite (`join_tasks`, `sleep_ms`, `thread_id`, `yield_now`) | section 5.3.5; section 7.3 | `e17_clause_spawns_task`; all `tests/detached-tasks` fixtures that use them | `clauses`/tasks; builtins in `call_builtin` |

## Not covered by this suite (declared limits)

- **Static typing / IFC / refinement of the post-V1 forms**: `themis-check` has
  conservative, partial checks (see `docs/design/post-v1-runtime-semantics.md`
  section 2.1); this suite gates on `themis-parse` acceptance plus
  `themis-post-run` behaviour, not on `themis-check` cleanliness. Runtime
  builtins are reported as `TYP-UNKNOWN-NAME` and arithmetic on opaque
  handler-clause parameters can draw `TYP-OPERATOR-MISMATCH` from
  `themis-check` while the runtime executes the fixture.
- **TIR lowering, VM/LLVM/native execution and verifier obligations** for
  handlers: `themis-lower` reports `unsupported post-V1 construct in V1 TIR
  lowering: ...`; the runtime interprets the parser AST.
- **Stateful handlers with mutable handler-local state**: handler clause bodies
  are expressions, so they cannot assign variables; the suite's
  multi-shot/nondeterminism/abort/reader-style handlers need no such state.
- **Continuation-capture semantics for impure forwarded clauses**: instead of
  running an impure enclosing clause exactly once, the runtime refuses the
  handler with `POST-RUN-REPLAY-UNSAFE` (`n21`, `n22`). Replay-pure forwarded
  clauses are supported and preserve the deep-handler value (`e20`).
- **Structured scopes, cancellation and timeouts**: outside the declared
  runtime subset.

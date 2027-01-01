# tests/detached-tasks

Post-V1 runtime conformance fixtures for `detached task NAME do ... end`:
real OS-thread execution, shared captured state, real joins and failure
propagation.

- `run_detached_tasks_suite.py` builds `themis-post-run` (and `themis-parse`),
  parses every fixture, runs it with `--json`, and checks the run report against
  `cases/<name>/expected.json`.
- `cases/<name>/main.themis` + `expected.json`: 14 positive cases (`d*`) and 14
  negative cases (`n*`); see `RESULTS.md` for the full table.
- `FEATURE-MAP.md`: maps the section 7 requirements of
  `spec/language/themis-post-v1-extensions.md` to cases and crate tests; the
  runner fails when a case is missing from the map.
- `RESULTS.json` / `RESULTS.md`: recorded result of the suite
  (`python3 tests/detached-tasks/run_detached_tasks_suite.py --write-results`).

The runner asserts more than program results: task records (`state`, `result`,
`parent`, `joined`, `logical_thread`), distinct real thread identities between
`main_thread` and every task, overlapping `[started_us, finished_us]` intervals
for concurrent cases, minimum task durations and minimum elapsed time. A
sequential fake join cannot pass these checks.

Semantics and declared limitations are in
`docs/design/post-v1-runtime-semantics.md`: a detached task is spawned with
`std::thread::Builder::spawn`, receives the spawner's lexical environment as
shared `Arc<Mutex<Value>>` cells, and is joined only by a real
`JoinHandle::join` (through `join_tasks()`, by a task joining its own children,
or by the entry thread joining all outstanding tasks at program exit). Failed
tasks propagate as `POST-RUN-JOIN-FAILED`; a failed task is never silently
dropped. A task body returns Unit (`ret expr` there must yield Unit), matching
the static tier's Unit return type for task bodies; a second `let` of a name in
one block is `POST-RUN-DUPLICATE-DECL`, matching `TYP-DUPLICATE-DECL`.

The suite does not require `themis-check` success: `themis-check` has
conservative/partial support for the post-V1 forms, reports the runtime builtins
`join_tasks`/`sleep_ms`/`thread_id`/`yield_now` as `TYP-UNKNOWN-NAME`, and
`themis-lower` has no TIR representation for effect declarations. Every fixture
is checked with `themis-parse` and executed with `themis-post-run`; see
`docs/design/post-v1-runtime-semantics.md` §2.1 and §10.

Run from any directory:

```
python3 tests/detached-tasks/run_detached_tasks_suite.py
```

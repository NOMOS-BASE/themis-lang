# tests/effect-handlers

Post-V1 runtime conformance fixtures for user-defined effect declarations,
`perform`, `handler ... with { ... }` and `resume`.

- `run_effect_handlers_suite.py` builds `themis-post-run` (and `themis-parse`),
  parses every fixture, runs it with `--json`, and checks the run report against
  `cases/<name>/expected.json`.
- `cases/<name>/main.themis` + `expected.json`: 20 positive cases and 22
  negative cases (see `RESULTS.md` for the full table).
- `FEATURE-MAP.md`: maps the section 5 requirements of
  `spec/language/themis-post-v1-extensions.md` to cases and crate tests; the
  runner fails when a case is missing from the map.
- `RESULTS.md` / `RESULTS.json`: recorded result of the suite
  (`python3 tests/effect-handlers/run_effect_handlers_suite.py --write-results`).

Semantics and declared limitations are in
`docs/design/post-v1-runtime-semantics.md`: deep handlers with multi-shot
resume implemented by replaying the handled body over a recorded operation
trace, a statically enforced replay-purity precondition (a handled body that can
reach a detached task, `join_tasks` or a function value is refused with
`POST-RUN-REPLAY-UNSAFE`), abortive clauses, return clauses, nested handlers and
outer-handler dispatch from clauses.

Run from any directory:

```
python3 tests/effect-handlers/run_effect_handlers_suite.py
```

# tests/errors -- Result, Option, propagation, conversion, panic and failure paths

Conformance suite for WP-09 (GATE-04, LDS 7 error model, DR-LDS-O07, O08,
O09 and DR-ASR-D16). Every fixture lives in `tests/errors/<group>/<name>/`
with `main.themis` (plus a second module where a boundary mix is needed) and
`expected.json`.

## Layout

- `positive/` -- accepted programs: exhaustive `Result` and `Option` match
  branches, propagation on `Result` (same error type) and on `Option`,
  declared error conversion, the three panic classes, an explicit unwind
  module boundary, and constructor-only programs that lower.
- `negative/` -- rejected programs: implicit exception syntax attempts,
  non-exhaustive and mismatched branches, propagation operand/return mismatch,
  conversion relation missing/ambiguous/transitive/blanket/not-failure-path,
  panic with live linear or capability, panic boundary mix, invalid panic
  class, panic on the Result channel, arity and return mismatches.
- `gap_witness/` -- lowering witnesses for two WP-09 gaps found during this
  suite (see RESULTS).

## expected.json

Same schema as `tests/ownership/README.md`: `ok`, `codes`, optional `lower`
(`ok` or `reject`), `lower_contains`, `lower_rc`, optional `tir` assertions
(`panic_sites`, `module_termination`, `conversion_relation_ids`,
`propagate_relation_ids`, `convert_relation_ids`, `failure_path_count`,
`mandatory_runtime_checks`, `function_count`) and an optional `note`.
`mandatory_runtime_checks` asserts the counts, the mandatory shape and the
per-check_kind `failure_behavior` (overflow `trap`, resource_quota
`panic_record` per LDS 4.6) of the DB-0.1 overflow (i64 add/sub/mul) and
resource_quota (call-depth per non-low_level function) runtime checks, their
program points and function `runtime_check_ids` linkage.

`panic_sites` assertions resolve the instruction `runtime_check_id` into the
module `runtime_checks` table and check `check_id`, `check_kind`,
`failure_behavior`, `program_point.function`, the function
`runtime_check_ids` list, `class`, `termination` and the `p.panic.` path id
prefix.

## Replay

```
python3 tests/errors/run_errors_suite.py
```

Runs from any working directory, builds the release binaries it needs, runs
each tool twice for determinism, and prints a group table plus
`ALL <N> CASES PASS`. Exits 1 on any failure. ASCII and standard library only.

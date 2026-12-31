# tests/ownership -- ownership, borrowing, regions and concurrency conformance suite

Conformance suite for WP-07 (GATE-04, LDS 6.2 checked application code
obligations, LDS 6.4 regions and allocators, DR-LDS-O05, O06 and D04).
Every fixture lives in `tests/ownership/<group>/<name>/` with one source
file (`main.themis`, plus a second `.themis` where a cross-module check is
needed) and an `expected.json`.

## Layout

- `positive/` -- accepted programs (move, linear consume, borrows, region
  alloc, structured scope checkpoint, two-tier atomics, move on both branches).
- `prohibition/` -- compile-fail corpus with at least one fixture for each
  of the nine prohibitions of LDS 6.2 (see `FEATURE-MAP.md`).
- `rule_boundary/` -- mutation-analogue corpus: a baseline positive plus one
  negative variant per ownership or borrowing rule, each expecting the
  registry code the rule emits.
- `concurrency/` -- verified concurrency subset: valid two-tier atomic use,
  race-free sibling tasks, an ordered parent statement before a spawn, a
  nested-scope pair with a derived unique cancel token, a scope body that
  returns before or in the middle of a block, a scope nested inside a task
  whose inner scope exits through a mid-block `ret`, a task-local `ret unit`
  in a function returning `Int`, forged derived cancel-token rejection,
  sibling/task-vs-parent/nested-scope data-race rejection, and out-of-subset
  constructs rejected by the parser.

## expected.json

Required keys:

- `ok` -- boolean expected `ok` field of `themis-check --json --check`.
- `codes` -- exact sorted diagnostic code list expected from the check
  document. Every code must exist in `spec/diagnostics/registry.json`.
- `prohibition` or `rule` -- optional prose label for the mapping tables.

Optional keys used by the runner:

- `lower`: `ok` runs `themis-lower --json` twice, validates the document with
  `tir-check --document`, requires `themis-print` to round-trip the document
  with exit 0 and non-empty output, checks the TIR schema and canonical form
  versions from `spec/tir/themis-tir-schema.md`, and applies `tir`
  assertions.
- `tir`: assertions on TIR module fields (`function_coverage`,
  `region_coverage_incomplete`, `function_effects`,
  `mandatory_runtime_checks` (expected counts of the DB-0.1 mandatory runtime
  checks: overflow per i64 add/sub/mul binop and resource_quota call-depth
  check per non-low_level function, plus mandatory shape, per-check_kind
  failure_behavior (overflow `trap`, resource_quota `panic_record` per LDS
  4.6) and program_point linkage),
  `cancel_path_ids`, `module_low_level`, `scope_regions`, `task_parents`,
  `scope_exit`, and the other keys implemented in
  `run_ownership_suite.py`). `scope_exit` checks the exit block selected by
  `terminator` (tail instructions, `task_join` tasks, `scope_join`), plus
  optional `block_count` (no dead block), optional `joins` (expected
  `scope_join` names in order; defaults to `[scope]`), and `single_joins`
  (exactly one join per task and one scope_join per expected join name
  across the whole region, none outside the exit block). Optional
  `scope_join_counts` is a scope-name to expected count map checked across
  every function region and block.
- `verify`: `pass` requires `tir-verify --json <doc>` to exit 0 with verdict
  `pass` on the lowered document.
- `verify_mutations`: list of negative witnesses applied to a copy of the
  lowered TIR document (`timeout_unit`, `drop_instruction_kinds`) where
  `tir-verify` must fail with verdict `fail(<expect>)`; exercises the
  verifier on a non-millisecond scope timeout.
- `note` -- free text ignored by the runner.

## Replay

From any working directory:

```
python3 tests/ownership/run_ownership_suite.py
```

The runner builds the release binaries it needs (`themis-check`,
`themis-lower`, `tir-check`, `tir-verify`, `themis-print`), runs every fixture
twice for determinism, and prints a per-group table followed by
`ALL <N> CASES PASS`.
It exits 1 on any failure. Python standard library only; every tracked file
is ASCII.

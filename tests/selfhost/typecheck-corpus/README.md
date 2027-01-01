# Selfhost typecheck corpus (R6 acceptance base)

This directory is the **stage0 acceptance base** for round R6 of the
self-hosted compiler workstream: a selfhost type, borrow and capability checker
that emits registered diagnostics with spans. It is independent of
[`tests/selfhost/corpus`](../corpus/) and its runner.

R6 is not implemented yet. Every fixture in this directory is checked by the
trusted stage0 `themis-check` (the Rust type checker in
`compiler/crates/typeck`). The manifest records the exact stage0 diagnostic
contract so that a future selfhost checker can be compared against it. See
[docs/design/selfhost-typecheck-plan.md](../../../docs/design/selfhost-typecheck-plan.md)
for the R6 architecture, rule-to-diagnostic mapping, borrow/linear/capability
analysis approach, span/source-map options and the stage0 changes required for
later phases.

## Run

From the repository root:

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py
```

Options: `--themis-check PATH` and `--themis-build PATH` overrides,
`--no-build` (require existing stage0 release binaries), `--no-run` (skip
positive build/run checks; check only), `--no-write` (do not rewrite
`RESULTS.json` / `RESULTS.md`), `--json` (print the deterministic result record
as JSON).

By default the runner builds `themis-check` and, only when a positive case
declares `run.build: true`, `themis-build` in release through
`cargo build --release --manifest-path compiler/Cargo.toml -p ...`. It uses the
Python 3 standard library only.

The runner writes deterministic `RESULTS.json` and `RESULTS.md` next to this
file: sorted keys, manifest case order, no timestamps, durations or absolute
paths. A repeated run on the same tree yields byte-identical result files.

## Layout

| Path | Purpose |
|---|---|
| `manifest.json` | Case list: name, kind, program path, rule id, expected `ok`, exact sorted `diagnostic_codes`, code-to-category map, and positive build/run declaration. |
| `positive/*.themis` | Programs that must pass stage0 `themis-check` (`ok: true`, zero codes) and, where `run.build` is true, build and run with stage0 `themis-build` at the declared exit status. |
| `negative/*.themis` | Programs that must fail stage0 `themis-check` with exactly the recorded registered code(s). |
| `run_typecheck_corpus.py` | Deterministic stage0 runner and R6 comparison harness (`--themis-check` override). |
| `RESULTS.json`, `RESULTS.md` | Deterministic recorded run: 40 cases, 40 passed, 0 failed. |

## Cases

40 cases: 6 positive and 34 negative. The negative set covers type mismatches,
mutability, record field kinds, effect sets, missing capability, capability
rights and scope escape, capability linearity, move/use-after-move, borrow
aliasing and dangling references, atomic place/tier, scope/task rules,
conversion/propagate and return mismatch, and array/record/enum/tuple errors.

| Family | Positive | Negative cases |
|---|---|---|
| Types, operators, calls, returns, mutability, records, enums, arrays, tuples | `positive_types_records_enums_arrays_tuples` | `neg_type_mismatch_let`, `neg_operator_mismatch`, `neg_not_callable`, `neg_return_mismatch`, `neg_arity_mismatch`, `neg_immutable_assign`, `neg_record_unknown_field`, `neg_record_missing_field`, `neg_record_field_type`, `neg_enum_pattern_mismatch`, `neg_non_exhaustive_match`, `neg_array_size`, `neg_array_element_type`, `neg_tuple_element_type` |
| Effects and capabilities | `positive_effects_capabilities` | `neg_effect_outside_set`, `neg_capability_absent`, `neg_capability_rights_widen`, `neg_capability_right_absent`, `neg_capability_scope_escape`, `neg_capability_linear_leak` |
| Ownership, moves, borrows, linearity | `positive_ownership_borrow_linear` | `neg_use_after_move`, `neg_move_of_borrowed`, `neg_mutable_alias`, `neg_aliasing_violation`, `neg_dangling_reference` |
| Atomics, scopes, tasks | `positive_atomics`, `positive_scope_task` | `neg_atomic_tier_invalid`, `neg_atomic_place_not_atomic`, `neg_task_outside_scope`, `neg_data_race`, `neg_cancel_misuse` |
| Conversion, propagation, error model | `positive_conversion_propagate` | `neg_propagate_operand`, `neg_propagate_return_mismatch`, `neg_conversion_missing`, `neg_conversion_not_failure_path` |

The five positives with `run.build: true` are built and executed by stage0
`themis-build`. `positive_scope_task` is check-only because the native backend
rejects the `CancelToken` enum (`LLVM-E-ABI: unresolved enum declaration
CancelToken`); the manifest records that reason.

## Acceptance contract for an R6 selfhost checker

Using this runner with `--themis-check <selfhost-check-wrapper>` (or replacing
the stage0 binary path) is the comparison procedure. A case passes when:

- the check is deterministic across two runs (identical stdout bytes and exit
  code);
- the JSON document `schema_version` equals the registry schema version
  (`spec/diagnostics/registry.json`, currently `1.2`);
- `ok` equals the manifest expectation and the exit code is `0` for a positive
  and `1` for a negative;
- for negatives, the sorted `diagnostic_codes` equal the manifest `codes`
  exactly, and every observed diagnostic has a registered code, the registry
  category and severity, a matching diagnostic `schema_version`, and a `span`
  object carrying `file`, `start_byte`, `end_byte`, `start_line`, `start_col`,
  `end_line` and `end_col`;
- for positives, `codes` is empty and `ok` is true.

The corpus compares codes, code-to-category mapping, registry validity and
span presence. It does not compare diagnostic text (`expected`, `actual`,
`constraints`, `rendered`) or the exact byte/line values of spans; those are
later R6 parity targets. The `themis-check --json` envelope also carries
`compile_time_budgets`, `monomorphization_caps`, `impl_selection`,
`modules` and `specializations`; the typecheck corpus does not require an R6
checker to reproduce those metadata fields.

## Notes and limits

- R6 is not implemented; passing this suite with stage0 says nothing about a
  selfhost checker. The corpus is the oracle and acceptance base.
- The 34 negatives are the requested bounded set; they are not the whole V1
  diagnostic registry. See the R6 plan for the additional `TYP-*`, `CAP-*`,
  `BRW-*`, `RGN-*`, `SCP-*`, `ERR-*` and `COH-*` codes that a later R6 phase
  must cover.
- Negative cases are single-file single-module programs; cross-module builds,
  trait/impl coherence and monomorphization budgets are outside this corpus.
- `neg_atomic_place_not_atomic` records `TYP-MISMATCH` (place is not
  `atomic T`) while `neg_atomic_tier_invalid` records the parser-level
  `SYN-ATOMIC-TIER-INVALID`; `neg_task_outside_scope` records the parser-level
  `SYN-TASK-OUTSIDE-SCOPE` rather than `SCP-TASK-ESCAPE`.

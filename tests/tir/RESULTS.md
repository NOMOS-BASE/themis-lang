# TIR conformance results

## Recorded run

- Code HEAD under test: `870af32` (`fix(typeck): dispatch targets exported fn names only`)
- Command: `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/tir/run_tir_suite.py`
- Invocation directories: repository root and `/tmp` (two consecutive runs,
  identical summary and identical failure list)
- Fixture count: 46 (`find tests/tir -name expected.json | wc -l` = 46)

## Group summary

| Group | Fixtures | Pass | Fail |
|---|---|---|---|
| roundtrip | 28 | 6 | 22 |
| unsupported | 2 | 2 | 0 |
| negative | 16 | 16 | 0 |
| total | 46 | 24 | 22 |

The runner exits 1: `FAILED 22 of 46 fixtures`. The suite is authored to the
lossless round-trip target (TIR schema 0.0.3) and is expected to be red until
the schema 0.0.3 and lossless lower/print changes land.

## Passing roundtrip fixtures (6)

The six passing roundtrip fixtures are `array_literal`, `atomic_expr`,
`capability_grant`, `let_mut_assign`, `scope_shadow` and `let_inferred`
(canonical text assertion disabled for `let_inferred`; TIR byte, digest and
symbol identity round trip asserted). None of them uses a named parameter,
record alias, payload binder or record pattern. Both unsupported fixtures and
all 16 negative fixtures pass.

## Failing roundtrip fixtures (22) and root causes

All 22 failures are deterministic and reproduce identical output on both runs.

| Root cause | Fixtures |
|---|---|
| Function argument names lost in TIR 0.0.2; printer synthesizes `p0`, `p1` | `atomic_relaxed`, `atomic_seq`, `borrow_immutable`, `borrow_mut`, `const_ref`, `dispatch_export`, `enum_catchall`, `enum_many_variants`, `enum_payload_match`, `export_version`, `generic_fn_specializations`, `if_expr`, `literals_float_text_bytes`, `move_linear`, `nested_if_match`, `prims_binop_not`, `record_literal_field`, `scope_region_alloc`, `trait_impl`, `tuple` (20 fixtures; `enum_payload_match` also loses payload binder names `n`, `a`, `b`) |
| Named record aliases normalized to structural records; generic alias type arguments lost and specialization identity lost on re-lower (TIR bytes and digest differ) | `generic_record` (`box<Int>` prints as `record { item: Int }`; `specializations` `record#0[i64]` is lost on re-lower; hash differs) |
| Record pattern lowered to a wildcard catch-all; record pattern switch with binders rejected by the TIR validator | `record_pattern` (`themis-lower` exits 2, TIR-22 `at most one catch-all arm is allowed`) |

`roundtrip/let_inferred` passes its TIR byte/digest/symbol checks; printer
materializes inferred `let` types (`let x = 1` prints `let x: Int = 1`), so
canonical text identity is not asserted for that fixture (`canonical_text:
false` in its `expected.json`).

Determinism observations: for every fixture where `themis-lower` succeeds,
two runs produce byte-identical TIR JSON and identical `--hash` records; for
every check-fail fixture two runs produce identical stderr and empty stdout.

## Negative fixtures (16)

- 12 ANS check-fail fixtures: `type_mismatch_let` (TYP-MISMATCH),
  `immutable_assign_and_mismatch` (TYP-IMMUTABLE-ASSIGN, TYP-MISMATCH),
  `return_mismatch` (TYP-RETURN-MISMATCH), `non_exhaustive_match`
  (TYP-NON-EXHAUSTIVE-MATCH), `arity_mismatch` (TYP-ARITY-MISMATCH),
  `operator_mismatch` (TYP-OPERATOR-MISMATCH),
  `duplicate_decl_and_unknown_type` (TYP-DUPLICATE-DECL, TYP-UNKNOWN-TYPE),
  `coherence_overlap` (COH-OVERLAP), `trait_bound_not_satisfied`
  (TYP-TRAIT-BOUND-NOT-SATISFIED), `budget_depth_limit`
  (BUDGET-DEPTH-LIMIT, profile `recursion_depth: 2`), `budget_fuel_limit`
  (BUDGET-FUEL-LIMIT), `dispatch_non_exported` (TYP-UNKNOWN-NAME).
- 4 negative TIR documents: `tir_doc_block_args_mismatch` (TIR-22),
  `tir_doc_unsupported_construct_bad` (TIR-21), `tir_doc_metadata_missing`
  (TIR-21), `tir_doc_coverage_missing` (TIR-20).

## Related checks

- `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures`:
  `verify-dir: 28 fixtures verified, 14 negative fixtures rejected, 0 failures`
- `python3 scripts/check-docs.py`: `11/11 rules passed, 0 failed, 0 warnings`

## Replay

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/tir/run_tir_suite.py
python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
python3 scripts/check-docs.py
find tests/tir -name expected.json | wc -l
```

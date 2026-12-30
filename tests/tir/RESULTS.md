# TIR conformance results

## Recorded run

- Code HEAD under test: `00dbc44` (`docs(architecture): close OD-03, OD-05, OD-09, OD-10 and OD-11 to match decision records`) with the runner fix in this commit (`test(tir): derive expected TIR versions from the schema artifact`); fixtures and compiler sources unchanged
- Command: `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/tir/run_tir_suite.py`
- Invocation directories: repository root and a scratch directory outside the
  repository (two consecutive runs, identical output, both exit 0)
- Fixture count: 46 (`find tests/tir -name expected.json | wc -l` = 46)
- Expected versions: read dynamically from `spec/tir/themis-tir-schema.md` at
  run time (`schema=0.0.5 canonical=0.0.5` on this run); the runner no longer
  hardcodes the old 0.0.2/0.0.3 allowlist, so a schema bump needs no runner
  edit. A missing or unreadable schema artifact or missing header line aborts
  the run with a `FAIL:` message.

## Group summary

| Group | Fixtures | Pass | Fail |
|---|---|---|---|
| roundtrip | 28 | 28 | 0 |
| unsupported | 2 | 2 | 0 |
| negative | 16 | 16 | 0 |
| total | 46 | 46 | 0 |

The runner exits 0 and prints `ALL 46 FIXTURES PASS`.

## Roundtrip fixtures (28)

All 28 roundtrip fixtures pass under TIR schema 0.0.5: lower `--json` twice is
byte-identical, `--hash` twice is identical, the document version pair equals
the spec pair, `tir-check --document` exits 0, `themis-print` output is
canonical and equals `themis-parse --canonical main.themis`, re-lowering the
printed ANS gives byte-identical TIR and the same digest, and TIR symbol IDs
match the parser declaration symbols (with `symbols` and `specializations`
compared when present). `roundtrip/let_inferred` keeps `canonical_text: false`
because the printer materializes inferred `let` types; its TIR byte, digest and
symbol identity checks pass.

## Unsupported fixtures (2)

`unsupported/load` and `unsupported/unload` pass: the `unsupported_construct`
marker is present, carries construct `load`/`unload` with unit type and the
expected `source_text`, and the document round trips under 0.0.5.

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
  (TIR-21), `tir_doc_coverage_missing` (TIR-20). The tracked `document.json`
  files were generated under 0.0.2, so the runner applies the schema-neutral
  `mutation` to the current 0.0.5 lowering output; if a tracked file ever
  matches the current schema version it is used as-is.

## Version source check

A mismatch probe validated the dynamic check: when the schema artifact is
temporarily set to 0.0.9 while the compiler still emits 0.0.5, the runner
prints `TIR versions from spec/tir/themis-tir-schema.md: schema=0.0.9
canonical=0.0.9` and fails 30 of 46 fixtures with
`tir_schema_version expected '0.0.9' from spec/tir/themis-tir-schema.md, got
'0.0.5'` (plus the canonical form and hash canonicalization version lines);
missing spec file and missing header lines both raise `FAIL:` immediately.

## Related checks

- `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures`:
  `verify-dir: 36 fixtures verified, 24 negative fixtures rejected, 0 failures`
- `python3 scripts/check-docs.py`: `11/11 rules passed, 0 failed, 0 warnings`

## Replay

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/tir/run_tir_suite.py
python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
python3 scripts/check-docs.py
find tests/tir -name expected.json | wc -l
```

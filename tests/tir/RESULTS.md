# TIR conformance results

## Recorded run

- Date: 2027-01-02 (Asia/Ho_Chi_Minh), published TIR schema artifact 0.0.10
  (schema 0.0.10, canonical form 0.0.10) with the V1 no-import emission tuple
  kept at 0.0.9 and the stage 2b/3a external-reference fixtures on 0.0.10
- Command: `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/tir/run_tir_suite.py`
- Fixture count: 61 (`find tests/tir -name expected.json | wc -l` = 61)
- Expected versions: read dynamically from `spec/tir/themis-tir-schema.md` at
  run time. On this run: published `schema=0.0.10 canonical=0.0.10`;
  no-import V1 emission `0.0.9`; import-using emission `0.0.10`. V1
  source-lowering fixtures must emit `0.0.9`/`0.0.9`; external-reference
  fixtures must carry the `0.0.10` tuple. A missing or unreadable schema
  artifact or missing header line aborts the run with a `FAIL:` message.

## Group summary

| Group | Fixtures | Pass | Fail |
|---|---|---|---|
| roundtrip | 28 | 28 | 0 |
| unsupported | 2 | 2 | 0 |
| negative | 16 | 16 | 0 |
| external | 15 | 15 | 0 |
| total | 61 | 61 | 0 |

The runner exits 0 and prints `ALL 61 FIXTURES PASS`. Two consecutive runs
produced the same result.

## Stage 2b external fixtures (TIR 0.0.10)

The `external` group adds 15 committed canonical TIR 0.0.10 documents for the
additive external-reference surface (`module.imports`, external named-type
`module_id`, `dispatch_external`): one positive fixture (`external_call_types`)
and 14 negatives covering unknown imported module, missing export, wrong
export version, result/contract signature mismatch, external type unknown
module/missing export, external reference without imports, version-gated
0.0.7-0.0.9 rejection of imports/external types/dispatch_external, unsorted
imports/exports and an unsupported interface-hash algorithm. The runner
validates each with `tir-check --document` twice (exit code, byte-identical
output), checks the digest record and `--json` digest equality on the positive
fixture and the exact TIR code set on negatives. V1 fixtures remain on the
0.0.9 emission tuple; the published spec artifact is now schema/canonical
0.0.10. The 15 external documents are mirrored in the published spec corpus as
`TIR-EXT-01.json` and `TIR-EXT-N01.json` to `TIR-EXT-N14.json` alongside the
frozen 49 positive and 32 negative V1 fixtures (50 positive, 46 negative
total), and `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` reports
50 verified, 46 negative rejected, 0 failures.

## TIR 0.0.9 re-baseline

Under TIR 0.0.9 (WP-27 static capability rights, Bytes conversion primitives,
Bytes equality, function values and indirect calls; 53 instruction kinds) the
runner was re-run unchanged: all 46 fixtures lower, print and round-trip and
the run records `schema=0.0.9 canonical=0.0.9`. The tracked per-fixture
`expected.json` files hold symbols/codes rather than version strings, and the
negative TIR documents are rebuilt from the current lowering output through
their schema-neutral `mutation`; fixture count is unchanged at 46.

## TIR 0.0.8 re-baseline

Under TIR 0.0.8 (re-recorded for release set 0.0.68; the tiered history is the
TIR 0.0.6 Stage B fixture re-baseline kept in the next section and the TIR
0.0.7 re-baseline of F12 `be9b6c0` and F13 `18208cc`, which this section
replaces) all 46 fixtures lower, print and round-trip without fixture edits:
the runner reads the schema/canonical version pair from the spec, the tracked
per-fixture `expected.json` files hold symbols/codes rather than version
strings, and the negative TIR documents are rebuilt from the current lowering
output through their schema-neutral `mutation` (the tracked `document.json`
files stay as historical inputs). Fixture count is unchanged at 46; the run
records `schema=0.0.8 canonical=0.0.8`.

## Stage B fixture re-baseline (0.0.6, kept for history)

The 0.0.6 schema closed the effect keyword set and added named lifetime
parameters for borrow regions. Fixtures that used pre-v1.1 spellings were
updated; no fixture was dropped and the expected symbol sets are unchanged:

| Fixture | Change | Reason |
|---|---|---|
| `roundtrip/atomic_expr` | `effects state` -> `effects memory_mutate` | closed effect keyword set |
| `roundtrip/atomic_relaxed` | `effects state` -> `effects memory_mutate` | closed effect keyword set |
| `roundtrip/atomic_seq` | `effects state` -> `effects memory_mutate` | closed effect keyword set |
| `roundtrip/borrow_immutable` | `fn f [region rr]`, drop legacy `scope rr` wrapper | named-region borrow must name a declared lifetime parameter |
| `roundtrip/borrow_mut` | `fn f [region rr]`, drop legacy `scope rr` wrapper | named-region borrow must name a declared lifetime parameter |
| `roundtrip/move_linear` | returns the linear value, `effects memory_mutate` | linear value must be consumed exactly once (OWN-LINEAR-LEAK) |
| `roundtrip/scope_region_alloc` | `fn f [region rr]`, `effects memory_mutate` | declared lifetime parameter and closed effect keyword set |
| `unsupported/load_ext` | `effects io` -> `effects environment` | closed effect keyword set |
| `unsupported/unload_ext` | `effects io` -> `effects environment` | closed effect keyword set |
| `negative/tir_doc_unsupported_construct_bad` | base `main.themis` uses `effects environment` | base source must lower before the unsupported-construct mutation |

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
  files were generated under older schema versions, so the runner applies the
  schema-neutral `mutation` to the current lowering output; if a tracked file
  matches the current schema version it is used as-is.

## Related checks

- `python3 scripts/check-docs.py`: `12/12 rules passed, 0 failed, 0 warnings`

## Replay

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/tir/run_tir_suite.py
python3 scripts/check-docs.py
find tests/tir -name expected.json | wc -l
```

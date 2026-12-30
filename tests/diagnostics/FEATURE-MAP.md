# Diagnostics conformance feature map (WP-06b)

## Conformance IDs (DR-LDS-D12)

| Conformance ID | Runner check | Codes or outcome |
|---|---|---|
| `DIAG-SNAP-01` | `Suite.check_snapshot_case` in `run_diagnostics_suite.py`: each of the 56 snapshot cases runs twice, byte-identical stdout, diagnostics picked by `code` deep-equal to the snapshot | all 56 reachable codes |
| `DIAG-SCHEMA-01` | `Suite.check_snapshot_case` (`themis-diag validate` on every snapshot) plus `Suite.check_validation_negatives` wrong `schema_version` | all 56 snapshots; negative `validate-wrong-schema-version` |
| `DIAG-REG-01` | `main` coverage check (cases equal registry minus `library-only.json`; snapshots equal cases) plus `Suite.check_validation_negatives` unknown code | 60 registry codes; negative `validate-unknown-code` |
| `DIAG-ENUM-01` | `Suite.check_validation_negatives` unknown severity and unknown category | negative `validate-unknown-severity`, `validate-unknown-category` |
| `DIAG-REMED-01` | `Suite.check_remediation`: four-grade wrapper fixture checked in Python, one diagnostic per grade validated | four grades in `spec/diagnostics/fixtures/remediation-grades.json` |
| `DIAG-TEXT-01` | `themis-diag validate` rendered formula on every snapshot plus `Suite.check_validation_negatives` tampered `rendered` in both project checks | all 56 snapshots; negative `validate-tampered-rendered` |
| `DIAG-LSP-01` | `Suite.check_lsp` on 10 snapshots: project twice byte-identical, field mapping checked in Python, unproject deep-equal | 10 snapshots in `ROUND_TRIP_CODES` |
| `DIAG-SARIF-01` | `Suite.check_sarif` on 10 snapshots: project twice byte-identical, field mapping checked in Python, unproject deep-equal | 10 snapshots in `ROUND_TRIP_CODES` |
| runtime-check record (section 5) | `Suite.check_runtime_check`: fixture exit 0, missing `evidence_ref` exit 1 | `spec/diagnostics/fixtures/runtime-check-record.json` |

## Code to case and snapshot

| Code | Category | Case file | Snapshot or library-only |
|---|---|---|---|
| `BUDGET-CYCLE` | budget | `cases/budget/BUDGET-CYCLE.json` | `snapshots/budget/BUDGET-CYCLE.json` |
| `BUDGET-DEPTH-LIMIT` | budget | `cases/budget/BUDGET-DEPTH-LIMIT.json` | `snapshots/budget/BUDGET-DEPTH-LIMIT.json` |
| `BUDGET-FUEL-LIMIT` | budget | `cases/budget/BUDGET-FUEL-LIMIT.json` | `snapshots/budget/BUDGET-FUEL-LIMIT.json` |
| `BUDGET-OVERRIDE-UNBOUNDED` | budget | `cases/budget/BUDGET-OVERRIDE-UNBOUNDED.json` | `snapshots/budget/BUDGET-OVERRIDE-UNBOUNDED.json` |
| `BUDGET-TYPE-LENGTH-LIMIT` | budget | `cases/budget/BUDGET-TYPE-LENGTH-LIMIT.json` | `snapshots/budget/BUDGET-TYPE-LENGTH-LIMIT.json` |
| `COH-GEN-OVERLAP` | coherence | `library-only.json` | library-only: `themis-typeck` `tests_coherence::generation_coherence_direct_calls` |
| `COH-ORPHAN` | coherence | `cases/coherence/COH-ORPHAN.json` | `snapshots/coherence/COH-ORPHAN.json` |
| `COH-OVERLAP` | coherence | `cases/coherence/COH-OVERLAP.json` | `snapshots/coherence/COH-OVERLAP.json` |
| `MONO-CYCLE` | monomorphization | `cases/monomorphization/MONO-CYCLE.json` | `snapshots/monomorphization/MONO-CYCLE.json` |
| `MONO-DEPTH-LIMIT` | monomorphization | `cases/monomorphization/MONO-DEPTH-LIMIT.json` | `snapshots/monomorphization/MONO-DEPTH-LIMIT.json` |
| `MONO-OVERRIDE-UNBOUNDED` | monomorphization | `cases/monomorphization/MONO-OVERRIDE-UNBOUNDED.json` | `snapshots/monomorphization/MONO-OVERRIDE-UNBOUNDED.json` |
| `MONO-SIZE-LIMIT` | monomorphization | `cases/monomorphization/MONO-SIZE-LIMIT.json` | `snapshots/monomorphization/MONO-SIZE-LIMIT.json` |
| `MONO-SPEC-LIMIT` | monomorphization | `cases/monomorphization/MONO-SPEC-LIMIT.json` | `snapshots/monomorphization/MONO-SPEC-LIMIT.json` |
| `SYN-ATOMIC-TIER-INVALID` | syntax | `cases/syntax/SYN-ATOMIC-TIER-INVALID.json` | `snapshots/syntax/SYN-ATOMIC-TIER-INVALID.json` |
| `SYN-DISALLOWED-TOKEN` | syntax | `cases/syntax/SYN-DISALLOWED-TOKEN.json` | `snapshots/syntax/SYN-DISALLOWED-TOKEN.json` |
| `SYN-DUPLICATE-FIELD` | syntax | `cases/syntax/SYN-DUPLICATE-FIELD.json` | `snapshots/syntax/SYN-DUPLICATE-FIELD.json` |
| `SYN-EXCLUDED-CONSTRUCT` | syntax | `cases/syntax/SYN-EXCLUDED-CONSTRUCT.json` | `snapshots/syntax/SYN-EXCLUDED-CONSTRUCT.json` |
| `SYN-EXPECTED-EXPR` | syntax | `cases/syntax/SYN-EXPECTED-EXPR.json` | `snapshots/syntax/SYN-EXPECTED-EXPR.json` |
| `SYN-EXPECTED-IDENT` | syntax | `cases/syntax/SYN-EXPECTED-IDENT.json` | `snapshots/syntax/SYN-EXPECTED-IDENT.json` |
| `SYN-EXPECTED-KEYWORD` | syntax | `cases/syntax/SYN-EXPECTED-KEYWORD.json` | `snapshots/syntax/SYN-EXPECTED-KEYWORD.json` |
| `SYN-EXPECTED-TOKEN` | syntax | `cases/syntax/SYN-EXPECTED-TOKEN.json` | `snapshots/syntax/SYN-EXPECTED-TOKEN.json` |
| `SYN-EXPECTED-TYPE` | syntax | `cases/syntax/SYN-EXPECTED-TYPE.json` | `snapshots/syntax/SYN-EXPECTED-TYPE.json` |
| `SYN-INVALID-ESCAPE` | syntax | `cases/syntax/SYN-INVALID-ESCAPE.json` | `snapshots/syntax/SYN-INVALID-ESCAPE.json` |
| `SYN-MISSING-EFFECTS` | syntax | `cases/syntax/SYN-MISSING-EFFECTS.json` | `snapshots/syntax/SYN-MISSING-EFFECTS.json` |
| `SYN-MISSING-TYPE-ANNOTATION` | syntax | `cases/syntax/SYN-MISSING-TYPE-ANNOTATION.json` | `snapshots/syntax/SYN-MISSING-TYPE-ANNOTATION.json` |
| `SYN-NESTING-DEPTH` | syntax | `cases/syntax/SYN-NESTING-DEPTH.json` | `snapshots/syntax/SYN-NESTING-DEPTH.json` |
| `SYN-NON-ASCII-CHARACTER` | syntax | `cases/syntax/SYN-NON-ASCII-CHARACTER.json` | `snapshots/syntax/SYN-NON-ASCII-CHARACTER.json` |
| `SYN-RESERVED-KEYWORD` | syntax | `cases/syntax/SYN-RESERVED-KEYWORD.json` | `snapshots/syntax/SYN-RESERVED-KEYWORD.json` |
| `SYN-UNEXPECTED-EOF` | syntax | `cases/syntax/SYN-UNEXPECTED-EOF.json` | `snapshots/syntax/SYN-UNEXPECTED-EOF.json` |
| `SYN-UNEXPECTED-TOKEN` | syntax | `cases/syntax/SYN-UNEXPECTED-TOKEN.json` | `snapshots/syntax/SYN-UNEXPECTED-TOKEN.json` |
| `SYN-UNTERMINATED-BLOCK` | syntax | `cases/syntax/SYN-UNTERMINATED-BLOCK.json` | `snapshots/syntax/SYN-UNTERMINATED-BLOCK.json` |
| `SYN-UNTERMINATED-STRING` | syntax | `cases/syntax/SYN-UNTERMINATED-STRING.json` | `snapshots/syntax/SYN-UNTERMINATED-STRING.json` |
| `TIR-18` | tir | `cases/tir/TIR-18.json` | `snapshots/tir/TIR-18.json` |
| `TIR-19` | tir | `cases/tir/TIR-19.json` | `snapshots/tir/TIR-19.json` |
| `TIR-20` | tir | `cases/tir/TIR-20.json` | `snapshots/tir/TIR-20.json` |
| `TIR-21` | tir | `cases/tir/TIR-21.json` | `snapshots/tir/TIR-21.json` |
| `TIR-22` | tir | `cases/tir/TIR-22.json` | `snapshots/tir/TIR-22.json` |
| `TIR-23` | tir | `library-only.json` | library-only: `themis-tir` `tests::hash_input_layout_and_version_binding` |
| `TIR-CBOR-01` | tir | `library-only.json` | library-only: `themis-tir` `tests::strict_cbor_decode_rejects_defects` |
| `TIR-HASH-01` | tir | `library-only.json` | library-only: `themis-diag` `tests::registry_lookup_and_unknown_code_rejection` |
| `TYP-ARITY-MISMATCH` | type | `cases/type/TYP-ARITY-MISMATCH.json` | `snapshots/type/TYP-ARITY-MISMATCH.json` |
| `TYP-ARRAY-SIZE` | type | `cases/type/TYP-ARRAY-SIZE.json` | `snapshots/type/TYP-ARRAY-SIZE.json` |
| `TYP-CONFLICTING-INFERENCE` | type | `cases/type/TYP-CONFLICTING-INFERENCE.json` | `snapshots/type/TYP-CONFLICTING-INFERENCE.json` |
| `TYP-DUPLICATE-DECL` | type | `cases/type/TYP-DUPLICATE-DECL.json` | `snapshots/type/TYP-DUPLICATE-DECL.json` |
| `TYP-EXPORT-INVALID` | type | `cases/type/TYP-EXPORT-INVALID.json` | `snapshots/type/TYP-EXPORT-INVALID.json` |
| `TYP-IMMUTABLE-ASSIGN` | type | `cases/type/TYP-IMMUTABLE-ASSIGN.json` | `snapshots/type/TYP-IMMUTABLE-ASSIGN.json` |
| `TYP-IMPL-SIGNATURE-MISMATCH` | type | `cases/type/TYP-IMPL-SIGNATURE-MISMATCH.json` | `snapshots/type/TYP-IMPL-SIGNATURE-MISMATCH.json` |
| `TYP-MISMATCH` | type | `cases/type/TYP-MISMATCH.json` | `snapshots/type/TYP-MISMATCH.json` |
| `TYP-MISSING-FIELD` | type | `cases/type/TYP-MISSING-FIELD.json` | `snapshots/type/TYP-MISSING-FIELD.json` |
| `TYP-NON-EXHAUSTIVE-MATCH` | type | `cases/type/TYP-NON-EXHAUSTIVE-MATCH.json` | `snapshots/type/TYP-NON-EXHAUSTIVE-MATCH.json` |
| `TYP-NOT-CALLABLE` | type | `cases/type/TYP-NOT-CALLABLE.json` | `snapshots/type/TYP-NOT-CALLABLE.json` |
| `TYP-NOT-CONSTANT` | type | `cases/type/TYP-NOT-CONSTANT.json` | `snapshots/type/TYP-NOT-CONSTANT.json` |
| `TYP-OPERATOR-MISMATCH` | type | `cases/type/TYP-OPERATOR-MISMATCH.json` | `snapshots/type/TYP-OPERATOR-MISMATCH.json` |
| `TYP-PATTERN-MISMATCH` | type | `cases/type/TYP-PATTERN-MISMATCH.json` | `snapshots/type/TYP-PATTERN-MISMATCH.json` |
| `TYP-RETURN-MISMATCH` | type | `cases/type/TYP-RETURN-MISMATCH.json` | `snapshots/type/TYP-RETURN-MISMATCH.json` |
| `TYP-TRAIT-BOUND-NOT-SATISFIED` | type | `cases/type/TYP-TRAIT-BOUND-NOT-SATISFIED.json` | `snapshots/type/TYP-TRAIT-BOUND-NOT-SATISFIED.json` |
| `TYP-UNKNOWN-FIELD` | type | `cases/type/TYP-UNKNOWN-FIELD.json` | `snapshots/type/TYP-UNKNOWN-FIELD.json` |
| `TYP-UNKNOWN-NAME` | type | `cases/type/TYP-UNKNOWN-NAME.json` | `snapshots/type/TYP-UNKNOWN-NAME.json` |
| `TYP-UNKNOWN-TYPE` | type | `cases/type/TYP-UNKNOWN-TYPE.json` | `snapshots/type/TYP-UNKNOWN-TYPE.json` |
| `TYP-UNRESOLVED-INFERENCE` | type | `cases/type/TYP-UNRESOLVED-INFERENCE.json` | `snapshots/type/TYP-UNRESOLVED-INFERENCE.json` |

# Diagnostics conformance feature map (WP-06b, Stage B re-baseline)

Registry version 0.0.8 (schema 1.2): 140 codes across 14 categories, 122 golden
snapshots and 18 library-only codes. The `module` category has 18 `MOD-ERR-*`
codes: 16 added in registry 0.0.7 for the module/import workspace driver and
2 added in registry 0.0.8 for module interface pins and interface record
versions; every one has a case and a snapshot under `cases/module/` and
`snapshots/module/`.

## Conformance IDs (DR-LDS-D12)

| Conformance ID | Runner check | Codes or outcome |
|---|---|---|
| `DIAG-SNAP-01` | `Suite.check_snapshot_case` in `run_diagnostics_suite.py`: each of the 122 snapshot cases runs twice, byte-identical stdout, diagnostics picked by `code` deep-equal to the snapshot | all 122 snapshot codes |
| `DIAG-SCHEMA-01` | `Suite.check_snapshot_case` (`themis-diag validate` on every snapshot) plus `Suite.check_validation_negatives` wrong `schema_version` | all 122 snapshots; negative `validate-wrong-schema-version` |
| `DIAG-REG-01` | `main` coverage check (cases equal registry minus `library-only.json`; snapshots equal cases) plus `Suite.check_validation_negatives` unknown code | 140 registry codes; negative `validate-unknown-code` |
| `DIAG-ENUM-01` | `Suite.check_validation_negatives` unknown severity and unknown category | negative `validate-unknown-severity`, `validate-unknown-category` |
| `DIAG-REMED-01` | `Suite.check_remediation`: four-grade wrapper fixture checked in Python, one diagnostic per grade validated | four grades in `spec/diagnostics/fixtures/remediation-grades.json` |
| `DIAG-TEXT-01` | `themis-diag validate` rendered formula on every snapshot plus `Suite.check_validation_negatives` tampered `rendered` | all 122 snapshots; negative `validate-tampered-rendered` |
| `DIAG-LSP-01` | `Suite.check_lsp` on 10 snapshots: project twice byte-identical, field mapping checked in Python, unproject deep-equal | 10 snapshots in `ROUND_TRIP_CODES` |
| `DIAG-SARIF-01` | `Suite.check_sarif` on 10 snapshots: project twice byte-identical, field mapping checked in Python, unproject deep-equal | 10 snapshots in `ROUND_TRIP_CODES` |
| runtime-check record (section 5) | `Suite.check_runtime_check`: fixture exit 0, missing `evidence_ref` exit 1 | `spec/diagnostics/fixtures/runtime-check-record.json` |

## Code to case and snapshot

| Code | Category | Case file | Snapshot or library-only |
|---|---|---|---|
| `BRW-ALIASING-VIOLATION` | borrow | `cases/borrow/BRW-ALIASING-VIOLATION.json` | `snapshots/borrow/BRW-ALIASING-VIOLATION.json` |
| `BRW-DANGLING-REFERENCE` | borrow | `cases/borrow/BRW-DANGLING-REFERENCE.json` | `snapshots/borrow/BRW-DANGLING-REFERENCE.json` |
| `BRW-LIFETIME-MISMATCH` | borrow | `cases/borrow/BRW-LIFETIME-MISMATCH.json` | `snapshots/borrow/BRW-LIFETIME-MISMATCH.json` |
| `BRW-MUTABLE-ALIAS` | borrow | `cases/borrow/BRW-MUTABLE-ALIAS.json` | `snapshots/borrow/BRW-MUTABLE-ALIAS.json` |
| `BUDGET-CYCLE` | budget | `cases/budget/BUDGET-CYCLE.json` | `snapshots/budget/BUDGET-CYCLE.json` |
| `BUDGET-DEPTH-LIMIT` | budget | `cases/budget/BUDGET-DEPTH-LIMIT.json` | `snapshots/budget/BUDGET-DEPTH-LIMIT.json` |
| `BUDGET-FUEL-LIMIT` | budget | `cases/budget/BUDGET-FUEL-LIMIT.json` | `snapshots/budget/BUDGET-FUEL-LIMIT.json` |
| `BUDGET-OVERRIDE-UNBOUNDED` | budget | `cases/budget/BUDGET-OVERRIDE-UNBOUNDED.json` | `snapshots/budget/BUDGET-OVERRIDE-UNBOUNDED.json` |
| `BUDGET-TYPE-LENGTH-LIMIT` | budget | `cases/budget/BUDGET-TYPE-LENGTH-LIMIT.json` | `snapshots/budget/BUDGET-TYPE-LENGTH-LIMIT.json` |
| `CAP-ABSENT` | capability | `cases/capability/CAP-ABSENT.json` | `snapshots/capability/CAP-ABSENT.json` |
| `CAP-ANALYSIS-PARTIAL` | capability | `library-only.json` | library-only: `themis-typeck` `tests_b7::positive_typed_coverage_partial_marker` |
| `CAP-DERIVED-NON-ATTENUABLE` | capability | `cases/capability/CAP-DERIVED-NON-ATTENUABLE.json` | `snapshots/capability/CAP-DERIVED-NON-ATTENUABLE.json` |
| `CAP-RIGHTS-WIDEN` | capability | `cases/capability/CAP-RIGHTS-WIDEN.json` | `snapshots/capability/CAP-RIGHTS-WIDEN.json` |
| `CAP-SCOPE-ESCAPE` | capability | `cases/capability/CAP-SCOPE-ESCAPE.json` | `snapshots/capability/CAP-SCOPE-ESCAPE.json` |
| `CAP-UNTRACEABLE-PARENT` | capability | `cases/capability/CAP-UNTRACEABLE-PARENT.json` | `snapshots/capability/CAP-UNTRACEABLE-PARENT.json` |
| `COH-GEN-OVERLAP` | coherence | `library-only.json` | library-only: `themis-typeck` `tests_coherence::generation_coherence_direct_calls` |
| `COH-ORPHAN` | coherence | `cases/coherence/COH-ORPHAN.json` | `snapshots/coherence/COH-ORPHAN.json` |
| `COH-OVERLAP` | coherence | `cases/coherence/COH-OVERLAP.json` | `snapshots/coherence/COH-OVERLAP.json` |
| `EFX-ANALYSIS-PARTIAL` | effect | `library-only.json` | library-only: `themis-typeck` `tests_b7::positive_typed_coverage_partial_marker` |
| `EFX-CANCEL-WITHOUT-TOKEN` | effect | `library-only.json` | library-only: `themis-typeck` `tests_b6::negative_cancel_param_missing_cancel_effect` |
| `EFX-OUTSIDE-SET` | effect | `cases/effect/EFX-OUTSIDE-SET.json` | `snapshots/effect/EFX-OUTSIDE-SET.json` |
| `ERR-CONVERSION-AMBIGUOUS` | error | `cases/error/ERR-CONVERSION-AMBIGUOUS.json` | `snapshots/error/ERR-CONVERSION-AMBIGUOUS.json` |
| `ERR-CONVERSION-BLANKET` | error | `cases/error/ERR-CONVERSION-BLANKET.json` | `snapshots/error/ERR-CONVERSION-BLANKET.json` |
| `ERR-CONVERSION-CHAIN` | error | `cases/error/ERR-CONVERSION-CHAIN.json` | `snapshots/error/ERR-CONVERSION-CHAIN.json` |
| `ERR-CONVERSION-MISSING` | error | `cases/error/ERR-CONVERSION-MISSING.json` | `snapshots/error/ERR-CONVERSION-MISSING.json` |
| `ERR-CONVERSION-NOT-FAILURE-PATH` | error | `cases/error/ERR-CONVERSION-NOT-FAILURE-PATH.json` | `snapshots/error/ERR-CONVERSION-NOT-FAILURE-PATH.json` |
| `ERR-PANIC-BOUNDARY-MIX` | error | `cases/error/ERR-PANIC-BOUNDARY-MIX.json` | `snapshots/error/ERR-PANIC-BOUNDARY-MIX.json` |
| `ERR-PANIC-IMPLICIT-UNWIND` | error | `library-only.json` | library-only: `themis-typeck` `tests_b8::positive_panic_unwind_declared_boundary` |
| `ERR-PANIC-LIVE-CAPABILITY` | error | `cases/error/ERR-PANIC-LIVE-CAPABILITY.json` | `snapshots/error/ERR-PANIC-LIVE-CAPABILITY.json` |
| `ERR-PANIC-LIVE-LINEAR` | error | `cases/error/ERR-PANIC-LIVE-LINEAR.json` | `snapshots/error/ERR-PANIC-LIVE-LINEAR.json` |
| `ERR-PROPAGATE-OPERAND` | error | `cases/error/ERR-PROPAGATE-OPERAND.json` | `snapshots/error/ERR-PROPAGATE-OPERAND.json` |
| `ERR-PROPAGATE-RETURN-MISMATCH` | error | `cases/error/ERR-PROPAGATE-RETURN-MISMATCH.json` | `snapshots/error/ERR-PROPAGATE-RETURN-MISMATCH.json` |
| `ERR-RUNTIME-CHECK-UNATTRIBUTED` | error | `library-only.json` | library-only: `themis-typeck` `tests_b8::positive_panic_three_classes_no_live_linear` |
| `MOD-ERR-ALIAS-COLLISION` | module | `cases/module/MOD-ERR-ALIAS-COLLISION.json` | `snapshots/module/MOD-ERR-ALIAS-COLLISION.json` |
| `MOD-ERR-CYCLE` | module | `cases/module/MOD-ERR-CYCLE.json` | `snapshots/module/MOD-ERR-CYCLE.json` |
| `MOD-ERR-DUPLICATE-ID` | module | `cases/module/MOD-ERR-DUPLICATE-ID.json` | `snapshots/module/MOD-ERR-DUPLICATE-ID.json` |
| `MOD-ERR-DUPLICATE-IMPORT` | module | `cases/module/MOD-ERR-DUPLICATE-IMPORT.json` | `snapshots/module/MOD-ERR-DUPLICATE-IMPORT.json` |
| `MOD-ERR-ENTRY` | module | `cases/module/MOD-ERR-ENTRY.json` | `snapshots/module/MOD-ERR-ENTRY.json` |
| `MOD-ERR-ID-MISMATCH` | module | `cases/module/MOD-ERR-ID-MISMATCH.json` | `snapshots/module/MOD-ERR-ID-MISMATCH.json` |
| `MOD-ERR-IMPORT-ID` | module | `cases/module/MOD-ERR-IMPORT-ID.json` | `snapshots/module/MOD-ERR-IMPORT-ID.json` |
| `MOD-ERR-INTERFACE-MISMATCH` | module | `cases/module/MOD-ERR-INTERFACE-MISMATCH.json` | `snapshots/module/MOD-ERR-INTERFACE-MISMATCH.json` |
| `MOD-ERR-INTERFACE-VERSION` | module | `cases/module/MOD-ERR-INTERFACE-VERSION.json` | `snapshots/module/MOD-ERR-INTERFACE-VERSION.json` |
| `MOD-ERR-IO` | module | `cases/module/MOD-ERR-IO.json` | `snapshots/module/MOD-ERR-IO.json` |
| `MOD-ERR-MANIFEST` | module | `cases/module/MOD-ERR-MANIFEST.json` | `snapshots/module/MOD-ERR-MANIFEST.json` |
| `MOD-ERR-MISSING` | module | `cases/module/MOD-ERR-MISSING.json` | `snapshots/module/MOD-ERR-MISSING.json` |
| `MOD-ERR-PRIVATE` | module | `cases/module/MOD-ERR-PRIVATE.json` | `snapshots/module/MOD-ERR-PRIVATE.json` |
| `MOD-ERR-SELF-IMPORT` | module | `cases/module/MOD-ERR-SELF-IMPORT.json` | `snapshots/module/MOD-ERR-SELF-IMPORT.json` |
| `MOD-ERR-UNKNOWN-ALIAS` | module | `cases/module/MOD-ERR-UNKNOWN-ALIAS.json` | `snapshots/module/MOD-ERR-UNKNOWN-ALIAS.json` |
| `MOD-ERR-UNKNOWN-MEMBER` | module | `cases/module/MOD-ERR-UNKNOWN-MEMBER.json` | `snapshots/module/MOD-ERR-UNKNOWN-MEMBER.json` |
| `MOD-ERR-UNSUPPORTED` | module | `cases/module/MOD-ERR-UNSUPPORTED.json` | `snapshots/module/MOD-ERR-UNSUPPORTED.json` |
| `MOD-ERR-WORKSPACE-REQUIRED` | module | `cases/module/MOD-ERR-WORKSPACE-REQUIRED.json` | `snapshots/module/MOD-ERR-WORKSPACE-REQUIRED.json` |
| `MONO-CYCLE` | monomorphization | `cases/monomorphization/MONO-CYCLE.json` | `snapshots/monomorphization/MONO-CYCLE.json` |
| `MONO-DEPTH-LIMIT` | monomorphization | `cases/monomorphization/MONO-DEPTH-LIMIT.json` | `snapshots/monomorphization/MONO-DEPTH-LIMIT.json` |
| `MONO-OVERRIDE-UNBOUNDED` | monomorphization | `cases/monomorphization/MONO-OVERRIDE-UNBOUNDED.json` | `snapshots/monomorphization/MONO-OVERRIDE-UNBOUNDED.json` |
| `MONO-SIZE-LIMIT` | monomorphization | `cases/monomorphization/MONO-SIZE-LIMIT.json` | `snapshots/monomorphization/MONO-SIZE-LIMIT.json` |
| `MONO-SPEC-LIMIT` | monomorphization | `cases/monomorphization/MONO-SPEC-LIMIT.json` | `snapshots/monomorphization/MONO-SPEC-LIMIT.json` |
| `OWN-LINEAR-DUPLICATE` | ownership | `cases/ownership/OWN-LINEAR-DUPLICATE.json` | `snapshots/ownership/OWN-LINEAR-DUPLICATE.json` |
| `OWN-LINEAR-LEAK` | ownership | `cases/ownership/OWN-LINEAR-LEAK.json` | `snapshots/ownership/OWN-LINEAR-LEAK.json` |
| `OWN-MOVE-OF-BORROWED` | ownership | `cases/ownership/OWN-MOVE-OF-BORROWED.json` | `snapshots/ownership/OWN-MOVE-OF-BORROWED.json` |
| `OWN-UNINITIALIZED-USE` | ownership | `library-only.json` | library-only: `themis-typeck` `tests_ownership::negative_use_after_move` |
| `OWN-USE-AFTER-MOVE` | ownership | `cases/ownership/OWN-USE-AFTER-MOVE.json` | `snapshots/ownership/OWN-USE-AFTER-MOVE.json` |
| `RGN-ALLOCATOR-MISMATCH` | region | `cases/region/RGN-ALLOCATOR-MISMATCH.json` | `snapshots/region/RGN-ALLOCATOR-MISMATCH.json` |
| `RGN-ESCAPE` | region | `cases/region/RGN-ESCAPE.json` | `snapshots/region/RGN-ESCAPE.json` |
| `RGN-GENERATION-EXPIRED` | region | `library-only.json` | library-only: `themis-typeck` `tests_b6::negative_allocator_alloc_outside_block` |
| `RGN-RELEASE-LIVE-VALUE` | region | `library-only.json` | library-only: `themis-typeck` `tests_b6::negative_region_escape_return_allocated` |
| `SCP-CANCEL-MISUSE` | scope | `cases/scope/SCP-CANCEL-MISUSE.json` | `snapshots/scope/SCP-CANCEL-MISUSE.json` |
| `SCP-DATA-RACE` | scope | `cases/scope/SCP-DATA-RACE.json` | `snapshots/scope/SCP-DATA-RACE.json` |
| `SCP-JOIN-ESCAPE` | scope | `cases/scope/SCP-JOIN-ESCAPE.json` | `snapshots/scope/SCP-JOIN-ESCAPE.json` |
| `SCP-TASK-ESCAPE` | scope | `library-only.json` | library-only: `themis-typeck` `tests_b6::syntax_task_outside_scope` |
| `SYN-AMBIGUOUS-LIFETIME` | syntax | `library-only.json` | library-only: `themis-typeck` `tests_ownership::negative_return_short_lifetime` |
| `SYN-ATOMIC-TIER-INVALID` | syntax | `cases/syntax/SYN-ATOMIC-TIER-INVALID.json` | `snapshots/syntax/SYN-ATOMIC-TIER-INVALID.json` |
| `SYN-CANCEL-TOKEN-UNDECLARED` | syntax | `cases/syntax/SYN-CANCEL-TOKEN-UNDECLARED.json` | `snapshots/syntax/SYN-CANCEL-TOKEN-UNDECLARED.json` |
| `SYN-CHILD-HANDLE-ESCAPE` | syntax | `library-only.json` | library-only: `themis-typeck` `tests_b6::negative_join_escape_after_scope` |
| `SYN-DISALLOWED-TOKEN` | syntax | `cases/syntax/SYN-DISALLOWED-TOKEN.json` | `snapshots/syntax/SYN-DISALLOWED-TOKEN.json` |
| `SYN-DUPLICATE-EFFECT` | syntax | `cases/syntax/SYN-DUPLICATE-EFFECT.json` | `snapshots/syntax/SYN-DUPLICATE-EFFECT.json` |
| `SYN-DUPLICATE-FIELD` | syntax | `cases/syntax/SYN-DUPLICATE-FIELD.json` | `snapshots/syntax/SYN-DUPLICATE-FIELD.json` |
| `SYN-DUPLICATE-RIGHT` | syntax | `cases/syntax/SYN-DUPLICATE-RIGHT.json` | `snapshots/syntax/SYN-DUPLICATE-RIGHT.json` |
| `SYN-EXCLUDED-CONSTRUCT` | syntax | `cases/syntax/SYN-EXCLUDED-CONSTRUCT.json` | `snapshots/syntax/SYN-EXCLUDED-CONSTRUCT.json` |
| `SYN-EXPECTED-EXPR` | syntax | `cases/syntax/SYN-EXPECTED-EXPR.json` | `snapshots/syntax/SYN-EXPECTED-EXPR.json` |
| `SYN-EXPECTED-IDENT` | syntax | `cases/syntax/SYN-EXPECTED-IDENT.json` | `snapshots/syntax/SYN-EXPECTED-IDENT.json` |
| `SYN-EXPECTED-KEYWORD` | syntax | `cases/syntax/SYN-EXPECTED-KEYWORD.json` | `snapshots/syntax/SYN-EXPECTED-KEYWORD.json` |
| `SYN-EXPECTED-TOKEN` | syntax | `cases/syntax/SYN-EXPECTED-TOKEN.json` | `snapshots/syntax/SYN-EXPECTED-TOKEN.json` |
| `SYN-EXPECTED-TYPE` | syntax | `cases/syntax/SYN-EXPECTED-TYPE.json` | `snapshots/syntax/SYN-EXPECTED-TYPE.json` |
| `SYN-INVALID-CAPABILITY-CLASS` | syntax | `cases/syntax/SYN-INVALID-CAPABILITY-CLASS.json` | `snapshots/syntax/SYN-INVALID-CAPABILITY-CLASS.json` |
| `SYN-INVALID-CAPABILITY-RIGHT` | syntax | `cases/syntax/SYN-INVALID-CAPABILITY-RIGHT.json` | `snapshots/syntax/SYN-INVALID-CAPABILITY-RIGHT.json` |
| `SYN-INVALID-ESCAPE` | syntax | `cases/syntax/SYN-INVALID-ESCAPE.json` | `snapshots/syntax/SYN-INVALID-ESCAPE.json` |
| `SYN-INVALID-PANIC-CLASS` | syntax | `cases/syntax/SYN-INVALID-PANIC-CLASS.json` | `snapshots/syntax/SYN-INVALID-PANIC-CLASS.json` |
| `SYN-LIFETIME-UNDECLARED` | syntax | `library-only.json` | library-only: `themis-typeck` `tests_ownership::negative_undeclared_lifetime_in_borrow_expr` |
| `SYN-LOW-LEVEL-MISPLACED` | syntax | `cases/syntax/SYN-LOW-LEVEL-MISPLACED.json` | `snapshots/syntax/SYN-LOW-LEVEL-MISPLACED.json` |
| `SYN-MISSING-ALLOCATOR` | syntax | `cases/syntax/SYN-MISSING-ALLOCATOR.json` | `snapshots/syntax/SYN-MISSING-ALLOCATOR.json` |
| `SYN-MISSING-AUDIT-MARKER` | syntax | `cases/syntax/SYN-MISSING-AUDIT-MARKER.json` | `snapshots/syntax/SYN-MISSING-AUDIT-MARKER.json` |
| `SYN-MISSING-EFFECTS` | syntax | `cases/syntax/SYN-MISSING-EFFECTS.json` | `snapshots/syntax/SYN-MISSING-EFFECTS.json` |
| `SYN-MISSING-LIFETIME-PARAM` | syntax | `library-only.json` | library-only: `themis-typeck` `tests_ownership::negative_missing_lifetime_param` |
| `SYN-MISSING-SCOPE-JOIN` | syntax | `cases/syntax/SYN-MISSING-SCOPE-JOIN.json` | `snapshots/syntax/SYN-MISSING-SCOPE-JOIN.json` |
| `SYN-MISSING-SCOPE-POLICY` | syntax | `cases/syntax/SYN-MISSING-SCOPE-POLICY.json` | `snapshots/syntax/SYN-MISSING-SCOPE-POLICY.json` |
| `SYN-MISSING-SCOPE-TIMEOUT` | syntax | `cases/syntax/SYN-MISSING-SCOPE-TIMEOUT.json` | `snapshots/syntax/SYN-MISSING-SCOPE-TIMEOUT.json` |
| `SYN-MISSING-TYPE-ANNOTATION` | syntax | `cases/syntax/SYN-MISSING-TYPE-ANNOTATION.json` | `snapshots/syntax/SYN-MISSING-TYPE-ANNOTATION.json` |
| `SYN-NESTING-DEPTH` | syntax | `cases/syntax/SYN-NESTING-DEPTH.json` | `snapshots/syntax/SYN-NESTING-DEPTH.json` |
| `SYN-NON-ASCII-CHARACTER` | syntax | `cases/syntax/SYN-NON-ASCII-CHARACTER.json` | `snapshots/syntax/SYN-NON-ASCII-CHARACTER.json` |
| `SYN-PROPAGATE-MISPLACED` | syntax | `cases/syntax/SYN-PROPAGATE-MISPLACED.json` | `snapshots/syntax/SYN-PROPAGATE-MISPLACED.json` |
| `SYN-REGION-HANDLE-OUT-OF-SCOPE` | syntax | `library-only.json` | library-only: `themis-typeck` `tests_b6::negative_region_escape_return_allocated` |
| `SYN-RESERVED-KEYWORD` | syntax | `cases/syntax/SYN-RESERVED-KEYWORD.json` | `snapshots/syntax/SYN-RESERVED-KEYWORD.json` |
| `SYN-SCOPE-TIMEOUT-INVALID` | syntax | `cases/syntax/SYN-SCOPE-TIMEOUT-INVALID.json` | `snapshots/syntax/SYN-SCOPE-TIMEOUT-INVALID.json` |
| `SYN-TASK-OUTSIDE-SCOPE` | syntax | `cases/syntax/SYN-TASK-OUTSIDE-SCOPE.json` | `snapshots/syntax/SYN-TASK-OUTSIDE-SCOPE.json` |
| `SYN-UNEXPECTED-EOF` | syntax | `cases/syntax/SYN-UNEXPECTED-EOF.json` | `snapshots/syntax/SYN-UNEXPECTED-EOF.json` |
| `SYN-UNEXPECTED-TOKEN` | syntax | `cases/syntax/SYN-UNEXPECTED-TOKEN.json` | `snapshots/syntax/SYN-UNEXPECTED-TOKEN.json` |
| `SYN-UNKNOWN-EFFECT` | syntax | `cases/syntax/SYN-UNKNOWN-EFFECT.json` | `snapshots/syntax/SYN-UNKNOWN-EFFECT.json` |
| `SYN-UNTERMINATED-BLOCK` | syntax | `cases/syntax/SYN-UNTERMINATED-BLOCK.json` | `snapshots/syntax/SYN-UNTERMINATED-BLOCK.json` |
| `SYN-UNTERMINATED-STRING` | syntax | `cases/syntax/SYN-UNTERMINATED-STRING.json` | `snapshots/syntax/SYN-UNTERMINATED-STRING.json` |
| `SYN-UNWIND-MISPLACED` | syntax | `cases/syntax/SYN-UNWIND-MISPLACED.json` | `snapshots/syntax/SYN-UNWIND-MISPLACED.json` |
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

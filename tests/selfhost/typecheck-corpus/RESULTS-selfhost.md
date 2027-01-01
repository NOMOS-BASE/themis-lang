# Self-host typecheck corpus results

Selfhost checker acceptance run: the R6 self-hosted checker is compared against the stage0 oracle contract recorded in `manifest.json`. See [the R6 plan](../../../docs/design/selfhost-typecheck-plan.md).

## Command

```
python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --themis-check <selfhost-check> --no-build --checker-kind selfhost --results-basename RESULTS-selfhost
```

## Summary

- Cases: 40 (6 positive, 34 negative)
- Passed: 40
- Failed: 0
- Positive build/run: 5 built and ran, 1 check-only
- Checker under test: selfhost checker (stage1) (`stage1`, sha256 `3e291be65b811d8aa46da3f1931698037bc3b0187578cb0853b6c7382067b86d`)
- Selfhost source: `selfhost/compiler.themis` (sha256 `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`)
- Note: stage1 built from selfhost/compiler.themis at 12f277d9...; built and ran 5 declared positives with stage0 themis-build
- Stage0 reference contract: `themis-check` (themis-typeck schema 1.2), registry version 0.0.8

## Positive cases

| Case | Rule | Expected | Observed | Positive build/run | Result |
|---|---|---|---|---|---|
| `positive_atomics` | `positive.atomics` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_conversion_propagate` | `positive.conversion-propagate` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_effects_capabilities` | `positive.effects-capabilities` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_ownership_borrow_linear` | `positive.ownership-borrow-linear` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_scope_task` | `positive.scope-task` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_types_records_enums_arrays_tuples` | `positive.types-records-enums-arrays-tuples` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |

## Negative cases

| Case | Rule | Expected codes (category) | Observed codes | Result |
|---|---|---|---|---|
| `neg_aliasing_violation` | `borrow.aliasing-violation` | BRW-ALIASING-VIOLATION (borrow) | BRW-ALIASING-VIOLATION | PASS |
| `neg_arity_mismatch` | `type.call-arity` | TYP-ARITY-MISMATCH (type) | TYP-ARITY-MISMATCH | PASS |
| `neg_array_element_type` | `array.element-type` | TYP-MISMATCH (type) | TYP-MISMATCH | PASS |
| `neg_array_size` | `array.size` | TYP-ARRAY-SIZE (type) | TYP-ARRAY-SIZE | PASS |
| `neg_atomic_place_not_atomic` | `atomic.place-not-atomic` | TYP-MISMATCH (type) | TYP-MISMATCH | PASS |
| `neg_atomic_tier_invalid` | `atomic.tier-invalid` | SYN-ATOMIC-TIER-INVALID (syntax) | SYN-ATOMIC-TIER-INVALID | PASS |
| `neg_cancel_misuse` | `scope.cancel-misuse` | SCP-CANCEL-MISUSE (scope) | SCP-CANCEL-MISUSE | PASS |
| `neg_capability_absent` | `capability.absent-on-call-path` | CAP-ABSENT (capability) | CAP-ABSENT | PASS |
| `neg_capability_linear_leak` | `capability.linear-leak` | OWN-LINEAR-LEAK (ownership) | OWN-LINEAR-LEAK | PASS |
| `neg_capability_right_absent` | `capability.right-absent` | CAP-RIGHT-ABSENT (capability) | CAP-RIGHT-ABSENT | PASS |
| `neg_capability_rights_widen` | `capability.rights-widen` | CAP-RIGHTS-WIDEN (capability) | CAP-RIGHTS-WIDEN | PASS |
| `neg_capability_scope_escape` | `capability.scope-escape` | CAP-SCOPE-ESCAPE (capability), OWN-LINEAR-LEAK (ownership) | CAP-SCOPE-ESCAPE, OWN-LINEAR-LEAK | PASS |
| `neg_conversion_missing` | `error.conversion-missing` | ERR-CONVERSION-MISSING (error) | ERR-CONVERSION-MISSING | PASS |
| `neg_conversion_not_failure_path` | `error.conversion-not-failure-path` | ERR-CONVERSION-NOT-FAILURE-PATH (error) | ERR-CONVERSION-NOT-FAILURE-PATH | PASS |
| `neg_dangling_reference` | `borrow.dangling-reference` | BRW-DANGLING-REFERENCE (borrow) | BRW-DANGLING-REFERENCE | PASS |
| `neg_data_race` | `scope.data-race` | SCP-DATA-RACE (scope) | SCP-DATA-RACE | PASS |
| `neg_effect_outside_set` | `effects.callee-outside-set` | EFX-OUTSIDE-SET (effect) | EFX-OUTSIDE-SET | PASS |
| `neg_enum_pattern_mismatch` | `pattern.type-mismatch` | TYP-PATTERN-MISMATCH (type) | TYP-PATTERN-MISMATCH | PASS |
| `neg_immutable_assign` | `mutability.immutable-assign` | TYP-IMMUTABLE-ASSIGN (type) | TYP-IMMUTABLE-ASSIGN | PASS |
| `neg_move_of_borrowed` | `ownership.move-of-borrowed` | OWN-MOVE-OF-BORROWED (ownership) | OWN-MOVE-OF-BORROWED | PASS |
| `neg_mutable_alias` | `borrow.mutable-alias` | BRW-MUTABLE-ALIAS (borrow) | BRW-MUTABLE-ALIAS | PASS |
| `neg_non_exhaustive_match` | `pattern.non-exhaustive` | TYP-NON-EXHAUSTIVE-MATCH (type) | TYP-NON-EXHAUSTIVE-MATCH | PASS |
| `neg_not_callable` | `type.call-not-callable` | TYP-NOT-CALLABLE (type) | TYP-NOT-CALLABLE | PASS |
| `neg_operator_mismatch` | `type.operator` | TYP-OPERATOR-MISMATCH (type) | TYP-OPERATOR-MISMATCH | PASS |
| `neg_propagate_operand` | `error.propagate-operand` | ERR-PROPAGATE-OPERAND (error) | ERR-PROPAGATE-OPERAND | PASS |
| `neg_propagate_return_mismatch` | `error.propagate-return-mismatch` | ERR-PROPAGATE-RETURN-MISMATCH (error) | ERR-PROPAGATE-RETURN-MISMATCH | PASS |
| `neg_record_field_type` | `record.field-type` | TYP-MISMATCH (type) | TYP-MISMATCH | PASS |
| `neg_record_missing_field` | `record.missing-field` | TYP-MISSING-FIELD (type) | TYP-MISSING-FIELD | PASS |
| `neg_record_unknown_field` | `record.unknown-field` | TYP-UNKNOWN-FIELD (type) | TYP-UNKNOWN-FIELD | PASS |
| `neg_return_mismatch` | `type.return` | TYP-RETURN-MISMATCH (type) | TYP-RETURN-MISMATCH | PASS |
| `neg_task_outside_scope` | `scope.task-outside-scope` | SYN-TASK-OUTSIDE-SCOPE (syntax) | SYN-TASK-OUTSIDE-SCOPE | PASS |
| `neg_tuple_element_type` | `tuple.element-type` | TYP-MISMATCH (type) | TYP-MISMATCH | PASS |
| `neg_type_mismatch_let` | `type.let-mismatch` | TYP-MISMATCH (type) | TYP-MISMATCH | PASS |
| `neg_use_after_move` | `ownership.use-after-move` | OWN-USE-AFTER-MOVE (ownership) | OWN-USE-AFTER-MOVE | PASS |

## Notes

- The corpus is independent of `tests/selfhost/corpus` and its runner. The checker binary is selected with `--themis-check`; positive build/run uses stage0 `themis-build` only for the declared executable checks.
- Positive cases with `run.build: true` are built and executed; `positive_scope_task` is check-only because the native backend rejects `CancelToken` (`LLVM-E-ABI: unresolved enum declaration CancelToken`). See manifest.json for the declared reason.
- Expected diagnostic codes are the exact sorted stage0 `themis-check --json` `diagnostic_codes`; the code -> category map is validated against `spec/diagnostics/registry.json` schema 1.2.
- This record is selfhost-check evidence against the stage0 oracle: code sets, categories, registry validity, span presence and positive build/run match. Diagnostic text and exact span byte/line values are not compared; R6.3-R6.5 remain a bounded local analysis, not a full borrow/lifetime checker.


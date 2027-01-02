# Self-host typecheck corpus results

Selfhost checker acceptance run: the R6 self-hosted checker is compared against the stage0 oracle contract recorded in `manifest.json`. See [the R6 plan](../../../docs/design/selfhost-typecheck-plan.md).

## Command

```
python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --themis-check <selfhost-check> --no-build --checker-kind selfhost --results-basename RESULTS-selfhost
```

## Summary

- Cases: 81 (16 positive, 65 negative)
- Passed: 81
- Failed: 0
- Positive build/run: 5 built and ran, 11 check-only
- Checker under test: selfhost checker (stage1) (`stage1`, sha256 `7c512a9c4fea374ee2f0351fefc38ad1d3ab5103c2d4ab544096376718d49793`)
- Selfhost source: `selfhost/compiler.themis` (sha256 `c2f1f5955a825f0fca28fe049a5a714d69456a64199ae5397a272402ab23c679`)
- Stage0 reference contract: `themis-check` (themis-typeck schema 1.2), registry version 0.0.8

## Positive cases

| Case | Rule | Expected | Observed | Positive build/run | Result |
|---|---|---|---|---|---|
| `positive_atomics` | `positive.atomics` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_conversion_propagate` | `positive.conversion-propagate` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_effects_capabilities` | `positive.effects-capabilities` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_ownership_borrow_linear` | `positive.ownership-borrow-linear` | ok=True | ok=True codes=[] | built+ran, exit 0 | PASS |
| `positive_r66_generic_bound` | `positive.r66.generic-bound` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_generic_enum` | `positive.r66.generic-enum` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_generic_enum_let_infer` | `positive.r66.generic-enum-let-infer` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_generic_impl_and_inference` | `positive.r66-generic-impl-and-inference` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_generic_record` | `positive.r66.generic-record` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_generic_record_fn` | `positive.r66.generic-record-fn` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_orphan_local_trait_accept` | `positive.r66.orphan-local-trait-accept` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_orphan_local_type_accept` | `positive.r66.orphan-local-type-accept` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_specialization_select` | `positive.r66-specialization-select` | ok=True | ok=True codes=[] | check-only | PASS |
| `positive_r66_trait_bound_satisfied` | `positive.r66-trait-bound-satisfied` | ok=True | ok=True codes=[] | check-only | PASS |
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
| `neg_r66_bound_not_satisfied` | `r66.bound-not-satisfied` | TYP-TRAIT-BOUND-NOT-SATISFIED (type) | TYP-TRAIT-BOUND-NOT-SATISFIED | PASS |
| `neg_r66_bound_trait_missing` | `r66.bound-missing-trait` | TYP-TRAIT-BOUND-NOT-SATISFIED (type) | TYP-TRAIT-BOUND-NOT-SATISFIED | PASS |
| `neg_r66_coh_overlap_blanket` | `r66.coh-overlap-blanket` | COH-OVERLAP (coherence) | COH-OVERLAP | PASS |
| `neg_r66_coh_overlap_same` | `r66.coh-overlap-same-head` | COH-OVERLAP (coherence) | COH-OVERLAP | PASS |
| `neg_r66_cross_module_impl_signature` | `r66.cross-module-impl-signature` | TYP-IMPL-SIGNATURE-MISMATCH (type) | TYP-IMPL-SIGNATURE-MISMATCH | PASS |
| `neg_r66_cross_module_overlap` | `r66.cross-module-overlap` | COH-OVERLAP (coherence) | COH-OVERLAP | PASS |
| `neg_r66_generic_bound_unmet` | `r66.generic-bound-unmet` | TYP-TRAIT-BOUND-NOT-SATISFIED (type) | TYP-TRAIT-BOUND-NOT-SATISFIED | PASS |
| `neg_r66_generic_conflicting` | `r66.generic-conflicting-inference` | TYP-CONFLICTING-INFERENCE (type) | TYP-CONFLICTING-INFERENCE | PASS |
| `neg_r66_generic_enum_arity` | `r66.generic-enum-arity` | TYP-ARITY-MISMATCH (type) | TYP-ARITY-MISMATCH | PASS |
| `neg_r66_generic_enum_non_exhaustive` | `r66.generic-enum-non-exhaustive` | TYP-NON-EXHAUSTIVE-MATCH (type) | TYP-NON-EXHAUSTIVE-MATCH | PASS |
| `neg_r66_generic_enum_variant_mismatch` | `r66.generic-enum-variant-mismatch` | TYP-RETURN-MISMATCH (type) | TYP-RETURN-MISMATCH | PASS |
| `neg_r66_generic_enum_wrong_pattern` | `r66.generic-enum-wrong-pattern` | TYP-NON-EXHAUSTIVE-MATCH (type), TYP-PATTERN-MISMATCH (type) | TYP-NON-EXHAUSTIVE-MATCH, TYP-PATTERN-MISMATCH | PASS |
| `neg_r66_generic_record_arity` | `r66.generic-record-arity` | TYP-ARITY-MISMATCH (type) | TYP-ARITY-MISMATCH | PASS |
| `neg_r66_generic_record_field_mismatch` | `r66.generic-record-field-mismatch` | TYP-MISMATCH (type) | TYP-MISMATCH | PASS |
| `neg_r66_generic_unknown_field` | `r66.generic-unknown-field` | TYP-UNKNOWN-FIELD (type) | TYP-UNKNOWN-FIELD | PASS |
| `neg_r66_generic_unresolved` | `r66.generic-unresolved-inference` | TYP-UNRESOLVED-INFERENCE (type) | TYP-UNRESOLVED-INFERENCE | PASS |
| `neg_r66_impl_body_effect` | `r66.impl-body-effect` | EFX-OUTSIDE-SET (effect) | EFX-OUTSIDE-SET | PASS |
| `neg_r66_impl_body_return_mismatch` | `r66.impl-body-return-mismatch` | TYP-RETURN-MISMATCH (type) | TYP-RETURN-MISMATCH | PASS |
| `neg_r66_impl_bound_missing` | `r66.impl-bound-missing` | TYP-TRAIT-BOUND-NOT-SATISFIED (type) | TYP-TRAIT-BOUND-NOT-SATISFIED | PASS |
| `neg_r66_impl_effects_mismatch` | `r66.impl-effects-mismatch` | TYP-IMPL-SIGNATURE-MISMATCH (type) | TYP-IMPL-SIGNATURE-MISMATCH | PASS |
| `neg_r66_impl_extra_method` | `r66.impl-extra-method` | TYP-IMPL-SIGNATURE-MISMATCH (type) | TYP-IMPL-SIGNATURE-MISMATCH | PASS |
| `neg_r66_impl_missing_method` | `r66.impl-missing-method` | TYP-IMPL-SIGNATURE-MISMATCH (type) | TYP-IMPL-SIGNATURE-MISMATCH | PASS |
| `neg_r66_impl_sig_and_overlap` | `r66.impl-signature-and-overlap` | COH-OVERLAP (coherence), TYP-IMPL-SIGNATURE-MISMATCH (type) | COH-OVERLAP, TYP-IMPL-SIGNATURE-MISMATCH | PASS |
| `neg_r66_impl_signature_mismatch` | `r66.impl-signature-mismatch` | TYP-IMPL-SIGNATURE-MISMATCH (type) | TYP-IMPL-SIGNATURE-MISMATCH | PASS |
| `neg_r66_orphan_blanket_foreign_trait` | `r66.orphan-blanket-foreign-trait` | COH-ORPHAN (coherence) | COH-ORPHAN | PASS |
| `neg_r66_orphan_foreign_trait_foreign_type` | `r66.orphan-foreign-trait-foreign-type` | COH-ORPHAN (coherence) | COH-ORPHAN | PASS |
| `neg_r66_orphan_foreign_trait_primitive` | `r66.orphan-foreign-trait-primitive` | COH-ORPHAN (coherence) | COH-ORPHAN | PASS |
| `neg_r66_special_same_head` | `r66.coh-special-same-head` | COH-OVERLAP (coherence) | COH-OVERLAP | PASS |
| `neg_r66_trait_bound_missing` | `r66.trait-bound-missing` | TYP-TRAIT-BOUND-NOT-SATISFIED (type) | TYP-TRAIT-BOUND-NOT-SATISFIED | PASS |
| `neg_r66_unknown_impl_trait` | `r66.impl-unknown-trait` | TYP-UNKNOWN-TYPE (type) | TYP-UNKNOWN-TYPE | PASS |
| `neg_r66_unknown_impl_type` | `r66.impl-unknown-type` | TYP-UNKNOWN-TYPE (type) | TYP-UNKNOWN-TYPE | PASS |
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
- This record is selfhost-check evidence against the stage0 oracle: code sets, categories, registry validity, span presence and positive build/run match. R6.7 additionally compares all diagnostic fields/rendered text/spans for `parity: exact` cases and seven-field spans for `span_parity` cases; for other cases diagnostic text and exact span byte/line values are not compared. R6.3-R6.5 remain a bounded local analysis, not a full borrow/lifetime checker.
- R6.6 coverage includes trait/impl method bodies, generic record/enum declarations and nominal type arguments, and a multi-module bundle mode (`programs`; stage0 receives the original files) for `COH-ORPHAN` and cross-module coherence/signature checks. `COH-GEN-OVERLAP` is a stage0 generation-reload API check never emitted by single-source `themis-check`; monomorphization caps and const-evaluation budgets are not checked. R6.7 diagnostic parity: cases with `parity: exact` compare all stage0 diagnostic fields, rendered text and spans; `span_parity` cases compare seven-field spans (multi-module). The selfhost run is given a `// @themis-file` marker bundle so per-file byte/line/column/file spans match stage0; other negative cases still compare codes/categories/registry validity/span presence, not full diagnostic text or spans. See the R6 plan sections 3.6-3.7.


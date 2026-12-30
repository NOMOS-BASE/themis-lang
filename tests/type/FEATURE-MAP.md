# tests/type -- feature and diagnostic map (DR-LDS-O14 closed subset)

Every supported feature of the closed V1 subset (DR-LDS-O14) and every
diagnostic code emitted by `themis-typeck` / `themis-check` mapped to the
fixture that exercises it. Fixture names are relative to `tests/type/`.

## Closed subset features

| Subset feature (DR-LDS-O14) | Conformance ID | Fixtures |
|---|---|---|
| Closed keyword and operator set; no macros, abbreviations, user-defined operators or implicit conversions | SUB-KW-01, SUB-EXCL-01 | positive/prims_and_binops, positive/comparison_and_logic, negative/typ_const_overflow, negative/typ_operator_mismatch, negative/typ_implicit_int_to_float, negative/typ_implicit_float_to_int, negative/typ_implicit_int_to_bool |
| Ownership, move and named-region borrowing | SUB-OWN-01 | positive/move_and_borrow, positive/region_alloc_borrow, positive/borrow_mut_region, positive/borrow_type |
| Lexical region and arena with an explicit allocator value | SUB-REG-01 | positive/region_alloc_borrow, positive/borrow_mut_region, positive/borrow_type, positive/linear_type |
| Linear resources (consumed exactly once; leaked linear value rejected) | SUB-LIN-01 | positive/linear_type |
| One structured scope; no detached tasks | SUB-SCOPE-01 | positive/scope_nested_shadowing, positive/load_unload |
| Two-tier atomics (sequential consistency plus relaxed tier) | SUB-ATOM-01 | positive/atomic_type, positive/atomic_seq_ops, positive/atomic_relaxed_ops |
| One declared aliasing model (Tree Borrows family) | SUB-ALIAS-01 | positive/borrow_type, positive/region_alloc_borrow, positive/borrow_mut_region (every fixture module declares `aliasing tree_borrows`) |
| Explicit effect sets, linear capabilities and boundary grants | SUB-EFF-01, SUB-CAP-01 | positive/capability_grant, positive/export_version, positive/dispatch (functions declare `effects none`, `effects memory_mutate`, `effects filesystem`; dispatch targets exported fn names only, see negative/typ_dispatch_not_exported) |
| Bidirectional checking with local HM inference; boundary annotations | SUB-INF-01 | positive/let_inferred, positive/let_annotated, positive/generic_fn_infer, positive/record_literal_field, negative/typ_unresolved_inference, negative/typ_conflicting_inference |
| Generics and traits with Rust-style coherence; monomorphization; no specialization, no negative impls | SUB-GEN-01 | positive/generic_fn_infer, positive/generic_record, positive/local_trait_impl, positive/generic_blanket_impl, positive/generic_bound_blanket; coherence/* (11 fixtures); mono/* (9 fixtures) |
| Bounded const evaluation with declared, overridable budgets | SUB-CONST-01 | positive/const_ref, positive/const_forward_ref; budget/* (9 fixtures); negative/typ_not_constant, negative/const_overflow |
| Module, lifecycle and generation constructs: stable module id, generation id, versioned export table, dispatch indirection, load/unload | SUB-MOD-01 | positive/export_version, positive/dispatch, positive/load_unload, negative/typ_dispatch_not_exported, coherence/local_type_accept (generation 2, impl identity carries the generation; dispatch targets exported fn names only) |

## Diagnostic codes

### Type diagnostics

| Code | Fixtures |
|---|---|
| TYP-ARITY-MISMATCH | negative/typ_arity_mismatch, negative/multi_return_and_arity |
| TYP-ARRAY-SIZE | negative/typ_array_size |
| TYP-CONFLICTING-INFERENCE | negative/typ_conflicting_inference |
| TYP-DUPLICATE-DECL | negative/typ_duplicate_decl, negative/typ_duplicate_local, negative/multi_duplicate_and_unknown_type |
| TYP-EXPORT-INVALID | negative/typ_export_invalid |
| TYP-IMMUTABLE-ASSIGN | negative/typ_immutable_assign, negative/multi_immutable_and_mismatch |
| TYP-IMPL-SIGNATURE-MISMATCH | negative/typ_impl_signature_mismatch |
| TYP-MISMATCH | negative/typ_mismatch_let, negative/typ_implicit_int_to_float, negative/typ_implicit_float_to_int, negative/typ_implicit_int_to_bool, negative/multi_immutable_and_mismatch |
| TYP-MISSING-FIELD | negative/typ_missing_field |
| TYP-NON-EXHAUSTIVE-MATCH | negative/typ_non_exhaustive_match, negative/multi_non_exhaustive_and_pattern |
| TYP-NOT-CALLABLE | negative/typ_not_callable, negative/multi_operator_and_not_callable |
| TYP-NOT-CONSTANT | negative/typ_not_constant |
| TYP-OPERATOR-MISMATCH | negative/typ_operator_mismatch, negative/typ_const_overflow, negative/multi_operator_and_not_callable |
| TYP-PATTERN-MISMATCH | negative/typ_pattern_mismatch, negative/multi_non_exhaustive_and_pattern |
| TYP-RETURN-MISMATCH | negative/typ_return_mismatch, negative/multi_return_and_arity |
| TYP-TRAIT-BOUND-NOT-SATISFIED | negative/typ_trait_bound_not_satisfied, coherence/trait_bound_not_satisfied |
| TYP-UNKNOWN-FIELD | negative/typ_unknown_field, negative/multi_unknown_name_and_field |
| TYP-UNKNOWN-NAME | negative/typ_unknown_name, negative/multi_unknown_name_and_field, negative/typ_dispatch_not_exported |
| TYP-UNKNOWN-TYPE | negative/typ_unknown_type, negative/multi_duplicate_and_unknown_type |
| TYP-UNRESOLVED-INFERENCE | negative/typ_unresolved_inference |

### Coherence diagnostics

| Code | Fixtures |
|---|---|
| COH-ORPHAN | coherence/orphan_foreign_trait_foreign_type, coherence/orphan_foreign_trait_primitive, coherence/orphan_blanket_foreign_trait |
| COH-OVERLAP | coherence/overlap_same_module, coherence/overlap_cross_module, coherence/overlap_blanket_vs_concrete |
| COH-GEN-OVERLAP | no CLI fixture: emitted only by the library API `check_generation_coherence` (load-time generation coherence); covered by the crate unit test in `compiler/crates/typeck/src/tests_coherence.rs` |

### Compile-time budget diagnostics

| Code | Fixtures |
|---|---|
| BUDGET-CYCLE | budget/cycle_type_self, budget/cycle_type_generic, budget/cycle_const |
| BUDGET-DEPTH-LIMIT | budget/depth_limit |
| BUDGET-FUEL-LIMIT | budget/fuel_declared_limit, budget/fuel_global_override |
| BUDGET-OVERRIDE-UNBOUNDED | budget/override_unbounded |
| BUDGET-TYPE-LENGTH-LIMIT | budget/type_length_limit |

### Monomorphization diagnostics

| Code | Fixtures |
|---|---|
| MONO-CYCLE | mono/cycle_self_expanding |
| MONO-DEPTH-LIMIT | mono/depth_limit |
| MONO-OVERRIDE-UNBOUNDED | mono/override_unbounded |
| MONO-SIZE-LIMIT | mono/size_limit |
| MONO-SPEC-LIMIT | mono/spec_limit |

## Acceptance fixtures without diagnostics

| Aspect | Fixtures |
|---|---|
| Orphan rule accepts local trait or local type | coherence/local_trait_accept, coherence/local_type_accept |
| Unique impl selection recorded in `impl_selection` | coherence/local_trait_accept, coherence/local_type_accept, coherence/unique_selection, coherence/bound_blanket_ok |
| Generic bound satisfied by a blanket impl | coherence/bound_blanket_ok, positive/generic_bound_blanket |
| Raised profile override accepted | budget/override_raise_ok, mono/override_raise_ok |
| Specialization identities recorded | mono/two_specializations, mono/generic_record, mono/generic_enum |

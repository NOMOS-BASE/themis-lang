# tests/errors -- feature and diagnostic map (WP-09, GATE-04)

Fixture paths are relative to `tests/errors/`.

## LDS 7 error model and DR-LDS-O07/O08/O09

| Feature | Fixtures |
|---|---|
| Exhaustive Result match (ok/err) | positive/er01_result_match_exhaustive, er03_result_match_with_conversion |
| Exhaustive Option match (some/none) | positive/er02_option_match_exhaustive |
| Result/Option constructors lower | positive/er11_constructors_without_match |
| No implicit exception syntax | negative/n01_implicit_exception_throw, n02_implicit_exception_question_mark |
| Non-exhaustive branch rejected | negative/n03_result_match_non_exhaustive, n04_option_match_non_exhaustive |
| Wrong variant pattern rejected | negative/n05_option_pattern_mismatch |
| Propagation on Result same error type | positive/er04_propagate_result_same_type |
| Propagation on Option | positive/er05_propagate_option |
| Propagation operand must be Result/Option | negative/n06_propagate_on_int_operand, n07_propagate_on_record_operand |
| Propagation return-type match | negative/n08_propagate_result_in_int_function, n09_propagate_result_in_option_function, n10_propagate_option_in_result_function, n11_propagate_option_element_mismatch |
| Propagation with conversion relation | positive/er13_propagate_conversion_relation (declared Text->Int relation lowers with propagate node, conversion_relation_id and path_id; resolved gap witness g01) |
| Declared conversion relation accepted | positive/er06_convert_declared_relation |
| Conversion relation missing / ambiguous / transitive / blanket | negative/n12_conversion_missing, n13_conversion_ambiguous, n14_conversion_transitive_chain, n15_conversion_blanket |
| Conversion only on failure path | negative/n16_conversion_not_failure_path |
| Closed panic classes | positive/er07_panic_invariant_violation, er08_panic_resource_exhaustion, er09_panic_explicit_abort |
| Explicit unwind boundary | positive/er10_panic_unwind_boundary |
| Panic with live linear / capability rejected | negative/n17_panic_with_live_linear, n18_panic_with_live_capability |
| Panic boundary mix across modules | negative/n19_panic_boundary_mix |
| Invalid or missing panic class | negative/n20_panic_invalid_class, n21_panic_missing_class |
| Panic never on the Result channel | negative/n22_panic_not_on_result_channel |
| Result arity and return mismatch | negative/n23_result_arity_mismatch, n24_plain_return_mismatch |
| Failure-path records in TIR | positive/er01, er02, er03 (err/none arm carries failure_path, count 1), positive/er14_result_option_match_failure_path (count 2: Result err arm and Option none arm; resolved gap witness g02) |

## Diagnostic codes emitted by fixtures

| Code | Fixtures |
|---|---|
| TYP-NON-EXHAUSTIVE-MATCH | negative/n03, n04, n05 |
| TYP-PATTERN-MISMATCH | negative/n05_option_pattern_mismatch |
| ERR-PROPAGATE-OPERAND | negative/n06_propagate_on_int_operand, n07_propagate_on_record_operand |
| ERR-PROPAGATE-RETURN-MISMATCH | negative/n08, n09, n10, n11 |
| ERR-CONVERSION-MISSING | negative/n12_conversion_missing |
| COH-OVERLAP | negative/n13_conversion_ambiguous |
| ERR-CONVERSION-AMBIGUOUS | negative/n13_conversion_ambiguous |
| ERR-CONVERSION-CHAIN | negative/n14_conversion_transitive_chain |
| ERR-CONVERSION-BLANKET | negative/n15_conversion_blanket |
| ERR-CONVERSION-NOT-FAILURE-PATH | negative/n16_conversion_not_failure_path |
| ERR-PANIC-LIVE-LINEAR | negative/n17_panic_with_live_linear |
| ERR-PANIC-LIVE-CAPABILITY | negative/n18_panic_with_live_capability |
| ERR-PANIC-BOUNDARY-MIX | negative/n19_panic_boundary_mix |
| SYN-INVALID-PANIC-CLASS | negative/n20_panic_invalid_class, n21_panic_missing_class |
| TYP-MISMATCH | negative/n22_panic_not_on_result_channel |
| TYP-ARITY-MISMATCH | negative/n23_result_arity_mismatch |
| TYP-RETURN-MISMATCH | negative/n11_propagate_option_element_mismatch, n24_plain_return_mismatch |
| SYN-UNEXPECTED-TOKEN | negative/n01_implicit_exception_throw |
| SYN-DISALLOWED-TOKEN | negative/n02_implicit_exception_question_mark |
| OWN-LINEAR-LEAK | negative/n17, n18 (panic with live linear/capability also leaves it unconsumed) |
| TYP-UNKNOWN-NAME | negative/n15_conversion_blanket |

## Registry codes with no CLI fixture in this suite

| Code | Reason |
|---|---|
| ERR-PANIC-IMPLICIT-UNWIND | reserved registry code; unwind only via declared boundary (tests/diagnostics/library-only.json) |
| ERR-RUNTIME-CHECK-UNATTRIBUTED | reserved registry code; every panic carries runtime_check_id (tests/diagnostics/library-only.json) |

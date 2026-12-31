# tests/ownership -- feature and diagnostic map (WP-07, GATE-04)

Fixture paths are relative to `tests/ownership/`.

## LDS 6.2 checked-code prohibitions

| Prohibition | Fixtures | Codes |
|---|---|---|
| Use-after-free | prohibition/p01_use_after_move, prohibition/p11_move_of_borrowed, rule_boundary/rb01_move_then_use, rule_boundary/rb02_field_use_after_field_move, rule_boundary/rb03_whole_record_after_partial_move, rule_boundary/rb09_borrow_of_moved | OWN-USE-AFTER-MOVE, OWN-MOVE-OF-BORROWED |
| Double free | prohibition/p02_double_consume, prohibition/p10_unconsumed_linear, rule_boundary/rb04_linear_double_consume, rule_boundary/rb05_linear_unconsumed | OWN-LINEAR-DUPLICATE, OWN-LINEAR-LEAK |
| Invalid aliasing of mutable memory | prohibition/p03_mutable_aliasing, prohibition/p12_aliasing_violation, rule_boundary/rb07_two_mut_borrows, rule_boundary/rb08_shared_over_mutable | BRW-MUTABLE-ALIAS, BRW-ALIASING-VIOLATION |
| Out-of-bounds access | prohibition/p04_out_of_bounds | SYN-UNEXPECTED-TOKEN (outside the closed subset; rejected at parse) |
| Invalid reference creation | prohibition/p05_invalid_reference_creation | BRW-DANGLING-REFERENCE |
| Lifetime bypass | prohibition/p06_lifetime_bypass, p13_region_escape, p14_allocator_mismatch, p15_join_escape, rule_boundary/rb10, rb11, rb12 | RGN-ESCAPE, RGN-ALLOCATOR-MISMATCH, BRW-DANGLING-REFERENCE, BRW-LIFETIME-MISMATCH, SCP-JOIN-ESCAPE, TYP-RETURN-MISMATCH |
| Data races | prohibition/p07_data_race, p16_cancel_misuse, concurrency/cc_negative_data_race_* | SCP-DATA-RACE, SCP-CANCEL-MISUSE |
| Uninitialized reads | prohibition/p08_uninitialized_read | SYN-EXPECTED-TOKEN (no uninitialized binding form; OWN-UNINITIALIZED-USE library-only) |
| Arbitrary pointer dereference without a verified contract | prohibition/p09_arbitrary_pointer_deref | TYP-UNKNOWN-TYPE (no pointer type in subset) |

## LDS 6.4 regions and allocators

| Obligation | Fixtures |
|---|---|
| Region lifetime checked; escape rejected | prohibition/p13_region_escape |
| Allocator argument matches the enclosing region | prohibition/p14_allocator_mismatch |
| Region handle borrow inside its block accepted | positive/region_alloc_borrow |
| Structured child handle rejected outside scope | prohibition/p15_join_escape |

## Concurrency subset (D-04)

| Construct | Fixture |
|---|---|
| Two-tier atomics (seq, relaxed) accepted | positive/atomic_seq, positive/atomic_relaxed, concurrency/cc_positive_atomic_seq_cas, cc_positive_atomic_relaxed |
| Race-free sibling tasks | concurrency/cc_positive_siblings_read_shared_param, cc_positive_siblings_atomic_stores |
| Ordered parent statement before spawn | concurrency/cc_positive_parent_write_before_spawn |
| Data race rejected | concurrency/cc_negative_data_race_two_writes, cc_negative_data_race_write_read, cc_negative_data_race_atomic_vs_nonatomic, cc_negative_data_race_field_write, cc_negative_data_race_parent_after_spawn |
| Out-of-subset rejected | concurrency/cc_out_of_subset_spawn, cc_out_of_subset_detached, cc_negative_atomic_tier_invalid |

## Diagnostic codes emitted by fixtures

| Code | Fixtures |
|---|---|
| OWN-USE-AFTER-MOVE | prohibition/p01_use_after_move, rule_boundary/rb01, rb02, rb03, rb09 |
| OWN-MOVE-OF-BORROWED | prohibition/p11_move_of_borrowed, rule_boundary/rb06 |
| OWN-LINEAR-DUPLICATE | prohibition/p02_double_consume, rule_boundary/rb04 |
| OWN-LINEAR-LEAK | prohibition/p02, p10_unconsumed_linear, rule_boundary/rb04, rb05 |
| BRW-MUTABLE-ALIAS | prohibition/p03_mutable_aliasing, rule_boundary/rb07 |
| BRW-ALIASING-VIOLATION | prohibition/p12_aliasing_violation, rule_boundary/rb08 |
| BRW-DANGLING-REFERENCE | prohibition/p05_invalid_reference_creation, p06_lifetime_bypass, rule_boundary/rb11 |
| BRW-LIFETIME-MISMATCH | rule_boundary/rb10, rb12 |
| RGN-ESCAPE | prohibition/p13_region_escape |
| RGN-ALLOCATOR-MISMATCH | prohibition/p14_allocator_mismatch |
| SCP-DATA-RACE | prohibition/p07_data_race, concurrency/cc_negative_data_race_two_writes, cc_negative_data_race_write_read, cc_negative_data_race_atomic_vs_nonatomic, cc_negative_data_race_field_write, cc_negative_data_race_parent_after_spawn |
| SCP-JOIN-ESCAPE | prohibition/p15_join_escape |
| SCP-CANCEL-MISUSE | prohibition/p16_cancel_misuse |
| SYN-UNEXPECTED-TOKEN | prohibition/p04_out_of_bounds |
| SYN-EXPECTED-TOKEN | prohibition/p08_uninitialized_read |
| SYN-EXCLUDED-CONSTRUCT | concurrency/cc_out_of_subset_spawn, cc_out_of_subset_detached |
| SYN-ATOMIC-TIER-INVALID | concurrency/cc_negative_atomic_tier_invalid |
| TYP-UNKNOWN-TYPE | prohibition/p09_arbitrary_pointer_deref |
| TYP-UNKNOWN-NAME | prohibition/p15_join_escape |
| TYP-RETURN-MISMATCH | rule_boundary/rb12 |

## Registry codes with no CLI fixture in this suite

| Code | Reason |
|---|---|
| OWN-UNINITIALIZED-USE | library-only; grammar has no uninitialized binding production (tests/diagnostics/library-only.json) |
| RGN-GENERATION-EXPIRED | library-only; no region release form |
| RGN-RELEASE-LIVE-VALUE | library-only; no explicit region release form |
| SCP-TASK-ESCAPE | shadowed by SYN-TASK-OUTSIDE-SCOPE at parse; library-only |

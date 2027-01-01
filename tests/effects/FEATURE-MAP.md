# tests/effects -- feature and diagnostic map (WP-08, GATE-04)

Fixture paths are relative to `tests/effects/`.

## LDS 8.1 effects / LDS 8.2 capabilities / DR-LDS-O13

| Feature | Fixtures |
|---|---|
| Callee effect included in caller set (accepted) | positive/e01_subset_call |
| Empty effect set (`effects none`) | positive/e02_effect_none_empty, positive/e04_attenuation_subset (effect present with capability) |
| Callee effect outside caller set rejected | negative/n01_effect_outside_set, n02_effect_outside_set_nested, n03_effect_outside_set_dispatch, n04_effect_outside_set_different_class |
| Capability boundary grant | positive/e03_capability_grant_boundary |
| Capability absent on call path rejected | negative/n05_capability_absent_on_call_path, n06_callee_missing_capability_signature |
| Attenuation rights subset accepted | positive/e04_attenuation_subset, e05_attenuation_full_rights, e06_attenuation_inferred_type |
| Attenuation rights widening rejected | negative/n07_capability_rights_widen |
| Non-attenuable class derivation rejected | negative/n08_capability_derived_non_attenuable |
| Grant origin boundary / audit marker | positive/e03_capability_grant_boundary, negative/n13_capability_forge_no_grant, n14_grant_outside_boundary, n15_non_attenuable_missing_audit |
| Lexical revocation / scope escape | negative/n09_capability_use_after_revoke_scope |
| Capability linearity | negative/n10_capability_double_use, n11_capability_copy_without_move, n12_capability_leak_unconsumed |
| Capability moved between bindings | positive/e07_capability_moved_between_bindings |
| Coverage marker absent vs incomplete | positive/e08_absent_vs_incomplete_markers, positive/e02_effect_none_empty, positive/e01_subset_call |
| Partial capability analysis marker | positive/e09_partial_marker_incomplete_markers (low_level and dispatch functions lower with coverage `incomplete`; resolved gap witness e09) |
| Failed static capability never downgraded to runtime check | negative/n16_static_capability_not_downgraded |
| Grant parameter `requires` right held by the available capability | positive/e11_capability_requires_satisfied |
| Grant parameter `requires` right absent from the attenuated binding | negative/n17_capability_right_absent (`CAP-RIGHT-ABSENT`) |
| Function value called indirectly lowers to `fn_ref`/`call_indirect` | positive/e10_function_value_indirect_call (closed former gap witness e09) |

## Diagnostic codes emitted by fixtures

| Code | Fixtures |
|---|---|
| EFX-OUTSIDE-SET | negative/n01_effect_outside_set, n02_effect_outside_set_nested, n03_effect_outside_set_dispatch, n04_effect_outside_set_different_class |
| CAP-ABSENT | negative/n05_capability_absent_on_call_path, n06_callee_missing_capability_signature, n16_static_capability_not_downgraded |
| CAP-RIGHT-ABSENT | negative/n17_capability_right_absent |
| CAP-RIGHTS-WIDEN | negative/n07_capability_rights_widen |
| CAP-DERIVED-NON-ATTENUABLE | negative/n08_capability_derived_non_attenuable |
| CAP-SCOPE-ESCAPE | negative/n09_capability_use_after_revoke_scope |
| CAP-UNTRACEABLE-PARENT | negative/n13_capability_forge_no_grant, n14_grant_outside_boundary |
| OWN-LINEAR-DUPLICATE | negative/n11_capability_copy_without_move |
| OWN-LINEAR-LEAK | negative/n09, n10, n11, n12 |
| OWN-USE-AFTER-MOVE | negative/n10_capability_double_use |
| SYN-MISSING-AUDIT-MARKER | negative/n15_non_attenuable_missing_audit |

## Registry codes with no CLI fixture in this suite

| Code | Reason |
|---|---|
| CAP-ANALYSIS-PARTIAL | reserved coverage-marker diagnostic; no emitter in the tree (typed coverage marker only) |
| EFX-ANALYSIS-PARTIAL | reserved coverage-marker diagnostic; no emitter in the tree |
| EFX-CANCEL-WITHOUT-TOKEN | no emitter; cancel-without-token is reported as SCP-CANCEL-MISUSE, covered in tests/ownership/prohibition/p16_cancel_misuse |

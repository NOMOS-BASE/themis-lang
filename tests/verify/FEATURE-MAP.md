# Independent TIR verifier conformance feature map (WP-32)

Map from verifier obligation classes and rules to the tracked suite cases in
`tests/verify/` and the crate-level rule tests in
`compiler/crates/verify/tests/`.

- Suite-only rows are observable through the released `tir-verify` binary and
  are exercised by `run_verify_suite.py` as cases V01-V31.
- Crate-test rows are rules whose negative input is rejected by `VR-STRUCT`
  first (`TIR-21`/`TIR-22`) or which are only reachable through the public
  `evaluate` entry point; they are exercised in
  `compiler/crates/verify/tests/coverage_v3.rs` (plus the existing
  `obligations.rs` tests for the pre-pass-2 rules).
- V29 covers every pre-v3 rule on the positive side through the 49 canonical
  positive fixtures and checks `VR-EXH=pass` and `VR-ABI=pass` for each.

## Obligation coverage

| Obligation | Rules added or changed | Suite cases | Crate tests |
|---|---|---|---|
| `VR-STRUCT` | TIR 0.0.9 acceptance window, `requires` on grant capability arguments, `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect`, `byte_text` structural rules (53 instruction kinds) | V17, V29, V30, V31 | `coverage_v3.rs` `bytes_eq_is_accepted_and_operand_types_are_checked`; `tests/primitive_instructions.rs`; `tests/verify.rs` |
| `VR-OWN` | `OWN-USE-AFTER-MOVE`; `OWN-LINEAR-USE-TWICE`, `OWN-PANIC-LIVE-LINEAR` and `OWN-LINEAR-DISCIPLINE` unchanged | V01, V02, V29 | `coverage_v3.rs` `own_*`; `obligations.rs` `own_*` |
| `VR-LIFE` | unchanged | V29 | `obligations.rs` `life_*` |
| `VR-RGN` | `bytes_from_text`, `text_from_bytes` and `byte_text` added to the allocating instruction set for `RGN-ALLOCATOR-MISMATCH`, `RGN-REGION-UNKNOWN`, `RGN-ESCAPE` and `RGN-REGION-DISCIPLINE` | V14, V15, V16, V29 | `coverage_v3.rs` `rgn_byte_conversion_*`; `obligations.rs` `rgn_*` |
| `VR-SCP` | `SCP-TIMEOUT-UNIT-UNKNOWN` removed: both `milliseconds` and `seconds` timeout units are modeled; `SCP-SCOPE-REGION-FIELDS` also re-checks timeout value/unit shape | V26, V29 | `coverage_v3.rs` `scp_seconds_timeout_is_proven`; `obligations.rs` `scp_*` |
| `VR-CONC` | `CONC-INTERPROCEDURAL-UNKNOWN` narrowed to unresolved call/dispatch/indirect targets while tasks may run; `CONC-ATOMIC-OPERAND-TYPE` added; `CONC-DR-SUBSET` extended over resolved callees; interprocedural parameter access summaries over direct calls, export-table dispatch and fn-type candidates | V20, V25, V29 | `coverage_v3.rs` `conc_indirect_call_in_task_region_is_analyzed`, `conc_unresolved_indirect_callee_stays_unknown`, `conc_interprocedural_*`, `conc_atomic_operand_types_are_rechecked`; `obligations.rs` `conc_*` |
| `VR-EFF` | Host-provisioned boundary `capability_grant` exempt from the class-effect rule; `capability_derive`/`capability_revoke` still require it; `dispatch` effects resolve through the export table; `call_indirect` resolves through direct `fn_ref`/`let` alias or fn-type candidates; `incomplete` coverage markers re-derived instead of yielding `unknown`; `EFF-DISPATCH-UNKNOWN` only for unresolved targets | V18, V19, V21, V22, V23, V27, V28, V29 | `coverage_v3.rs` `eff_*`; `obligations.rs` `eff_*` |
| `VR-CAP` | `CAP-REQUIRED-RIGHT` covers direct calls, dispatch and indirect calls and intersects rights through block parameters; `CAP-ATTENUATION` checks parent rights for all provenance forms; `incomplete` coverage markers re-derived; `CAP-DISCIPLINE` extended | V12, V13, V24, V29 | `coverage_v3.rs` `cap_*`; `obligations.rs` `cap_*` |
| `VR-ERR` | unchanged | V29 | `obligations.rs` `err_*` |
| `VR-EXH` | New defect-checked fragment: `EXH-PATTERN-KIND`, `EXH-CLOSED-COVERAGE`, `EXH-DEFAULT-DISPOSITION`, `EXH-ARM-UNIQUE`, `EXH-PAYLOAD-ATTRIBUTION`, `EXH-MATCH-DISCIPLINE` | V03, V04, V05, V20, V29 | `coverage_v3.rs` `exh_*` |
| `VR-ABI` | New defect-checked fragment: `ABI-ENTRY-SIGNATURE`, `ABI-ENTRY-SHAPE`, `ABI-EXPORT-VISIBILITY`, `ABI-EXPORT-RESOLUTION`, `ABI-CAPABILITY-GRANT`, `ABI-DISPATCH-TARGET`, `ABI-MODULE-CONTRACT`, `ABI-CONTRACT-DISCIPLINE` | V06-V11, V29 | `coverage_v3.rs` `abi_*` |

## Rule to case map

| Rule id | Obligation | Suite case | Crate test |
|---|---|---|---|
| `STRUCT-CANONICAL` | `VR-STRUCT` | V17, V29, V30, V31 | `verify.rs` positive/negative tests |
| `OWN-USE-AFTER-MOVE` | `VR-OWN` | V01, V02 | `coverage_v3.rs` `own_use_after_move_fails`, `own_moved_result_used_once_is_proven` |
| `OWN-LINEAR-USE-TWICE` | `VR-OWN` | V29 (fixture TIR-OBL-01 via crate) | `obligations.rs` `own_fails_linear_use_twice_obl_01` |
| `OWN-PANIC-LIVE-LINEAR` | `VR-OWN` | - | `obligations.rs` `own_fails_panic_live_linear` |
| `OWN-LINEAR-DISCIPLINE` | `VR-OWN` | V01 (absent on fail), V02 | `obligations.rs` `own_proven_ok_tir_13` |
| `LIFE-BORROW-REGION-UNDECLARED` | `VR-LIFE` | V29 positives | `obligations.rs` `life_fails_borrow_type_undeclared_region` |
| `LIFE-BORROW-AFTER-MOVE`, `LIFE-BORROW-RESULT-TYPE`, `LIFE-TREE-BORROWS-SUBSET`, `LIFE-ALIASING-UNSUPPORTED` | `VR-LIFE` | V29 positives | `obligations.rs` `life_*` |
| `RGN-ALLOCATOR-MISMATCH` | `VR-RGN` | V15 | `coverage_v3.rs`, `obligations.rs` |
| `RGN-REGION-UNKNOWN` | `VR-RGN` | V29 | `obligations.rs` |
| `RGN-ESCAPE` | `VR-RGN` | V16 | `coverage_v3.rs` |
| `RGN-REGION-DISCIPLINE` | `VR-RGN` | V14, V17 | `coverage_v3.rs` |
| `SCP-SCOPE-REGION-FIELDS` | `VR-SCP` | V26, V29 | `obligations.rs` `scp_*` |
| `SCP-JOIN-MISSING`, `SCP-CANCEL-MISUSE` | `VR-SCP` | V29 | `obligations.rs` `scp_*` |
| `SCP-STRUCTURED-DISCIPLINE` | `VR-SCP` | V26, V29 | `obligations.rs` `scp_proven_*`, `coverage_v3.rs` `scp_seconds_timeout_is_proven` |
| `CONC-INTERPROCEDURAL-UNKNOWN` | `VR-CONC` | V20 (resolved, proven), V29 | `coverage_v3.rs` `conc_unresolved_indirect_callee_stays_unknown`, `conc_indirect_call_in_task_region_is_analyzed`; `obligations.rs` `conc_call_inside_task_region_is_analyzed` |
| `CONC-ATOMIC-PLACE-TYPE` | `VR-CONC` | V29 | `obligations.rs` `conc_*` |
| `CONC-ATOMIC-OPERAND-TYPE` | `VR-CONC` | V29 | `coverage_v3.rs` `conc_atomic_operand_types_are_rechecked` (evaluate level) |
| `CONC-DATA-RACE` | `VR-CONC` | V25 | `coverage_v3.rs` `conc_interprocedural_callee_write_races_parent_read`; `obligations.rs` `conc_*` |
| `CONC-DR-SUBSET` | `VR-CONC` | V20 | `coverage_v3.rs` `conc_interprocedural_callee_read_only_is_proven`; `obligations.rs` `conc_*` |
| `EFF-ANALYSIS-INCOMPLETE` | `VR-EFF` | V29 (TIR-49 unknown) | `obligations.rs` `unknown_eff_analysis_incomplete` |
| `EFF-DISPATCH-UNKNOWN` | `VR-EFF` | V29 | `coverage_v3.rs` `eff_dispatch_unresolved_target_is_unknown` (evaluate level), `conc_unresolved_indirect_callee_stays_unknown` |
| `EFF-OUTSIDE-SET` | `VR-EFF` | V19, V22, V23, V28 | `coverage_v3.rs` |
| `EFF-INCLUSION` | `VR-EFF` | V18, V21, V27 | `coverage_v3.rs` |
| `CAP-ANALYSIS-INCOMPLETE` | `VR-CAP` | V29 (TIR-49 unknown) | `obligations.rs` `unknown_cap_analysis_incomplete` |
| `CAP-REQUIRED-RIGHT` | `VR-CAP` | V13, V24 | `coverage_v3.rs` `cap_required_right_*`, `cap_required_right_through_block_param_is_intersected`, `cap_requires_declaration_order_is_rechecked` |
| `CAP-ATTENUATION` | `VR-CAP` | V29; V12/V13 pass without widening | `coverage_v3.rs` `cap_derive_cannot_widen_grant_argument_rights`; `obligations.rs` `cap_fails_attenuation_subset` |
| `CAP-GRANT-DECLARED`, `CAP-AMBIENT`, `CAP-LINEAR-TWICE` | `VR-CAP` | V29 | `obligations.rs` `cap_*` |
| `CAP-DISCIPLINE` | `VR-CAP` | V12, V21 | `obligations.rs`, `coverage_v3.rs` |
| `ERR-*` | `VR-ERR` | V29 | `obligations.rs` `err_*` |
| `EXH-PATTERN-KIND` | `VR-EXH` | - | `coverage_v3.rs` `exh_pattern_kind_mismatch_fails` (evaluate level; TIR-22 rejects first) |
| `EXH-CLOSED-COVERAGE` | `VR-EXH` | - | `coverage_v3.rs` `exh_missing_closed_variant_fails` (evaluate level), `exh_partial_closed_match_with_default_is_proven` (positive) |
| `EXH-DEFAULT-DISPOSITION` | `VR-EXH` | - | `coverage_v3.rs` `exh_default_on_exhaustive_match_fails`, `exh_missing_default_on_open_match_fails` (evaluate level) |
| `EXH-ARM-UNIQUE` | `VR-EXH` | - | `coverage_v3.rs` `exh_duplicate_arms_fail` (evaluate level) |
| `EXH-PAYLOAD-ATTRIBUTION` | `VR-EXH` | V05 | `coverage_v3.rs` `exh_misattributed_payload_binding_fails`, `exh_payload_reading_a_different_scrutinee_fails_through_verify` |
| `EXH-MATCH-DISCIPLINE` | `VR-EXH` | V03, V04, V20, V29 | `coverage_v3.rs` `exh_proven_on_closed_matches` |
| `ABI-ENTRY-SIGNATURE` | `VR-ABI` | V06, V07 | `coverage_v3.rs` `abi_entry_*` |
| `ABI-ENTRY-SHAPE` | `VR-ABI` | V08 | `coverage_v3.rs` `abi_entry_shape_requires_fn_kind` |
| `ABI-EXPORT-VISIBILITY` | `VR-ABI` | V09 | `coverage_v3.rs` `abi_exported_function_must_be_public` |
| `ABI-CAPABILITY-GRANT` | `VR-ABI` | V10 | `coverage_v3.rs` `abi_capability_export_requires_grant_boundary` |
| `ABI-EXPORT-RESOLUTION` | `VR-ABI` | V29 | `coverage_v3.rs` `abi_export_signature_mismatch_is_evaluated_independently` (evaluate level) |
| `ABI-DISPATCH-TARGET` | `VR-ABI` | V29 (fixture TIR-19 dispatch target) | `coverage_v3.rs` `abi_dispatch_target_is_rechecked` (evaluate level) |
| `ABI-MODULE-CONTRACT` | `VR-ABI` | V29 | `coverage_v3.rs` `abi_module_identity_is_rechecked` (evaluate level) |
| `ABI-CONTRACT-DISCIPLINE` | `VR-ABI` | V06, V11 | `coverage_v3.rs` `abi_proven_on_export_fixtures` |

## Suite infrastructure coverage

| Concern | Case |
|---|---|
| Deterministic `--json` report output and canonical one-line JSON | every V01-V28 case (two runs compared) |
| Sequential claim/evidence ids, one-to-one evidence and proof presence | every V01-V28 case |
| 11 obligation ids reported, never `absent` | every V01-V28 case and V29 |
| Differential compiler/verifier agreement over all 81 canonical fixtures | V29 |
| `--fuzz` determinism, zero crashes/hangs, random and mutation coverage | V30 |
| `--claims` / `--json` mode parity | V31 |

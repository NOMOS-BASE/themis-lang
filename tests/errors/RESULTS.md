# tests/errors -- run results

## Source state

- Base revision: `a2edf6df5daf3c5233b44fdda0dd0830f57a228e`, with only
  `tests/errors/**` added.
- Binaries: `themis-check`, `themis-lower`, `tir-check` (release, built by the
  runner).
- Registry schema `1.2` from `spec/diagnostics/registry.json`; TIR schema and
  canonical form `0.0.7` from `spec/tir/themis-tir-schema.md`.
- Decision records read: DR-LDS-O07, O08, O09, DR-ASR-D16.
- Date: 2026-12-31 (Asia/Ho_Chi_Minh).
- Re-run on HEAD 94f0bbb (includes C9a 7c3a0a7): golden expected.json now
  asserts the DB-0.1 mandatory runtime_checks (resource_quota call-depth check
  per non-low_level function, overflow check per i64 add/sub/mul binop) via
  mandatory_runtime_checks instead of no_runtime_checks; counts unchanged
  (37/37).
- Re-run for F4f on HEAD `fc9f00d`: the TIR 0.0.8 recursion budget (LDS 4.6)
  makes the per-function `resource_quota` check fail with `panic_record`; the
  runner now asserts `failure_behavior` per check_kind (overflow `trap`,
  resource_quota `panic_record`) instead of forcing `trap` on every mandatory
  check. No expected file changed. Two consecutive runs `ALL 37 CASES PASS`
  (registry 1.2, TIR schema and canonical form 0.0.8).

## Replay

```
python3 tests/errors/run_errors_suite.py
```

## Result

```
ALL 37 CASES PASS
```

Two consecutive runs ended with `ALL 37 CASES PASS`, exit code 0. Each fixture
runs `themis-check` twice and lowered fixtures run `themis-lower --json`
twice; stdout, stderr and exit codes were identical between runs.

| Group | Cases | Pass | Fail |
|---|---:|---:|---:|
| positive | 13 | 13 | 0 |
| negative | 24 | 24 | 0 |
| total | 37 | 37 | 0 |

Every expected and emitted code is in the registry with matching category and
severity; every check document carries the registry schema version; every
lowered document was validated by `tir-check --document`.

## WP-09 exit criteria map

| Exit criterion | Fixtures | Result |
|---|---|---|
| No source syntax provides implicit exception propagation | negative/n01_implicit_exception_throw (SYN-UNEXPECTED-TOKEN), negative/n02_implicit_exception_question_mark (SYN-DISALLOWED-TOKEN) | met |
| Every Result/Option branch is handled or explicitly propagated | positive/er01_result_match_exhaustive, er02_option_match_exhaustive, er03_result_match_with_conversion; negative/n03_result_match_non_exhaustive, n04_option_match_non_exhaustive, n05_option_pattern_mismatch (TYP-NON-EXHAUSTIVE-MATCH, TYP-PATTERN-MISMATCH) | met at check |
| Propagation accepted only on Result/Option with matching enclosing return | positive/er04_propagate_result_same_type, er05_propagate_option, er13_propagate_conversion_relation; negative/n06..n11 (ERR-PROPAGATE-OPERAND, ERR-PROPAGATE-RETURN-MISMATCH) | met at check and at lowering (er13: declared Text->Int relation lowers with propagate node, conversion_relation_id and path_id; tir-check accepts, no TIR-22) |
| Error conversion is one declared relation step | positive/er06_convert_declared_relation (rel_Text_Int in conversions and convert instruction), er13_propagate_conversion_relation (propagate with rel_Text_Int); negative/n12_conversion_missing, n13_conversion_ambiguous, n14_conversion_transitive_chain, n15_conversion_blanket, n16_conversion_not_failure_path | met |
| TIR contains failure-path records for each branch | positive/er01, er02, er03 (`failure_path_count` 1 on the err/none arm), er14_result_option_match_failure_path (`failure_path_count` 2: one Result err arm and one Option none arm in one document) | met |
| Every panic site traceable to an identifier and termination behaviour | positive/er07_panic_invariant_violation, er08_panic_resource_exhaustion, er09_panic_explicit_abort, er10_panic_unwind_boundary: each panic has class, termination, `p.panic.*` path id, resolved `rc.*` runtime check with check_kind, failure_behavior `panic_record`, mandatory true, program point; negative/n17_panic_with_live_linear, n18_panic_with_live_capability, n19_panic_boundary_mix, n20, n21, n22 | met |
| Error-path coverage definition recorded and applied | DR-ASR-D16 (DECIDED); mapping table below | partial: EPC-01/02/07 path ids reachable (arm `failure_path`, propagate `path_id`, panic `p.panic.*`); sibling-cancellation, timeout and cleanup-failure path ids are outside TIR 0.0.7 |

## Panic traceability

| Class | Expected termination | Check kind | Fixture |
|---|---|---|---|
| invariant_violation | abort | external_condition | positive/er07_panic_invariant_violation |
| resource_exhaustion | abort | resource_quota | positive/er08_panic_resource_exhaustion |
| explicit_abort | abort | external_condition | positive/er09_panic_explicit_abort |
| invariant_violation | unwind (module boundary) | external_condition | positive/er10_panic_unwind_boundary |

Every lowered panic instruction carries `runtime_check_id` matching
`^rc\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[0-9]+$` (TIR schema 0.0.7 section 1.2.4),
listed in the function `runtime_check_ids`, and a unique `p.panic.*` path id.

## DR-ASR-D16 (D-16) error-path coverage mapping

| EPC id | Category | Fixture witness in this suite or dependency | Result at this revision |
|---|---|---|---|
| EPC-01 | Result and Option failure-return edge | positive/er01, er02; er14_result_option_match_failure_path | err/none switch arms carry `failure_path` (node, path_id, conversion_relation_id, exit_kind); er14 witnesses count 2 |
| EPC-02 | Propagation conversion failure edge | positive/er04, er05, er13; negative/n12..n16 | propagate node records `conversion_relation_id` and `path_id`; er13 declared Text->Int relation lowers and validates (no TIR-22) |
| EPC-03 | Cancellation checkpoint edge | tests/ownership/positive/scope_checkpoint_join | lowered `cancel` instruction carries `path_id` |
| EPC-04 | Sibling-cancellation delivery | none | no TIR path id for sibling delivery in lowerer output |
| EPC-05 | Timeout-induced failure | none | scope `timeout` literal recorded; no timeout path id in lowerer output |
| EPC-06 | Cleanup-failure path | none | no cleanup-failure path id in lowerer output |
| EPC-07 | Abnormal termination path | positive/er07, er08, er09, er10 | lowered panic carries `p.panic.*` path id and runtime check |
| EPC-08 | Covered and uncovered path-ID lists required | none (assurance layer) | per-branch `failure_path` path ids exist for Result/Option match arms; full covered/uncovered page belongs to the assurance layer |
| EPC-09 | Mandatory cancellation and cleanup coverage blocks | none (assurance layer) | depends on EPC-04..06 path ids |
| EPC-10 | Determinism across compiler versions | runner two-run comparison; `tir-check --document` | lowered output byte-identical across two runs |
| EPC-11 | Verifier re-derivation without trusting the compiler | WP-10 verifier suite | out of scope of this suite |
| EPC-12 | TIR-09/TIR-10 path-ID schema round trip and hash sensitivity | spec/tir fixtures TIR-44; this suite witnesses panic/cancel path ids and arm `failure_path` (er01-er03, er14) | met |

## Gap witness status after TIR 0.0.7

| Witness | Before | Status at this revision |
|---|---|---|
| `errors/gap_witness/g01_propagate_conversion_lower_reject` (propagate with declared conversion relation E' != E rejected by validation, TIR-22) | gap (check ok, lower document rejected) | resolved in TIR 0.0.7 (F12): propagate node carries `conversion_relation_id` `rel_Text_Int` and a `path_id`, tir-check accepts the document. Converted to positive case `positive/er13_propagate_conversion_relation` |
| `errors/gap_witness/g02_failure_path_records_absent` (failure_path count 0; Result/Option match lowering rejected) | gap (er01-er03 checked but not lowered; no arm `failure_path` in any document) | resolved in TIR 0.0.7 (F12): Result/Option match lowers to switch arms `ok`/`err`/`some`/`none` with `failure_path` on the err/none arm. Converted to positive case `positive/er14_result_option_match_failure_path` (lowered count 2: one Result err arm, one Option none arm); er01-er03 assert `failure_path_count` 1 |
| Legacy effect keywords (`io`, `state`, `heap`) | accepted by the parser before F13 | resolved by F13: parser rejects them with `SYN-UNKNOWN-EFFECT`; the closed effect set is the only accepted spelling; this suite uses only closed keywords |

Historical notes on the pre-F12 state of the g01/g02 witnesses are kept in
the git history of this file; no gap witness remains in tests/errors.

Every tracked file in this suite is ASCII and free of repository-internal
markers.

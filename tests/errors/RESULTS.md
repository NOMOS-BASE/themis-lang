# tests/errors -- run results

## Source state

- Base revision: `a2edf6df5daf3c5233b44fdda0dd0830f57a228e`, with only
  `tests/errors/**` added.
- Binaries: `themis-check`, `themis-lower`, `tir-check` (release, built by the
  runner).
- Registry schema `1.2` from `spec/diagnostics/registry.json`; TIR schema and
  canonical form `0.0.6` from `spec/tir/themis-tir-schema.md`.
- Decision records read: DR-LDS-O07, O08, O09, DR-ASR-D16.
- Date: 2026-12-31 (Asia/Ho_Chi_Minh).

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
| positive | 11 | 11 | 0 |
| negative | 24 | 24 | 0 |
| gap_witness | 2 | 2 | 0 |
| total | 37 | 37 | 0 |

Every expected and emitted code is in the registry with matching category and
severity; every check document carries the registry schema version; every
lowered document was validated by `tir-check --document`.

## WP-09 exit criteria map

| Exit criterion | Fixtures | Result |
|---|---|---|
| No source syntax provides implicit exception propagation | negative/n01_implicit_exception_throw (SYN-UNEXPECTED-TOKEN), negative/n02_implicit_exception_question_mark (SYN-DISALLOWED-TOKEN) | met |
| Every Result/Option branch is handled or explicitly propagated | positive/er01_result_match_exhaustive, er02_option_match_exhaustive, er03_result_match_with_conversion; negative/n03_result_match_non_exhaustive, n04_option_match_non_exhaustive, n05_option_pattern_mismatch (TYP-NON-EXHAUSTIVE-MATCH, TYP-PATTERN-MISMATCH) | met at check |
| Propagation accepted only on Result/Option with matching enclosing return | positive/er04_propagate_result_same_type, er05_propagate_option; negative/n06..n11 (ERR-PROPAGATE-OPERAND, ERR-PROPAGATE-RETURN-MISMATCH) | met at check; conversion case lower gap g01 |
| Error conversion is one declared relation step | positive/er06_convert_declared_relation (rel_Text_Int in conversions and convert instruction); negative/n12_conversion_missing, n13_conversion_ambiguous, n14_conversion_transitive_chain, n15_conversion_blanket, n16_conversion_not_failure_path | met |
| TIR contains failure-path records for each branch | gap_witness/g02_failure_path_records_absent: `failure_path_count` 0; Result/Option match lowering rejected in er01-er03 | not met by lowering; recorded as gap |
| Every panic site traceable to an identifier and termination behaviour | positive/er07_panic_invariant_violation, er08_panic_resource_exhaustion, er09_panic_explicit_abort, er10_panic_unwind_boundary: each panic has class, termination, `p.panic.*` path id, resolved `rc.*` runtime check with check_kind, failure_behavior `panic_record`, mandatory true, program point; negative/n17_panic_with_live_linear, n18_panic_with_live_capability, n19_panic_boundary_mix, n20, n21, n22 | met |
| Error-path coverage definition recorded and applied | DR-ASR-D16 (DECIDED); mapping table below | partial: EPC-01/02/07 path ids reachable; arm `failure_path` and cleanup/sibling/timeout path ids absent from lowerer output |

## Panic traceability

| Class | Expected termination | Check kind | Fixture |
|---|---|---|---|
| invariant_violation | abort | external_condition | positive/er07_panic_invariant_violation |
| resource_exhaustion | abort | resource_quota | positive/er08_panic_resource_exhaustion |
| explicit_abort | abort | external_condition | positive/er09_panic_explicit_abort |
| invariant_violation | unwind (module boundary) | external_condition | positive/er10_panic_unwind_boundary |

Every lowered panic instruction carries `runtime_check_id` matching
`^rc\.[A-Za-z0-9_]+\.[A-Za-z0-9_]+\.[0-9]+$` (TIR schema 0.0.6 section 1.2.4),
listed in the function `runtime_check_ids`, and a unique `p.panic.*` path id.

## DR-ASR-D16 (D-16) error-path coverage mapping

| EPC id | Category | Fixture witness in this suite or dependency | Result at this revision |
|---|---|---|---|
| EPC-01 | Result and Option failure-return edge | positive/er01, er02 check; gap_witness/g02 | check passes; lowered TIR has no `failure_path` arm record (gap) |
| EPC-02 | Propagation conversion failure edge | positive/er04, er05; gap_witness/g01, g02 | propagate instruction records `conversion_relation_id`; conversion path g01 rejected by TIR-22; no path id on propagate |
| EPC-03 | Cancellation checkpoint edge | tests/ownership/positive/scope_checkpoint_join | lowered `cancel` instruction carries `path_id` |
| EPC-04 | Sibling-cancellation delivery | none | no TIR path id for sibling delivery in lowerer output |
| EPC-05 | Timeout-induced failure | none | scope `timeout` literal recorded; no timeout path id in lowerer output |
| EPC-06 | Cleanup-failure path | none | no cleanup-failure path id in lowerer output |
| EPC-07 | Abnormal termination path | positive/er07, er08, er09, er10 | lowered panic carries `p.panic.*` path id and runtime check |
| EPC-08 | Covered and uncovered path-ID lists required | none (assurance layer) | per-branch path ids absent from lowerer output |
| EPC-09 | Mandatory cancellation and cleanup coverage blocks | none (assurance layer) | depends on EPC-04..06 path ids |
| EPC-10 | Determinism across compiler versions | runner two-run comparison; `tir-check --document` | lowered output byte-identical across two runs |
| EPC-11 | Verifier re-derivation without trusting the compiler | WP-10 verifier suite | out of scope of this suite |
| EPC-12 | TIR-09/TIR-10 path-ID schema round trip and hash sensitivity | spec/tir fixtures TIR-44; this suite witnesses panic/cancel path ids | arm `failure_path` round trip covered by spec fixture only |

## Gaps found while building this suite

F12/F13 addendum: `er01`-`er03` and `g01` now lower successfully under TIR
0.0.7 (their expected.json records `lower: ok`). The rejection notes below
record the pre-F12 state and are kept for history.

- **Result/Option match cannot be lowered to TIR 0.0.6.**
  `compiler/crates/tir-lower/src/lower.rs:2462-2471` rejects `match` on
  `Result`/`Option`; the TIR switch `variant` arm requires an enum scrutinee
  (`spec/tir/themis-tir-schema.md:433`). Source branches are checked
  (er01-er03 pass) but no lowered document exists for them, so no per-branch
  failure path can appear in TIR for an explicit match. Documented in
  `compiler/crates/tir-lower/README.md:192-197`.
- **No lowered program emits an arm `failure_path` record.** The typed model
  records arm failure paths only for Result/Option match arms
  (`compiler/crates/typeck/src/error_model.rs:530,635,790`) and attaches them
  in `compiler/crates/typeck/src/typed.rs:1703`; lowering writes `failure_path`
  only for switch arms (`compiler/crates/tir-lower/src/lower.rs:2498`), and
  those are exactly the arms blocked above. The `propagate` instruction
  carries only `conversion_relation_id` (schema 0.0.6 section 1.6, line 386).
  Witnessed by gap_witness/g02 (`failure_path_count` 0).
- **Propagation with an error conversion is rejected by TIR validation.**
  `g01_propagate_conversion_lower_reject` passes `themis-check` (DR-LDS-O07
  allows a declared conversion relation on the failure branch; O08 requires
  one relation step) but `themis-lower` produces a document that the validator
  rejects at `compiler/crates/tir/src/validate.rs:5937-5944` with `propagate
  return type must match the Result operand type`. The schema sentence at
  `spec/tir/themis-tir-schema.md:386` both requires the return type to equal
  the operand type and requires relation `from`/`to` to equal the operand and
  return error types, which is contradictory when they differ.
- **Legacy effect keywords** (`io`, `state`, `heap`) were accepted by the
  parser before F13 and are now rejected with `SYN-UNKNOWN-EFFECT`; the
  closed effect keyword set is the only accepted spelling. This suite uses
  only closed keywords.

Every tracked file in this suite is ASCII and free of repository-internal
markers.

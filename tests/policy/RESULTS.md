# Promotion policy suite results

Deterministic record of the last run; no timestamps, paths or process ids.

- Total: 33
- Passed: 33
- Failed: 0

| Case | Title | Result | Checks | Spec |
|---|---|---|---|---|
| P01 | Development baseline evaluates to allow with all rules satisfied or not_applicable | PASS | 9 | THEMIS-POLICY-001 5.1, 8.1; THEMIS-ASSURANCE-SPEC-001 17 |
| P02 | Decision record is machine-readable with all required fields | PASS | 26 | THEMIS-POLICY-001 9.1; THEMIS-ASSURANCE-SPEC-001 17.1; D-08 |
| P03 | Decision content hash, signature digest and verify-decision hold | PASS | 9 | THEMIS-POLICY-001 4.4, 9.2; D-08 |
| P04 | Audit store path convention decisions/<date>/<id>.json and index entry | PASS | 11 | THEMIS-POLICY-001 10; D-08, D-18 |
| P05 | Evaluation deterministic for a fixed --now and changes with another --now | PASS | 9 | THEMIS-POLICY-001 9.2; D-08 |
| P06 | Truth table: rejected claim blocks with POL-REJECTED-BLOCKS | PASS | 6 | THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17 |
| P07 | Truth table: unknown claim blocks with POL-UNKNOWN-BLOCKS | PASS | 5 | THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17 |
| P08 | Truth table: required proven_static with checked_static blocks | PASS | 4 | THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17 |
| P09 | Truth table: runtime check not present in final artifact blocks | PASS | 4 | THEMIS-POLICY-001 5.1, 5.2 |
| P10 | Truth table: failing test evidence blocks POL-TESTS-PASS | PASS | 4 | THEMIS-POLICY-001 5.1, 5.2 |
| P11 | Truth table: pending assumption blocks POL-ASSUMPTIONS-ACCEPTED | PASS | 4 | THEMIS-POLICY-001 5.1, 5.2; THEMIS-ASSURANCE-SPEC-001 17 |
| P12 | Assumption absent from policy accepted list blocks | PASS | 5 | THEMIS-POLICY-001 5.2 POL-ASSUMPTIONS-ACCEPTED |
| P13 | Stale evidence package blocks POL-STALE-BLOCK evidence_not_fresh | PASS | 5 | THEMIS-POLICY-001 5.2, 8.2; THEMIS-ASSURANCE-SPEC-001 17 |
| P14 | Package hash that does not recompute blocks POL-STALE-BLOCK | PASS | 5 | THEMIS-POLICY-001 5.2, 8.2 |
| P15 | Revision source_revision mismatch blocks POL-STALE-BLOCK | PASS | 5 | THEMIS-POLICY-001 5.2, 8.2 |
| P16 | Revision tir_hash mismatch blocks POL-STALE-BLOCK | PASS | 5 | THEMIS-POLICY-001 5.2, 8.2 |
| P17 | Unsigned policy blocks POL-UNSIGNED-BLOCK unsigned | PASS | 5 | THEMIS-POLICY-001 4.5, 5.2, 8.2 |
| P18 | Withdrawn default profile rejected POL-E-PROFILE with no rule outcomes | PASS | 6 | THEMIS-POLICY-001 4.3, 6, 8.2; D-07 |
| P19 | Unrecognized target profile blocks POL-TARGET-COMPATIBILITY | PASS | 5 | THEMIS-POLICY-001 5.2, 8.2 |
| P20 | Policy weakening freshness floor rejected POL-E-WEAKEN before evaluation | PASS | 8 | THEMIS-POLICY-001 5.4, 6 |
| P21 | Policy weakening failure_count_max rejected POL-E-WEAKEN | PASS | 2 | THEMIS-POLICY-001 5.4, 6 |
| P22 | Staging mutation threshold without threshold_reference rejected POL-E-WEAKEN | PASS | 2 | THEMIS-POLICY-001 5.4, 6; D-15 |
| P23 | Development, staging and production policies validate with 22 rules and V1 mutation thresholds | PASS | 12 | THEMIS-POLICY-001 4.1, 5.1, 5.4; THEMIS-ASSURANCE-SPEC-001 17.2 |
| P24 | Translator report presented as evidence rejected POL-TRANSLATOR-NOT-EVIDENCE | PASS | 6 | THEMIS-POLICY-001 7.2, 8.2, 8.3; THEMIS-ASSURANCE-SPEC-001 17.1 |
| P25 | Missing required input member blocks POL-INPUT-MISSING | PASS | 5 | THEMIS-POLICY-001 5.2, 8.2 |
| P26 | Unevaluable added rule outcome unknown and blocks POL-RULE-UNEVALUABLE | PASS | 6 | THEMIS-POLICY-001 5.2, 5.5, 6 |
| P27 | Missing mandatory domain coverage blocks POL-MANDATORY-DOMAIN | PASS | 5 | THEMIS-POLICY-001 5.2 |
| P28 | Dependency on unknown claim blocks POL-DEPENDENCY-STATUS | PASS | 5 | THEMIS-POLICY-001 5.2; THEMIS-ASSURANCE-SPEC-001 17 |
| P29 | Undeclared capability grant blocks POL-CAPABILITY-GRANT | PASS | 5 | THEMIS-POLICY-001 5.2 |
| P30 | Unexcluded critical advisory blocks POL-KNOWN-VULN-EXCLUSIONS | PASS | 5 | THEMIS-POLICY-001 5.2 |
| P31 | Policy and input assurance profile mismatch blocks POL-E-PROFILE | PASS | 5 | THEMIS-POLICY-001 6, 8.2; D-07 |
| P32 | Audit store append-only: second decision keeps first record and appends index | PASS | 7 | THEMIS-POLICY-001 10; D-08 |
| P33 | Tampered decision record rejected by verify-decision | PASS | 4 | THEMIS-POLICY-001 9.2; D-08 |

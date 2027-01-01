# Evidence package assurance suite results

Deterministic record of the last run; no timestamps, paths or process ids.

- Total: 35
- Passed: 35
- Failed: 0

| Case | Title | Result | Checks | Spec |
|---|---|---|---|---|
| A01 | Seed fixture validates; package hash reproduces and is stable | PASS | 7 | THEMIS-EVIDENCE-001 13 EVP-01, EVP-11; GATE-07 |
| A02 | All eight statuses roundtrip with declared status equal to effective | PASS | 22 | THEMIS-EVIDENCE-001 4, 5; THEMIS-ASSURANCE-SPEC-001 20.5 |
| A03 | status_basis missing checker_id on proven_static rejected | PASS | 4 | THEMIS-EVIDENCE-001 12 EVP-VR-04; 13 EVP-02 |
| A04 | not_applicable with missing rule_id fails closed | PASS | 5 | THEMIS-EVIDENCE-001 12 EVP-VR-05, EVP-VR-15; D-14 |
| A05 | not_applicable with unresolvable rule_id fails closed to unknown | PASS | 4 | THEMIS-EVIDENCE-001 12 EVP-VR-15; 13 EVP-03 |
| A06 | not_applicable with non-tool basis_kind rejected | PASS | 3 | THEMIS-EVIDENCE-001 12 EVP-VR-04; 13 EVP-02 |
| A07 | Mutation evidence cannot back proven_static | PASS | 3 | THEMIS-EVIDENCE-001 12 EVP-VR-13, EVP-VR-14; D-15 |
| A08 | Translation-validation evidence cannot back proven_static | PASS | 4 | THEMIS-EVIDENCE-001 12 EVP-VR-14; 13 EVP-04 |
| A09 | Differential-execution evidence backs at most tested | PASS | 4 | THEMIS-EVIDENCE-001 12 EVP-VR-14 |
| A10 | Runtime-check evidence backs only checked_runtime | PASS | 4 | THEMIS-EVIDENCE-001 12 EVP-VR-14 |
| A11 | Rejected status dominates and stays rejected | PASS | 4 | THEMIS-EVIDENCE-001 10.4, 12 EVP-VR-16 |
| A12 | Unknown status dominates and stays unknown | PASS | 3 | THEMIS-EVIDENCE-001 10.4, 12 EVP-VR-16 |
| A13 | Valid dependency chain keeps established statuses | PASS | 4 | THEMIS-EVIDENCE-001 10.1, 10.4 |
| A14 | Dependency cycle rejected with ASR-E-DEP-CYCLE and cycle path | PASS | 4 | THEMIS-EVIDENCE-001 10.2, 12 EVP-VR-08; 13 EVP-08 |
| A15 | Invalidated evidence propagates transitively to unknown | PASS | 4 | THEMIS-EVIDENCE-001 10.3, 10.4; 13 EVP-09, EVP-15 |
| A16 | Dependent of a rejected claim fails closed to unknown | PASS | 3 | THEMIS-EVIDENCE-001 10.3, 10.4; 13 EVP-09 |
| A17 | Pending assumption invalidates direct and transitive dependents | PASS | 3 | THEMIS-EVIDENCE-001 10.3, 12 EVP-VR-17; 13 EVP-09 |
| A18 | Changed source_revision marks package, claims and evidence stale | PASS | 6 | THEMIS-EVIDENCE-001 3, 12 EVP-VR-10; 13 EVP-10 |
| A19 | TIR hash mismatch rejected with ASR-E-TIR-HASH-MISMATCH | PASS | 5 | THEMIS-EVIDENCE-001 3, 12 EVP-VR-10; 13 EVP-10 |
| A20 | Matching revision and TIR hash verify with empty stale list | PASS | 3 | THEMIS-EVIDENCE-001 3.1, 12 EVP-VR-10 |
| A21 | Package revision change without record rebind rejected | PASS | 4 | THEMIS-EVIDENCE-001 12 EVP-VR-10 |
| A22 | Package hash reproducible twice and stable across non-semantic fields | PASS | 3 | THEMIS-EVIDENCE-001 9, 12 EVP-VR-11; 13 EVP-11 |
| A23 | Changed proposition without package hash recompute rejected | PASS | 4 | THEMIS-EVIDENCE-001 9, 12 EVP-VR-11 |
| A24 | Closed-world schema rejects unknown member and bare digest | PASS | 6 | THEMIS-EVIDENCE-001 12 EVP-VR-01, EVP-VR-19; 13 EVP-02 |
| A25 | Duplicate claim_id and unsorted claims rejected | PASS | 7 | THEMIS-EVIDENCE-001 12 EVP-VR-09 |
| A26 | Mutation score record validates with exact rational aggregates | PASS | 10 | THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; D-15; 13 EVP-12 |
| A27 | Mutation score record with inconsistent counts rejected | PASS | 3 | THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; D-15 |
| A28 | Substituted evidence_ref output_digest rejected | PASS | 4 | THEMIS-EVIDENCE-001 12 EVP-VR-07; 13 EVP-07 |
| A29 | Tracked E14 full-rule-coverage campaign report validates; operator set, equivalent policy, counts, score formula, scope and duration match DR-ASR-D15 revision 3 Annex A and the report hash is pinned | PASS | 47 | THEMIS-EVIDENCE-001 7.3; DR-ASR-D15 rev 3 A.1; D-15; MUT-16 |
| A30 | Real campaign mutation payloads of all three V1 classes validate as E0a mutation evidence records and aggregate to 118/129 | PASS | 23 | THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; DR-ASR-D15 rev 3 A.1; MUT-01, MUT-03, MUT-06 |
| A31 | Campaign payload with score numerator or denominator off the killed/(generated-equivalent) formula rejected | PASS | 10 | THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; DR-ASR-D15 MUT-06 |
| A32 | Equivalent mutant excluded without a non-empty justification rejected | PASS | 8 | THEMIS-EVIDENCE-001 7.3, 12 EVP-VR-13; DR-ASR-D15 MUT-03, MUT-04 |
| A33 | Campaign report naming application_code as a target class rejected for the V1 gate | PASS | 3 | DR-ASR-D15 V1 mutation scope, MUT-11; THEMIS-EVIDENCE-001 7.3 |
| A34 | Campaign report class or root scope_targets naming application_code rejected by the report validator and by the E0a mutation payload validator (EVP-VR-13) | PASS | 16 | DR-ASR-D15 rev 3 V1 mutation scope, MUT-11; THEMIS-EVIDENCE-001 7.3 |
| A35 | E14 V1 campaign covers the full declared rule inventory of all three target classes and records the DECIDED application-code scope decision with its measured cost basis | PASS | 151 | DR-ASR-D15 rev 3 A.1; THEMIS-EVIDENCE-001 7.3; MUT-11, MUT-16 |

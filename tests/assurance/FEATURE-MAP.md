# Assurance suite: requirement to case map

Sources: `spec/evidence/themis-evidence-package.md` (THEMIS-EVIDENCE-001),
`spec/assurance/themis-assurance-spec.md` section 17 and section 20, D-14,
D-15, and the Stage E QA acceptance criteria.

| Requirement | Case ids |
|---|---|
| Seed package validates; package hash reproduces stored digest (EVP-01, EVP-11) | A01, A22 |
| Package hash reproducible twice; identical semantic inputs equal hashes | A01, A22 |
| Package hash stable across operational_log, created_at, provenance | A22 |
| Package hash changes when a claim proposition changes | A23 |
| All eight statuses preserved with status_basis validated; no collapse (ASR 20.5) | A02 |
| status_basis negative: missing checker_id on proven_static (EVP-VR-04, EVP-02) | A03 |
| not_applicable missing rule_id -> invalid / fail closed (EVP-VR-05, EVP-VR-15, D-14) | A04 |
| not_applicable unresolvable rule_id fails closed to unknown (EVP-03) | A05 |
| not_applicable non-tool basis_kind rejected (EVP-VR-04, EVP-02) | A06 |
| Mutation evidence never backs proven_static (EVP-VR-13, EVP-VR-14, D-15) | A07 |
| Translation-validation evidence never backs proven_static (EVP-VR-14) | A08 |
| Differential-execution evidence backs at most tested (EVP-VR-14) | A09 |
| Runtime-check evidence backs only checked_runtime (EVP-VR-14) | A10 |
| Rejected status dominates | A11 |
| Unknown status dominates | A12 |
| Valid dependency chain keeps established statuses | A13 |
| Dependency cycle rejected with cycle path (EVP-VR-08, ASR-E-DEP-CYCLE) | A14 |
| Transitive invalidation of invalidated evidence marks dependents unknown (EVP-09) | A15 |
| Dependent of rejected claim fails closed to unknown (EVP-09, EVP-VR-16) | A16 |
| Pending assumption invalidates direct and transitive dependents (EVP-VR-17) | A17 |
| Changed source_revision marks package, claims and evidence stale (EVP-10) | A18 |
| TIR hash mismatch rejected (ASR-E-TIR-HASH-MISMATCH) | A19 |
| Matching revision triple verifies with empty stale list | A20 |
| Revision change without record rebind rejected (EVP-VR-10) | A21 |
| Closed-world schema rejects unknown member and bare digest (EVP-VR-01, EVP-VR-19) | A24 |
| Duplicate claim_id and unsorted claims rejected (EVP-VR-09) | A25 |
| Mutation score record validates with exact rational aggregate (D-15, EVP-12) | A26 |
| Mutation score record with inconsistent counts rejected (EVP-VR-13) | A27 |
| Evidence digest binding rejects substituted output_digest (EVP-VR-07, EVP-07) | A28 |
| Tracked E14 campaign report validates; operator set, equivalent policy, counts, score formula, three-class scope and duration match DR-ASR-D15 revision 3 A.1 and report hash/metrics are pinned (MUT-01, MUT-02, MUT-03, MUT-16) | A29 |
| Real campaign class payloads of all three V1 classes validate as E0a mutation evidence records and aggregate to 129/129 (EVP-VR-13, MUT-01, MUT-03, MUT-06) | A30 |
| Score formula numerator or denominator mismatch rejected (EVP-VR-13, MUT-06) | A31 |
| Equivalent mutant exclusion without non-empty justification rejected (EVP-VR-13, MUT-03, MUT-04) | A32 |
| Campaign report naming application_code as a target class rejected for the V1 gate (MUT-11) | A33 |
| Campaign report class or root scope_targets naming application_code (case-insensitive) rejected by the report validator and the E0a mutation payload validator (EVP-VR-13, MUT-11) | A34 |
| E14 V1 campaign covers the full declared rule inventory (125 rules, 0 uncovered) and records the DECIDED application-code scope decision with measured cost basis (DR-ASR-D15 rev 3 A.1, MUT-11, MUT-16) | A35 |
| ASCII/English tracked, python3 stdlib runner | suite files are ASCII; runner imports stdlib only |

## Campaign scope note

The tracked E14 V1 campaign covers only the V1 three-class rule inventory (129 mutants, 125 declared rules). Post-0.3.0 runtime, TIR 0.0.10 imports, package module-table, selfhost and connection-limit code is application code outside the V1 mutation-gated scope and is covered by its own suites, not by the mutation score; see DR-ASR-D15 revision 3 Annex B and the mutation campaign annex.

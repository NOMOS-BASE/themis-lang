# DR-ASR-D15 — Per-profile and per-domain mutation thresholds calibrated from the V1 campaign, declared operator set and equivalent-mutant policy, `tested` evidence only, V1 scope verifier rules / TCTL validators / claim mapping

```text
Record ID: DR-ASR-D15
Decision ID: D-15
Owning specification: THEMIS-ASSURANCE-SPEC-001 §8, §15, §17.1, §17.2, §20 item 11, §21 O-8
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the E14 mutation campaign shows that the calibrated per-profile and per-domain thresholds cannot be met by a correct implementation of the V1 target classes, if the operator set cannot be declared per language of the V1 target classes, if the equivalent-mutant policy proves untriable at the measured triage cost, if a mutation score is recorded as proof or as `proven_static`, or if the campaign cost and runtime justify a wider mutation scope beyond V1.
```

## Decision

Status change: OPEN -> DECIDED.

- **No single global threshold.** The specification fixes no universal numeric mutation-score threshold. Each policy records per-profile and per-domain thresholds in its `mutation_thresholds` map, keyed by the mutation target class and declared per assurance profile; a threshold is a property of a profile and a target class, not a constant of the specification.
- **Per-profile requirement.** The `development` profile does not require mutation evidence. The `staging` and `production` profiles require a declared threshold for each mutation-gated domain in the policy; a staging or production policy with a missing or empty `mutation_thresholds` entry for a gated domain fails closed. This restates §17.2 with the values governed by this decision.
- **Verifier rules and translator validators gated higher than application code.** The threshold declared for verifier rules, for TCTL validator rules and for translator claim-mapping rules MUST each be strictly higher than any application-code threshold declared by the same policy. A policy that declares an application-code threshold equal to or higher than a verifier-rule, TCTL-validator or claim-mapping threshold fails closed. Application code is not mutation-gated in V1; the relation exists only if a policy declares an application-code threshold.
- **Mutation evidence declares the operator set.** A mutation test report MUST include `mutation_operator_set`: the enabled operators by name with their definitions and a versioned operator-set identifier, and the default-vs-non-default status of each operator. Operators are enabled by default only when they are stable and minimise equivalent mutants; an operator that does not meet those criteria is not enabled by default and is enabled only with a recorded rationale.
- **Mutation evidence declares the equivalent-mutant policy.** A mutation test report MUST include `equivalent_mutant_policy`: the triage rule used to classify a mutant as equivalent, and a per-mutant justification for every mutant excluded from the score denominator. Equivalent mutants are excluded from the denominator only through that recorded policy; an unclassified surviving mutant counts as survived; an absent or undeclared equivalent-mutant policy makes the mutation evidence invalid and it cannot satisfy a policy threshold.
- **Mutation score definition and fields.** `mutation_score` is `mutants_killed` divided by `mutants_generated` minus the mutants excluded as equivalent under the declared policy. The mutation evidence reports `mutants_generated`, `mutants_killed`, `mutants_survived`, `mutants_equivalent` (with the exclusion policy reference), `mutation_score`, `scope_targets`, the target class and verification domain, the `assurance_profile`, `test_run_ids`, `test_corpus_id`, environment hashes and seeds or replay references. The evidence is `tested` evidence under §4 and §8 only.
- **Mutation score is `tested` evidence only, never proof.** A claim whose evidence includes a mutation score has a status no stronger than `tested`. A mutation score MUST NOT be recorded as `proven_static`, MUST NOT be described as a proof, and a mutation report is never a formal proof object. No policy may accept mutation score in place of a required static proof.
- **Thresholds calibrated from the V1 mutation campaign.** Threshold values are calibrated from the V1 mutation campaign (E14) run on the V1 target classes with a declared operator set and equivalent-mutant policy; the campaign records mutants generated, killed, survived and equivalent, the score per domain and the campaign runtime, and the calibrated value per profile and per domain is recorded in the policy record with a reference to the campaign evidence. A staging or production threshold not derived from campaign data is invalid. The thresholds are recalibrated when the corpus, the target classes or the operator set changes, and each policy records its `threshold_reference`.
- **V1 mutation scope.** V1 gates run mutation only on (1) verifier rules, (2) TCTL validator rules and (3) translator claim-mapping rules. Whole-codebase mutation is deferred beyond V1; a V1 policy MUST NOT require a whole-codebase mutation campaign at promotion, and §20 item 11 is scoped accordingly. Reopening for a wider scope requires measured campaign cost and runtime.

The owning specification THEMIS-ASSURANCE-SPEC-001 §8, §15, §17.1, §17.2, §20 item 11 and §21 O-8, the Index §3 row D-15, and the open decisions plan row D-15 are updated in the same change record.

## Alternatives

- **A1 — One global numeric threshold for every domain, profile and code class.** Trade-off: one number to check, but the empirical mutation study shows 27% of real faults were not coupled to commonly used mutants and 17% had no suitable operator, so one number neither calibrates to a code class nor distinguishes a verifier rule from application code. Rejected; thresholds are per profile and per domain and calibrated from the V1 campaign.
- **A2 — Mutation score as `proven_static` or as proof.** Trade-off: a strong-looking headline for a test suite, but mutation testing is an empirical sample over generated mutants with a declared operator set and cannot establish a universal property. Rejected; mutation score is `tested` evidence only.
- **A3 — No equivalent-mutant policy.** Trade-off: no triage work, but equivalent mutants stay in the denominator or are excluded by guesswork and the score no longer measures the suite. Rejected; the equivalent-mutant policy and per-mutant justification are required in the mutation evidence.
- **A4 — Full-codebase mutation at every promotion.** Trade-off: the broadest score, but the cost and runtime of mutating the whole codebase at every staging and production promotion is disproportionate, and the meaningful V1 risk sits in the assurance rules. Rejected; V1 runs mutation only on verifier rules, TCTL validator rules and translator claim-mapping rules, and whole-codebase mutation is deferred.
- **A5 — No mutation testing at all in V1.** Trade-off: nothing to build or triage, but the §15 requirement and §20 item 11 are left with no acceptance evidence and a weakened verifier rule suite would not be detected. Rejected; the three V1 target classes are gated and §20 item 11 is scoped to them.
- **A6 — Gate only application code; leave verifier rules and validators ungated.** Trade-off: agents see a familiar metric, but the code whose correctness carries the assurance claims is then the least tested. Rejected; verifier rules and translator validators are gated strictly higher than application code.
- **A7 — Let application code carry the same or a higher threshold than verifier rules.** Trade-off: simple uniform policy values, but it spends the mutation budget on application code and leaves the assurance rules at a weaker gate. Rejected; a policy declaring an equal or higher application-code threshold fails closed.
- **A8 — Adopt a fixed conventional number (for example 80%) without campaign data.** Trade-off: no campaign needed, but the surveyed sources give no universally valid numeric threshold and a fixed number is not calibrated to the operator set, the corpus or the code class. Rejected; thresholds are calibrated from the V1 mutation campaign.
- **A9 — Let each tool's default operator set run undeclared.** Trade-off: no operator list to maintain, but two runs with different tool defaults produce incomparable scores and a non-default operator that creates many equivalent mutants goes unrecorded. Rejected; the operator set is declared in the mutation evidence.
- **A10 — Accept mutation evidence without declaring the score denominator.** Trade-off: a single score field, but an excluded equivalent mutant or an unclassified survivor silently changes the ratio. Rejected; the report declares generated, killed, survived and equivalent counts and the exclusion policy.

## Test corpus

- Mutation campaign fixtures for the V1 target classes: one fixture per verifier rule class, TCTL validator rule class and translator claim-mapping rule class, each with a small seed defect and an expected killed mutant.
- Operator-set fixtures: a report with a declared operator set and version passes schema validation; a report missing the operator set fails; a non-default operator without a rationale fails.
- Equivalent-mutant policy fixtures: a report with a declared triage rule and per-mutant justification passes; an exclusion without justification fails; an absent policy makes the evidence invalid; an unclassified surviving mutant counts as survived.
- Score formula fixtures: `mutation_score = mutants_killed / (mutants_generated - mutants_excluded_equivalent)`; a report whose score does not match the counts fails validation.
- Threshold-map fixtures per profile and domain: development without mutation evidence passes; staging and production with a declared per-domain threshold pass; staging or production with a missing or empty threshold fail closed for a gated domain.
- Gate-relation fixtures: a policy with verifier-rule, TCTL-validator and claim-mapping thresholds strictly higher than an application-code threshold passes; an application-code threshold equal to or higher than any of those fails closed.
- Scope fixtures: a V1 policy requiring mutation of verifier rules, TCTL validator rules and claim-mapping rules passes; a V1 policy requiring whole-codebase mutation is rejected; a report whose `scope_targets` names application code is rejected for a V1 gate.
- Status fixtures: a mutation-backed claim recorded `tested` passes validation; the same claim recorded `proven_static` or described as proof is rejected.
- Calibration fixtures: a staging or production threshold without a `threshold_reference` to the campaign evidence is invalid; a threshold recalibrated after a corpus or operator-set change records the new reference.
- E14 mutation campaign evidence: mutants generated, killed, survived and equivalent, score per domain and campaign runtime on verifier rules, TCTL validator rules and translator claim-mapping rules.
- Conformance test IDs: `MUT-01` operator-set declaration, `MUT-02` non-default operator rationale, `MUT-03` equivalent-mutant policy declaration, `MUT-04` per-mutant exclusion justification, `MUT-05` unclassified survivor counts as survived, `MUT-06` score formula, `MUT-07` profile requirement (development optional, staging and production required), `MUT-08` per-domain threshold map, `MUT-09` missing threshold fails closed, `MUT-10` verifier-rule and validator thresholds strictly above application code, `MUT-11` V1 mutation scope targets, `MUT-12` whole-codebase requirement rejected in V1, `MUT-13` `tested` only and never `proven_static`, `MUT-14` calibration reference required, `MUT-15` recalibration on corpus or operator-set change, `MUT-16` E14 campaign summary fields.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface; the `MUT-*` fixture suite and the E14 campaign run from the repository root once the verifier, TCTL validator and translator claim mapping exist.

## Agent task benchmark

`not_applicable`.

Reason: D-15 fixes an internal assurance-evidence threshold policy and mutation-evidence schema; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix section 3.2. The evidence used instead is the E14 mutation campaign on the verifier-rule, TCTL-validator and translator claim-mapping classes, the `MUT-*` fixtures, the E10 negative corpus and the E12 policy matrix.

## Implementation cost

- Parser: none; no source syntax changes.
- Compiler: none directly; mutation runs on the rule implementations, not on emitted programs.
- Verifier: mutation harness for verifier rules with a declared operator set and per-rule kill detection.
- Translator: mutation harness for TCTL validator rules and claim-mapping rules; claim-mapping mutants are generated from the mapping table, not from rendered text.
- Assurance tooling: mutation evidence schema fields (`mutation_operator_set`, `equivalent_mutant_policy`, `mutants_generated`, `mutants_killed`, `mutants_survived`, `mutants_equivalent`, `mutation_score`, `scope_targets`, `threshold_reference`); validation that a mutation-backed claim is `tested` only.
- Policy engine: `mutation_thresholds` map per profile and per domain, the strictly-higher relation for verifier rules and translator validators, the fail-closed missing-threshold rule, the calibration reference check and the rejection of a whole-codebase requirement in V1.
- Cost calibration: E14 measures campaign runtime, mutants generated and killed, equivalent-mutant triage effort and the score distribution per domain; the calibrated thresholds and triage budget follow from those measurements.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the mutation threshold policy of THEMIS-ASSURANCE-SPEC-001 §8, §15, §17.1 and §17.2, the mutation evidence fields, the `tested`-only rule and the V1 mutation scope.
- Observation: the `MUT-*` fixtures show that a report missing the operator set, the equivalent-mutant policy, a per-mutant exclusion justification or the calibration reference fails validation; a policy with a missing staging or production threshold fails closed; a policy with an application-code threshold equal to or higher than a verifier-rule, TCTL-validator or claim-mapping threshold fails closed; a V1 policy requiring whole-codebase mutation is rejected; a mutation-backed claim recorded `proven_static` is rejected; the score formula matches the counts.
- Static analysis: because no numeric threshold is a specification constant, no policy can pass by naming a conventional number without campaign data; because the denominator is defined by the declared equivalent-mutant policy and an unclassified survivor counts as survived, a score cannot be inflated by unrecorded exclusions; because the verifier-rule and validator thresholds must be strictly higher than any application-code threshold, the assurance-carrying rules are the most strongly gated class; because mutation evidence is capped at `tested`, a mutation score cannot be read as a universal property or substitute for a static proof; because the V1 scope is a closed three-class set and whole-codebase mutation is rejected, the V1 gate cost is bounded and the deferred scope has a recorded revisit condition.
- Assumptions: the declared operator set is stable within one operator-set version; the per-mutant justification is reviewable; the E14 corpus and the target classes are fixed for a calibration run; the policy engine is fail-closed under §17 and D-07; mutation evidence is bound to source, TIR and environment hashes under §15.
- Failure modes controlled: a conventional threshold adopted without data; a mutation score reported as proof or as `proven_static`; equivalent mutants excluded without justification; an unclassified survivor counted as killed; a missing staging or production threshold treated permissively; application code gated at or above the verifier rules; whole-codebase mutation required at every V1 promotion; an undeclared operator set making two scores incomparable; a stale threshold after a corpus or operator-set change.

## Evidence link

- [Are Mutants a Valid Substitute for Real Faults in Software Testing? (FSE 2014)](https://dl.acm.org/doi/10.1145/2635868.2635929) — empirical mutant-to-fault coupling, the limits of a single operator set and the case against a universal numeric threshold.
- [PIT mutation operators](https://pitest.org/quickstart/mutators/) — default operators kept stable and selected to minimise equivalent mutants.
- [Assurance 2.0: A Manifesto (arXiv:2004.10474)](https://arxiv.org/abs/2004.10474) — test evidence distinguished from proof and explicit scope of evidence.
- [Themis Versioning Policy §5](../../spec/compatibility/versioning-policy.md) — house-rule versioning of versioned evidence schemas.
- Decision records [DR-ASR-D03](DR-ASR-D03.md), [DR-ASR-D07](DR-ASR-D07.md), [DR-ASR-D08](DR-ASR-D08.md), [DR-ASR-D14](DR-ASR-D14.md) and [DR-TRL-D19](DR-TRL-D19.md); the [Assurance Specification](../../spec/assurance/themis-assurance-spec.md) §8, §15, §17; the [open decisions plan](../plan/open-decisions.md) §1 and §3; and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-15. The decision unblocks the Stage E exit criterion on the mutation threshold and conformance criterion 11 of [THEMIS-ASSURANCE-SPEC-001 §20](../../spec/assurance/themis-assurance-spec.md) for the mutation suite scope, and AC-03 remains subject to the published metrics. The `MUT-*` fixtures and the E14 calibration campaign remain to be run before the calibrated thresholds are recorded in a policy.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

# DR-ASR-D15 — Per-profile and per-domain mutation thresholds calibrated from the V1 campaign, declared operator set and equivalent-mutant policy, `tested` evidence only, V1 scope verifier rules / TCTL validators / claim mapping

```text
Record ID: DR-ASR-D15
Decision ID: D-15
Owning specification: THEMIS-ASSURANCE-SPEC-001 §8, §15, §17.1, §17.2, §20 item 11, §21 O-8
Status: DECIDED
Gate: GATE-E
Date: 2027-01-02
Revision: 3 (document version 0.0.4, 2 January 2027; revision 2 is document version 0.0.3, revision 1 is document version 0.0.2, revision 0 is document version 0.0.1)
Approver: maintainer
Revisit condition: Reopen if the E14 mutation campaign shows that the calibrated per-profile and per-domain thresholds cannot be met by a correct implementation of the V1 target classes, if the operator set cannot be declared per language of the V1 target classes, if the equivalent-mutant policy proves untriable at the measured triage cost, if a mutation score is recorded as proof or as `proven_static`, or if the campaign cost and runtime justify a wider mutation scope beyond V1.
```

## Decision

Status change: OPEN -> DECIDED.

Revision 1 (document version 0.0.2) applies the revisit condition to the campaign data:
the E14 V1 mutation campaign results at the measured revision and the calibrated
per-profile per-domain thresholds are recorded in Annex A. The decision values are
unchanged: no single global threshold, the per-profile requirement, the
strictly-higher-than-application-code relation, the declared operator set and
equivalent-mutant policy, the score formula, the `tested`-only rule and the V1 scope
are the same as revision 0. Status stays DECIDED.

Revision 2 (document version 0.0.3) corrects the `domain` cell of the `verifier_rules`
target class in Annex A from `verify` to the legal domain code `trans`: `verify` is not
a code of the closed E0a verification-domain enum, and the regenerated campaign report
records `trans` for the verifier rules class, matching the verifier-rules mutation
record of the evidence example package. Revision 2 also refreshes Annex A to the
regenerated report (`docs/design/mutation-campaign-report.json`, file SHA-256
`9bdc222ce8b54c2c25e2abaf417e2631c7742aa48dff3cc14340438291010376`): the campaign counts
are unchanged (52 mutants generated, 37 killed, 15 survived, 0 equivalent; scores 11/13,
13/17 and 13/22), the measured revision and the class durations are those of the
regenerated report, and the calibrated thresholds, the threshold policy, the declared
operator set, the equivalent-mutant policy, the score formula, the `tested`-only rule
and the V1 scope are unchanged. Revision 2 further records that the V1 scope rule
rejecting a `scope_targets` entry that names application code matches the
implementation: a `scope_targets` entry containing the substring `application_code`
(case-insensitive) is rejected by the mutation campaign report validator and by the
assurance mutation payload validator with `EVP-VR-13`, while the three declared class
targets `themis-verify:ruleset:v2`, `themis-translate:validate:tctl:v1` and
`themis-translate:claim-mapping:v1` are accepted. Status stays DECIDED.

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

Revision 3 (document version 0.0.4) records the expanded E14 V1 mutation campaign at the
closure compiler series: the campaign covers the full declared rule inventory of the
three V1 target classes instead of the 52-mutant sample. After the 11 surviving mutants
of the 0.2.1 run were closed by strengthened tests, the campaign was re-run cleanly at
release revision `a6a24bf270d839ad80de9378d43d921295f30437`: 129 mutants generated,
129 killed, 0 survived, 0 equivalent; scores `verifier_rules` 57/57 = 1.0,
`tctl_validator_rules` 42/42 = 1.0 and `claim_mapping_rules` 30/30 = 1.0; total
`275856` ms (132592 / 85432 / 57814 ms); all 125 of 125 declared rules fully killed.
The per-mutant review of `mut_ver_02` (`OWN-PANIC-LIVE-LINEAR`, `weaken-boundary`) found
an observable difference through the public `evaluate` boundary on a non-TIR-conforming
document (a panic instruction typed linear); it is therefore killed by a boundary test
and is not excluded as equivalent. The equivalent-mutant policy still has zero
exclusions. Revision 3 also records the DECIDED V1 mutation-scope decision for
application code. The decision values are unchanged: no single global threshold, the
per-profile requirement, the strictly-higher-than-application-code relation, the
declared operator set `ops-assurance-v1` version `1.0`, the declared equivalent-mutant
policy with zero exclusions, the score formula, the `tested`-only rule and the V1
three-class scope are the same as revision 2. The calibrated thresholds are unchanged
(`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules`
59/100, `threshold_reference` `dr-asr-d15-rev1-e14-v1`): each remains at or below
the measured campaign score and its two-decimal floor, so no policy fixture or
threshold changes in this revision. Status stays DECIDED. The 0.2.1 pass-3 re-run on
branch `wp32-closure` moved only the report hash, measured revision and durations with
counts, survivors, scores and thresholds unchanged; the 0.3.0 clean re-run after the
mutation closure recorded the 0.3.0 counts and pins; the 0.5.0 candidate clean re-run on
2 January 2027 at revision `a6a24bf270d839ad80de9378d43d921295f30437` re-anchors the
same 129/129/0/0 result to the post-0.3.0 tree without changing counts, rules,
thresholds or decision values. Annex B.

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

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-15. The decision unblocks the Stage E exit criterion on the mutation threshold and conformance criterion 11 of [THEMIS-ASSURANCE-SPEC-001 §20](../../spec/assurance/themis-assurance-spec.md) for the mutation suite scope, and AC-03 remains subject to the published metrics. Revision 1 records the E14 campaign results and the calibrated thresholds, so a staging or production policy threshold is now derived from campaign data; revision 2 corrects the `verifier_rules` domain cell and refreshes the report reference without changing those results; the `MUT-*` conformance fixtures remain to be run over the published schemas.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

## Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 29 December 2026 | Initial record (revision 0): closes O-8 with the per-profile and per-domain mutation threshold decision: no single global threshold; development does not require mutation evidence; staging and production declare a `mutation_thresholds` entry per gated V1 class and fail closed when missing or empty; the verifier-rule, TCTL-validator and claim-mapping thresholds strictly higher than any application-code threshold; the declared operator set and equivalent-mutant policy; the score formula; `tested` evidence only; the V1 mutation scope (verifier rules, TCTL validator rules, translator claim-mapping rules) and the revisit condition. | DR-ASR-D15 |
| 0.0.2 | 1 January 2027 | Revision 1: records the E14 V1 mutation campaign results at measured revision `717f642e07ff569a8488a44023dbc24589833b03` (52 mutants generated, 37 killed, 15 survived, 0 equivalent; scores 11/13, 13/17 and 13/22 per class; 170593 ms; operator set `ops-assurance-v1` version `1.0`; declared equivalent-mutant policy with zero exclusions) and the calibrated per-profile per-domain thresholds (development: not required; staging and production: `verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100, each strictly above the application-code baseline 1/2, `threshold_reference` `dr-asr-d15-rev1-e14-v1`). The threshold policy, operator-set requirement, equivalent-mutant policy, `tested`-only rule, V1 scope and status DECIDED are unchanged. Annex A. | DR-ASR-D15 |
| 0.0.3 | 1 January 2027 | Revision 2: corrects the `domain` cell of the `verifier_rules` target class from `verify` to the legal domain code `trans` (`verify` is not a code of the closed E0a domain enum; the regenerated report records `trans`, matching the verifier-rules mutation record of the evidence example package), refreshes Annex A to the regenerated campaign report (file SHA-256 `9bdc222ce8b54c2c25e2abaf417e2631c7742aa48dff3cc14340438291010376`, measured revision `518dfb3f03c5991202f256fb92f87bec91e0ecb2`, class durations 17215 / 62926 / 80009 ms and total 160163 ms); the campaign counts (52 generated, 37 killed, 15 survived, 0 equivalent; scores 11/13, 13/17 and 13/22) and the calibrated thresholds (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100; `threshold_reference` `dr-asr-d15-rev1-e14-v1`) are unchanged, as are the threshold policy, operator-set requirement, equivalent-mutant policy, `tested`-only rule, V1 scope and status DECIDED; records that the V1 scope rule rejecting a `scope_targets` entry that names application code (substring `application_code`, case-insensitive) with `EVP-VR-13` matches the implementation. Annex A. | DR-ASR-D15 |
| 0.0.4 | 2 January 2027 | Revision 3: records the full-rule-coverage E14 V1 campaign at measured revision `a6a24bf270d839ad80de9378d43d921295f30437` (re-anchored at release set 0.5.0 (candidate)) after the 11 survivors of the 0.2.1 run were closed by strengthened tests (per-mutant review of `mut_ver_02` found an observable difference through the public `evaluate` boundary, so it is killed rather than excluded): 129 mutants generated, 129 killed, 0 survived, 0 equivalent; verifier 57/57, TCTL 42/42, claim mapping 30/30; report SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`; 125/125 declared rules fully killed; total 275856 ms (132592 / 85432 / 57814 ms). The DECIDED V1 scope decision that application code is out of scope and not gated is unchanged; calibrated thresholds unchanged (21/25, 19/25, 59/100; `threshold_reference` unchanged), operator set, equivalent-mutant policy with zero exclusions, score formula, `tested`-only rule and status DECIDED unchanged. Annex B. | DR-ASR-D15 |

## Annex A — Revision 1 (document version 0.0.2) and updated in revision 2 (document version 0.0.3): E14 mutation campaign results and calibrated thresholds

This annex is part of revision 1 of the record and is updated in revision 2. It records
the campaign results the thresholds are calibrated from, the calibrated values per
assurance profile and per domain, and what changes and what does not. The campaign
counts are the same in revision 1 and revision 2; the report reference, the measured
revision, the class durations and the `verifier_rules` domain cell are those of the
regenerated report recorded in revision 2.

### A.1 Campaign results at the measured revision

Campaign `campaign:E14:V1` (producer `tool.themis.mutate` 0.1.0) ran on measured
revision `518dfb3f03c5991202f256fb92f87bec91e0ecb2` with seed `seed=20270101-e14-v1`
and sampling mode `exhaustive-over-declared-sites`, over the three V1 target classes.
The report is [docs/design/mutation-campaign-report.json](../design/mutation-campaign-report.json)
(record kind `themis.evidence_record.v1`, evidence type `mutation_test_report`, status
`tested`; file SHA-256 `9bdc222ce8b54c2c25e2abaf417e2631c7742aa48dff3cc14340438291010376`).

The report was regenerated in revision 2 to record the legal domain code `trans` for the
`verifier_rules` class, matching the closed E0a verification-domain enum and the
verifier-rules mutation record of the evidence example package. The generated, killed,
survived and equivalent counts, the per-class scores and the operator set are unchanged
(52 mutants generated, 37 killed, 15 survived, 0 equivalent); the measured revision and
the `duration_ms` values are those of the regenerated report. The regenerated report
records root `scope_targets` `themis-verify:ruleset:v2`,
`themis-translate:validate:tctl:v1` and `themis-translate:claim-mapping:v1`.

Operator set `ops-assurance-v1` version `1.0`: five default operators and one
non-default operator with a recorded rationale.

| Operator | Default | Definition (short) |
|---|---|---|
| `drop-guard` | yes | replace a rule guard condition with the literal false |
| `invert-condition` | yes | negate or invert a rule condition |
| `weaken-boundary` | yes | move an integer comparison boundary by one |
| `swap-verdict-status` | yes | replace a rule verdict or classification literal with another legal value |
| `drop-finding` | yes | drop a recorded finding entry from the rule output |
| `swap-mapping-key` | no (rationale recorded in the report) | mutate schema-visible claim-mapping identifiers, keys, prefixes and mapped counts |

Equivalent-mutant policy: one declared triage rule, exclusions `[]`. A mutant is
classified equivalent only when a recorded per-mutant review proves identical
observable behaviour for every input under the invariant at the mutated site; every
excluded equivalent mutant carries a non-empty justification; an unclassified surviving
mutant counts as survived. Zero mutants were classified equivalent.

| target_class | domain | mutants generated | killed | survived | equivalent | mutation_score | duration_ms |
|---|---|---|---|---|---|---|---|
| `verifier_rules` | `trans` | 13 | 11 | 2 | 0 | 11/13 = 0.846 | 17215 |
| `tctl_validator_rules` | `trans` | 17 | 13 | 4 | 0 | 13/17 = 0.765 | 62926 |
| `claim_mapping_rules` | `trans` | 22 | 13 | 9 | 0 | 13/22 = 0.591 | 80009 |
| total | | 52 | 37 | 15 | 0 | 37/52 | 160163 |

The `verifier_rules` class carries domain `trans`; `verify` is not a code of the closed
E0a verification-domain enum and was the invalid value corrected in revision 2.

### A.2 Calibrated thresholds per assurance profile and per domain

The calibration basis is the measured campaign score per class rounded down to two
decimals (a conservative floor, so a correct V1 implementation that repeats the campaign
result meets the threshold).

| assurance_profile | verifier_rules | tctl_validator_rules | claim_mapping_rules | application_code |
|---|---|---|---|---|
| `development` | not required | not required | not required | not required |
| `staging` | 21/25 = 0.84 | 19/25 = 0.76 | 59/100 = 0.59 | baseline 1/2 = 0.50, not gated |
| `production` | 21/25 = 0.84 | 19/25 = 0.76 | 59/100 = 0.59 | baseline 1/2 = 0.50, not gated |

- Basis per class: `verifier_rules` 11/13 = 0.846154, floor 0.84 = 21/25;
  `tctl_validator_rules` 13/17 = 0.764706, floor 0.76 = 19/25; `claim_mapping_rules`
  13/22 = 0.590909, floor 0.59 = 59/100.
- Application-code baseline 1/2 = 0.50 is the baseline recorded in the campaign
  `proposed_thresholds`. Application code is not mutation-gated in V1. A staging or
  production policy MUST declare all three gated class thresholds strictly above 0.50
  and at or above the calibrated value of the class; any declared application-code
  threshold MUST be strictly lower than each of the three gated class thresholds.
- The staging and production calibration is the same numbers: the campaign measured each
  target class once at the measured revision, and the measured score is a property of
  the target class and the operator set. A policy may declare a higher (stricter)
  threshold for any class; a threshold below the calibrated value is rejected.
- Every gated class threshold carries `threshold_reference`
  `dr-asr-d15-rev1-e14-v1`, which resolves to this revision and the campaign report.
  The placeholder reference `e14-campaign-pending-uncalibrated` is retired and rejected.
- A mutation evidence record cites the declared policy threshold; the `POL-MUTATION`
  evaluation compares the record `mutation_score` rational against the declared
  `minimum_score` of the class (THEMIS-POLICY-001 §5.2).

### A.3 What changes and what does not

- Changes: the calibrated threshold values and their `threshold_reference` are recorded
  here; the staging and production example policies of THEMIS-POLICY-001 carry them
  (artifact version 0.0.2); the policy floor table and check tool validate them.
  Revision 2 additionally corrects the `verifier_rules` domain cell to `trans` and
  refreshes the report reference (file SHA-256, measured revision, class durations) to
  the regenerated report; the campaign counts and the calibrated thresholds are
  unchanged.
- Does not change: no single global threshold; development does not require mutation
  evidence; staging and production require a declared threshold per gated class and
  fail closed when missing or empty; the strictly-higher-than-application-code relation;
  the declared operator set; the declared equivalent-mutant policy; the score formula;
  the `tested`-only rule; the V1 mutation scope; status `DECIDED`.
- Scope-target rule matches the implementation: a V1 mutation report whose
  `scope_targets` contains an entry that names application code (any entry containing
  the substring `application_code`, case-insensitive) is rejected by the mutation
  campaign report validator and by the assurance mutation payload validator with
  `EVP-VR-13`; the three declared class targets `themis-verify:ruleset:v2`,
  `themis-translate:validate:tctl:v1` and `themis-translate:claim-mapping:v1` are
  accepted.
- The E14 campaign is `tested` evidence only and is not a proof object. The 15 surviving
  mutants remain open suite-strengthening work and are not equivalent mutants.

### A.4 Revisit condition for the calibrated values

Reopen if a later campaign on the same target classes, operator set and corpus measures
a lower score for a class than the calibrated value, if the operator set, the target
classes or the corpus change, if the E14 campaign is re-run at another revision, if a
policy needs a threshold below the calibrated value, or if the campaign cost or runtime
justifies a wider mutation scope. A change to a calibrated value is a new revision of
this record (revision row plus annex), not a new threshold decision; a change to a
threshold policy rule is a new decision record.


## Annex B — Revision 3 (document version 0.0.4): full-rule-coverage campaign and V1 scope decision

This annex is part of revision 3 of the record. It supersedes the revision-1/2
campaign counts in Annex A; Annex A remains history. The evidence pins below are the
clean 0.4.0 re-run after the 11 surviving mutants of the 0.2.1 run were closed by
strengthened tests; the prior pass-3 pins at revision `0d3607c1...` are history.

### B.1 Campaign results

Campaign `campaign:E14:V1` (producer `tool.themis.mutate` 0.1.0) ran on measured
revision `a6a24bf270d839ad80de9378d43d921295f30437` with seed
`seed=20270101-e14-v1` and sampling mode `exhaustive-over-declared-sites`, over the
closed three V1 target classes and every declared rule. The report is
[docs/design/mutation-campaign-report.json](../design/mutation-campaign-report.json)
(record kind `themis.evidence_record.v1`, evidence type `mutation_test_report`,
status `tested`; file SHA-256
`f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`).

| target_class | domain | rules declared | mutants generated | killed | survived | equivalent | mutation_score | duration_ms |
|---|---|---|---|---|---|---|---|---|
| `verifier_rules` | `trans` | 55 | 57 | 57 | 0 | 0 | 57/57 = 1.000 | 132592 |
| `tctl_validator_rules` | `trans` | 40 | 42 | 42 | 0 | 0 | 42/42 = 1.000 | 85432 |
| `claim_mapping_rules` | `trans` | 30 | 30 | 30 | 0 | 0 | 30/30 = 1.000 | 57814 |
| total | | 125 | 129 | 129 | 0 | 0 | 129/129 = 1.000 | 275856 |

The campaign covers the full declared rule inventory: 125 rules declared, 125 covered,
0 uncovered; 125 rules fully killed and 0 with survivors. The 11 mutants that survived
in the 0.2.1 pass-3 run are closed by strengthened tests rather than by any exclusion:
the verifier survivor `mut_ver_02` (`OWN-PANIC-LIVE-LINEAR`, `weaken-boundary`) was
reviewed per mutant and killed by a boundary test through the public `evaluate`
endpoint (a non-TIR-conforming document with a panic instruction typed linear shows an
observable difference between `def.order >= instr.order` and `def.order > instr.order`;
`verify_bytes` still rejects it structurally before ownership evaluation); the 5 TCTL
survivors are killed by new TRP-VR-09, TRP-VR-14, TCTL-DEPRECATED-TERM,
TCTL-COMPLETENESS-UNSUPPORTED and TCTL-REG-DEPRECATED-SINCE assertions; the 5
claim-mapping survivors are killed by new assertions on `source_ref.ref_kind`,
`status_basis.assurance_claim_id`, claim `semantic_fact_ids`, queue `subject_id` and
coverage `included`.

Scope limit for the post-0.3.0 tree (0.5.0 candidate): the campaign remains the V1 three-class
inventory (`verifier_rules`, `tctl_validator_rules`, `claim_mapping_rules`, 129
mutants, 125 declared rules). The post-0.3.0 changes (ABI 0.6.0 host-runtime
resources, scheduler and zero-copy paths; TIR 0.0.10 imports; package module
tables; selfhost R6/R9 and connection limits) are application code outside the V1
mutation-gated scope, so no new mutants were added and their behaviour is covered
by their own suites, not by this score. Existing mutants still apply: 128 anchors
were unchanged; `mut_ver_13`'s anchor was shortened from an oversized 70,958-byte
span to the unique local `RGN-LOWLEVEL-UNKNOWN` guard after the TIR 0.0.10
`dispatch_external` additions, with a 1024-byte anchor/replacement regression in
`compiler/crates/mutate/tests/engine.rs`. The campaign ran with a clean tree at
the measured revision (only the report and translator result files were written
by the run; no source diff or backup remained).

Operator set `ops-assurance-v1` version `1.0` and the equivalent-mutant policy with zero
exclusions are unchanged; the score formula and the `tested`-only rule are unchanged.

### B.2 Calibrated thresholds

The calibration basis is the measured score rounded down to two decimals:
`verifier_rules` 1.00, `tctl_validator_rules` 1.00, `claim_mapping_rules` 1.00. The
calibrated policy thresholds are unchanged at `verifier_rules` 21/25 (0.84),
`tctl_validator_rules` 19/25 (0.76), `claim_mapping_rules` 59/100 (0.59), with
`threshold_reference` `dr-asr-d15-rev1-e14-v1`; each remains at or below the measured
score and its floor, so the staging and production policy fixtures are unchanged. The
per-profile requirement and the strictly-higher-than-application-code relation remain
in force.

### B.3 V1 mutation scope: application code is out of scope (DECIDED)

The V1 mutation scope remains the closed three-class set; application code is not
mutation-gated in V1. The report `scope_decision` records: `decision_record`
`DR-ASR-D15`, `decision_revision` 3, `status` `decided`, `gated_classes` the three V1
classes, `application_code` `{in_scope: false, gated: false, status: out_of_scope}`,
and the measured cost basis (129 mutants, 129 killed, 0 survived, 0 equivalent,
275856 ms, 129 test-command invocations; per-class durations above). No
`application_code` target class, threshold or `scope_targets` entry is published; the
report validator and the E0a mutation payload validator continue to reject such a
target. Widening the scope is a new revision under the revisit condition, not a V1
campaign change; this is a recorded DECIDED scope decision, not an open gap.

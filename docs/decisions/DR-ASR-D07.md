# DR-ASR-D07 — Three graded promotion profiles (development, staging, production) with fail-closed rules and capped production independence

```text
Record ID: DR-ASR-D07
Decision ID: D-07
Owning specification: THEMIS-ASSURANCE-SPEC-001 §17, §17.1, §17.2, §20 item 9, §21 O-5; THEMIS-ARCH-LANG-001 §5.8, §23.1 OD-07
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if a policy or profile adds rules until the profile set becomes an accidental safety standard, if production independence requires a third-party assessor, if a profile cannot be expressed in the policy schema of THEMIS-ASSURANCE-SPEC-001 §17.1, if the negative policy matrix per profile fails, if the mutation threshold decision D-15 fixes values the staging profile cannot declare, or if a policy weakens a blocking default rule.
```

## Decision

Status change: OPEN -> DECIDED.

- **Three graded profiles named exactly `development`, `staging` and `production`.** A policy names exactly one of the three as its `assurance_profile` (with its `target_profile`) in the policy schema of THEMIS-ASSURANCE-SPEC-001 §17.1. The former single `default` profile is withdrawn; the policy engine rejects `default` and any unrecognized name (fail closed).
- **Development.** The §17 default policy plus the §5.1 mandatory static checks, the required tests and an L1 provenance record (provenance exists and is recorded, not authenticity evidence). Independent verifier, mutation threshold, accepted assumptions, TCB manifest and independent reviewer are not required.
- **Staging.** All development requirements plus independent verifier evidence for the §5.2 obligation set (D-03), a mutation threshold declared per domain in the policy (values remain governed by D-15 OPEN; a staging policy with no declared threshold fails closed) and a signed provenance record (L2).
- **Production.** All staging requirements plus every assumption in scope accepted under §12 (owner, scope, review trigger or expiry, acceptance state), a TCB manifest under §11 with its hash bound into the assurance package and every non-base entry validated or explicitly accepted, provenance declared at the L3 target (a record below the declared level is listed as a declared gap with justification and independent reviewer acceptance; L3 is a target, no hardened build platform exists in V1) and one independent reviewer.
- **Production independence cap.** Independent verifier plus ONE human reviewer distinct from the author of the change; no third-party assessor in V1; the reviewer does not produce the evidence.
- **No level import.** Profiles import no DO-178C design assurance level, IEC 61508 SIL or ISO 26262 ASIL; a policy MUST NOT use those level names or claim compliance with those standards. The profile names are internal promotion-rigor grades.
- **Fail-closed grading.** A profile changes the required evidence only; every §17 blocking default rule applies to every profile. A profile adds rules but MUST NOT waive or weaken a default rule; an unsatisfied mandatory rule, a missing required evidence item or an unknown rule evaluates to `block`. A policy adds a rule only with its rationale in the policy record (V1 cap = the rules needed for fail-closed promotion).
- **Per-profile rule table.** The rule table for the three profiles lives in §17.2; the independent reviewer does not author, approve or produce evidence.

The owning specification THEMIS-ASSURANCE-SPEC-001 §17, §17.1, §17.2, §20 item 9 and §21 O-5, the Index §1.1 and §3 rows, and the open decisions plan row D-07 are updated in the same change record.

## Alternatives

- **A1 — Keep a single `default` profile for every environment.** Trade-off: one rule set to implement and test, but development, staging and production then require the same evidence and a low-risk change carries the full production cost while a production change has no stronger gate than a development change. Rejected; the single `default` profile is withdrawn and replaced by three graded profiles.
- **A2 — Import DO-178C DAL, IEC 61508 SIL or ISO 26262 ASIL levels or claim compliance.** Trade-off: familiar terminology for assessors, but those standards define objectives and activities for their own domains and a Themis profile cannot claim their compliance without their evidence and assessor processes, so the names would overstate what the profile enforces. Rejected; a policy MUST NOT use those level names or claim compliance.
- **A3 — One universal production-only policy for every environment.** Trade-off: one policy record and one negative matrix, but every local development build would need accepted assumptions, a TCB manifest, an L3 provenance target and an independent reviewer, which blocks the ordinary development loop. Rejected; the three graded profiles fix a lower development floor and a higher production floor.
- **A4 — Require a third-party or accredited assessor for production.** Trade-off: external independent assurance, but V1 has no assessor process, no accreditation path and no budget for it, and it would make production promotion depend on an external party. Rejected; production independence is capped at the independent verifier and one human reviewer.
- **A5 — Require two independently implemented verifiers plus an external reviewer for production.** Trade-off: stronger independence, but the cost of a second verifier implementation and its conformance suite in V1 is not justified when the independent verifier already re-derives its obligations from canonical TIR under D-03. Rejected; one independent verifier plus one human reviewer distinct from the author.
- **A6 — Let policy authors define arbitrary new profile names.** Trade-off: extensibility, but an unbounded profile set becomes an accidental safety standard and the engine cannot guarantee that every name maps to a known rule table. Rejected; exactly three names are accepted and any other name fails closed.
- **A7 — Let a profile waive blocking default rules.** Trade-off: fewer blocked promotions in some environments, but a waived blocking rule removes the fail-closed guarantee that the default policy establishes. Rejected; a profile adds rules and MUST NOT waive or weaken a default rule.
- **A8 — Let the same author review a production change (self-review).** Trade-off: no coordination needed for one-person teams, but the author then validates their own evidence and the reviewer independence is lost. Rejected; production requires one human reviewer distinct from the author of the change.

## Test corpus

- Negative policy matrix per profile: one fixture for every fail-closed condition of §17.2 that applies to the profile, in which the policy is accepted or rejected at the expected point.
- Profile-name fixtures: a policy naming `development`, `staging` or `production` is accepted; a policy naming `default` or an unknown name is rejected.
- Per-profile rule coverage fixtures: for each profile, the required rule set is present and a policy missing a required rule or evidence field fails closed.
- E12 policy-matrix evidence: the measured policy-matrix run per profile.
- Conformance test IDs: `POL-01` profile name recognition (three accepted; `default` and unknown rejected), `POL-02` development minimal rule set, `POL-03` staging requires independent verifier evidence, `POL-04` staging requires a declared mutation threshold (absent threshold blocks), `POL-05` staging requires signed L2 provenance, `POL-06` production requires every assumption accepted (unaccepted or expired blocks), `POL-07` production requires the TCB manifest hash bound into the assurance package and every non-base entry validated or accepted, `POL-08` production provenance below the declared level is a listed gap with reviewer acceptance, `POL-09` production requires one human reviewer distinct from the author (same author blocks), `POL-10` production independence cap (no third-party assessor required; a policy demanding one has no V1 conforming fixture), `POL-11` a policy using DO-178C/IEC 61508/ISO 26262 level names or claiming compliance is rejected, `POL-12` a policy cannot waive or weaken a blocking default rule, `POL-13` unknown rule id or absent mandatory input fails closed.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface; the policy-matrix fixtures run from the repository root once the policy engine exists.

## Agent task benchmark

`not_applicable`.

Reason: D-07 fixes internal assurance promotion grades with no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix §3.2. The evidence used instead is E10, E11, the E12 policy matrix, the E14 mutation campaign, the E25 checker prototype and the `POL-*` fixtures above.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: the per-profile obligation set of §5.2 (D-03) and the verifier evidence fields.
- Assurance tooling: three profile rule tables, declared mutation thresholds and provenance level fields, and the independence reviewer reference.
- Estimated cost is measured by the E12 effort per profile and the policy-matrix run.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the three graded promotion profiles of THEMIS-ASSURANCE-SPEC-001 §17.2, the fail-closed rule that a profile changes evidence only, the independence cap and the prohibition on importing external design assurance, integrity or safety level names.
- Observation: the negative policy matrix per profile shows that a policy naming `default` or an unknown name, a staging policy missing independent verifier evidence, a declared mutation threshold or signed L2 provenance, and a production policy missing accepted assumptions, the bound TCB manifest, the provenance declaration or a reviewer distinct from the author each block promotion; a policy using DO-178C, IEC 61508 or ISO 26262 level names is rejected.
- Static analysis: because the three profile names are a closed set, a policy that names `default` or an unknown name is rejected before evaluation; because a profile may add rules but may not waive or weaken a blocking default rule, every §17 blocking default applies at every profile; because production requires acceptance of every assumption in scope, a TCB manifest with its hash bound into the package, and a reviewer distinct from the author, an unaccepted assumption, an unvalidated TCB entry or a self-review cannot reach production.
- Assumptions: the independent verifier is independent and in the TCB per DR-ASR-D06; the mutation threshold values of D-15 are OPEN; provenance levels are recorded declarations, not authentication proof; the serialization profile of D-19 is OPEN.
- Failure modes controlled: unknown profile treated permissively; development evidence promoted to production; self-review; level-name compliance claim; a waived mandatory rule; an unvalidated TCB entry inherited from a lower profile; an unaccepted assumption read as accepted; a self-declared higher provenance level.

## Evidence link

- [SLSA build track basics](https://slsa.dev/spec/v1.2/build-track-basics) — graded build levels and provenance levels as promotion-rigor grades.
- [The Update Framework specification](https://theupdateframework.github.io/specification/latest/) — role-separated signing, threshold keys and offline root.
- [Sigstore documentation](https://docs.sigstore.dev/) — keyless signing and transparency-log options deferred beyond V1.
- Decision records [DR-ASR-D03](DR-ASR-D03.md), [DR-ASR-D06](DR-ASR-D06.md), [DR-ARCH-D05](DR-ARCH-D05.md) and [DR-ASR-D08](DR-ASR-D08.md); the [Assurance Specification](../../spec/assurance/themis-assurance-spec.md) §17; the [open decisions plan](../plan/open-decisions.md) §1; and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-07. The decision unblocks the Stage E exit criterion on the promotion policy and conformance criterion 9 of [THEMIS-ASSURANCE-SPEC-001 §20](../../spec/assurance/themis-assurance-spec.md). The `POL-*` suite, the negative policy matrix and the E12 measurements remain to be run.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

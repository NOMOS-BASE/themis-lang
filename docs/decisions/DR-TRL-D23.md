# DR-TRL-D23 — Three-state evidence retrieval vocabulary with retrieval_status and retrieval_attempt kept distinct from assurance statuses and staleness states

```text
Record ID: DR-TRL-D23
Decision ID: D-23
Owning specification: THEMIS-TRANSLATION-SPEC-001 §5, §5.3, §7, §12, §15; THEMIS-ASSURANCE-SPEC-001 §8, §16, §17
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if a retrieval failure cannot be classified into the three states without ambiguity, if an artifact store cannot return a retry-after value or error class, if the independent verifier cannot verify the artifact hash at retrieval, if evidence health or retrieval state cannot stay distinct from the eight assurance statuses and the staleness states of [THEMIS-ASSURANCE-SPEC-001 §16], or if a mandatory non-present evidence item can pass promotion.
```

## Decision

Status change: OPEN -> DECIDED.

- **Exact three-state enum.** Three-state evidence retrieval vocabulary fixed as the exact enum values `present`, `unretrievable`, `absent`. Definitions follow.
- **`present`.** The evidence record exists AND the artifact is fetched AND the computed artifact digest equals the recorded `output_digest` (hash verified). Only `present` evidence is retrieved. `present` is a retrieval fact, not an assurance status: a present evidence item is not thereby validated, and its own evidence status, staleness state and claim status still apply.
- **`unretrievable`.** The evidence record exists but a hash-verified artifact cannot be fetched now (unavailable store, timeout, transport or access error, or a fetched artifact whose digest does not match the recorded `output_digest`). It is retryable for fetch failures; an integrity mismatch is not cleared by retry and always blocks. It maps to `unknown`/unavailable wording in reports and to a blocking policy outcome when mandatory.
- **`absent`.** No evidence record exists for the referenced evidence identifier. It is not a fetch failure and MUST NOT be reported as `unretrievable`; it is reported as no record existing and maps to `unknown` when material and to a blocking policy outcome when mandatory.
- **Required retrieval fields.** Each evidence record MUST carry `retrieval_status` (the exact enum above) and `retrieval_attempt` as a structured object with at least: `attempted_at` (timestamp with time zone and clock source), `error_class` (stable enum value; use `none` when present, and for `unretrievable`: `storage_unavailable`, `timeout`, `access_denied`, `transport_error`, `integrity_mismatch`), and `retry_after` (a Retry-After-style delay or HTTP-date, required for retryable failures, null otherwise). `absent` has no fetch attempt: `retrieval_attempt` is null and the report records that no evidence record exists. Optional `attempt_number`. A report evidence projection carries the same `retrieval_status` and `retrieval_attempt`.
- **Blocking rule.** Both non-present states (`unretrievable` and `absent`) block promotion when the evidence is mandatory for a claim, domain or package, under the fail-closed default policy of [THEMIS-ASSURANCE-SPEC-001 §17]; a policy or profile MUST NOT waive this block. Neither non-present state may be reported as validated, as a pass or as `present`. An `unretrievable` item MUST NOT be reported as `absent`; an `absent` item MUST NOT be reported as `unretrievable`.
- **Retry and escalation.** Retry follows `retry_after`; after the declared retry limit or window an `unretrievable` mandatory item stays `unretrievable` and remains blocking and is escalated as an operational retrieval failure; it never flips to `absent`. Absence is a record-level fact and never changes because of a retry.
- **Separate vocabularies.** Evidence health is a separate vocabulary from both the eight assurance statuses of [THEMIS-ASSURANCE-SPEC-001 §4] and the staleness states (`fresh`, `stale`, `invalidated`, `unverified`) of [THEMIS-ASSURANCE-SPEC-001 §16]. Evidence health uses `valid`, `incomplete`, `invalidated`, `unretrievable`; `retrieval_status` is its own field; a translator or policy report MUST keep claim assurance status, evidence staleness state and evidence retrieval status as three separate fields and MUST NOT reuse an assurance status value as a retrieval status or evidence health value (or the reverse).
- **Mapping table.** `present` maps to report wording "the evidence record exists and its artifact hash is verified" (never stronger than the evidence's own status) and to a policy outcome determined by the existing mandate rules; `unretrievable` maps to report wording "the evidence record exists but its artifact cannot be retrieved" (unknown/unavailable) and to policy outcome `block` when mandatory else `unknown`; `absent` maps to report wording "no evidence record exists" (unknown) and to policy outcome `block` when mandatory else `unknown`. A claim that depends on a non-present mandatory evidence item MUST NOT be reported above `unknown`.
- **Scope directives.** This decision also applies to translation reports (§7 and §12) and to assurance package evidence projections; ASSUR §8 already requires each evidence record to state whether its artifact is retrievable, and §16 staleness stays owned by ASSUR.

The owning specification THEMIS-TRANSLATION-SPEC-001 §5, §5.3, §7 and §15, the Index §3 row D-23 and the open decisions plan row D-23 are updated in the same change record.

## Alternatives

- **A1 — A single `missing` flag.** Trade-off: one boolean field, but it collapses a fetch failure and a nonexistent record into one value so a report and a policy cannot tell them apart. Rejected; the exact three-state enum keeps `unretrievable` and `absent` distinct.
- **A2 — Treat a fetch failure as absence.** Trade-off: fewer states to emit, but an unavailable store would be reported as no record existing and the real evidence status would be hidden. Rejected; `unretrievable` is its own state and is never reported as `absent`.
- **A3 — Treat absence as unknown without distinction.** Trade-off: simple report wording, but a missing mandatory record and an unretrievable artifact need different operational responses and escalation. Rejected; both states are kept and both block when mandatory.
- **A4 — Reuse the eight assurance statuses for evidence health.** Trade-off: one vocabulary for everything, but retrieval facts would be read as assurance statuses and a present item could be mistaken for validated. Rejected; evidence health and `retrieval_status` are separate vocabularies.
- **A5 — Fold retrieval status into the §16 staleness state.** Trade-off: fewer fields, but a stale artifact can still be retrievable and an unretrievable artifact is not a staleness value. Rejected; staleness stays owned by ASSUR §16 and retrieval status is its own field.
- **A6 — Treat `present` retrieval as validation.** Trade-off: convenient, but fetching an artifact and verifying its hash does not establish the claim and would duplicate an assurance decision. Rejected; `present` is a retrieval fact only.
- **A7 — Auto-convert `unretrievable` to `absent` after a retry timeout.** Trade-off: tidier reports, but it would launder a fetch failure into a nonexistent record and defeat escalation. Rejected; an unretrievable mandatory item stays `unretrievable` and blocking after the retry limit.
- **A8 — Store only `artifact_uri` with no retrieval fields.** Trade-off: smaller record, but a report cannot state whether the artifact was fetched, what failed or when to retry. Rejected; `retrieval_status` and `retrieval_attempt` are required fields.

## Test corpus

- A `present` record whose artifact fetch succeeds and hash verifies.
- An artifact removed or store unavailable while the evidence record still exists yields `unretrievable`, not `absent`, with `retrieval_attempt.attempted_at`, `error_class` and `retry_after` recorded.
- A timeout fixture and an access-denied fixture.
- A fetched artifact with a hash mismatch yields `unretrievable` with error class `integrity_mismatch` and blocks even after retry.
- A reference with no evidence record yields `absent` with null `retrieval_attempt`.
- A mandatory `unretrievable` item and a mandatory `absent` item each block promotion.
- A translator report keeps claim assurance status, evidence staleness state and retrieval status separate.
- Negative fixtures that reject reporting `unretrievable` as `absent`, reporting either non-present state as validated, or reusing an assurance status value as retrieval status.
- Retry-after honoured and escalation keeps `unretrievable` without flipping to `absent`.
- Mapping table fixtures for report wording and policy outcome.
- Conformance test IDs: `EVS-01` present, `EVS-02` unretrievable fetch failure, `EVS-03` artifact removed while record exists, `EVS-04` integrity mismatch, `EVS-05` absent, `EVS-06` `retrieval_attempt` fields, `EVS-07` mandatory non-present blocks promotion, `EVS-08` no validation claim, `EVS-09` three fields kept separate, `EVS-10` retry-after and escalation, `EVS-11` wording mapping, `EVS-12` policy outcome mapping.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`; the negative retrieval corpus runs from the repository root once the assurance engine exists.

## Agent task benchmark

`not_applicable`.

Reason: D-23 fixes an internal evidence retrieval vocabulary used by assurance, policy and translation artifacts; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix section 3.2. The evidence used instead is the negative retrieval corpus (artifact removed while the evidence record exists, unavailable store, absent record), the wording and policy mapping fixtures and E10/E12.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: checks the artifact hash at retrieval and records the retrieval attempt outcome.
- Assurance engine: emits `retrieval_status` and `retrieval_attempt`, applies `retry_after` and the blocking rule.
- Translator: projects the retrieval state into report wording and keeps it separate from assurance status and staleness.
- Policy engine: treats `unretrievable` and `absent` as blocking when mandatory.
- Test corpus controls; fixtures.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the three-state evidence retrieval vocabulary (`present`, `unretrievable`, `absent`), the `retrieval_status` and `retrieval_attempt` fields, the error-class enum, the retry and escalation rule, the blocking rule for mandatory non-present items and the separation from the assurance statuses and the staleness states.
- Observation: the `EVS-*` fixtures yield `present` only when the artifact is fetched and its digest matches; an artifact removed while the record exists yields `unretrievable`; a missing record yields `absent` with null `retrieval_attempt`; a hash mismatch yields `unretrievable` with `integrity_mismatch` and blocks; mandatory non-present items block promotion; retry escalation keeps `unretrievable`.
- Static analysis: because the enum is finite, a fetch failure cannot collapse into absence; because both non-present states block when mandatory under the fail-closed policy, a missing or unavailable mandatory item cannot pass promotion; because claim assurance status, staleness state and retrieval status are separate fields, evidence health cannot be read as an assurance status; because retry escalation keeps an unretrievable item in its state, it cannot be laundered into absence.
- Assumptions: the artifact store returns an error class and a retry-after value; the verifier has a trusted digest algorithm; staleness remains owned by ASSUR §16.
- Failure modes controlled: a fetch failure reported as absence; absence reported as unretrievable; a non-present state reported as validated or as a pass; an assurance status reused as a retrieval status or evidence health; an unretrievable item silently flipped to absent after retry; a mandatory non-present item passing promotion; a retrieval attempt recorded without timestamp, error class or retry-after.

## Evidence link

- [RFC 9110, HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110) — 404 versus 503 and Retry-After.
- [RFC 7493, The I-JSON Message Format](https://www.rfc-editor.org/rfc/rfc7493)
- [SLSA build track basics](https://slsa.dev/spec/v1.2/build-track-basics)
- [in-toto](https://in-toto.io/)
- [The Update Framework specification](https://theupdateframework.github.io/specification/latest/)
- Decision records [DR-ASR-D03](DR-ASR-D03.md), [DR-ASR-D08](DR-ASR-D08.md), [DR-ASR-D16](DR-ASR-D16.md), [DR-TRL-D19](DR-TRL-D19.md); the [Assurance Specification](../../spec/assurance/themis-assurance-spec.md) §8 and §16; the [Translation Specification](../../spec/translation/themis-translation-spec.md) §7; the [open decisions plan](../plan/open-decisions.md) §1; the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-23. The decision unblocks the Stage E exit criterion on unavailable versus nonexistent evidence, the translation §7 rule and the assurance evidence retrieval fields of §8. The `EVS-*` fixtures remain to be run.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

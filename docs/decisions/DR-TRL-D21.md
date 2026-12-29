# DR-TRL-D21 — Claim-level review decisions and revision reopening

```text
Record ID: DR-TRL-D21
Decision ID: D-21
Owning specification: THEMIS-TRANSLATION-SPEC-001 §13, §14, §15
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if claim-level granularity cannot preserve auditability, if a revision change cannot be classified deterministically into changed versus unchanged claims, or if review records need to become mutable.
```

## Decision

Status change: OPEN -> DECIDED.

- **Review unit is the claim.** A translation review decision references `claim_ids`, `report_content_hash` and `source_revision`. `reviewed_report_hash` stays bound to `report_content_hash`.
- **Report approval is an aggregate.** Report-level approval is an aggregate of per-claim decisions and exists only when every material claim in the reviewed report has a current per-claim decision of `approved`; a `rejected` or `changes_requested` decision blocks report approval. The aggregate is computed and is not a substitute for the per-claim records.
- **Reopening is claim-scoped.** A new revision reopens ONLY claims whose proposition or statement, assurance status (`claim_kind` or `assurance_status`), evidence references, `tir_hash` or `report_content_hash` changed. An unchanged claim keeps its prior decision and carries a pointer `prior_review_id` (the prior `review_id`) with the prior decision preserved.
- **Identity and rationale are mandatory.** Every review decision records reviewer identity (`reviewer_id`), producer identity (translator or producer identity and version) and `rationale`.
- **Silence is never approval.** Generation or reviewer silence is NEVER approval; the absence of a review decision is not `approved` and MUST NOT be aggregated as approval.
- **Reopening is a new record.** Reopening is a NEW decision record with a new `review_id`, never an edit of an existing record; prior review records are immutable and append-only.
- **Review decision fields.** The review decision fields extend [THEMIS-TRANSLATION-SPEC-001 §13]: `review_id`, `review_schema_version`, `reviewer_id`, `producer_id`, `claim_ids`, `report_content_hash`, `source_revision`, `decision` (one of `approved`, `rejected`, `changes_requested`, `deeper_evidence_requested`), `rationale`, `decided_at`, and `prior_review_id` where applicable.

The owning specification THEMIS-TRANSLATION-SPEC-001 §13, §14 and §15, the Index §3 row D-21 and the open decisions plan row D-21 are updated in the same change record.

## Alternatives

- **A1 — Per-report review only.** Trade-off: one decision per report and less bookkeeping, but a single changed claim reopens the whole report and unchanged claims lose their review trail. Rejected; the review unit is the claim and report approval is computed from per-claim decisions.
- **A2 — Reopen every claim on every revision.** Trade-off: simple invalidation rule, but reviewers must re-approve unchanged claims and review cost grows with report size. Rejected; only claims whose proposition, status, evidence, `tir_hash` or `report_content_hash` changed reopen.
- **A3 — Never reopen prior decisions on a new revision.** Trade-off: the least reviewer effort, but a changed proposition or assurance status would inherit an obsolete approval. Rejected; changed claims reopen under a new decision record.
- **A4 — Mutable review records edited in place.** Trade-off: one current record per claim, but the audit trail of prior decisions and the reopening history is destroyed. Rejected; review records are immutable and append-only and reopened under a new `review_id`.
- **A5 — Implicit approval from generation or reviewer silence.** Trade-off: no explicit decision needed, but an unreviewed report would be read as approved and reviewer inactivity would pass silently. Rejected; absence of a decision is not `approved` and is never aggregated as approval.
- **A6 — A single report approval flag without per-claim records.** Trade-off: one field to store, but it cannot say which claims were reviewed, by whom or on which report hash and revision. Rejected; report approval is an aggregate of per-claim decisions.
- **A7 — Carry forward unchanged claim decisions without `prior_review_id`.** Trade-off: smaller review records, but a reader cannot trace a carried-forward decision back to its prior `review_id`. Rejected; unchanged claims carry `prior_review_id` and the prior decision is preserved.
- **A8 — Reopen by comparing rendered wording instead of structured fields.** Trade-off: works from the visible report alone, but wording-only rendering changes would reopen claims and unstable text would make reopening non-deterministic. Rejected; reopening is classified from the structured fields listed in the decision.

## Test corpus

- Per-claim decision fixtures bound to `claim_ids`, `report_content_hash` and `source_revision`.
- Report-aggregate fixtures: approval when every material claim is approved; blocked by `rejected` or `changes_requested`.
- Revision fixtures where only changed claims reopen and unchanged claims carry `prior_review_id` with the prior decision preserved.
- Change-classification fixtures for proposition or statement, `claim_kind` or `assurance_status`, evidence references, `tir_hash` and `report_content_hash`.
- Negative fixtures for absent decision treated as approval, generation or silence aggregated as approval, mutable review record edits, missing `reviewer_id`, missing `producer_id` and missing `rationale`.
- Reopening fixture asserting a new `review_id` and an unchanged prior record.
- Conformance test IDs: `REV-01` per-claim decision fields, `REV-02` report approval aggregate, `REV-03` rejected or changes_requested blocks report approval, `REV-04` new revision reopens only changed claims, `REV-05` unchanged claim keeps prior decision with `prior_review_id`, `REV-06` proposition change reopens, `REV-07` assurance status change reopens, `REV-08` evidence reference change reopens, `REV-09` `tir_hash` or `report_content_hash` change reopens, `REV-10` absent decision and silence are not approval, `REV-11` reopening is a new record and prior records are immutable, `REV-12` `reviewer_id`, `producer_id` and `rationale` are required.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`; the review workflow fixture suite runs from the repository root once the translator and review tooling exist.

## Agent task benchmark

`not_applicable`.

Reason: D-21 fixes an internal assurance, evidence and translation review schema and policy; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix section 3.2. The evidence used instead is the E23 review workflow corpus, the E21 review-decision evidence and the D-19 review-record round-trip fixtures.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Translator and review tooling: compute claim deltas on a new revision, emit append-only review records with `prior_review_id`, and compute the report-level approval aggregate from per-claim decisions.
- Documentation and fixtures.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the claim-level review unit, the review decision fields, the report-level approval aggregate, the claim-scoped reopening rule, mandatory reviewer identity, producer identity and rationale, the no-implicit-approval rule and the append-only review records.
- Observation: the `REV-*` fixtures bind a decision to `claim_ids`, `report_content_hash` and `source_revision`; a report aggregate is approved only when every material claim is approved and is blocked by `rejected` or `changes_requested`; a new revision reopens only the changed claims and carries `prior_review_id` on unchanged claims; silence and absent decisions are not approval; reopening produces a new `review_id` and leaves the prior record unchanged.
- Static analysis: because report approval is a computed aggregate over per-claim decisions, a missing claim decision cannot be counted as approval; because reopening is classified from the structured fields proposition, assurance status, evidence references, `tir_hash` and `report_content_hash`, a changed proposition or status cannot keep an obsolete approval; because review records are append-only, prior decisions remain auditable; because reviewer identity, producer identity and rationale are mandatory, a review decision is attributable and explainable.
- Assumptions: each material claim has a stable `claim_id`; the structured report exposes the fields needed for claim-delta classification; review records are stored append-only.
- Failure modes controlled: an unreviewed report counted as approved; reviewer silence aggregated as approval; a changed claim keeping a stale approval; an unchanged claim reopening unnecessarily; a prior decision overwritten in place; a review decision without reviewer, producer or rationale; report approval without per-claim records.

## Evidence link

- [GSN Community Standard Version 3 (SCSC-141C)](https://scsc.uk/r1386.pdf?stream=1)
- [Assurance 2.0: A Manifesto](https://arxiv.org/abs/2004.10474)
- [in-toto specification](https://in-toto.io/)
- [SLSA v1.2 build track basics](https://slsa.dev/spec/v1.2/build-track-basics)
- [Google code review developer guide: Small CLs](https://google.github.io/eng-practices/review/developer/small-cls.html)
- Decision records [DR-TRL-D19](DR-TRL-D19.md), [DR-TRL-D23](DR-TRL-D23.md), [DR-ASR-D03](DR-ASR-D03.md), [DR-ASR-D08](DR-ASR-D08.md); the [Translation Specification](../../spec/translation/themis-translation-spec.md) §13; the [open decisions plan](../plan/open-decisions.md) §1; the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-21. The decision unblocks the Stage E exit criterion on claim-level human review records and the Translation §14 item on claim-level review decisions. The `REV-*` fixtures remain to be run.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

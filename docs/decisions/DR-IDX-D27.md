# DR-IDX-D27 — Acceptance criteria and approver for the documentation set

```text
Record ID: DR-IDX-D27
Decision ID: D-27
Owning specification: THEMIS-INDEX-001 §6, §7
Status: DECIDED
Gate: GATE-DOC
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the approver role is split from the gate conformance record, if the required docs-check gate is replaced by another gate, or if a release is approved by the author of its change.
```

## Decision

Status change: OPEN -> DECIDED.

The acceptance criteria for the documentation set are machine-checkable:

1. `python3 scripts/check-docs.py` passes on the change.
2. The `docs-check` status check is required on `main` and green for the change.
3. Every specification change has a revision-history row, a `CHANGELOG.md` entry and
   correct cross-references.
4. No placeholder text and no `"planned"` wording appears in a normative clause.
5. The approver is the single role `maintainer`.
6. The approver is not the author of the change being approved.
7. QA produces the gate evidence independently of the approver.
8. The project owner keeps the override.

The approver role `maintainer` approves both a decision record and the gate conformance
record. One role closes both D-18 and D-27 without a second approver role.

## Alternatives

- **A1 — No machine-checkable criteria; acceptance by maintainer reading only.**
  Trade-off: no tooling to build, but acceptance is not repeatable, a green check cannot
  be cited, and a regression in the document set is found only by manual reading.
  Rejected because the documentation set is a release artifact that needs a repeatable
  gate.
- **A2 — The approver is the author of the change.** Trade-off: one actor and less
  latency, but no second pair of eyes and no evidence of independent acceptance.
  Rejected because the approver must be independent of the author, as in the
  designated-reviewer model.
- **A3 — A different approver for each specification (option B of the owner question).**
  Trade-off: each domain gets a specialist approver, but five approver roles must be
  staffed and D-18 and D-27 would not close together. Rejected because one shared role
  closes both decisions and the evidence is produced independently by QA.
- **A4 — A separate approver for the decision record and for the gate conformance
  record.** Trade-off: a clearer split of duties, but two roles and two handoffs per
  change. Rejected because one role for both records keeps the approver responsibility
  unambiguous; QA independence is preserved by producing evidence, not by approving.
- **A5 — A third-party assessor for V1.** Trade-off: external independence, but cost and
  lead time are not justified before 1.0.0. Rejected for V1.

## Test corpus

- Fixtures: the Batch 0 records in this directory and the documentation change that
  closes D-18, D-25, D-26 and D-27.
- Conformance test IDs: `DOC-01` manifest check under D-28 (OPEN); `DOC-02` relative-link
  and banned-pattern rules of `scripts/check-docs.py`; `DOC-03` self-test of
  `scripts/check-docs.py`; `DOC-04` revision-history row and `CHANGELOG.md` entry for
  the release set, checked by review at this revision and by D-28 when it lands.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test`; the `docs-check` workflow in
  `.github/workflows/docs-check.yml` runs the same check.

## Agent task benchmark

`not_applicable`.

Reason: D-27 is a documentation-governance decision. It sets acceptance criteria and the
approver for the document set; it has no effect on source syntax, compiler behaviour or
agent-authored programs. The evidence used instead is the documentation check output
and the review of the Batch 0 change record.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Documentation maintenance: a review by the approver role that is not the author, QA
  gate evidence produced independently, and the documentation check run per change. The
  check extensions for criteria 3 to 5 are implemented in `scripts/check-docs.py` under
  D-28 (OPEN). No change to existing conformance suites.

## Correctness and safety analysis

Test observation with the documentation checks in Test corpus, plus a static analysis of
the approval rule.

- Scope: acceptance criteria for the six specification documents and the decision
  registry; the approver role and independence rule. It does not define language
  semantics, the TIR schema, assurance statuses or translation rules.
- Assumptions: the repository is public; the `docs-check` workflow exists; the
  maintainer role in `GOVERNANCE.md` is the single role written as `maintainer`; the
  project owner keeps the override for a change to a DECIDED value.
- Failure mode controlled: an author approving their own change and a specification
  change landing without a revision-history row or a changelog entry.

## Evidence link

- [GitHub Docs — About protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)
  — required status checks on a protected branch.
- [GitHub Docs — About rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)
  — enforced rules and bypass actors.
- [The TC39 Process](https://tc39.es/process-document/) — designated reviewer who is not
  an author of the specification text.
- [The Rust RFC process](https://rust-lang.github.io/rfcs/0002-rfc-process.html) — review
  before a change is accepted.
- [Documentation consistency check](../../scripts/check-docs.py) and the
  [documentation index](../../spec/documentation-index.md) §6.

## Blocked acceptance criteria

None of AC-01 to AC-14 of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
is blocked by D-27. D-27 gates the documentation release gate GATE-DOC and the
approval of every decision record.

## Owner approval

Approved by the approver role `maintainer` named in this record. The approver is not the
author of this record. The project owner keeps the override and still decides a change
to a DECIDED value, a scope change and the 1.0.0 approval.

# DR-IDX-D25 — Single definition of the eight assurance statuses

```text
Record ID: DR-IDX-D25
Decision ID: D-25
Owning specification: THEMIS-INDEX-001 §4; THEMIS-ASSURANCE-SPEC-001 §4
Status: DECIDED
Gate: GATE-DOC
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if a second specification starts quoting the status table, if the Assurance Specification changes the eight statuses, or when a documentation check finds a duplicated status definition.
```

## Decision

Status change: OPEN -> DECIDED.

The eight assurance statuses have one definition in the documentation set:

- [THEMIS-ASSURANCE-SPEC-001 §4](../../spec/assurance/themis-assurance-spec.md) remains
  the sole authority for the meaning of the eight statuses and states that other
  documents must not paraphrase them.
- [THEMIS-INDEX-001 §4](../../spec/documentation-index.md) holds the single verbatim
  quotation of the status table, reproducing the Assurance Specification table without
  change. The Index section says that the owning specification remains the sole
  authority.
- Every other specification, claim schema, report and translator profile cites
  `[THEMIS-INDEX-001 §4]` or `[THEMIS-ASSURANCE-SPEC-001 §4]` and does not copy the
  eight definitions.
- A change record that touches a status definition lists the affected acceptance
  criteria and conformance test IDs and bumps the release set under
  [DR-IDX-D26](DR-IDX-D26.md).

At this revision the quotation in the Index §4 table matches the Assurance
Specification §4 table verbatim; no text change was required in either table.

## Alternatives

- **A1 — Synchronise the eight definitions in every specification that uses them.**
  Trade-off: each specification reads standalone, but the same eight definitions exist
  in several places, every wording fix must be repeated, and the copies drift apart.
  Rejected because two normative definitions of one status set create two sources of
  truth.
- **A2 — Keep the definitions only in the Assurance Specification and add a warning
  note in the other documents that the wording could differ.** Trade-off: one
  definition and less editing, but a warning does not resolve which wording applies and
  does not stop a reader from quoting a local copy. Rejected because a normative
  document set needs one cited definition, not a disclaimer.
- **A3 — Move the normative definition into the Documentation Index and have the
  Assurance Specification cite the Index.** Trade-off: the cross-document index becomes
  the single location, but it would take over an authority that belongs to the
  Assurance Specification. Rejected because the Index states that it does not define
  assurance statuses and does not redefine another specification's authority.
- **A4 — Add an automated cross-check test that counts duplicated definitions and
  fails on a second copy.** Trade-off: an additional check to maintain in
  `scripts/check-docs.py`, but it turns the wording rule into a machine-checkable
  condition. Adopted as the enforcement step of this decision; the count of locations
  is tracked as a documentation check under D-28 (OPEN).

## Test corpus

- Fixtures: the assurance status table in
  [THEMIS-ASSURANCE-SPEC-001 §4](../../spec/assurance/themis-assurance-spec.md) and the
  quotation in [THEMIS-INDEX-001 §4](../../spec/documentation-index.md); a documentation
  diff that compares the two tables word for word.
- Conformance test IDs: `DOC-01` manifest check under D-28 (OPEN), which includes the
  count of duplicated status definitions; `DOC-02` relative-link and banned-pattern
  rules of `scripts/check-docs.py`; `DOC-03` self-test of `scripts/check-docs.py`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test`.

## Agent task benchmark

`not_applicable`.

Reason: D-25 is a documentation-governance decision. It aligns the wording of the
assurance status model across documents and does not change source syntax, compiler
behaviour or what an agent authors. The evidence used instead is the table comparison
and the documentation checks listed in Test corpus.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Documentation maintenance: one verbatim table in the Index §4, one authority
  statement in the Assurance Specification §4, and cross-references in the affected
  specs. The duplicated-definition counter is added to `scripts/check-docs.py` under
  D-28 (OPEN). No change to existing conformance suites.

## Correctness and safety analysis

Test observation: the status table in the Index §4 is a verbatim copy of the table in
the Assurance Specification §4, with the same eight rows and the same `Proof?` column.

- Scope: the definition and citation of the eight assurance statuses in the
  documentation set. It does not change any status meaning, any obligation or any
  promotion rule.
- Assumptions: the Assurance Specification §4 is the sole authority for the meaning of
  the statuses; the Index §4 is a quotation and its owning specification governs; the
  eight statuses are `proven_static`, `checked_static`, `checked_runtime`, `tested`,
  `assumed`, `unknown`, `rejected` and `not_applicable`.
- Failure mode controlled: a second document paraphrases or silently upgrades a status,
  or two documents define the same status differently.

## Evidence link

- [THEMIS-ASSURANCE-SPEC-001 §4](../../spec/assurance/themis-assurance-spec.md) — the
  sole definition of the eight assurance statuses and the citation rule.
- [THEMIS-INDEX-001 §4](../../spec/documentation-index.md) — the verbatim quotation and
  the authority statement.
- [THEMIS-INDEX-001 §3.2 X-07](../../spec/documentation-index.md) — the decided row that
  requires eight distinct statuses.
- [THEMIS-VERSION-001 §5](../../spec/compatibility/versioning-policy.md) — the change
  class rule applied to a status wording change.

## Blocked acceptance criteria

None of AC-01 to AC-14 of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
is blocked by D-25. D-25 gates the documentation release gate GATE-DOC and the wording
of assurance claims that cite the statuses.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

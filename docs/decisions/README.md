# Decision record registry

This directory is the single registry of decision records for Themis Lang. It is named
by the [Documentation Index](../../spec/documentation-index.md) §1.2, §3 and §6 and is
governed by the registry conventions decided in
[DR-IDX-D18](DR-IDX-D18.md).

A decision record is the evidence carrier for a status change in the consolidated
decision register of the [Documentation Index](../../spec/documentation-index.md) §3.
The register in the Index remains the authoritative status table; a record in this
directory explains and evidences the decision that the register row refers to.

## Record identifier

Every record has an identifier of the form `DR-<REG>-<ID>`:

- `DR` is the fixed prefix for decision records.
- `<REG>` is the owning register code: `LDS` for the Language Design Specification,
  `ARCH` for the Architecture Specification, `ASR` for the Assurance Specification,
  `TRL` for the Translation Specification, and `IDX` for the Documentation Index and
  cross-document decisions.
- `<ID>` is the decision identifier from the register, without the hyphen, for example
  `D18` in `DR-IDX-D18`.

One decision has exactly one record file, named `<record id>.md` in this directory.
A record identifier is stable: it does not change when the record is revised, and it
is not reused for another decision. A change to a DECIDED value opens a new record
with a new identifier; the earlier record is not edited to hide the earlier outcome.

## Machine-readable header

The first block of every record is a `text` code block with one `Field: value` line
per header field. The field names are fixed:

```text
Record ID: DR-<REG>-<ID>
Decision ID: <register id, for example D-18>
Owning specification: <document ID and section>
Status: <DECIDED or OPEN>
Gate: <gate code, for example GATE-DOC>
Date: <ISO 8601 date, YYYY-MM-DD>
Approver: <approver role>
Revisit condition: <condition or trigger that reopens the decision>
```

The `Status` value is the status recorded in the [Documentation Index](../../spec/documentation-index.md)
§3 row of the same decision. A record is `DECIDED` only when the owning specification
and the Index §3 row are updated in the same change record.

## Record body

The body follows the abbreviated decision record template in the
[open decisions plan](../plan/open-decisions.md) §3.2 and covers all six mandatory
components of [THEMIS-LANG-LDS-001 §19.3](../../spec/language/themis-language-design-spec.md):

| Body section | Mandatory component |
|---|---|
| Alternatives | Competing alternatives, at least two, each with a trade-off and the reason it was rejected |
| Test corpus | Corpus, fixtures and conformance test IDs used to exercise the decision |
| Agent task benchmark | Benchmark result, or `not_applicable` with the reason when the decision has no source-facing effect |
| Implementation cost | Estimated and measured parser, compiler and verifier cost |
| Correctness and safety analysis | A proof, a static analysis or a test observation, with scope and assumptions |
| Evidence link, Blocked acceptance criteria, Owner approval | Stable record ID, evidence link, owning specification, blocked acceptance criteria and outcome |

Each section heading in this table appears in every record. An agent task benchmark is
written as `not_applicable` only with a stated reason and the alternative evidence
used instead.

## Evidence link

An evidence link MUST point to a public, tracked source:

- a public standard, official documentation page or arXiv address;
- a file tracked in this repository, given by relative path; or
- another record in this directory.

A link to unpublished working material does not satisfy the evidence requirement. The
evidence link is recorded in the record and is not a substitute for the corpus or
conformance fixtures that the decision closes with.

## Approver role

A single approver role, written as `maintainer` in every public document, approves a
decision record and the gate conformance record. The approver is not the author of the
change being approved. QA produces the gate evidence independently; the approver does
not produce it. The project owner keeps the override and still decides a change to a
DECIDED value, a scope change, the 1.0.0 approval and legal matters. The role is
recorded in [DR-IDX-D27](DR-IDX-D27.md).

## Closing a record

1. Draft the alternatives and the experiment from the row in the
   [open decisions plan](../plan/open-decisions.md) §1.
2. Run the experiment or analysis and record the corpus, seeds and results as the
   evidence link.
3. Write the record against the template and check that all six mandatory components
   exist.
4. Obtain approval from the approver role; the approver is not the author.
5. In the same change record, update the owning specification, the `Status` column of
   the [Documentation Index](../../spec/documentation-index.md) §3 row, and the
   corresponding row of the [open decisions plan](../plan/open-decisions.md) §1.
6. Classify the change and bump the release set under
   [THEMIS-VERSION-001 §5](../../spec/compatibility/versioning-policy.md): a compatible
   documentation change increments PATCH, an incompatible change increments MINOR.
   Add a revision-history row to every changed specification and a
   [CHANGELOG](../../CHANGELOG.md) entry for the new version.
7. Run `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`
   from the repository root; both must pass before the change is released.

A change to a DECIDED value, or a decision outside the owning specification, requires a
new specification version under [DR-IDX-D26](DR-IDX-D26.md), not an edit in place of
the existing record.

## Records in this registry

| Record ID | Decision ID | Owning specification | Status | Gate |
|---|---|---|---|---|
| [DR-IDX-D18](DR-IDX-D18.md) | D-18 | THEMIS-INDEX-001 | DECIDED | GATE-DOC |
| [DR-IDX-D25](DR-IDX-D25.md) | D-25 | THEMIS-INDEX-001 | DECIDED | GATE-DOC |
| [DR-IDX-D26](DR-IDX-D26.md) | D-26 | THEMIS-INDEX-001 | DECIDED | GATE-DOC |
| [DR-IDX-D27](DR-IDX-D27.md) | D-27 | THEMIS-INDEX-001 | DECIDED | GATE-DOC |
| [DR-ARCH-D11](DR-ARCH-D11.md) | D-11 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-A |
| [DR-ARCH-D13](DR-ARCH-D13.md) | D-13 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-A |
| [DR-ARCH-D29](DR-ARCH-D29.md) | D-29 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-A |
| [DR-ARCH-D30](DR-ARCH-D30.md) | D-30 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-A |
| [DR-ARCH-D01](DR-ARCH-D01.md) | D-01 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-A |
| [DR-ARCH-D09](DR-ARCH-D09.md) | D-09 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-A |
| [DR-ARCH-D10](DR-ARCH-D10.md) | D-10 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-A |
| [DR-LDS-O14](DR-LDS-O14.md) | O-14 | THEMIS-LANG-LDS-001 | DECIDED | GATE-A |
| [DR-LDS-D12](DR-LDS-D12.md) | D-12 | THEMIS-LANG-LDS-001 | DECIDED | GATE-A |
| [DR-LDS-O04](DR-LDS-O04.md) | O-04 | THEMIS-LANG-LDS-001 | DECIDED | GATE-A |
| [DR-LDS-O11](DR-LDS-O11.md) | O-11 | THEMIS-LANG-LDS-001 | DECIDED | GATE-A |
| [DR-LDS-O12](DR-LDS-O12.md) | O-12 | THEMIS-LANG-LDS-001 | DECIDED | GATE-A |
| [DR-LDS-O05](DR-LDS-O05.md) | O-05 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-LDS-O06](DR-LDS-O06.md) | O-06 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-LDS-O07](DR-LDS-O07.md) | O-07 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-LDS-O08](DR-LDS-O08.md) | O-08 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-LDS-O09](DR-LDS-O09.md) | O-09 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-LDS-O10](DR-LDS-O10.md) | O-10 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-LDS-D04](DR-LDS-D04.md) | D-04 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-LDS-O13](DR-LDS-O13.md) | O-13 | THEMIS-LANG-LDS-001 | DECIDED | GATE-B |
| [DR-ARCH-D02](DR-ARCH-D02.md) | D-02 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-C |
| [DR-ASR-D03](DR-ASR-D03.md) | D-03 | THEMIS-ASSURANCE-SPEC-001 | DECIDED | GATE-B |
| [DR-ARCH-D05](DR-ARCH-D05.md) | D-05 | THEMIS-ARCH-LANG-001 | DECIDED | GATE-C |
| [DR-ASR-D06](DR-ASR-D06.md) | D-06 | THEMIS-ASSURANCE-SPEC-001 | DECIDED | GATE-E |
| [DR-ASR-D16](DR-ASR-D16.md) | D-16 | THEMIS-LANG-LDS-001 | DECIDED | GATE-E |
| [DR-ASR-D17](DR-ASR-D17.md) | D-17 | THEMIS-ASSURANCE-SPEC-001 | DECIDED | GATE-B |
| [DR-IDX-D28](DR-IDX-D28.md) | D-28 | THEMIS-INDEX-001 | DECIDED | GATE-DOC |
| [DR-ASR-D07](DR-ASR-D07.md) | D-07 | THEMIS-ASSURANCE-SPEC-001 | DECIDED | GATE-E |
| [DR-ASR-D08](DR-ASR-D08.md) | D-08 | THEMIS-ASSURANCE-SPEC-001 | DECIDED | GATE-E |
| [DR-TRL-D19](DR-TRL-D19.md) | D-19 | THEMIS-TRANSLATION-SPEC-001 | DECIDED | GATE-E |
| [DR-TRL-D23](DR-TRL-D23.md) | D-23 | THEMIS-TRANSLATION-SPEC-001 | DECIDED | GATE-E |
| [DR-ASR-D14](DR-ASR-D14.md) | D-14 | THEMIS-ASSURANCE-SPEC-001 | DECIDED | GATE-E |
| [DR-ASR-D15](DR-ASR-D15.md) | D-15 | THEMIS-ASSURANCE-SPEC-001 | DECIDED | GATE-E |
| [DR-TRL-D21](DR-TRL-D21.md) | D-21 | THEMIS-TRANSLATION-SPEC-001 | DECIDED | GATE-E |
| [DR-TRL-D22](DR-TRL-D22.md) | D-22 | THEMIS-TRANSLATION-SPEC-001 | DECIDED | GATE-E |
| [DR-TRL-D24](DR-TRL-D24.md) | D-24 | THEMIS-TRANSLATION-SPEC-001 | DECIDED | GATE-E |
| [DR-TRL-D20](DR-TRL-D20.md) | D-20 | THEMIS-TRANSLATION-SPEC-001 | DECIDED | GATE-E |
| [DR-LDS-O01](DR-LDS-O01.md) | O-01 | THEMIS-LANG-LDS-001 | DECIDED | GATE-00 |
| [DR-LDS-D31](DR-LDS-D31.md) | D-31 | THEMIS-STDLIB-001 | DECIDED | GATE-13 |
| [DR-LDS-O15](DR-LDS-O15.md) | O-15 | THEMIS-LANG-LDS-001 | DECIDED | GATE-D |
| [DR-LDS-D32](DR-LDS-D32.md) | D-32 | THEMIS-LANG-LDS-001 | DECIDED | GATE-13 |
| [DR-LDS-D33](DR-LDS-D33.md) | D-33 | THEMIS-LANG-LDS-001 | DECIDED | GATE-02, GATE-15 |
| [DR-LDS-O02](DR-LDS-O02.md) | O-02 | THEMIS-LANG-LDS-001 | DECIDED | GATE-00 |
| [DR-LDS-O03](DR-LDS-O03.md) | O-03 | THEMIS-LANG-LDS-001 | DECIDED | GATE-00 |
| [DR-IDX-D34](DR-IDX-D34.md) | D-34 | THEMIS-INDEX-001 | DECIDED | GATE-16 |

# DR-IDX-D18 — Machine-readable format and storage location of decision records

```text
Record ID: DR-IDX-D18
Decision ID: D-18
Owning specification: THEMIS-INDEX-001 §3, §7; THEMIS-LANG-LDS-001 §19.2, §19.3
Status: DECIDED
Gate: GATE-DOC
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the registry location or the header schema fails a documentation check under D-28 twice in one release cycle, or when the first ten records show that the fixed header fields cannot express a recorded decision.
```

## Decision

Status change: OPEN -> DECIDED.

Decision records live in one centralized registry, this directory `docs/decisions/`,
with one Markdown file per decision. Each file starts with the machine-readable header
defined in [README.md](README.md): Record ID, Decision ID, Owning specification,
Status, Gate, Date, Approver and Revisit condition. The body starts from the
abbreviated template in the [open decisions plan](../plan/open-decisions.md) §3.2 and
covers the six mandatory components of [THEMIS-LANG-LDS-001 §19.3](../../spec/language/themis-language-design-spec.md).
The consolidated register in the [Documentation Index](../../spec/documentation-index.md)
§3 remains the authoritative status table and its `Reference` column names the record
identifier. Every postponed item keeps an owner, a revisit condition and a date.

The approver role is the single role `maintainer`, defined in [DR-IDX-D27](DR-IDX-D27.md).

## Alternatives

- **A1 — Store each record beside its owning specification, for example
  `spec/language/decisions/`.** Trade-off: a reader of a specification finds its records
  nearby, but the records are split across five documents, no single list shows the
  record set, and every specification gains a directory that is not part of the
  release set. Rejected because the consolidated decision register is cross-document
  and a scattered registry cannot be counted or checked by one manifest check.
- **A2 — One JSON file per record, in the same registry directory.** Trade-off: fields
  parse without a Markdown reader, but prose alternatives, scope and assumptions become
  escaped strings, and review of the reasoning in a pull request is harder. Rejected
  because the six mandatory components are an argument and evidence narrative first and
  a machine manifest second.
- **A3 — Write the outcome directly into the register table of the Documentation Index
  §3.** Trade-off: one place to read and no second file, but a table row cannot carry
  alternatives, corpus, benchmark, cost, correctness scope and evidence link, and it
  would grow the authority table beyond its purpose. Rejected because
  [THEMIS-LANG-LDS-001 §19.3] requires a separate record per decision.
- **A4 — A light record with alternatives, evidence link and approver only.** Trade-off:
  less writing per decision, but it drops the test corpus, implementation cost,
  correctness scope and blocked acceptance criteria. Rejected because
  [THEMIS-LANG-LDS-001 §19.3] requires all eight items for every open decision; the
  agent task benchmark is written as `not_applicable` with a reason where it does not
  apply.

## Test corpus

The registry convention is exercised by the records in this directory and by the
documentation consistency check.

- Fixtures: the four Batch 0 records ([DR-IDX-D18](DR-IDX-D18.md),
  [DR-IDX-D25](DR-IDX-D25.md), [DR-IDX-D26](DR-IDX-D26.md), [DR-IDX-D27](DR-IDX-D27.md))
  written against the template in the [open decisions plan](../plan/open-decisions.md)
  §3.2.
- Conformance test IDs: `DOC-01` registry manifest check (every record has the fixed
  header fields and a unique record identifier; enforcement is extended into
  `scripts/check-docs.py` by D-28, still OPEN); `DOC-02` relative-link and banned-pattern
  rules of `scripts/check-docs.py`; `DOC-03` self-test of `scripts/check-docs.py`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test`, both run from the repository root.

## Agent task benchmark

`not_applicable`.

Reason: D-18 is a documentation-governance decision. It does not change source syntax,
compiler behaviour, diagnostics or any artifact that an agent authors or repairs, so
no source-facing agent task benchmark exists. The evidence used instead is the dry-run
of the template on the Batch 0 records and the documentation checks listed in Test
corpus.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Documentation maintenance: one Markdown file per decision, one header block per
  record, one row per record in [README.md](README.md); header parsing and counting are
  added to `scripts/check-docs.py` under D-28 (OPEN). No change to existing conformance
  suites.

## Correctness and safety analysis

Test observation with the documentation checks in Test corpus, plus a static analysis
of the record set.

- Scope: registry layout, header fields and the relation between a record and a
  register row. This decision does not define language semantics, the TIR schema,
  assurance statuses or translation rules.
- Assumptions: every record file is tracked in the public repository; the register in
  the Documentation Index §3 stays the single authoritative status table; the approver
  role `maintainer` from [DR-IDX-D27](DR-IDX-D27.md) is used for every record.
- Failure mode controlled: two documents claim different outcomes for one decision. The
  header repeats the register status, and a mismatch is a documentation defect found by
  the check under D-28.

## Evidence link

- [MADR 3.0.0](https://adr.github.io/madr/) — decision record template with considered
  options and consequences.
- [Documenting Architecture Decisions, M. Nygard](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions)
  — one decision per file, status field in the record.
- [The TC39 Process](https://tc39.es/process-document/) — a named reviewer distinct from
  the author for a specification stage.
- [Open decisions plan](../plan/open-decisions.md) §3 — the six mandatory components
  and the abbreviated template used as the starting schema.
- [Decision record registry](README.md) — this registry's conventions.

## Blocked acceptance criteria

None of the acceptance criteria AC-01 to AC-14 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) is
blocked by D-18. D-18 gates the documentation release gate GATE-DOC and the existence of
a record for every other decision in the consolidated register.

## Owner approval

Approved by the approver role `maintainer` named in [DR-IDX-D27](DR-IDX-D27.md). The
approver is not the author of this record. The project owner keeps the override and
still decides any change to a DECIDED value.

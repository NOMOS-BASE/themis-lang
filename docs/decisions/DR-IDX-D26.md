# DR-IDX-D26 — Version-bump and compatibility-record convention for the specification set

```text
Record ID: DR-IDX-D26
Decision ID: D-26
Owning specification: THEMIS-INDEX-001 §6, §11; THEMIS-VERSION-001 §5, §6, §7, §8
Status: DECIDED
Gate: GATE-DOC
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen after three to five version bumps to compare the recorded PATCH and MINOR counts and the share of incompatible changes listed in the compatibility record, or if a release needs a rule the house rule does not cover.
```

## Decision

Status change: OPEN -> DECIDED.

The version-bump and compatibility-record convention for the specification set is the
house rule of [THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md),
confirmed for every release below 1.0.0:

- An incompatible change increments MINOR and resets PATCH to zero.
- A compatible change, including a correction, a clarification, an editorial fix or a
  backward-compatible addition, increments PATCH.
- Version 1.0.0 is assigned only with written project owner approval; the MAJOR
  component stays 0 until then.
- Pre-release identifiers of the form `0.y.z-rc.N` and `0.y.z-alpha.N` are allowed for
  trial releases; they are not used in the `Version` header of a released
  specification document and build metadata is not used in document headers.
- The repository has no root `VERSION` file; the versioned artifacts are the ones
  listed in [THEMIS-VERSION-001 §4](../../spec/compatibility/versioning-policy.md), and
  the release set is the single shared version of the six specification documents
  recorded in the [Documentation Index](../../spec/documentation-index.md) §1.
- A release is marked with an annotated Git tag `v<version>` at the commit that
  contains the released artifact versions, their revision-history rows and the matching
  `CHANGELOG.md` entry.
- `CHANGELOG.md` follows Keep a Changelog 1.1.0 and lists every incompatible change,
  deprecation and removal of the release.
- Each release-set version has a compatibility record that states the release-set
  version and date, the change class, the incompatible changes with affected artifact
  and public surface, the deprecated and removed elements, the affected documents and
  their revision-history rows, the conformance test IDs and acceptance criteria, and the
  open decisions the change touches.

## Alternatives

- **A1 — Only the earlier statement that a public surface can change in any release
  before 1.0.0.** Trade-off: the simplest text, but nothing distinguishes a breaking
  edit from an editorial fix and a second-party reader cannot tell from the version
  number whether a release is compatible. Rejected because it gives the version number
  no signal and loses the compatibility record.
- **A2 — Pure Semantic Versioning 2.0.0 with no house rule inside `0.y.z`.** Trade-off:
  no project-specific rule to maintain, but Semantic Versioning states that anything may
  change in `0.y.z` and defines no bump rule there, so a patch release could break a
  hash or a schema unnoticed. Rejected because each change needs a classified,
  recorded compatibility statement.
- **A3 — Start the release set at 0.1.0 per the Semantic Versioning FAQ.** Trade-off: a
  conventional start for software used in production, but this is a documentation
  baseline with no implementation and no public consumer. Rejected because the project
  decided the starting version `0.0.1` as the baseline.
- **A4 — No pre-release identifiers below 1.0.0.** Trade-off: a simpler version
  vocabulary, but a trial release then needs a full MINOR or PATCH bump with a
  permanent changelog entry. Rejected because a pre-release form keeps the temporary
  status visible.
- **A5 — A root `VERSION` file as the version source of truth.** Trade-off: one file to
  read from tooling, but it duplicates the documentation index and can drift from the
  `Version` headers. Rejected because the release set version is recorded in the
  documentation index and in each document header.
- **A6 — Lightweight Git tags for releases.** Trade-off: less Git data, but no tagger
  and no date in the tag object. Rejected because an annotated tag carries the release
  information with the tag.

## Test corpus

- Fixtures: the release-set bump of this record to 0.0.2, applied to all six
  specification documents with revision-history rows and a `CHANGELOG.md` compatibility
  record.
- Conformance test IDs: `DOC-01` manifest check under D-28 (OPEN); `DOC-02` documentation
  style rules (`0.y.z` version form, versionless file names) of
  `scripts/check-docs.py`; `DOC-03` self-test of `scripts/check-docs.py`; `DOC-04`
  revision-history row and changelog entry present for the release set.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test`; the example annotated tag for the release
  is `v0.0.2`.

## Agent task benchmark

`not_applicable`.

Reason: D-26 is a documentation-governance decision. It changes how the specification
set is versioned and recorded; it has no effect on source syntax, compiler behaviour or
agent-authored programs. The evidence used instead is the dry run of the house rule on
the 0.0.2 release-set bump and the compatibility record in `CHANGELOG.md`.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Documentation maintenance: one version bump of six headers, one revision-history row
  per changed document, one `CHANGELOG.md` entry with a compatibility record, and one
  annotated tag per release. The header version form is already enforced by
  `scripts/check-docs.py`; release-level checks are extended under D-28 (OPEN).

## Correctness and safety analysis

Test observation from the 0.0.2 bump and a static analysis of the house rule against
Semantic Versioning 2.0.0.

- Scope: version numbers, bump classes, release tags, changelog entries and
  compatibility records for the specification set and the artifacts listed in
  THEMIS-VERSION-001 §4. It does not define language semantics, the TIR schema,
  assurance statuses or translation rules.
- Assumptions: Semantic Versioning 2.0.0 defines no bump rule inside `0.y.z`; therefore
  the house rule is a project policy and is applied as written in THEMIS-VERSION-001
  §5.1. The project owner approval gate for 1.0.0 is unchanged.
- Evidence that a version number alone is not a compatibility signal: the Maven release
  study by Raemaekers, van Deursen and Visser (2014) reports that 30.0 percent of the
  analysed releases contain at least one breaking change, with a similar share in major
  and minor releases. The compatibility record is the recorded statement that closes
  that gap, not the version number alone.

## Evidence link

- [Semantic Versioning 2.0.0](https://semver.org/) — `0.y.z` semantics and the 1.0.0
  public-API definition.
- [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/) — changelog sections,
  categories and ISO 8601 dates.
- [Pro Git — Git Basics: Tagging](https://git-scm.com/book/en/v2/Git-Basics-Tagging) —
  annotated tags carry the tagger, date and message.
- [Raemaekers, van Deursen and Visser, 2014](https://repository.tudelft.nl/file/File_69eb5c49-e7a8-4dcc-b087-719f850bec45?preview=1)
  — breaking-change frequency in Maven releases.
- [THEMIS-VERSION-001](../../spec/compatibility/versioning-policy.md) §5 to §8 — the
  house rule, tag, changelog and compatibility-record rules.

## Blocked acceptance criteria

None of AC-01 to AC-14 of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
is blocked by D-26. D-26 gates every future specification amendment and
[THEMIS-INDEX-001 §6](../../spec/documentation-index.md) change record.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner approval gate for version 1.0.0 is unchanged and is recorded
in `GOVERNANCE.md`.

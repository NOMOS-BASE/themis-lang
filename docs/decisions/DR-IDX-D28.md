# DR-IDX-D28 — Manifest and consistency check for the specification set

```text
Record ID: DR-IDX-D28
Decision ID: D-28
Owning specification: THEMIS-INDEX-001 §6, §7
Status: DECIDED
Gate: GATE-DOC
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the documentation set stops covering all six specification documents, if a new manifest or consistency rule reports a false positive on `main`, if the checker runtime exceeds 30 seconds in the `docs-check` workflow, or when the pin of a GitHub Actions dependency is updated to a new full-length commit SHA.
```

## Decision

Status change: OPEN -> DECIDED.

The existing `scripts/check-docs.py` checker is extended into the manifest and consistency
check for the documentation set. No second tool is created. The six existing rules stay
required and fail the run exactly as before:

1. `spec-metadata` — every tracked file under `spec/**/*.md` carries the metadata
   markers and a `0.y.z` version. The rule scope stays `spec/**/*.md` only; a draft note
   outside `spec/` is not required to carry metadata.
2. `spec-filename` — a specification file name does not embed a version suffix.
3. `banned-patterns` — a public tracked text file contains no non-English text or
   working-material marker (Q-CHK-01: retained as a hard failure, no warning window).
4. `tracked-ignored` — a tracked file that is also matched by ignore rules is a hard
   failure.
5. `relative-links` — every inline relative Markdown link points at an existing local
   path.
6. `documentation-index` — the Document inventory section of the index lists existing
   specification files.

Four new consistency rules are added to the same script:

7. `release-set-version` — the `**Version:**` headers of the tracked specification files
   agree on one version, that version equals the index header version, and the index
   `Release set` line carries the same version.
8. `decision-register` — every decision record in `docs/decisions/DR-*.md` has a Record
   ID matching its file name, a Decision ID that exists in the index decision register
   section 3, and a Status that matches the index row; the count of DECIDED rows for
   O-/D- decisions equals the count of DECIDED records, and every DECIDED O-/D- row has
   a record.
9. `changelog-entry` — `CHANGELOG.md` carries a level-two heading for the current
   release-set version.
10. `reference-links` — reference-style link definitions `[label]: target` resolve
    their relative targets like inline links, and every full or collapsed reference-style
    usage resolves to a definition (P-CHK-03).

The four new rules run in advisory mode by default: a failure prints `WARN` and does not
change the exit code. The `--strict-consistency` flag promotes the same failures to
`FAIL` and exit code 1. The advisory-first order follows Q-RSK-03: the new rules become
required only after they cover all six specification documents with zero warnings on
`main`. The dry run below records that coverage and the zero-warning result, so the
remaining switch is to add `--strict-consistency` in the workflow, which is the flip
criterion from advisory to required.

The `docs-check` GitHub Actions workflow runs `python3 scripts/check-docs.py --self-test`
before `python3 scripts/check-docs.py`. Every `uses:` dependency stays pinned to a
full-length commit SHA; no action pin changes in this record.

## Alternatives

- **A1 — Build a second manifest checker beside `scripts/check-docs.py`.** Trade-off: a
  clean separation between the file-level checks and the manifest checks, but two tools
  with two rule sets, two exit codes and two workflow steps can drift and a failure has
  two possible owners. Rejected because D-28 forbids a second tool; the manifest rules
  share the tracked-file list and helper code of the existing script.
- **A2 — Enable the new rules as required immediately.** Trade-off: the strongest gate
  from the first commit, but any false positive on the current repository blocks every
  documentation change and the coverage of the six specification documents is not yet
  proven. Rejected under Q-RSK-03: advisory first, required after the six-spec coverage
  and zero-warning criterion in this record.
- **A3 — Widen rule 1 metadata checks to every Markdown file in the repository.** Trade-off:
  one uniform metadata check, but a draft note or support document under `docs/` would be
  forced to carry specification metadata and internal drafting notes would have a reason
  to move under `spec/`. Rejected under Q-CHK-03: rule 1 stays scoped to `spec/**/*.md`.
- **A4 — Downgrade rule 3 on Vietnamese characters to a time-limited warning.** Trade-off:
  a softer transition for non-English edits, but the public files are clean and a warning
  window leaves a known defect accepted by the gate. Rejected under Q-CHK-01: rule 3
  stays a hard failure.
- **A5 — Keep rule 5 as inline-only and leave reference-style links unchecked.** Trade-off:
  fewer patterns to parse, but a broken `[label]: path` definition or an unresolved
  `[text][label]` usage would pass the link rule while an inline link fails it. Rejected
  under P-CHK-03: the reference-style form is checked with the same target resolution as
  inline links, including the existing external-link exemption.
- **A6 — New rules in a separate strict-mode script run from the workflow.** Trade-off: no
  flag in the existing script, but a duplicate entry point that must be kept in step with
  the advisory run. Rejected because one script, one rule table and one `--strict-consistency`
  flag keeps the advisory and required modes on the same code path.

## Test corpus

- Fixtures: `python3 scripts/check-docs.py --self-test` builds throwaway git
  repositories outside the work tree. The suite keeps the thirteen original fixtures for
  rules 1 to 6 and adds fifteen fixtures for rules 7 to 10 and the hardening items:
  release-set agreement and mismatch; decision register agreement; Record ID / file name
  mismatch; Decision ID missing from the index; record and index status mismatch; DECIDED
  row count mismatch; missing index section 3 heading; CHANGELOG heading present and
  missing; valid reference-style definitions and usages; broken reference-style definition
  target; unresolved reference-style usage; metadata rule not applied to non-spec Markdown;
  advisory mode exits 0 while strict mode exits 1.
- Conformance test IDs: `DOC-01` manifest check for the inventory, decision registry,
  release-set versions and changelog entry (`release-set-version`, `decision-register`,
  `changelog-entry`); `DOC-02` relative-link and banned-pattern rules including the
  reference-style form (`relative-links`, `reference-links`, `banned-patterns`); `DOC-03`
  self-test of `scripts/check-docs.py`; `DOC-04` revision-history row and `CHANGELOG.md`
  entry for the release set, checked by `changelog-entry` and review at this revision.
- Commands: `python3 scripts/check-docs.py`, `python3 scripts/check-docs.py
  --strict-consistency` and `python3 scripts/check-docs.py --self-test`, all run from the
  repository root; the `docs-check` workflow in `.github/workflows/docs-check.yml` runs
  the self-test and the default check.
- Dry run E22 on the current repository at this release: 0 false positives from the ten
  rules in default mode; 0 warnings and exit code 0 in `--strict-consistency` mode; 6 of 6
  specification documents covered by `release-set-version`; 12 of 12 decision records
  checked against 12 DECIDED O-/D- rows by `decision-register`; `changelog-entry` finds
  the 0.0.6 heading; `reference-links` resolves the external reference-style definitions
  in `CODE_OF_CONDUCT.md` with no failure. Runtime: about 0.12 seconds for the default
  check and about 1.3 seconds for the 28 self-tests on the dry-run host. Criterion to flip
  the four new rules from advisory to required: all six specification documents covered
  and zero warnings on `main`; the switch is the `--strict-consistency` flag in the
  `docs-check` workflow.

## Agent task benchmark

`not_applicable`.

Reason: D-28 is a documentation-governance decision. It extends a documentation checker
and a CI workflow; it has no effect on source syntax, compiler behaviour, diagnostics or
any artifact that an agent authors or repairs. The evidence used instead is the dry run
E22, the 28 self-test fixtures and the repository check output listed in Test corpus.

## Implementation cost

- Parser: none beyond the Markdown and header parsing already present in
  `scripts/check-docs.py`; the new rules add table, header-block and reference-definition
  line scans over tracked files.
- Compiler: none.
- Verifier: none.
- Documentation maintenance: one decision record, one index register row and revision
  entry, one CHANGELOG entry with its compatibility record, the version header alignment
  of the six specification documents, and one companion artifact row in the index for
  `scripts/check-docs.py`. Measured check runtime is recorded in Test corpus. No change to
  existing conformance suites.

## Correctness and safety analysis

Test observation with the fixtures and dry run in Test corpus, plus a static analysis of
the rule scope.

- Scope: the manifest and consistency rules of `scripts/check-docs.py`, the advisory and
  strict modes, and the `docs-check` workflow steps. It does not define language
  semantics, the TIR schema, assurance statuses, translation rules or the content of any
  decision other than D-28.
- Assumptions: the repository is public and tracked files are listed by git; the index
  section 3 table uses the stable five-column row shape; each decision record carries the
  first `text` header block defined in `docs/decisions/README.md`; `CHANGELOG.md` follows
  Keep a Changelog headings; external, anchor and mailto link targets stay exempt from
  path resolution as in rule 5.
- Failure mode controlled: a specification header, the index release-set line, a
  decision record and its register row, or the changelog heading drifting apart without
  a failing gate. Advisory mode reports a mismatch without blocking a change until the
  flip criterion is met; strict mode blocks it.

## Evidence link

- [GitHub Docs — Workflow syntax for GitHub Actions](https://docs.github.com/en/actions/writing-workflows/workflow-syntax-for-github-actions)
  — pinned `uses:` references and workflow steps.
- [GitHub Docs — About protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)
  — required status checks on the default branch.
- [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/) — versioned
  `## [<version>]` headings.
- [MADR 3.0.0](https://adr.github.io/madr/) — decision record structure used in this
  registry.
- [Documentation consistency check](../../scripts/check-docs.py), the
  [docs-check workflow](../../.github/workflows/docs-check.yml) and the
  [documentation index](../../spec/documentation-index.md) §1, §3, §6 and §11.

## Blocked acceptance criteria

None of AC-01 to AC-14 of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
is blocked by D-28. D-28 implements the release consistency gate GATE-DOC and supports the
decision-register checks of D-18.

## Owner approval

Approved by the approver role `maintainer` named in [DR-IDX-D27](DR-IDX-D27.md). The
approver is not the author of this record. The project owner keeps the override and still
decides a change to a DECIDED value, a scope change and the 1.0.0 approval.

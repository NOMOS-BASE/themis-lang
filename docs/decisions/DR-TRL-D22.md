# DR-TRL-D22 — Summary-first report presentation over the canonical structured report

```text
Record ID: DR-TRL-D22
Decision ID: D-22
Owning specification: THEMIS-TRANSLATION-SPEC-001 §5.1, §12, §14, §15
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if pagination cannot be stable across identical inputs, if a material claim can be dropped from the canonical report, or if configured limits cannot be expressed in report metadata.
```

## Decision

Status change: OPEN -> DECIDED.

- **Summary-first structure.** A rendered report starts with a header carrying counts by assurance status, domain, severity and coverage BEFORE the detail; a paginated claim list follows, with a stable cursor and deterministic ordering. The ordering is fixed (for example a stable `claim_id` or section order) and is never random or insertion order.
- **Explicit counts.** Every rendered page and header carries `total_claim_count` and `omitted_claim_count`.
- **No material claim omitted from the canonical report.** No material claim is ever omitted from the canonical structured report; pagination and a claim limit are a view over the canonical report only and never remove a claim from it.
- **Pagination view.** A claim limit per rendered page (`page_size` or configured limit) and stable `cursor` tokens page through the claims, with a "show-all" expansion path that returns all claims and remains deterministic.
- **Large-report warning.** When the claim count exceeds a configured threshold (`large_report_threshold`), the renderer emits a large-report warning and requires an explicit deeper-report or show-all request before full expansion; the warning is emitted, never a silent truncation.
- **Canonical report authority.** The canonical structured report always contains all material claims; rendered summaries and pages reference claims by `claim_ids`.

The owning specification THEMIS-TRANSLATION-SPEC-001 §5.1, §12, §14 and §15, the Index §3 row D-22 and the open decisions plan row D-22 are updated in the same change record.

## Alternatives

- **A1 — One flat long report.** Trade-off: no pagination logic, but a large report is hard to scan and the reviewer must read every claim before forming an overview. Rejected; the summary-first header and paginated claim list are fixed.
- **A2 — Silent truncation at the claim limit.** Trade-off: bounded rendering cost, but omitted claims are invisible and a reviewer cannot tell the report is incomplete. Rejected; `total_claim_count` and `omitted_claim_count` are explicit and the limit is a view over the canonical report only.
- **A3 — Hiding claims from the canonical report.** Trade-off: smaller canonical artifact, but a material claim would be absent from the authoritative report and from every later view. Rejected; the canonical structured report always contains every material claim.
- **A4 — Random or insertion ordering.** Trade-off: the simplest iteration order, but identical inputs could yield different page boundaries and cursors. Rejected; ordering is fixed and deterministic.
- **A5 — Forcing reviewers through the full report.** Trade-off: no summary or expansion path to build, but reviewers must read every claim even when a summary is enough for the first pass. Rejected; the summary header is always first and full expansion is explicit.
- **A6 — Pagination output as the authoritative artifact.** Trade-off: one artifact to store, but the reviewed artifact would depend on page size and cursor position. Rejected; the canonical structured report is authoritative and pagination is a view over it.
- **A7 — Offset-based pagination with mutable positions.** Trade-off: simple page numbers, but a changed claim count shifts pages and a cursor no longer maps to the same claim. Rejected; cursors are stable tokens over deterministic ordering.
- **A8 — Summary header only with no accessible claim detail.** Trade-off: the smallest view, but a reviewer cannot reach the full claims and evidence behind the counts. Rejected; the paginated claim list and the show-all path expose every canonical claim.

## Test corpus

- Summary header fixtures with counts by assurance status, domain, severity and coverage emitted before the detail.
- Deterministic-ordering fixtures over the same input yielding the same claim sequence and page boundaries.
- Stable-cursor fixtures across identical inputs and a pagination view that leaves every canonical claim intact.
- Count fixtures asserting `total_claim_count` and `omitted_claim_count` on every rendered page and header.
- Limit and expansion fixtures for `page_size`, configured claim limit and the deterministic show-all path.
- Large-report fixture above `large_report_threshold`: warning emitted and explicit deeper-report or show-all request required; negative fixture rejecting silent truncation, omitting a material claim from the canonical report or dropping a claim on a page boundary.
- Negative fixtures rejecting random or insertion ordering and pagination as the authoritative artifact.
- Conformance test IDs: `RPT-01` summary counts by assurance status, `RPT-02` summary counts by domain, `RPT-03` summary counts by severity, `RPT-04` summary counts by coverage, `RPT-05` summary before detail, `RPT-06` deterministic ordering, `RPT-07` stable cursor pagination, `RPT-08` total and omitted counts on every page and header, `RPT-09` pagination never drops a canonical claim, `RPT-10` page size and configured claim limit, `RPT-11` show-all expansion returns all claims deterministically, `RPT-12` large-report warning above `large_report_threshold` requires explicit expansion.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`; the report-renderer fixture suite runs from the repository root once the translator implementation exists.

## Agent task benchmark

`not_applicable`.

Reason: D-22 fixes an internal assurance, evidence and translation report presentation schema and policy; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix section 3.2. The evidence used instead is the E23 large-report prototype and review workflow corpus, the reader-timing measurements from the E23 study and the D-19 report round-trip fixtures.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none.
- Translator and report renderer: summary counting by status, domain, severity and coverage; stable cursor pagination with deterministic ordering; the `large_report_threshold` check and show-all expansion path.
- Documentation and fixtures. UI behaviour is out of backend scope.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the summary-first report structure, deterministic ordering, stable cursors, `page_size` and claim limits, `total_claim_count` and `omitted_claim_count`, the rule that pagination is a view over the canonical report only, the show-all expansion path and the `large_report_threshold` warning.
- Observation: the `RPT-*` fixtures emit counts by status, domain, severity and coverage before the detail; identical inputs yield the same ordering and cursor sequence; every rendered page reports total and omitted counts; a paginated view and a show-all expansion both reference every material claim in the canonical report; a report above `large_report_threshold` emits the warning instead of truncating silently.
- Static analysis: because the canonical structured report always contains all material claims and pagination references claims by `claim_ids`, a material claim cannot be dropped by a page limit; because ordering and cursors are deterministic, identical inputs produce identical pages; because `omitted_claim_count` is explicit on every page and header, a truncated view cannot be mistaken for the complete report; because the large-report threshold emits a warning and requires an explicit request, full expansion is never silent.
- Assumptions: the canonical structured report exists before rendering; claim records carry stable `claim_id` values; configured `page_size` and `large_report_threshold` are recorded in report metadata.
- Failure modes controlled: a material claim omitted from the canonical report; a page limit silently truncating claims; a page or header without total and omitted counts; non-deterministic or insertion ordering; a cursor that shifts between identical inputs; a large report returned without a warning or an explicit expansion request; pagination treated as the authoritative artifact.

## Evidence link

- [Nielsen Norman Group: Progressive Disclosure](https://www.nngroup.com/articles/progressive-disclosure/)
- [Google code review developer guide: Small CLs](https://google.github.io/eng-practices/review/developer/small-cls.html)
- Decision records [DR-TRL-D19](DR-TRL-D19.md), [DR-TRL-D21](DR-TRL-D21.md), [DR-TRL-D23](DR-TRL-D23.md), [DR-ASR-D03](DR-ASR-D03.md), [DR-ASR-D08](DR-ASR-D08.md); the [Translation Specification](../../spec/translation/themis-translation-spec.md) §5.1 and §12; the [open decisions plan](../plan/open-decisions.md) §1; the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-22. The decision unblocks the Stage E exit criterion on large-report presentation and the Translation §14 item on summary-first reports that omit no material claim. The `RPT-*` fixtures remain to be run.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

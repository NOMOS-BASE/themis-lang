# DR-LDS-D33 — Grammar-selection measurement scope: syntax metrics on all six candidate families and semantic metrics on the selected candidate

```text
Record ID: DR-LDS-D33
Decision ID: D-33
Owning specification: THEMIS-LANG-LDS-001 §3.4; THEMIS-ARCH-LANG-001 §20; build plan GATE-02
Status: DECIDED
Gate: GATE-02, GATE-15
Date: 2027-01-01
Approver: maintainer
Revisit condition: Reopen if a grammar family other than C2 is selected and published, if a tracked compiler for a rejected candidate family is added, or if the owner requires a per-family semantic experiment for the five rejected candidates.
```

## Decision

The GATE-02 measurement scope is fixed as follows:

- **Syntax-surface metrics are measured for all six candidate families** C1 to
  C6. The measured values are the ones recorded in
  [DR-LDS-O01](DR-LDS-O01.md) and the Stage 0 experiment record; they are
  syntax-level proxies and are not presented as semantic measurements.
- **Semantic metrics are measured on the selected candidate C2** (the grammar
  actually implemented and published under `spec/grammar/`): the eight-metric
  benchmark of [THEMIS-BENCH-001](../../spec/benchmark/themis-benchmark.md)
  and AC-12, on corpus `v1` and seeds `1`, `2`, `3`, as fixed by
  [DR-LDS-O15](DR-LDS-O15.md).
- **Per-family semantic metrics for the five rejected candidates C1, C3, C4,
  C5 and C6 are retired.** Those candidate families were never implemented as
  compilers; the obligation to produce a semantic measurement for them is
  removed, and the plan change record `BP-CHG-01` is converted from a
  deviation into the permanent GATE-02 definition.
- No selection decision is reopened: [DR-LDS-O01](DR-LDS-O01.md) still selects
  candidate C2 `kw-record-delimited` with the 13-token ASCII punctuation
  allowlist, and [DR-LDS-O15](DR-LDS-O15.md) revision 1 still fixes the
  eight-metric set, corpus `v1`, seeds `1`, `2`, `3`, thresholds and baseline.
- The GATE-02 pass condition is re-recorded at the revision that carries this
  decision: clause 1 (selection by decision record), clause 2 (all required
  metrics measured under this scope) and clause 3 (the eight §19.3 items),
  with no change to any fail condition.

## Alternatives

- **A1 — Implement compiler front ends for C1, C3, C4, C5 and C6 and measure
  the semantic metrics on all six candidate families.** Trade-off: the literal
  original clause would be satisfied; but five candidate compilers with
  different concrete syntax and no specification authority, five additional
  semantic test corpora and a new experiment campaign are a research project
  that delays the V1.1/V1.2 closure for a decision that is already made.
  Rejected; the rejected candidates have no published normative syntax.
- **A2 — Keep the per-family obligation `N/A` as a temporary plan caveat
  (`BP-CHG-01`).** Trade-off: no new decision record; but the gate would keep
  a permanent deviation and an owner question attached, while the facts (only
  C2 is implemented) cannot change without implementing the rejected families.
  Rejected; a stable rule is clearer than an indefinite exception.
- **A3 — Measure a proxy semantic metric for the rejected candidates without a
  compiler.** Trade-off: cheap; but a proxy over an unimplemented grammar is
  not the semantic verification the Language Design Specification §3.4
  requires and would overstate the evidence. Rejected; no invented measurement.
- **A4 — Drop the metric obligation entirely, including syntax metrics.**
  Trade-off: simplest; but would discard the recorded Stage 0 measurement of
  all six families and weaken GATE-02. Rejected.
- **A5 — Syntax metrics on all six families; semantic metrics on the selected
  candidate C2; rejected-candidate semantic metrics retired (chosen).**
  Trade-off: accepts the actually implemented measurement surface and removes
  a dead obligation; the deviation is recorded permanently and the owner can
  reopen it under the revisit condition. Accepted.

## Test corpus

- `python3 tests/grammar/run_conformance.py`: `ALL 5 SUITES PASS` at the
  measured revision; the grammar artifact under `spec/grammar/` is the grammar
  of candidate C2.
- `python3 tests/bench/run_bench_suite.py`: 23 of 23 cases; the seed-1
  baseline records the eight threshold rows on the deterministic arms and
  AC-12 outcome `pass` under DR-LDS-O15 revision 1.
- `python3 scripts/check-docs.py` and `--self-test`: documentation checks for
  the record, register row and plan change.
- Evidence for the plan change: the GATE-02 record and `BP-CHG-01` in
  [docs/plan/build-plan.md](../../docs/plan/build-plan.md), the O-01 and O-15
  decision records, and `tests/bench/RESULTS.md`.

## Agent task benchmark

`not_applicable`.

Reason: D-33 fixes the measurement scope of the grammar-selection gate. It
adds no source syntax, no semantic rule, no diagnostic and no repair surface;
the agent benchmark arms, corpus and thresholds are fixed by DR-LDS-O15 and
unchanged. The evidence used instead is the Stage 0 syntax metrics, the
grammar conformance suites and the GATE-02 record.

## Implementation cost

- Documentation: one decision register row `D-33`, this record, its row in
  [docs/decisions/README.md](README.md), the build plan GATE-02 and
  `BP-CHG-01` wording, and the live decision counts in the public pages.
- Code: none for the semantic scope itself. No compiler crate, grammar
  artifact, standard-library module, fixture, ABI record or benchmark arm is
  changed by this decision.

## Correctness and safety analysis

The decision changes no language semantic rule, type rule, effect rule,
capability rule, TIR field, ABI entry, diagnostic code or threshold. It only
records which measurements support the already DECIDED grammar selection
([DR-LDS-O01](DR-LDS-O01.md)). The measurement rule remains fail-closed: a
GATE-02 record without the selection decision record, without the eight §19.3
items, or without the measured syntax metrics for all six families fails the
gate. No per-family semantic claim is made for an unimplemented candidate, so
the evidence does not overstate coverage. No universal-verification claim is
introduced.

Assumptions: the Stage 0 syntax metrics of the six families are the recorded
measurements in the experiment artifacts; the only implemented and published
grammar is candidate C2; the C2 benchmark thresholds and baseline are fixed by
DR-LDS-O15.

## Evidence link

- [THEMIS-LANG-LDS-001 §3.4 and §20](../../spec/language/themis-language-design-spec.md)
  and [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md):
  grammar selection and acceptance criteria.
- [DR-LDS-O01](DR-LDS-O01.md): selection of candidate C2 and the punctuation
  allowlist; [DR-LDS-O15](DR-LDS-O15.md): benchmark thresholds, corpus and
  seeds.
- [docs/plan/build-plan.md §Plan change records and §Gate records](../../docs/plan/build-plan.md):
  `BP-CHG-01` and the GATE-02 record.
- [spec/grammar/](../../spec/grammar/), `tests/grammar/RESULTS.md` and
  `tests/bench/RESULTS.md`.

## Blocked acceptance criteria

None. This record retires a dead per-family obligation for five candidates
that have no published compiler; it does not block any V1, V1.1 or V1.2
criterion. The gate is re-recorded at the V1.2 revision under GATE-15.

## Owner approval

The project owner approved the closure plan that includes the D-33 decision
scope. The approver role `maintainer` records the decision under DR-IDX-D27;
the project owner retains the override and the change-of-scope authority under
[GOVERNANCE.md](../../GOVERNANCE.md). The change is a compatible clarification
of the measurement scope (PATCH class under
[THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md)).

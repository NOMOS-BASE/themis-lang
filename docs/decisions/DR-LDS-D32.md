# DR-LDS-D32 — Standard-library acceptance criteria as normative V1 acceptance criteria

```text
Record ID: DR-LDS-D32
Decision ID: D-32
Owning specification: THEMIS-LANG-LDS-001 §20; THEMIS-ARCH-LANG-001 §20; THEMIS-STDLIB-001 §1
Status: DECIDED
Gate: GATE-13, GATE-14
Date: 2027-01-01
Approver: maintainer
Revisit condition: Reopen if the standard-library delivery contract of THEMIS-STDLIB-001 changes, if a new standard-library cluster or module is added outside WP-22 to WP-25, or if the owner moves standard-library acceptance to a different gate or document.
```

## Decision

The standard-library delivery is a normative acceptance criterion of the V1
specification set.

- [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
  gains **AC-15 — Standard library is delivered and verified**. The criterion
  requires the standard-library gate GATE-13 to pass: all 13 clusters of
  [THEMIS-ARCH-LANG-001 §14](../../spec/architecture/themis-architecture-spec.md)
  have at least one module; every module under `std/` has a passing positive
  fixture, a passing negative fixture and the five reloadable cases
  `LOAD-01` to `LOAD-05`; every conformance ID of
  [THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md) has a fixture row
  with at least one passing fixture and no `not yet implemented` or `partial`
  row; the seven network API MUST items of
  [THEMIS-LANG-LDS-001 §11](../../spec/language/themis-language-design-spec.md)
  each map to a passing fixture; and the gate record names the measured
  revision, the check output and any declared limitation.
- [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md)
  gains the corresponding criterion **11**: standard-library delivery matches
  the delivery contract, verified by the GATE-13 record and the tracked
  standard-library suite.
- GATE-13, previously proposed at plan level only, becomes the normative
  standard-library gate of the V1 acceptance set. GATE-09 and GATE-10 are
  re-recorded against the extended criteria (15 language criteria and 11
  architecture criteria) at the revision that first carries this record.
- The standard-library companion artifact THEMIS-STDLIB-001, the conformance
  IDs `STD-FS-01` to `STD-AGT-06`, and the existing module and error-code
  sets are not renamed or renumbered by this record. No MUST is lowered,
  reworded or waived.

The record answers build plan open item `BP-Q-09`:
[THEMIS-LANG-LDS-001 §11](../../spec/language/themis-language-design-spec.md)
states standard-library requirements as MUST, but no acceptance criterion or
gate of the six-document set covered them, so a V1 release could have passed
GATE-09 to GATE-12 without a standard library.

## Alternatives

- **A1 — Keep GATE-13 plan-level.** Trade-off: no specification version bump
  and no new criterion; but the V1 acceptance table of THEMIS-LANG-LDS-001 §20
  and THEMIS-ARCH-LANG-001 §20 would still not require any standard library,
  and a release could claim V1 acceptance with no stdlib delivered. Rejected;
  it leaves the gap that BP-Q-09 identified.
- **A2 — Fold the standard library into AC-14 (V1 supported subset).**
  Trade-off: one fewer acceptance row; but AC-14 is about the closed language
  subset of DR-LDS-O14 and the per-feature conformance mapping of `tests/`.
  The standard library is a separate delivery contract with its own 13
  clusters, 27 modules, 53 conformance IDs and 318 fixtures; merging the two
  would make a language-subset failure indistinguishable from a library
  delivery failure and would hide the scope difference. Rejected.
- **A3 — Add one normative criterion in the Language Design Specification only
  and leave the Architecture Specification unchanged.** Trade-off: a smaller
  specification diff; but the architecture's §14 defines the 13 clusters and
  §20 is the architecture acceptance gate, so the architecture would continue
  to omit the library it defines. Rejected; both owning specifications carry
  the criterion.
- **A4 — Make THEMIS-STDLIB-001 itself an acceptance gate rather than attach
  the criterion to §20.** Trade-off: one fewer sentence in the two main
  specifications; but GATE-09 and GATE-10 enumerate their criteria in §20 and
  the gate process is cumulative over the stage gates. An external artifact
  without a §20 slot would not be checked by the V1 acceptance record.
  Rejected.
- **A5 — Add AC-15 and architecture criterion 11, make GATE-13 normative and
  keep the existing gate process (chosen).** Trade-off: one additional
  criterion row in each owning specification, a new decision record row and a
  re-record of GATE-09 and GATE-10; it closes the normative gap while
  preserving every existing criterion, the standard-library artifact, the
  module set and the conformance IDs. Accepted.

## Test corpus

- `python3 tests/stdlib/run_stdlib_suite.py` from the repository root: exit 0,
  `status: complete`, `harness_built: true`, 318 of 318 fixtures passing,
  27 of 27 modules, 53 of 53 conformance IDs with fixture rows, 13 of 13
  clusters and 7 of 7 network API MUST rows at the measured revision.
- `python3 tests/stdlib/run_stdlib_suite.py --self-test`: 59 of 59 self-tests.
- `cargo test --manifest-path tests/stdlib/harness/Cargo.toml`: harness tests
  passing.
- `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py
  --self-test`: documentation checks for the added criterion rows, the
  decision row `D-32`, the record registry count and the release-set headers.
- The gate evidence is the GATE-13 record in
  [docs/plan/build-plan.md §Gate records](../../docs/plan/build-plan.md) and
  the tracked reports [tests/stdlib/RESULTS.md](../../tests/stdlib/RESULTS.md)
  and [tests/stdlib/RESULTS.json](../../tests/stdlib/RESULTS.json). The
  GATE-09 and GATE-10 re-records at the same revision cite these criteria.

## Agent task benchmark

`not_applicable`.

Reason: D-32 is a documentation and acceptance-criteria decision. It adds no
source syntax, no semantic rule, no diagnostic, no repair surface and no new
source-facing obligation; the existing agent benchmark arms and the source
language are unchanged. The evidence used instead is the standard-library
fixture suite, its coverage summary and the GATE-13 gate record.

## Implementation cost

- Documentation: one criterion row in THEMIS-LANG-LDS-001 §20, one criterion
  bullet in THEMIS-ARCH-LANG-001 §20, one decision-register row `D-32`, this
  record, its row in [docs/decisions/README.md](README.md), the build plan
  open-item closure and the live decision-count updates in the public pages.
- Code: none. No compiler crate, standard-library source, fixture, schema or
  ABI record changes because of this record.
- Measured cost at adoption: `python3 scripts/check-docs.py` 12 of 12 rules
  and the self-test suite; no build time is added.

## Correctness and safety analysis

The decision is a specification-level acceptance criterion. It does not
change any source semantics, typing rule, effect rule, capability rule, TIR
field, ABI entry, diagnostic code or conformance fixture. The criterion is
deterministic and derived from tracked data: the 13 clusters of
[THEMIS-ARCH-LANG-001 §14](../../spec/architecture/themis-architecture-spec.md),
the module inventory and conformance IDs of
[THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md), and the fixture rows
of the standard-library suite. A release that omits a cluster, a module, a
conformance ID, a positive or negative fixture, a reloadable case or a
network API MUST row fails GATE-13 and therefore GATE-09 and GATE-10.

The change is fail-closed: the new criterion is added; no existing criterion
is relaxed or removed. An empty or missing standard-library report cannot
pass the criterion because the suite requires the parsed artifact, the
harness and every fixture row to be present and successful. The record does
not claim universal verification; the bounded standard-library QA gaps are
reported by the suite and by the gate record, and the plan keeps the gate
record as the authority for any declared limitation.

Assumptions: the standard-library test runner remains the oracle defined in
[tests/stdlib/README.md](../../tests/stdlib/README.md); the gate record is
evaluated at a named revision; the source revision is recorded in the
RESULTS files.

## Evidence link

- [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md):
  AC-15 and the criterion table.
- [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md):
  architecture criterion 11.
- [THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md): the standard-library
  artifact, version 0.0.5.
- [THEMIS-INDEX-001 §3](../../spec/documentation-index.md): decision row `D-32`.
- [tests/stdlib/README.md](../../tests/stdlib/README.md),
  [tests/stdlib/RESULTS.md](../../tests/stdlib/RESULTS.md) and
  [tests/stdlib/RESULTS.json](../../tests/stdlib/RESULTS.json): standard-library
  suite, fixture contract and recorded run.
- [docs/plan/build-plan.md §Gate records](../../docs/plan/build-plan.md):
  GATE-09, GATE-10, GATE-13 and GATE-14 records.

## Blocked acceptance criteria

None. This record adds AC-15 and architecture criterion 11 and blocks no
existing criterion or work package. The new criterion is satisfied by the
standard-library suite at the revision that carries this record; the plan's
V1.1 work closes the recorded QA gaps under GATE-14 and re-records the gate
evidence.

## Owner approval

The project owner directed that the standard-library acceptance criteria be
raised to normative text and that work proceed on the V1.1 closure plan. The
approver role `maintainer` records the decision under DR-IDX-D27; the project
owner retains the override and the change of scope authority under
[GOVERNANCE.md](../../GOVERNANCE.md). The change is classified as a compatible
normative addition (PATCH under
[THEMIS-VERSION-001 §5.1](../../spec/compatibility/versioning-policy.md))
alongside the V1.1 release-set milestone recorded in the CHANGELOG.

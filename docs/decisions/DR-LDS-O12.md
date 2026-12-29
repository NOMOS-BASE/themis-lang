# DR-LDS-O12 — Monomorphization with three declared caps and explicit shared-code reduction

```text
Record ID: DR-LDS-O12
Decision ID: O-12
Owning specification: THEMIS-LANG-LDS-001 §5.1, §5.2, §5.3, §19.1
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the E15 measurement over the generic-heavy corpus shows that the provisional caps reject legitimate generic code, if a build profile needs a cap override form the build-profile record cannot express, if shared-code reduction is proposed without equivalence evidence, or if the O-15 benchmark pilot shows that code-size growth blocks the frozen build-time threshold.
```

## Decision

Status change: OPEN -> DECIDED.

- **Monomorphization stays the V1 strategy (L-11).** Every concrete generic
  instantiation receives a specialized implementation. The compiler MUST NOT
  switch to type erasure or dictionary passing as a code-size optimization, and a
  cap hit never triggers such a switch.
- **Three declared caps, enforced by the implementation.** A generic build is
  subject to three numeric caps:
  - **Instantiation depth per item** — the depth of nested generic
    specializations rooted at one generic item. Provisional default: `128`.
  - **Specializations per generic item** — the number of distinct concrete
    specializations generated for one generic item. Provisional default:
    `1024`.
  - **Code-size/build-time cap** — the generated code size and the build time
    for monomorphization of one build. Provisional defaults: `67108864` bytes
    (64 MiB) of generated monomorphized code and `300` seconds of build time.
- **Defaults are explicitly provisional until E15.** All four numbers are
  provisional defaults, not measured values. The E15 measurement over the
  generic-heavy corpus (Vec/Map/tree-shaped generics, nested const arithmetic,
  recursive trait bounds) supplies code-size and compile-time growth at the
  candidate caps; the measured values replace the provisional defaults before the
  Stage A exit is frozen. Replacing a provisional default is a compatible
  clarification within this record, not a new decision.
- **Caps are overridable per build profile and recorded in TIR metadata.** A
  build profile MAY declare a finite integer override for each cap. An override
  MUST be finite and declared; an unbounded override is rejected. The caps in
  force (cap kind, value, whether default or build-profile override) are
  recorded in TIR metadata under the `monomorphization_caps` field. The recorded
  values are the ones the build actually used.
- **Cap hits are diagnostics that name the cap and the limit.** A program that
  exceeds a cap is rejected with a registered diagnostic code (D-12) whose
  message names the cap kind and the limit value, and whose structured fields
  carry the cap kind, the limit, the observed value and the generic item or
  instantiation cycle. A cap hit is never reported as a successful build with an
  alternative lowering.
- **Self-expanding or non-terminating instantiation is rejected.** An
  instantiation cycle is reported by a diagnostic naming the cycle or the
  enforced cap; it is the same detection mechanism as the instantiation-depth
  cap.
- **Shared-code reduction is explicit, evidenced and never silent.** Any
  shared-code reduction (deduplication of identical specializations, call-site
  dictionary passing as an optimization) is an explicit backend transformation
  flagged in the build output, with semantic-equivalence evidence stated under
  LDS §14, and it never changes the observable behavior or the specialization
  identities recorded in TIR. It is disabled unless the backend declares it and
  its equivalence evidence is recorded. Silent deduplication in codegen is
  prohibited.
- **No cap-exceeded fallback.** Exceeding a cap rejects the build with the
  diagnostic above; it does not switch to erasure, dictionary passing or any
  other sharing strategy. Changing that requires amending L-11 and a new decision
  record.

The owning specification §5.1, §5.2, §5.3 and §19.1, the Index §3 row O-12 and
the open decisions plan row O-12 are updated in the same change record.

## Alternatives

- **A1 — Uncapped monomorphization.** Trade-off: no legitimate generic program
  is rejected, but code size and compile time grow without bound on
  generic-heavy code, and a self-expanding instantiation can run the compiler
  until it exhausts memory or a timeout. Rejected; declared caps make the limit
  explicit and the diagnostic deterministic.
- **A2 — Switch to type erasure or dictionary passing when a cap is exceeded.**
  Trade-off: keeps the build succeeding, but changes the execution model per
  program, defeats L-11 and LDS §5.1, and makes specialization identities depend
  on whether a cap was hit. Rejected; a cap hit rejects the build with a named
  diagnostic.
- **A3 — Go 1.18-style hybrid monomorphization plus dictionary passing.** Trade-off:
  separate compilation and smaller code in some cases, but the measured result
  still reports code bloat, poor compilation speed and limited code coverage,
  and it adds a dictionary representation to the first backend. Rejected for V1;
  shared-code reduction stays an explicit, evidenced backend transform.
- **A4 — Silent deduplication in codegen.** Trade-off: smaller output with no
  source change, but two specializations sharing code without recorded evidence
  can change behavior when an assumption does not hold, and the specialization
  identities in TIR no longer match the emitted code. Rejected; sharing requires
  explicit declaration and equivalence evidence.
- **A5 — Hard-coded caps with no build-profile override.** Trade-off: simplest
  to implement, but a standard-library unit with many specializations and a small
  checked module cannot share one value, and a legitimate build has no declared
  way to raise a cap. Rejected; overrides are finite, declared and recorded in
  TIR metadata.
- **A6 — One hybrid cap only (a single build-time wall-clock cap).** Trade-off:
  fewer counters, but a single wall-clock cap depends on machine speed and
  gives no deterministic diagnostic naming the offending item. Rejected; the
  three counters are deterministic and name the cap kind.

## Test corpus

- Fixtures (created in WP-04): an instantiation-depth fixture at the cap
  (accepted) and beyond it (rejected with a diagnostic naming the depth cap); a
  specialization-count fixture below `1024` (accepted) and beyond (rejected with
  a diagnostic naming the cap and the generic item); a self-expanding
  instantiation fixture that expects a cycle-or-cap diagnostic; a code-size and
  build-time fixture over a generic-heavy corpus that records measured size and
  time; a build-profile override fixture that raises a cap and expects the
  override in TIR metadata; an unbounded-override fixture that must be rejected;
  a shared-code reduction fixture that requires explicit declaration plus
  equivalence evidence and rejects silent deduplication; a cap-exceeded fixture
  that asserts no switch to erasure or dictionary passing occurs.
- Conformance test IDs: `MONO-DEPTH-01` (instantiation depth cap per item
  enforced), `MONO-SPEC-01` (specializations-per-generic-item cap enforced),
  `MONO-SIZE-01` (code-size/build-time cap enforced and measured),
  `MONO-CYCLE-01` (self-expanding or non-terminating instantiation rejected with a
  cycle-or-cap diagnostic), `MONO-CAP-META-01` (TIR metadata carries the
  `monomorphization_caps` record and the specialization identities),
  `MONO-OVR-01` (declared build-profile override accepted and recorded; unbounded
  override rejected), `MONO-SHARE-01` (shared-code reduction is explicit with
  equivalence evidence; silent deduplication rejected), `MONO-NOFALLBACK-01`
  (cap exceeded rejects with a diagnostic and no fallback lowering), and the
  experiment `E15`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the monomorphization suites run from the repository root once
  the type checker, monomorphization pass and backend exist.

## Agent task benchmark

Source-facing: generic cap hits are diagnostics an agent must repair and the
numeric caps change how many correct generic programs a build accepts, so this
decision carries a benchmark obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata, plus the
  generic-heavy measurement corpus of `E15` (Vec/Map/tree-shaped generics,
  nested const arithmetic, recursive trait bounds).
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics: `E15` measurements — code-size growth, compile-time growth,
  instantiation-depth and specialization-count distributions, cap-hit frequency
  and false-rejection count at the provisional caps; the per-feature agent
  first-pass rate and repair iterations for generic tasks; and the AC-12 metric
  set (first-pass parse rate, first-pass verification success, generation
  tokens, context size, repair iterations, regression rate, build time and
  verification cost) reported per generic feature.
- Status: report-only until O-15 freezes the thresholds after the E18 pilot; the
  provisional caps are replaced by measured values from `E15` before the Stage A
  exit is frozen. No threshold is fixed in this record.

## Implementation cost

- Parser: none directly.
- Compiler: high. The monomorphization collector tracks one instantiation per
  concrete specialization with a depth counter per item and a specialization
  count per generic item; the code-size and build-time caps measure the emitted
  set; a build-profile override reader and a `monomorphization_caps` TIR
  metadata record; diagnostic paths for each cap kind.
- Verifier: low. The verifier reads `monomorphization_caps` and specialization
  identities from TIR and rejects a build metadata record with a missing cap or
  an unbounded override.
- Backend: moderate. A declared shared-code reduction transform with a
  declaration flag and equivalence evidence, disabled unless both are present.
- Tooling: stable diagnostic codes for each cap kind and for silent-dedup
  rejection.

## Correctness and safety analysis

Static analysis of the cap enforcement and shared-code rules plus the planned
test observation on the monomorphization fixtures and the E15 measurement,
stated with scope and assumptions.

- Scope: monomorphization as the V1 generic strategy (L-11) with the three
  declared caps, override and TIR metadata rules, cap-hit diagnostics, exclusion
  of a cap-exceeded fallback, and explicit shared-code reduction under LDS §14.
  Trait coherence is governed by [DR-LDS-O04](DR-LDS-O04.md); compile-time
  evaluation budgets by [DR-LDS-O11](DR-LDS-O11.md); diagnostics schema and codes
  by [DR-LDS-D12](DR-LDS-D12.md); TIR metadata ownership by D-01.
- Observation: a per-item depth counter bounds recursive instantiation and
  detects self-expanding cycles; a per-item specialization counter and a
  code-size/build-time cap make the emitted specialization set finite, so the
  monomorphization pass terminates; the caps are recorded in TIR metadata, so a
  rejected build is reproducible; no cap-hit path changes the lowering strategy,
  so a build accepted under the caps has one monomorphized program; a
  shared-code reduction changes only emitted code, not specialization identities
  or behavior, when its equivalence evidence is recorded. Evidence kind: static
  analysis of the rule, with test observation planned on the listed fixtures and
  the E15 measurement selecting the final cap values.
- Assumptions: the monomorphization collector is the only producer of
  specializations; the caps are checked before codegen; the TIR metadata records
  the caps in force; shared-code reduction is off unless declared with equivalence
  evidence; the E15 corpus is run on the fixed seeds before default values are
  frozen.
- Failure mode controlled: unbounded code bloat or build time, a
  self-expanding instantiation, a cap hit silently changing the execution model
  to erasure or dictionary passing, a silent dedup that changes behavior, and a
  cap value that depends on the build machine.

## Evidence link

- [Rust Compiler Development Guide: Monomorphization](https://rustc-dev-guide.rust-lang.org/backend/monomorph.html)
  — the monomorphization collector and whole-program instance set behind L-11.
- [The Rust Reference: Limits](https://doc.rust-lang.org/reference/attributes/limits.html)
  — declared numeric limits recorded in the language reference.
- [Generic Go to Go: Dictionary-Passing, Monomorphisation, and Hybrid (arXiv:2208.06810)](https://arxiv.org/abs/2208.06810)
  — measured code bloat, compile speed and coverage of monomorphization, dictionary
  passing and hybrid strategies.
- [Go: Type Parameters Proposal (design 43651)](https://go.googlesource.com/proposal/+/master/design/43651-type-parameters.md)
  — the separate-compilation versus interface/dictionary trade-off.
- [Carbon: Generics details](https://github.com/carbon-language/carbon-lang/blob/trunk/docs/design/generics/details.md)
  — checked generics with definition checking and witness tables rejected outside
  dynamic dispatch.
- [DR-LDS-D12](DR-LDS-D12.md) — the diagnostic schema and stable codes for cap
  diagnostics.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-12 blocked AC-05 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage A type-checker exit and the O-11 compile-time-budget decision. Closing
O-12 unblocks those references: monomorphization stays the strategy with the
three declared caps, override and TIR metadata rules, cap diagnostics, no
cap-exceeded fallback and explicit, evidenced shared-code reduction. The Stage A
exit still requires the monomorphization suites above to pass and the E15
measurement to confirm the caps.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

# DR-ARCH-D05 — Per-pass preservation contract for critical TIR passes: mandatory differential execution, bounded translation validation, LLVM lowering and LLVM passes in the TCB

```text
Record ID: DR-ARCH-D05
Decision ID: D-05
Owning specification: THEMIS-ARCH-LANG-001 §6.3, §19, §23.1 OD-04; THEMIS-ASSURANCE-SPEC-001 §10, §11
Status: DECIDED
Gate: GATE-C
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the bounded translation-validation runs on the Optimization IR shapes the compiler emits show a false-negative rate above the recorded threshold, if the frozen corpus cannot catch injected pass bugs at the agreed rate, if differential execution cannot reach a critical TIR-to-TIR pass because that pass operates outside the defined-behaviour boundary of TIR, if the cost of validating TIR-to-LLVM lowering is not bounded by the TCB manifest, or if a validator for the TIR-level transformation becomes available and makes the bounded SMT mechanism replaceable.
```

## Decision

Status change: OPEN -> DECIDED.

- **Every critical TIR-to-TIR pass carries a per-pass preservation contract.** For each critical pass the compiler release records the pass identity and version, the preservation contract it claims, the preservation mechanism that discharges it, and the evidence produced by that mechanism. A pass that cannot show its preservation evidence does not get promoted, regardless of which agent or module produced it.
- **Differential execution against the reference TIR evaluator is mandatory for every critical TIR-to-TIR pass.** The same frozen corpus runs through the reference TIR evaluator and through the pass; any disagreement blocks the release. Differential execution is the required baseline mechanism because it needs no validator per transformation and gives an oracle for the defined-behaviour subset of TIR; the oracle only works inside that defined-behaviour boundary, which is a declared part of the TIR schema.
- **Bounded SMT translation validation (Alive2-style) where a validator exists.** Where a validator for a transformation exists, the pass adds bounded translation validation: it checks each transformation instance automatically through an SMT solver, limits resource consumption (for example loop unrolling and a time and memory bound), and does not require changes to the transformation. Bounded validation may miss a bug, so it supplements and never replaces differential execution. The validator and the IR semantics it checks are TCB members (record [DR-ASR-D06](DR-ASR-D06.md)).
- **TIR-to-LLVM lowering and LLVM passes are explicit TCB members.** Validation at the TIR level does not cover the lowering of canonical TIR to LLVM IR and does not cover LLVM's own passes. TIR-to-LLVM lowering and every LLVM pass enabled for the build are named in the TCB manifest of the profile ([THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md)); the pinned LLVM toolchain is a declared assumption record with provenance.
- **LLVM-side translation validation in CI is an evidence kind distinct from proof.** A bounded translation-validation run over LLVM IR (alive-tv-style) in CI is recorded as bounded translation-validation evidence, not as a proof and not as a static analysis verdict. It covers the transformations it exercises on the inputs it runs; a pass or IR shape it does not cover stays in the TCB manifest. The evidence record carries the validator identity and version, the bound, the corpus and the result.
- **Every pass not covered by a declared preservation mechanism is named in the TCB manifest.** The TCB manifest of each assurance profile lists every compiler pass that no declared preservation mechanism covers, with its justification ([THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md)). The fallback is explicit and per pass; a pass never leaves the TCB manifest silently.
- **No fully verified compiler in V1.** A CompCert-style or CakeML-style compiler with a machine-checked semantic-preservation proof is not part of V1. CompCert and CakeML are reference points for the cost of a proof-based compiler and for the post-V1 gate; they are not a V1 build option.
- **An optimization MUST NOT remove required runtime checks** unless the compiler proves the checked condition always holds under the relevant assumptions ([THEMIS-ARCH-LANG-001 §6.3](../../spec/architecture/themis-architecture-spec.md)).

The owning specification §6.3, §19 and §23.1 OD-04, the Assurance Specification §10, §11 and §21 O-10, the Index §3 row D-05, the open decisions plan row D-05 and the registry table in [docs/decisions/README.md](README.md) are updated in the same change record.

## Alternatives

- **A1 — Fully verified compiler in V1 (CompCert/CakeML style).** Trade-off: the strongest end-to-end guarantee, but it is proof engineering at scale (CompCert's qualification for avionics was a multi-year effort and the seL4 proof base is over a million lines), binds TIR and the compiler to one proof assistant, and blocks the agent-led V1 build. Rejected for V1; kept as a post-V1 gate.
- **A2 — No validation and TCB-only fallback.** Trade-off: the cheapest compiler, and the TCB manifest would still make the trust explicit, but a miscompiling optimizer would be found only by accident and every pass would sit in the TCB. Rejected; mandatory differential execution plus bounded translation validation is the declared baseline.
- **A3 — Unbounded translation validation.** Trade-off: would remove the miss cases of bounded validation, but unbounded SMT checking does not terminate on loops and is impractical per compiler run; the Alive2 authors treat bounded validation as the automatic mode. Rejected; validation is bounded and its limits are recorded in the evidence.
- **A4 — Proof-producing transformations everywhere.** Trade-off: each transformation would emit a proof object, but it requires a proof-checker kernel and a proof format per transformation, and D-17 (proof logic and checker) remains OPEN. Rejected for V1; proof-producing transformations MAY be added where practical without replacing the declared preservation contract.
- **A5 — Treat TIR-level validation as covering TIR-to-LLVM lowering and LLVM passes.** Trade-off: one assurance story and no TCB entries for LLVM, but a TIR-level check says nothing about the lowering or about LLVM's own transformations, and the claim would be false. Rejected; lowering and LLVM passes are explicit TCB members and alive-tv in CI is separate evidence.
- **A6 — Record an alive-tv run as a proof.** Trade-off: a simpler evidence label, but bounded validation is incomplete and is produced by a validator that trusts the IR semantics; labelling it a proof would overstate the evidence. Rejected; it is an evidence kind distinct from proof.
- **A7 — No preservation mechanism for passes that are only used in debug or test builds.** Trade-off: less validation work, but a debug flag changes what is tested and a pass left outside the contract is a pass nobody validated. Rejected; any pass that is not covered by a declared mechanism is named in the TCB manifest.

## Test corpus

- Critical-pass list fixture: the enumerated list of critical TIR-to-TIR passes with, for each pass, its declared preservation contract, mechanism and evidence record; a pass with no mechanism appears in the TCB manifest fixture.
- Injected pass-bug corpus: one injected bug per critical pass on the frozen corpus; the differential oracle and the bounded translation-validation runs must catch the injected bug at the recorded rate, and the measured catch rate and the corpus size needed are recorded (E11).
- Bounded translation-validation fixture: a transformation instance inside the bound that is valid, one that is invalid and produces a counterexample, and one outside the bound (`unknown`, never `pass`); the false-negative rate is measured on the Optimization IR shapes the compiler emits.
- Defined-behaviour boundary fixture: the well-defined TIR subset generator; a program outside the defined-behaviour boundary is not fed to the differential oracle and the boundary is part of the TIR schema.
- TIR-to-LLVM lowering gap fixture: a lowering case and an LLVM pass case recorded as TCB members, with the alive-tv run recorded as bounded translation-validation evidence and not as a proof.
- Evidence-kind fixture: the same transformation instance produces a differential-execution record, a bounded translation-validation record and an alive-tv record; the three evidence kinds are distinct and none is recorded as a proof.
- TCB cost fixture: TCB cost per pass, the size of the TCB manifest and the cost of validating the lowering gap recorded per release.
- Conformance test IDs: `PRES-01` (per-pass preservation contract and critical-pass list), `PRES-02` (mandatory differential execution on the frozen corpus and disagreement blocks the release), `PRES-03` (bounded translation validation with counterexample and `unknown` outside the bound), `PRES-04` (defined-behaviour boundary input to the oracle), `PRES-05` (TIR-to-LLVM lowering and LLVM passes in the TCB manifest), `PRES-06` (alive-tv CI evidence kind distinct from proof), `PRES-07` (uncovered pass named in the TCB manifest), `PRES-08` (injected pass-bug catch rate and corpus-size measurement), `PRES-09` (TCB cost per pass).
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface; the preservation suites run from the repository root once the compiler passes exist.

## Agent task benchmark

`not_applicable`.

Reason: D-05 fixes the internal preservation mechanism for critical compiler passes and the resulting TCB composition; the preservation mechanism is not observable in source syntax and its effect on agents is indirect, as recorded in the not_applicable group for internal compiler, IR and package formats and preservation mechanisms in the decision recommendation matrix §3.2. No source-facing agent task benchmark exists. The evidence used instead is the E11 pass preservation evidence (injected pass-bug catch rate, corpus size needed, bounded translation-validation false negatives and TCB cost per pass), the E9 VM-versus-reference-evaluator cross-check, the E20 host and toolchain reproducibility evidence, and the indirect effect tracked by the E18 obligation pilot through the compiler result.

## Implementation cost

- Parser: none directly; no source syntax changes.
- Compiler: one preservation-contract record per critical TIR-to-TIR pass; a differential execution harness that runs the frozen corpus through the reference TIR evaluator and the pass and compares results; a bounded SMT translation-validation hook where a validator exists; the defined-behaviour boundary of TIR on the oracle input; the pass identities and versions in the TCB manifest.
- Verifier: none directly; the verifier stays the independent obligation checker of D-03. The differential oracle consumes canonical TIR; a disagreement is a failure type the evidence model records.
- Runtime: an alive-tv-style CI job for LLVM-side bounded validation, recorded as an evidence kind of its own; the pinned LLVM toolchain and seed compiler appear as assumption records.
- Estimated cost is measured by E11: catch rate of injected pass bugs, corpus size needed, bounded translation-validation false negatives and TCB cost per pass; the measurement is recorded before the critical-pass list is frozen.

## Correctness and safety analysis

Test observation plus a static analysis of the preservation contract, stated with scope and assumptions. This is not a proof.

- Scope: the preservation contract for critical TIR-to-TIR passes, the bounded translation-validation mechanism, the TCB composition for TIR-to-LLVM lowering and LLVM passes, and the evidence kinds produced. Language semantics remain owned by [THEMIS-LANG-LDS-001 §16](../../spec/language/themis-language-design-spec.md); the obligation split stays with [DR-ASR-D03](DR-ASR-D03.md).
- Observation: a critical TIR-to-TIR pass with an injected bug is caught by differential execution on the frozen corpus or the release is blocked; bounded translation validation returns a counterexample or `unknown`, never a false `pass` outside its bound; a lowering case or LLVM pass that the mechanism does not cover is present in the TCB manifest; an alive-tv run is recorded as bounded translation-validation evidence and not as a proof.
- Static analysis: differential execution on a frozen corpus is an empirical oracle over the exercised inputs only; bounded translation validation checks each transformation instance under a resource bound and is incomplete, so the mechanism is a declared preservation contract whose limits are recorded, not a universal semantic-preservation theorem. Therefore TIR-to-LLVM lowering and LLVM passes cannot be discharged by TIR-level evidence and stay explicit TCB members.
- Assumptions: the reference TIR evaluator is an independent implementation of the same TIR semantics; the frozen corpus stays inside the defined-behaviour boundary of TIR; the bounded translation validator's IR semantics and the SMT solver's soundness are trusted and recorded in the TCB; the pinned LLVM toolchain, seed compiler and host toolchain are assumption records with provenance ([THEMIS-ASSURANCE-SPEC-001 §12](../../spec/assurance/themis-assurance-spec.md)); proof logic and proof-checker kernel remain OPEN (D-17).
- Failure modes controlled: a miscompiling pass is promoted without preservation evidence; a bounded validation run is reported as a proof; TIR-level evidence is claimed to cover the lowering or LLVM passes; an uncovered pass is omitted from the TCB manifest; the oracle is fed a program outside its defined-behaviour boundary; an optimizer removes a required runtime check without proving the condition holds.
- Evidence kinds: test observation (differential execution and bounded translation validation), static analysis (preservation-contract analysis) and assumption records; the bounded translation-validation run and the alive-tv run are evidence kinds distinct from proof.

## Evidence link

- [Alive2: Bounded Translation Validation for LLVM (PLDI 2021)](https://users.cs.utah.edu/~regehr/alive2-pldi21.pdf) and the [Alive2 repository](https://github.com/AliveToolkit/alive2) — bounded SMT translation validation, the bound limits, the validator and IR semantics in the TCB, and the distinction between bounded validation and proof.
- [Formal verification of a realistic compiler (CompCert, CACM 2009)](https://xavierleroy.org/publi/compcert-CACM.pdf) and [CompCert](https://compcert.org/) — the cost of a fully verified compiler and the proof-base scale.
- [CakeML](https://cakeml.org/) — a proven-correct compiler that bootstraps itself inside HOL, the second verified-compiler reference point.
- [Finding and Understanding Bugs in C Compilers (Csmith, PLDI 2011)](https://www.cs.utah.edu/~regehr/papers/pldi11-preprint.pdf) — differential testing inside the defined-behaviour boundary as an oracle.
- [The seL4 Microkernel: An Introduction](https://sel4.systems/About/seL4-whitepaper.pdf) — small trusted kernel and explicit assumptions (the TCB-minimisation model).
- [WebAssembly 3.0 Core Specification — Validation](https://webassembly.github.io/spec/core/valid/index.html) — validation of the artifact before execution and the typed-stack model.
- Decision records [DR-ASR-D06](DR-ASR-D06.md) (per-profile TCB composition), [DR-ARCH-D13](DR-ARCH-D13.md) (runtime evolution), [DR-ARCH-D02](DR-ARCH-D02.md) (VM bytecode and differential oracle) and [DR-ASR-D03](DR-ASR-D03.md) (obligation split), the [open decisions plan](../plan/open-decisions.md) §3 and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-05. The decision unblocks the Stage C exit criterion on preservation, the optimiser assurance clause of [THEMIS-ARCH-LANG-001 §6.3](../../spec/architecture/themis-architecture-spec.md), the TCB-manifest requirement of [THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md) and acceptance criterion AC-07 (native and VM execution preserve the same semantics). The E11 measurement and the preservation suites remain to be run before those suites are conformant.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

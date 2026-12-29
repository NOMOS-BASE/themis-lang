# DR-ASR-D03 — Compiler and independent verifier obligation split: closed declared V1 verifier fragment, unknown/unsupported never absent, verifier result authoritative

```text
Record ID: DR-ASR-D03
Decision ID: D-03
Owning specification: THEMIS-ASSURANCE-SPEC-001 §5.1, §5.2, §21; THEMIS-ARCH-LANG-001 §5.5, §23.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the E10 negative corpus shows a false `unknown` rate above the declared threshold, if an obligation class of the V1 fragment cannot be re-derived from canonical TIR without compiler metadata, if full type re-checking becomes cheap and complete, or if the closed V1 verifier fragment cannot support the Stage B exit criterion.
```

## Decision

Status change: OPEN -> DECIDED.

- **The compiler performs the full static checks of §5.1.** No obligation of [THEMIS-ASSURANCE-SPEC-001 §5.1](../../spec/assurance/themis-assurance-spec.md) is removed from the compiler by this decision.
- **The independent verifier re-derives a closed, declared obligation set from canonical TIR.** The verifier uses its own declared ruleset and version and consumes canonical TIR; it never accepts a compiler assertion, a compiler-inferred fact or compiler metadata as the result. The V1 verifier fragment is closed and declared in [THEMIS-ASSURANCE-SPEC-001 §5.2](../../spec/assurance/themis-assurance-spec.md): structural and canonical validity, ownership, lifetime/region, effect inclusion, capability/authority, exhaustiveness and ABI-contract. Type re-checking is re-derived only where the rule is cheap and complete, and is not a V1 obligation class of its own.
- **Partial or out-of-fragment analysis is reported `unknown` or `unsupported`, never `absent`.** The four cells absent / partial / unsupported / unknown are distinct. An analysis that cannot be completed, or an obligation outside the declared fragment, is never reported as the absence of the property and never as a pass; an absent property is reported only when the verifier's own ruleset establishes absence from canonical TIR. An `unknown` or `unsupported` result blocks promotion under §17.
- **Differential comparison is recorded where both sides check the same obligation.** For every obligation class in the matrix, the evidence records whether the compiler side and the verifier side are compared (differential check) or whether the verifier result alone is authoritative. The matrix states the comparison for each row.
- **The verifier result is authoritative evidence.** The compiler assertion is never accepted as the verification result; where the two disagree, the verifier result stands and the disagreement is recorded as a failure, not resolved in the compiler's favour. Verification evidence carries its evidence kind and is never recorded as a proof (D-17 remains OPEN for proof logic).
- **Each obligation class has a declared matrix row.** [THEMIS-ASSURANCE-SPEC-001 §5.2](../../spec/assurance/themis-assurance-spec.md) carries the V1 rows with the compiler-side check, the verifier-side independent re-derivation from canonical TIR, the evidence type produced by each side, and the differential or verifier-authoritative comparison for the rows: structural and canonical validity, ownership, lifetime/region, effect inclusion, capability/authority flow, exhaustiveness and ABI-contract.

The owning specification §5.1, §5.2 and §21 O-2, the Architecture Specification §5.5 and §23.1 OD-02, the Index §3 row D-03, the open decisions plan row D-03 and the registry table in [docs/decisions/README.md](README.md) are updated in the same change record.

## Alternatives

- **A1 — Full independent re-typecheck and re-derivation of all 14 domains in V1.** Trade-off: the strongest independence, but it duplicates the compiler in the safety foundation, delays the Stage B exit and doubles the type-rule maintenance cost while the supported subset is still being frozen. Rejected; the V1 fragment is the closed declared set above, with type re-checking re-derived only where cheap and complete.
- **A2 — Verifier as a thin structural validator only.** Trade-off: the cheapest verifier to build and fuzz, but it could not re-derive ownership, lifetime/region, effect or capability/authority, so the assurance claim would rest entirely on the compiler. Rejected; the closed fragment includes the safety-obligation classes.
- **A3 — Trust compiler metadata or compiler assertions.** Trade-off: the verifier becomes fast and simple, but a compiler bug or a forged coverage marker passes as verified evidence and independence is lost. Rejected; the verifier derives every result from canonical TIR with its own ruleset and never accepts an assertion.
- **A4 — Define the obligation matrix during implementation.** Trade-off: no documentation work up front, but the split would be chosen ad hoc by each rule and unsupported obligations would have no declared status. Rejected; the closed V1 fragment and the matrix rows are fixed now.
- **A5 — Compiler result authoritative; verifier spot-checks only.** Trade-off: less verifier work and fewer disagreements to triage, but a disagreement would be settled in favour of the side whose bug is being checked. Rejected; the verifier result is authoritative and disagreement is a recorded failure.
- **A6 — Report partial analysis as absent.** Trade-off: simpler reporting, but absence would be conflated with an incomplete check and promotion would reject a property that was never established rather than block on an honest `unknown`. Rejected; partial and out-of-fragment results are `unknown` or `unsupported`.

## Test corpus

- Negative corpus with one fixture per obligation class of the V1 fragment: structural/canonical violation, ownership violation, lifetime/region escape, effect outside the declared effect set, capability/authority violation, non-exhaustive match, ABI-contract violation.
- The 4-cell absent / partial / unsupported / unknown fixture matrix: a property genuinely absent from canonical TIR reported as absent; a property whose analysis is partial reported as `unknown`; an obligation outside the declared fragment reported as `unsupported`; an undecided analysis reported as `unknown`; a partial or unsupported cell is never reported as absent.
- Compiler/verifier rejection overlap corpus: one fixture per obligation class and a corpus of conflicting implementations, with rejection overlap, cost per verifier rule and false `unknown` rate measured (E10).
- Differential comparison fixtures: each row records whether the two sides are compared; a fixture where the compiler and verifier disagree is resolved in favour of the verifier and recorded as a failure.
- No-trust fixture: a forged compiler assertion or coverage marker claiming a property that canonical TIR does not support is rejected by the verifier.
- Conformance test IDs: `VER-STR-01` (structural and canonical validity), `VER-OWN-01` (ownership re-derivation), `VER-LIFE-01` (lifetime/region re-derivation), `VER-EFF-01` (effect inclusion), `VER-CAP-01` (capability and authority flow), `VER-EXH-01` (exhaustiveness), `VER-ABI-01` (ABI-contract), `VER-CELL-01` (4-cell absent/partial/unsupported/unknown matrix), `VER-DIFF-01` (differential comparison recorded and disagreement resolved for the verifier), `VER-AUTH-01` (verifier result authoritative), `VER-NOTRUST-01` (compiler assertion never accepted), `VER-COST-01` (cost per verifier rule and false `unknown` rate).
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface; the verifier suites run from the repository root once the verifier exists.

## Agent task benchmark

`not_applicable`.

Reason: D-03 fixes the division of static obligations between the compiler and the independent verifier; these are internal assurance artifacts with no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix §3.2. The effect on agent-authored code is indirect, through the verifier result that becomes evidence. The evidence used instead is the E10 negative corpus (compiler/verifier rejection overlap, cost per verifier rule, false `unknown` rate and the 4-cell absent/partial/unsupported/unknown matrix), E11 differential and translation-validation evidence, and the E18 obligation pilot with the authority-flow and effect-inclusion negative fixtures.

## Implementation cost

- Parser: none directly; no source syntax changes.
- Compiler: full static checks of §5.1 stay in place; canonical TIR must materialize the facts the verifier re-derives (effect sets, call graph, capability derivation records and coverage markers) so the verifier does not need compiler metadata.
- Verifier: one rule set per obligation class of the closed V1 fragment with a stable rejection code; structural and canonical validity is the cheapest rule class, ownership, lifetime/region, effect and capability/authority the most expensive; type re-checking is deferred until it is cheap and complete.
- Cost calibration: E10 measures the cost per verifier rule and the compiler/verifier rejection overlap; a rule stays in the verifier only if its independent re-derivation is cheaper than the risk it covers.
- Runtime: none; the verifier is a static oracle and its decoder and validator are TCB members.

## Correctness and safety analysis

Static analysis of the obligation split plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the division of static obligations between compiler checks and independent verifier checks, the closed V1 verifier fragment, the treatment of partial and out-of-fragment analysis, and the authority of the verifier result. Language semantics remain owned by [THEMIS-LANG-LDS-001](../../spec/language/themis-language-design-spec.md) and the mandatory static check list by [THEMIS-ASSURANCE-SPEC-001 §5.1](../../spec/assurance/themis-assurance-spec.md).
- Observation: the verifier re-derives every V1 obligation class from canonical TIR with its own ruleset; a forged compiler assertion is rejected; a partial or out-of-fragment obligation is reported `unknown` or `unsupported` and never as absent; disagreement between compiler and verifier is recorded against the compiler; a negative fixture per obligation class is rejected by the verifier.
- Static analysis: because the verifier consumes canonical TIR and accepts no compiler assertion, its result is independent of compiler correctness within the declared fragment; the closed fragment bounds what the verifier claims and the `unknown`/`unsupported` reporting prevents a gap from being read as absence.
- Assumptions: canonical TIR is the single semantic authority (X-10); the verifier ruleset and version are declared in the evidence; the supported subset is the closed list of DR-LDS-O14; type re-checking is not assumed for V1; proof logic and checker remain OPEN (D-17).
- Failure modes controlled: a compiler bug is accepted as verification evidence; partial analysis is reported as absent; an obligation outside the fragment silently passes; a disagreement is not recorded; evidence is recorded as a proof instead of a test observation or static analysis.
- Evidence kinds: static analysis and test observation.

## Evidence link

- [WebAssembly 3.0 Core Specification — Validation](https://webassembly.github.io/spec/core/valid/index.html) — structural and typed validation re-derived from the artifact, the model for a load-time rule set.
- [The seL4 Microkernel: An Introduction](https://sel4.systems/About/seL4-whitepaper.pdf) — small trusted kernel, explicit assumptions and proof-scope boundaries.
- [FAA Advisory Circular AC 20-115D](https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC_20-115D.pdf) and [DOT/FAA/AR-06/54](https://www.faa.gov/sites/faa.gov/files/aircraft/air_cert/design_approvals/air_software/AR-06-54_VerificationTools.pdf) — graded rigor proportionate to risk and independent tool assessment.
- [Assurance 2.0: A Manifesto (arXiv:2004.10474)](https://arxiv.org/abs/2004.10474) — explicit scope, assumptions and independent evidence.
- [Alive2: Bounded Translation Validation for LLVM (PLDI 2021)](https://users.cs.utah.edu/~regehr/alive2-pldi21.pdf) — bounded validation as test evidence, distinct from proof.
- [RFC 8785 JSON Canonicalization Scheme](https://www.rfc-editor.org/rfc/rfc8785.html) — canonical input for verification and evidence.
- Decision records [DR-LDS-O13](DR-LDS-O13.md), [DR-LDS-O14](DR-LDS-O14.md) and [DR-ARCH-D02](DR-ARCH-D02.md), the [open decisions plan](../plan/open-decisions.md) §3 and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-03. The decision unblocks the Stage B safety-foundation exit, the verifier obligation matrix of THEMIS-ASSURANCE-SPEC-001 §5.2 and acceptance criterion AC-10 (independent rejection of invalid TIR without trusting compiler output). The E10 negative corpus and the verifier suites remain to be run before those suites are conformant.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

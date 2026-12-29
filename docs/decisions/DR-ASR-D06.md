# DR-ASR-D06 — Minimal explicit trusted computing base per assurance profile: profile TCB lists with runtime-evolution components, assumption records, published TCB manifest and the compiler never authoritative for its own claims

```text
Record ID: DR-ASR-D06
Decision ID: D-06
Owning specification: THEMIS-ASSURANCE-SPEC-001 §10, §11, §12, §21 O-4; THEMIS-ARCH-LANG-001 §6.3, §11
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if a profile cannot publish its TCB manifest with identity, version, hash, role and justification for every entry, if the reachability registry cannot enumerate every handle class that can reach a generation, if the per-profile delta lets a staging or production entry inherit an unvalidated pass or the pinned LLVM toolchain without explicit acceptance, if the TCB change rate or manifest size shows the TCB is growing without justification, or if the proof-checker kernel decision D-17 changes which checker kernel is listed.
```

## Decision

Status change: OPEN -> DECIDED.

- **The TCB is minimal and explicit per assurance profile.** Each assurance profile (development, staging and production, per the profile rules of [THEMIS-ASSURANCE-SPEC-001 §17](../../spec/assurance/themis-assurance-spec.md)) publishes its own TCB manifest; there is no single universal TCB inherited across profiles. A profile adds a TCB member only with a recorded justification and independent approval.
- **Base TCB members per profile.** Every profile lists at least:
  - the canonical TIR decoder (bounded decoding and canonical-form check);
  - the independent verifier with its rule set and version (decision D-03, record [DR-ASR-D03](DR-ASR-D03.md));
  - the proof-checker kernel, where a proof path is used (D-17 remains OPEN for the logic and kernel choice);
  - the policy engine (fail-closed and separate from compiler and translator);
  - the decision-record emitter;
  - every compiler pass that no declared preservation mechanism covers (decision D-05, record [DR-ARCH-D05](DR-ARCH-D05.md));
  - the runtime-evolution components fixed by decision D-13 (record [DR-ARCH-D13](DR-ARCH-D13.md)): the module loader, the generation-ID allocator, the reachability registry, the migration-contract validator and the supervisor.
- **The development profile may carry unvalidated passes and the pinned LLVM toolchain in its TCB.** Each such entry is listed in the manifest with its justification. Validated passes and the independent verifier stay listed as the base members above.
- **Staging and production require each entry to be validated or explicitly accepted.** An uncovered pass or a pinned LLVM toolchain entry in the staging or production profile MUST be either covered by a declared preservation mechanism or explicitly accepted as a TCB entry with a recorded justification and independent approval. No entry is inherited from the development profile without that validation or acceptance.
- **Host toolchain, LLVM pin, seed compiler, OS, hardware and crypto are explicit assumption records with provenance.** They are not TCB members by default. Each is an assumption record under [THEMIS-ASSURANCE-SPEC-001 §12](../../spec/assurance/themis-assurance-spec.md) with `assumption_id`, owner, scope, rationale, review trigger or expiry, dependent claim IDs, acceptance state and provenance. An assumption that is not accepted by the profile's promotion policy is treated as unknown for a mandatory obligation and blocks promotion.
- **Publish the TCB manifest.** Each profile publishes a TCB manifest whose records carry, for every entry: component identity, version, content hash, role in the assurance chain and justification for inclusion in the TCB. The TCB manifest hash is recorded in the assurance package ([THEMIS-ASSURANCE-SPEC-001 §8.1](../../spec/assurance/themis-assurance-spec.md)). Compiler passes not covered by a declared preservation check appear in the manifest.
- **The compiler is never authoritative for its own claims.** The compiler does not write its own TCB entry, its evidence, the policy, the promotion decision or the benchmark corpus. It is an untrusted producer; the evidence it feeds is produced independently by the verifier, the preservation contracts of D-05 and the frozen-corpus suites. A candidate compiler module that cannot show its preservation evidence stays in the TCB manifest and is not promoted.

The owning specification §10, §11, §12 and §21 O-4, the Architecture Specification §6.3 and §11, the Index §3 row D-06 and the open decisions plan row D-06 are updated in the same change record. The proof-checker kernel remains conditional on D-17; the runtime-evolution components are the D-13 components and no new runtime contract is defined by this record.

## Alternatives

- **A1 — Broad TCB including the whole compiler and the SMT solver.** Trade-off: everything trusted in one place and no preservation contract to maintain, but the TCB grows until no claim is meaningful and `proven_static` becomes vacuous. Rejected; the TCB is minimal and enumeration-limited, and a solver or validator is listed only where it is actually used.
- **A2 — Narrow TCB silently assuming the decoder and the loader.** Trade-off: the TCB manifest is small and looks stronger, but a bug in the decoder or in the module loader bypasses the assurance chain without any declaration. Rejected; the canonical TIR decoder and the runtime-evolution components are listed.
- **A3 — One universal TCB for all profiles.** Trade-off: one manifest to review, but the development profile cannot carry unvalidated passes and the pinned LLVM toolchain without giving staging and production the same trust, and the profile delta cannot be audited. Rejected; each profile publishes its own manifest and delta.
- **A4 — Treat the agent-generated candidate and its authoring trace as trusted.** Trade-off: the self-evolution loop can certify itself quickly, but the candidate then defines its own evidence and its own TCB entry. Rejected; the compiler is never authoritative for its own claims and the candidate cannot write evidence, policy or TCB entries.
- **A5 — Put OS, firmware, drivers, hardware and crypto in the TCB by default.** Trade-off: a complete-looking list, but those components are not verified in V1, so every claim would depend on an unverified TCB entry instead of an explicit assumption with an owner, expiry and acceptance state. Rejected; they are explicit assumption records under §12 unless a profile supplies evidence.
- **A6 — Prove the OS, hardware or crypto in V1.** Trade-off: a smaller assumption set, but the proof effort is out of proportion to the V1 compiler and the proof base is larger than the compiler itself. Rejected for V1; the assumptions remain explicit with review triggers.
- **A7 — No TCB manifest bound into the assurance package.** Trade-off: less evidence plumbing, but a claim could name a different TCB at review time and an added TCB entry would be invisible. Rejected; the manifest is published per profile and its hash is recorded in the assurance package.

## Test corpus

- Per-profile TCB manifest fixtures: one manifest per profile (development, staging, production) with the base members (canonical TIR decoder, independent verifier, proof-checker kernel where used, policy engine, decision-record emitter, uncovered compiler passes, module loader, generation-ID allocator, reachability registry, migration-contract validator, supervisor) and the required fields identity, version, content hash, role and justification.
- Per-profile delta fixtures: the development manifest carries an unvalidated pass and the pinned LLVM toolchain entry with justification; the same entries in staging or production are rejected unless validated or explicitly accepted; the diff between the manifests is recorded.
- Manifest hash fixture: the TCB manifest hash equals the value recorded in the assurance package; changing one entry changes the hash and the package hash.
- Assumption record fixtures: host toolchain, LLVM pin, seed compiler, OS, hardware and crypto records with provenance, owner, scope, rationale, review trigger or expiry, dependent claim IDs and acceptance state; an absent or expired accepted assumption blocks promotion; an unaccepted assumption is treated as unknown for a mandatory obligation.
- Authority fixture: a negative test where the compiler or a candidate module tries to write its own TCB entry, its evidence, the policy or the promotion decision and the attempt is rejected.
- Handle-class enumeration fixture: the reachability registry lists every handle class that can reach a generation (stack frame, callback, thread, task, function reference, external handle), and the TCB manifest size and the reachability-table size are measured (E19).
- Manifest-size and change-rate fixture: the number of TCB entries per profile, the measured TCB change rate across releases and the review cadence for TCB additions; the role of diverse double-compiling (DDC) recorded as a periodic audit rather than a TCB argument (E20).
- Conformance test IDs: `TCB-BASE-01` (base TCB members present per profile), `TCB-RT-01` (runtime-evolution components in the manifest), `TCB-DEV-01` (development profile carries unvalidated pass and pinned LLVM with justification), `TCB-STG-01` (staging entry validated or explicitly accepted), `TCB-PRD-01` (production entry validated or explicitly accepted, no silent inheritance), `TCB-DELTA-01` (per-profile manifest delta), `TCB-MAN-01` (manifest record fields), `TCB-HASH-01` (manifest hash bound into the assurance package), `TCB-ASM-01` (assumption record schema, provenance, review trigger and acceptance), `TCB-AUTH-01` (compiler never authoritative for its own claims; write attempt rejected), `TCB-SIZE-01` (TCB entry count, manifest size and change rate measured).
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface; the TCB manifest schema tests and the negative suites run from the repository root once the assurance package exists.

## Agent task benchmark

`not_applicable`.

Reason: D-06 fixes the composition of the trusted computing base per assurance profile and the manifest and assumption-record obligations; these are internal assurance and evidence artifacts with no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix §3.2. The effect on agent-authored code is indirect, through the TCB manifest and the promotion evidence. The evidence used instead is the E11 differential and translation-validation evidence, the E12 policy-matrix evidence, the E19 dispatch, reachability and migration cost measurements, the E20 host feasibility and reproducibility evidence, the E25 checker prototype, and the negative TCB manifest and assumption fixtures above.

## Implementation cost

- Parser: none directly; no source syntax changes.
- Compiler: the compiler release records its critical passes and preservation coverage (D-05) and emits the uncovered-pass list for the TCB manifest; no compiler component writes TCB entries or evidence.
- Verifier: the independent verifier, the canonical TIR decoder and the proof-checker kernel (where used) stay the TCB members; the verifier ruleset and version are recorded in the manifest.
- Assurance tooling: one TCB manifest schema per profile with identity, version, content hash, role and justification; an assumption-record schema under §12; the manifest hash bound into the assurance package; the policy engine and decision-record emitter listed; a negative suite for the write-attempt and unaccepted-entry cases.
- Runtime: module loader, generation-ID allocator, reachability registry, migration-contract validator and supervisor are listed in every profile's manifest; the reachability-table and manifest-size cost is measured by E19 and E20.
- Estimated cost is measured by the per-profile manifest review, the number and justification of TCB entries, the reachability-table size and the measured TCB change rate across releases.

## Correctness and safety analysis

Static analysis of the TCB boundary plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the composition of the trusted computing base per assurance profile, the manifest fields, the treatment of host, toolchain, OS, hardware and crypto as assumption records, and the rule that the compiler is never authoritative for its own claims. Language semantics remain owned by [THEMIS-LANG-LDS-001](../../spec/language/themis-language-design-spec.md) and the obligation split by [DR-ASR-D03](DR-ASR-D03.md).
- Observation: each profile publishes a manifest with the base members and the runtime-evolution components; an unvalidated pass or pinned LLVM entry in staging or production is rejected unless validated or explicitly accepted; a compiler write attempt to its own TCB entry is rejected; an assumption without owner, scope, review trigger or acceptance blocks promotion; the manifest hash in the assurance package changes when an entry changes.
- Static analysis: every TCB member is either enumerated in the manifest with a justification or declared as an assumption record with its owner and review trigger, so a claim can name exactly what it trusts; minimality and explicit enumeration bound the trusted set, and a per-profile manifest prevents a higher profile from inheriting trust it did not accept.
- Assumptions: the canonical TIR decoder, verifier and policy engine are independently testable components; the evaluator, validator and solver semantics are trusted only where used and are listed in the manifest; OS, firmware, drivers, hardware and crypto are assumption records with provenance unless a profile supplies evidence; the proof logic and checker kernel remain OPEN (D-17); the runtime-evolution components are those fixed by [DR-ARCH-D13](DR-ARCH-D13.md).
- Failure modes controlled: a TCB entry is added with no justification; a TCB entry is silently inherited by staging or production; a decoder, loader or registry bug is left outside the manifest; the compiler certifies its own claim or writes its own TCB entry; an unaccepted assumption is read as an accepted one; the manifest hash is not bound into the assurance package; an external component is implied to be verified without evidence.
- Evidence kinds: static analysis and test observation; assumption records are not evidence; the TCB manifest is a declared dependency record, and no claim may imply that a TCB member or assumption is verified without evidence.

## Evidence link

- [The seL4 Microkernel: An Introduction](https://sel4.systems/About/seL4-whitepaper.pdf) — small trusted kernel, explicit assumptions and proof-scope boundaries.
- [Formal verification of a realistic compiler (CompCert, CACM 2009)](https://xavierleroy.org/publi/compcert-CACM.pdf) and [CakeML](https://cakeml.org/) — the cost and scope of a verified compiler and the proof-base scale in the TCB.
- [Alive2: Bounded Translation Validation for LLVM (PLDI 2021)](https://users.cs.utah.edu/~regehr/alive2-pldi21.pdf) — bounded validation as evidence distinct from proof and its validator and IR semantics in the TCB.
- [SLSA Specification v1.2 — Build track basics](https://slsa.dev/spec/v1.2/build-track-basics) and [The Update Framework specification](https://theupdateframework.github.io/specification/latest/) — provenance grading and role-separated trust thresholds.
- [JVM TI specification](https://docs.oracle.com/en/java/javase/21/docs/specs/jvmti.html) and [JEP 159](https://openjdk.org/jeps/159) — change classification and per-kind redefinition limits for the migration-contract validator.
- [Erlang/OTP code loading](https://www.erlang.org/doc/system/code_loading.html) and [supervisor behaviour](https://www.erlang.org/doc/system/sup_princ.html) — two-generation module loader, reachability and supervisor model in the TCB.
- Decision records [DR-ARCH-D05](DR-ARCH-D05.md) (preservation mechanism and TCB fallback), [DR-ARCH-D13](DR-ARCH-D13.md) (runtime-evolution components), [DR-ARCH-D02](DR-ARCH-D02.md) (bytecode decoder and validator in the TCB) and [DR-ASR-D03](DR-ASR-D03.md) (independent verifier), the [open decisions plan](../plan/open-decisions.md) §3 and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-06. The decision unblocks the Stage E exit criterion on TCB and assumption reporting, the TCB-manifest requirement of [THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md), conformance criterion 8 of [THEMIS-ASSURANCE-SPEC-001 §20](../../spec/assurance/themis-assurance-spec.md) and acceptance criterion AC-07 (native and VM execution preserve the same semantics). The TCB manifest suites and the E19/E20 measurements remain to be run before those suites are conformant.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.

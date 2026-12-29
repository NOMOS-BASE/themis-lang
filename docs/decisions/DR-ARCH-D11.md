# DR-ARCH-D11 — Compiler host language, bootstrap, toolchain pin and ARM64 ABI

```text
Record ID: DR-ARCH-D11
Decision ID: D-11
Owning specification: THEMIS-ARCH-LANG-001 §6.1, §18; THEMIS-LANG-LDS-001 §19.2
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the host-language feasibility trial fails on the pinned toolchain, if the two-builder rebuild of the pinned toolchain and seed is not bit-for-bit equal, or if the project owner adopts the reading that self-evolve requires a self-hosted compiler in V1.
```

## Decision

Status change: OPEN -> DECIDED.

- The V1 compiler is written in a memory-safe host language, **Rust**, and is
  **non-self-hosted** in V1.
- The seed compiler, the minimum seed compiler version accepted for a release and the
  LLVM pin as an exact `major.minor.patch` release are recorded in the build provenance of
  every artifact; when MLIR is adopted the pin covers the same LLVM/MLIR monorepo
  revision. A pin update is a reviewed change with a rebuild-and-compare test; a floating
  latest toolchain is not permitted.
- Self-hosting is a staged step after V1, opened by a written gate: stage0 seed to
  stage1, stage2 and stage3 same-result comparison, with diverse double-compiling as a
  periodic audit rather than a build path.
- The V1 compiler is a reloadable unit from the first implementation slice: stable module
  ID, generation ID, versioned export table, dispatch indirection and a reachability
  registry (shared contract with [DR-ARCH-D13](DR-ARCH-D13.md)).
- The Apple ARM64 ABI profile (AAPCS64 with the Apple platform divergences) is a
  normative companion artifact with an assembly-level conformance suite that also gates
  any later backend.
- Source maps are emitted as DWARF 5 debug information and an ECMA-426 source map from
  one TIR source-span table, with no second span source.

The owning specification §6.1 and §18, the Index §3 row D-11 and the open decisions plan
row D-11 are updated in the same change record.

## Alternatives

- **A1 — A self-hosted compiler in V1 (staged bootstrap from a downloaded stage0).**
  Trade-off: the compiler is its own first user and the trust chain is shorter in the
  long run, but the seed and the ABI surface widen before the TIR schema is frozen, and
  stage1 inherits the ABI of the precompiled stage0. Rejected because the V1 goal is a
  working compiler that can replace its own modules by hot-swap, not a fixed-point
  bootstrap; self-hosting stays a gated post-V1 step.
- **A2 — Proof-assistant bootstrap in the CompCert or CakeML style.** Trade-off: the
  strongest correctness story, but the compiler and its semantics bind to one proof
  ecosystem and the effort is multi-year. Rejected for V1; this matches the ruling to
  keep the TCB declared rather than proved.
- **A3 — A bootstrap-version ladder from a C seed (the Go style).** Trade-off: a small
  documented seed rule, but it still needs a seed compiler and a C toolchain, so it buys
  no trust advantage over a recorded seed in a memory-safe host. Rejected.
- **A4 — Full-source bootstrap from a tiny seed (the bootstrappable or Nix model).**
  Trade-off: the strongest supply-chain story, but the highest effort and toolchain
  surface for a first compiler. Rejected for V1.
- **A5 — A floating latest LLVM, or pinning only the minor version.** Trade-off: less
  rebuild work, but the Optimization IR semantics move between releases and a recorded
  artifact hash cannot be reproduced. Rejected.
- **A6 — Assume plain AAPCS64 and record ABI notes in a build document only.** Trade-off:
  no companion artifact to maintain, but the Apple platform diverges on reserved
  registers, frame records, the red zone, stack padding, odd-register arguments, caller
  side extension and variadic rules; an unverified assumption would break FFI and
  variadic calls silently. Rejected.
- **A7 — A separate debug-info pass and a source map derived from generated output.**
  Trade-off: simpler backend, but two span sources drift and provenance cannot be traced
  from artifact to source through one table. Rejected.

## Test corpus

- Fixtures: a host-language feasibility trial on the pinned toolchain; a hello-circle
  compile slice; two-builder bit-for-bit rebuild of the pinned toolchain and seed compiler;
  an ABI conformance list covering variadic calls and FFI edge cases; a span-coverage
  corpus including inlined and generated code.
- Conformance test IDs: `CMP-ABI-01` (assembly-level ABI conformance for the Apple ARM64
  profile), `CMP-PROV-01` (build provenance records seed identity, minimum seed version
  and the exact LLVM pin), `CMP-MAP-01` (DWARF 5 and ECMA-426 projection from one TIR span
  table), `LOAD-01` (compiler module exposes stable module ID, generation ID and
  versioned export table).
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of this
  decision; the compile, rebuild and ABI suites run from the repository root once the
  compiler exists.

## Agent task benchmark

`not_applicable`.

Reason: D-11 is an implementation-side decision about the host language, bootstrap,
toolchain pin, ABI artifact and source-map emission; it adds no source syntax, compiler
diagnostic or artifact surface that an agent authors or repairs, so no source-facing agent
task benchmark exists. The evidence used instead is the host-feasibility trial, the
two-builder rebuild and the ABI conformance list recorded in Test corpus.

## Implementation cost

- Parser: none directly; the parser is written in the chosen host and inherits the pin.
- Compiler: one-time cost of building the V1 compiler in Rust against the pinned LLVM;
  the module boundary required by D-13 adds a versioned export table and dispatch
  indirection to the compiler build.
- Verifier: no change to the verifier; the compiler-to-verifier separation is preserved.
- Documentation: one new companion artifact (Apple ARM64 ABI profile plus conformance
  suite), one provenance field set for the seed and toolchain, and one span table feeding
  both source-map projections.

## Correctness and safety analysis

Static analysis plus a recorded feasibility observation, stated with scope and
assumptions.

- Scope: host language, bootstrap staging, toolchain pin, ABI profile and source-map
  projection. This decision does not define TIR fields, the canonical serialization, the
  VM bytecode format or the preservation mechanism for critical passes.
- Observation: a memory-safe host removes whole classes of compiler bugs by
  construction; a bit-for-bit reproducible rebuild with a recorded seed and pin makes the
  trust chain auditable; a single span table removes the divergence between debug
  information and source maps; an assembly-level ABI suite turns platform divergences
  into checked cases.
- Assumptions: the pinned toolchain and seed are available on macOS Apple Silicon ARM64;
  the rebuild is deterministic on a clean machine; the TIR schema freeze is a
  precondition for the later self-hosting gate.
- Failure mode controlled: an unrecorded or floating toolchain whose artifacts cannot be
  reproduced, and an ABI assumption that is never exercised at assembly level.

## Evidence link

- [The Rust Programming Language](https://doc.rust-lang.org/book/) and the
  [rustc development guide: what bootstrapping does](https://rustc-dev-guide.rust-lang.org/building/bootstrapping/what-bootstrapping-does.html)
  — stage0 to stage3 bootstrap shape and the seed ABI leak.
- [Go: Installing Go from source](https://go.dev/doc/install/source) — bootstrap-version
  ladder policy.
- [Reproducible Builds: definitions](https://reproducible-builds.org/docs/definition/) —
  bit-for-bit rebuild condition.
- [SLSA v1.2 build provenance](https://slsa.dev/spec/v1.2/build-provenance) — provenance
  fields for builder, recipe and toolchain identity.
- [Reflections on Trusting Trust, K. Thompson](https://cs.cmu.edu/~rdriley/487/papers/Thompson_1984_ReflectionsonTrustingTrust.pdf)
  and [Diverse Double-Compiling, D. Wheeler, arXiv:1004.5534](https://arxiv.org/abs/1004.5534)
  — trusting-trust and the periodic audit.
- [LLVM release timeline](https://llvm.org/docs/HowToReleaseLLVM.html) and
  [LLVM developer policy](https://llvm.org/docs/DeveloperPolicy.html) — release cadence
  and bounded IR compatibility behind the exact pin.
- [Writing ARM64 code for Apple platforms](https://developer.apple.com/documentation/xcode/writing-arm64-code-for-apple-platforms)
  and [AAPCS64](https://github.com/ARM-software/abi-aa/blob/main/aapcs64/aapcs64.rst) —
  the ABI profile divergences.
- [DWARF 5](https://dwarfstd.org/doc/DWARF5.pdf) and
  [ECMA-426 source maps](https://tc39.es/ecma426/) — the two derived projections from one
  span table.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is
blocked by D-11. The decision unblocks the Stage A work packages that share one host and
one pinned toolchain (WP-03, WP-04, WP-05) and the Stage C compiler work package (WP-11).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

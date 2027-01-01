# DR-IDX-D34 — Post-V1 expansion scope: bounded language extensions, editor navigation, distributed runtime, remote package registry and self-hosted bootstrap

```text
Record ID: DR-IDX-D34
Decision ID: D-34
Owning specification: THEMIS-INDEX-001 §3; THEMIS-LANG-LDS-001 §19.2; THEMIS-ARCH-LANG-001 §18
Status: DECIDED
Gate: GATE-16
Date: 2027-01-01
Approver: maintainer
Revisit condition: Reopen if an owner directive changes the post-V1 scope, if a bounded extension is promoted into the V1 supported subset, if a new platform, TLS/non-loopback registry or distributed execution tier is added, or if a correctness defect shows that a bounded slice can approve an unsafe or ill-typed program.
```

## Decision

Status change: OPEN -> DECIDED for **D-34**.

The project opens a post-V1 expansion track in release set 0.3.0 while keeping the V1
subset, all V1 decisions, the V1 preservation contract and the V1 promotion scope
unchanged. The track is scoped to nine additive, bounded capabilities. The GATE-16
record states the measured evidence and the retained limitations of each capability at
the release revision; a capability that is not measured there is not claimed.

1. **Information-flow control (IFC)** with `secret T` types, `declassify expr` and a
   conservative explicit/implicit flow checker. Confidential types erase to their base
   type at TIR lowering; `themis-check` rejects a flow from a secret source or a secret
   branch condition to a public destination unless it crosses an explicit `declassify`.
2. **Refinement and bounded dependent types** with `refine T where <expr>` (`it` is the
   refined value) and indexed array sizes (`array T n`). The checker runs a bounded
   interval/constant analysis and rejects an unproven obligation. General dependent type
   families (Pi types, arbitrary term indices and theorem proving) remain out of
   fragment and are not claimed.
3. **User-defined effect handlers** with `effect NAME do fn OP(...) -> T ... end`,
   `perform`, `handler EXPR with { return ..., OP(...) -> ... }` and `resume`. The
   execution tier is the post-V1 AST runtime (`themis-post-run`); TIR lowering of user
   effects is not claimed and remains outside the TIR schema.
4. **Trait specialization** with `impl special ...`. Coherence allows overlap only when
   one impl is strictly more specific than the other; selection prefers the most
   specific special impl; V1 non-special coherence is unchanged.
5. **Detached tasks** with `detached task NAME do ... end`. The post-V1 AST runtime
   executes detached tasks as real independent workers and joins at program exit.
   Structured-scope V1 tasks remain the only TIR/language-scope task form.
6. **LSP completion and navigation** (`textDocument/completion`, definition,
   references, documentSymbol, hover and workspace/symbol) with UTF-16 position mapping,
   a symbol index over compiler symbols, tolerant recovery for incomplete source and
   retained diagnostics parity.
7. **Remote package registry** as a loopback HTTP/1.1, content-addressed, token-gated
   registry (`themis-registry`) with publish, fetch, verify and yank, and deterministic
   `REG-ERR-*` failures. TLS, non-loopback networking and transitive remote resolution
   are not claimed.
8. **Distributed runtime** as loopback nodes with a remote dispatch protocol,
   caller-bound capability tokens, class/rights policy checks, deadlines, cancellation
   and two execution kinds: the deterministic expression evaluator and the
   process-isolated native executable bridge (`themis-dist`). It does not execute
   TIR/bytecode/stdlib modules and is not a cluster scheduler.
9. **Self-hosted compiler bootstrap** as a stage0 Rust-built seed plus a
   Themis-authored SB-0.1 subset compiler front end (`selfhost/compiler.themis`) that
   compiles the declared SB-0.1 subset to canonical TIR, with stage1 and stage2
   emitting byte-identical TIR for the compiler source, stage2 and stage3 object
   files byte-identical, and equal stage0/stage1/stage2 exits on the 9-program
   corpus. The stage0-to-stage1 comparison is a declared structural projection, not
   byte equality, and the compiler self-build declares a 4,000,000-frame recursion
   budget. Only the SB-0.1 compiler front end is self-hosted; the backend, LLVM,
   linker, verifier, diagnostics and full V1 language are not, and the V1 compiler
   remains Rust and non-self-hosted.

The existing 0.2.x post-V1 items are verified by the post-V1 closure audit (TLS
provider, Bytes constructor/SHA-1/base64/codec encode, host read-back bytes,
thread/deadline task runtime, capability class query, `capability_derive` lowering and
the process-isolated native executable bridge). The 11 E14 mutation survivors are
closed by strengthened tests and the campaign is re-run on the final revision. RC11
full model checking and the ABI object-file `LOAD-01` contract remain accepted
verification-depth/out-of-fragment limits; application-code mutation remains out of
V1 scope; no other platform and no real-model benchmark baseline are required.

## Alternatives

- **A1 — Do not open a post-V1 track.** Trade-off: no new surface. Rejected: the owner
  objective explicitly asks for these capabilities and a documented bounded slice is
  better than a silent deferral.
- **A2 — Add the capabilities to the V1 supported subset without bounds.** Trade-off:
  a single surface, but it would invalidate V1 decisions O-10/O-13/O-14/D-11, require a
  new TIR schema for handlers/effects, and make full dependent type checking and
  self-hosting claims without a proof or a complete implementation. Rejected.
- **A3 — Bounded post-V1 track with declared fragments (chosen).** Trade-off: extra
  surface and new work packages; each capability has an explicit fragment, execution
  tier and limitation, V1 remains stable, and no V1 gate or promotion claim changes.
  Accepted.
- **A4 — Build a separate product/repository.** Trade-off: no coupling, but duplicates
  the compiler, diagnostics, tests and assurance model. Rejected.

## Test corpus

The bounded slices are exercised by tracked suites and evidence records:

- [tests/grammar](../../tests/grammar/RESULTS.md): five grammar suites at grammar v1.3
  (artifact 0.0.40), including the post-V1 syntax samples and negative rejects.
- [tests/ifc](../../tests/ifc/run_ifc_suite.py), `tests/refinement`,
  `tests/specialization`: static-semantics fixtures for IFC, refinement/dependent
  indexing and specialization coherence and selection.
- [tests/effect-handlers](../../tests/effect-handlers/RESULTS.md) and
  [tests/detached-tasks](../../tests/detached-tasks/RESULTS.md): `themis-post-run`
  execution fixtures for handlers, `perform`, `resume` and detached tasks.
- [tests/lsp](../../tests/lsp/RESULTS.md): LSP conformance cases, including completion
  and navigation (C25 to C35), with the crate tests under `compiler/crates/lsp`.
- [tests/registry](../../tests/registry/RESULTS.md) and
  [tests/distributed](../../tests/distributed/RESULTS.md): loopback registry and
  distributed-runtime black-box suites plus their crate tests.
- [`tests/selfhost`](../../tests/selfhost/RESULTS.md): 105 of 105 bootstrap checks for
  the declared SB-0.1 subset, with the stage1/stage2 TIR fixed point and stage2/stage3
  object identity recorded.
- [tests/post-v1](../../tests/post-v1/RESULTS.md): post-V1 closure evidence audit.
- [tests/verify](../../tests/verify/RESULTS.md), [tests/translator](../../tests/translator/RESULTS.md),
  [tests/assurance](../../tests/assurance/RESULTS.md), the E14 mutation campaign and the
  existing suites remain green; the GATE-16 record carries the measured counts at the
  release revision.

## Agent task benchmark

`not_applicable`: no new source-facing agent benchmark arm or threshold is introduced;
the V1 benchmark corpus, schema 2.0 model-runner protocol, deterministic stub baseline
and thresholds are unchanged. No real-model baseline is measured.

## Implementation cost

The cost is bounded to the new crates, post-V1 type/runtime passes and their suites.
The GATE-16 record in [docs/plan/build-plan.md](../../docs/plan/build-plan.md) carries
the measured crate, test, run and file counts at the release revision; this record does
not substitute an estimate for the measured values.

## Correctness and safety analysis

Test observations and static analyses, not proofs. The IFC and refinement checkers are
conservative and fail closed when a proof is outside the bounded arithmetic fragment;
the post-V1 runtime executes a declared pure/structured subset and reports unsupported
constructs; the registry and distributed runtime are loopback-only, std-only, forbid
unsafe code, bound bodies/headers/timeouts and enforce declared tokens/policies; the
native bridge is process-isolated and never loads code in-process; the self-host
bootstrap emits TIR validated by `tir-check` and built by `themis-build --tir`, and its
agreement is checked on the declared corpus. No V1 assurance status, proof claim or
authority matrix is upgraded. RC11 full model checking and ABI `LOAD-01` remain
out-of-fragment/depth limits. No claim is made for other platforms, TLS/non-loopback
networking, full dependent types, full effect checking in TIR, arbitrary self-hosting or
production readiness.

## Evidence link

- [THEMIS-INDEX-001 §3](../../spec/documentation-index.md) and this record in the
  [decision registry](README.md).
- [THEMIS-POST-LANG-001](../../spec/language/themis-post-v1-extensions.md) and
  [`docs/design/post-v1-language-syntax.md`](../../docs/design/post-v1-language-syntax.md).
- [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) and
  [`docs/design/selfhost-bootstrap.md`](../../docs/design/selfhost-bootstrap.md).
- [THEMIS-LSP-001](../../spec/lsp/themis-lsp.md) and `docs/design/lsp-symbols.md`.
- [THEMIS-REG-001](../../spec/registry/themis-registry.md) and
  `docs/design/registry-remote-registry.md`.
- [THEMIS-DIST-001](../../spec/distributed/themis-distributed-runtime.md) and
  `docs/design/distributed-runtime.md`.
- [`docs/design/post-v1-language-syntax.md`](../../docs/design/post-v1-language-syntax.md),
  [`docs/design/post-v1-static-semantics.md`](../../docs/design/post-v1-static-semantics.md),
  [`docs/design/post-v1-runtime-semantics.md`](../../docs/design/post-v1-runtime-semantics.md)
  and [`docs/design/post-v1-closure.md`](../../docs/design/post-v1-closure.md).
- The GATE-16 record in [docs/plan/build-plan.md](../../docs/plan/build-plan.md).

## Blocked acceptance criteria

None. The V1 acceptance criteria of THEMIS-LANG-LDS-001 §20 and
THEMIS-ARCH-LANG-001 §20 are unchanged; this record is additive and blocks no V1
criterion.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

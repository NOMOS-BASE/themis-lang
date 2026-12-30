# DR-ARCH-D29 — Two-tier execution at the change-frequency boundary: AOT native for L0–L3, validated bytecode on the verified VM interpreter (tier 0) for the dynamic tier L4

```text
Record ID: DR-ARCH-D29
Decision ID: D-29
Owning specification: THEMIS-ARCH-LANG-001 §8.1, §8.2, §8.3, §18, §19
Status: DECIDED
Gate: GATE-A
Date: 2026-12-30
Approver: maintainer
Revisit condition: Reopen if a measured change-frequency record over two consecutive release windows places an L4 module below one change per window while an L2–L3 module changes in both windows, or if the interpreter at tier 0 fails VM-DIFF-01 against the reference evaluator on the shared corpus or exceeds the VM-FUZZ-01 bounded decoder fuzz budget, or if a measured live-frame hot-swap of an L4 bytecode module requires deoptimization or an in-place swap, or if the reachability registry of D-13 cannot name every handle class that can reach an L4 generation.
```

## Decision

Status change: OPEN -> DECIDED.

The execution model of Themis Lang is two-tier, and the boundary between AOT native
execution and bytecode execution is the change-frequency boundary.

- **Tiering L0–L4 by change frequency.**
  - L0–L1 (boot and core, runtime services) are AOT native (LLVM) and immutable; a change
    is delivered by blue-green replacement.
  - L2–L3 (standard library, framework) are versioned AOT native modules; they change
    rarely and are replaced by blue-green deployment or a version switch.
  - L4 (business logic) is bytecode; it changes frequently and is loaded and replaced by
    hot-load and hot-swap under the two generations of record
    [DR-ARCH-D13](DR-ARCH-D13.md).
- **Bytecode is the carrier of the dynamic tier.** Hot-load, hot-reload and hot-swap for
  L4 are carried by bytecode; every bytecode module is validated at load time by the
  load-time validator of record [DR-ARCH-D02](DR-ARCH-D02.md) before any instruction
  executes.
- **Interpreter is tier 0.** The interpreter of the verified VM (§8.2) is the execution
  mode of the dynamic tier in V1. The VM interpreter is the tier-0 engine; a JIT may be
  added as a later tier after verification and is not part of V1: JIT compilation still
  "MAY be added after verification" ([THEMIS-ARCH-LANG-001 §8.3](../../spec/architecture/themis-architecture-spec.md)).
- **Hot-swap contract is unchanged.** Hot-swap still uses the two generations `current`
  and `old` and the reachability registry of record [DR-ARCH-D13](DR-ARCH-D13.md). There
  is no deoptimization, no in-place swap, and no ownership or reference-count promotion
  at runtime.
- **No earlier decision is reopened.** D-02 (bytecode format), D-13 (runtime-evolution
  levels and swap contract) and D-11 (compiler host and toolchain) keep their status and
  value, and the memory model does not change: ownership, borrowing, regions and explicit
  allocators, with no tracing GC.

The owning specification §8.1, §8.2, §8.3, §18 and §19, the Index §3 row D-29, the build
plan V1 target and WP-12 deliverables, the feature roadmap row and the registry table in
[docs/decisions/README.md](README.md) are updated in the same change record.

## Alternatives

- **A1 — Keep native-primary, with the verified VM only for dynamic or isolated
  execution (status quo).** Trade-off: the V1 profile needs no tier table and the native
  path is the only primary path, but a frequently changing L4 module has no stated
  delivery carrier, hot-load and hot-swap have no code format named for them, and the VM
  stays an auxiliary path whose performance tier is unspecified. Rejected; the tier
  boundary is made explicit and bytecode becomes the carrier of the dynamic tier.
- **A2 — TV-first in full: the interpreter for every tier, with an early JIT.** Trade-off:
  one execution engine and one code path for every module, but L0–L3 lose the AOT
  performance of the native backend, the whole V1 surface depends on interpreter speed,
  and the JIT would ship before verification, against §8.3 "MAY be added after
  verification". Rejected; AOT remains primary for L0–L3 and performance-critical code
  and no JIT is in V1.
- **A3 — Hybrid at the change-frequency boundary (chosen): AOT native for L0–L3 and
  performance-critical code, validated bytecode on the verified VM interpreter (tier 0)
  for the dynamic tier L4.** Trade-off: two execution modes to keep semantically equal and
  a tier classification to check, but the common path keeps native performance, L4 gains
  a validated load-time-checked carrier for hot-load and hot-swap, the interpreter is the
  single dynamic-tier engine in V1, and the two modes are already measured against each
  other by the differential corpus. Accepted; the two modes must preserve the same
  language semantics and a disagreement is a release-blocking failure (§8.2, §20).

## Test corpus

- Tier fixtures: one module at each of L0–L1, L2–L3 and L4 with the execution mode and
  replacement mechanism of the tier; a check that an L0–L1 or L2–L3 module is delivered
  AOT native and an L4 module is delivered as bytecode.
- Dynamic-tier fixtures: an L4 bytecode module loaded, reloaded and hot-swapped under the
  two generations `current` and `old` with a live stack frame that completes on the old
  generation and new calls entering the new generation; a third load while the old
  generation is reachable fails closed (reusing the D-13 corpus).
- Cross-tier differential fixture: the same corpus program compiled AOT native and
  executed as bytecode on the verified VM interpreter yields equal results; a disagreement
  is a release-blocking failure.
- Negative bytecode fixtures: a malformed container, an ill-typed module and a module
  whose generation identity is bad are rejected at load before any instruction executes.
- Hot-swap negative fixture: a body-only change is accepted; a layout, export or signature
  change is rejected by the verifier with a stable error code; no deopt path and no
  in-place swap path exists to exercise.
- Conformance test IDs: `VM-DEC-01` (decode a valid container), `VM-DEC-02` (reject a
  malformed container with a stable code), `VM-VAL-01` (typed structural validation),
  `VM-VAL-02` (structured control-flow rejection), `VM-SEC-01` (versioned sections,
  unknown required section rejected), `VM-DBG-01` (debug chunk strip equivalence),
  `VM-GEN-01` (generation identity and third-generation fail-closed), `VM-OBJ-01`
  (ownership and capability facts encoding and coverage markers), `VM-FUZZ-01` (bounded
  decoder fuzz budget), `VM-DIFF-01` (VM versus reference evaluator cross-check).
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of this
  decision; the runtime and VM suites run from the repository root once the VM exists.

## Agent task benchmark

`not_applicable`.

Reason: D-29 fixes the execution tiering of the V1 profile and the execution mode of the
dynamic tier; it adds no source syntax, diagnostic or repair surface of its own. No
source-facing agent task benchmark exists, so the evidence used instead is the tier
fixtures, the cross-tier differential corpus and the load, generation and differential
conformance suites of Test corpus, together with the D-13 runtime-evolution fixtures.

## Implementation cost

- Parser: none; D-29 adds no source syntax.
- Compiler: the AOT path to LLVM and ARM64 for L0–L3 and performance-critical code, and a
  bytecode emitter from the same canonical TIR for L4; no second semantic source is
  introduced.
- Verifier: no new obligation; the load-time validator of D-02 is reused unchanged on
  every bytecode module.
- Runtime: a tier classification at load and two execution modes; the interpreter of the
  verified VM as tier 0 for the dynamic tier; hot-load, hot-reload and hot-swap of L4
  bytecode through the two generations and the reachability registry of D-13; no JIT
  engine, no deoptimization map and no runtime ownership or reference-count promotion.
- Estimated cost is measured on the shared corpus by the VM differential run and the
  D-13 dispatch-indirection and hot-swap fixtures.

## Correctness and safety analysis

Test observation plus a static analysis of the tier boundary, stated with scope and
assumptions. This is not a proof.

- Scope: the partition of execution modes at the L0–L4 change-frequency boundary, the
  role of bytecode as the carrier of the dynamic tier L4, the interpreter as tier 0, and
  the hot-swap contract inherited unchanged from D-13. Language semantics remain owned by
  [THEMIS-LANG-LDS-001](../../spec/language/themis-language-design-spec.md).
- Observation: load-time validation rejects an invalid bytecode module before execution;
  new calls enter the new generation while a live frame completes on the old one; a third
  load while an old generation is reachable fails closed; a corpus program yields equal
  results on the AOT native path and on the VM interpreter or the disagreement blocks the
  release.
- Static analysis: the tier boundary follows code lifetime rather than a runtime
  threshold, so the choice of mode is fixed at load and no runtime decision depends on a
  profiler; keeping L0–L3 AOT native and L4 bytecode validated at load preserves the
  static-first verification stance; removing deoptimization and in-place swap means the
  generation replacement of D-13 is the only replacement mechanism, and no ownership or
  reference-count state has to be promoted at runtime.
- Assumptions: the bytecode format is the one fixed by D-02 (validated at load, typed
  stack-based, generation identity); the two-generation contract and reachability
  registry are the ones fixed by D-13; the native path and the interpreter preserve the
  same semantics and are cross-checked on the shared corpus; the AOT backend is the
  LLVM path fixed by D-11.
- Failure modes controlled: a frequently changing L4 module has no delivery carrier; an
  unvalidated bytecode module executes; a structural change is swapped in place; a
  runtime threshold or profiler decides an execution mode; native and interpreter paths
  diverge without being detected; a JIT path bypasses load-time validation.
- Evidence kinds: test observation and static analysis.

## Evidence link

- [WebAssembly 3.0 Core Specification — Validation](https://webassembly.github.io/spec/core/valid/index.html) — typed stack validation and the load-time validation model of the bytecode executed by the interpreter.
- [Java Virtual Machine Specification, Java SE 21 §4](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html) and [JVM TI specification](https://docs.oracle.com/en/java/javase/21/docs/specs/jvmti.html) — class-file verification on load and the limits of redefinition, the precedent for keeping deoptimization and in-place swap out of V1.
- [Erlang/OTP code loading](https://www.erlang.org/doc/system/code_loading.html) — the two-generation current/old model reused by the dynamic tier through D-13.
- [Blue-green deployment, M. Fowler](https://martinfowler.com/bliki/BlueGreenDeployment.html) — the replacement mechanism of the AOT tiers L0–L3.
- Decision records [DR-ARCH-D02](DR-ARCH-D02.md) (validated bytecode format), [DR-ARCH-D13](DR-ARCH-D13.md) (runtime-evolution levels and swap contract) and [DR-ARCH-D11](DR-ARCH-D11.md) (compiler host and pinned LLVM toolchain); the [open decisions plan](../plan/open-decisions.md) §3 and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is
blocked by D-29. The decision unblocks the dynamic-tier execution path of WP-12 and lets
the bytecode container, load-time validator and interpreter proceed before or in parallel
with the native compiler WP-11 without changing the Stage C gate; the differential
execution of the shared corpus on native and VM paths remains the verification method of
§20.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

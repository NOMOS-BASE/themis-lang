# DR-ARCH-D30 — Generation-scoped arena lifetime: the reachability registry is the only release gate, runtime ownership and reference-count promotion is prohibited

```text
Record ID: DR-ARCH-D30
Decision ID: D-30
Owning specification: THEMIS-ARCH-LANG-001 §9, §11.3
Status: DECIDED
Gate: GATE-A
Date: 2026-12-30
Approver: maintainer
Revisit condition: Reopen if the reachability registry of record DR-ARCH-D13 cannot name every handle class that can reach a module generation, if a measured hot-swap of a module generation requires an existing value to cross the generation boundary without a migration contract, if a measured V1 workload needs shared ownership that cannot be expressed without reference counting, or if the independent verifier cannot re-derive the lifetime and region obligations of THEMIS-LANG-LDS-001 §6.4 for a generation arena from canonical TIR under record DR-ASR-D03.
```

## Decision

Status change: OPEN -> DECIDED.

The lifetime of an allocation region is bound to the module generation that owns it, and the
release of a generation arena goes through one gate only.

- **Lifetime is bound to the generation.** A region or arena of a module generation has the
  lifetime of that generation. Module-scoped storage of a generation lives in the arena of
  that generation. Lexical `region` and `arena` blocks keep the rules of
  [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md): an explicit
  block introduces a named region handle, the handle is local to the block, the region ends
  at block exit, and region escape is rejected statically.
- **The reachability registry is the only release gate.** A generation arena is freed only
  when the reachability registry of record [DR-ARCH-D13](DR-ARCH-D13.md) confirms that no
  stack frame, callback, thread, task, function reference or external handle can reach the
  generation. Static escape analysis alone MUST NOT be used to free a generation arena.
- **No lifetime or ownership promotion at runtime.** A swap that would require changing the
  lifetime of an existing value, that is a value escaping across a generation boundary, is
  rejected fail-closed. This is the same stance by which D-13 rejected in-place
  hot-replacement of structural changes. Promoting ownership or lifetime at runtime is
  prohibited.
- **No reference counting or shared ownership in V1.** Reference counting and shared
  ownership are not part of V1 and there is no implicit resource acquisition. If they are
  needed later, they are a language abstraction carrying a verifier obligation under record
  [DR-ASR-D03](DR-ASR-D03.md), not a behaviour that exists only at runtime.

No earlier decision is reopened. D-02 (bytecode format), D-13 (runtime-evolution levels,
swap contract and reachability registry), D-11 (compiler host and toolchain) and D-04
(V1 memory model, atomic ordering set and verified concurrency subset) keep their status
and value; the memory model stays ownership, borrowing, regions and explicit allocators
with no tracing GC.

The owning specification §9 and §11.3, the Index §3 row D-30, the registry table in
[docs/decisions/README.md](README.md) and the release-set documents are updated in the
same change record.

## Alternatives

- **A1 — Keep the status quo: no stated rule tying an allocation region to its module
  generation and no stated release gate for a generation arena.** Trade-off: no new rule
  to check, but the memory lifetime of a reloadable module is left to each importer, a
  generation arena could be freed while a callback or task can still reach it, and the
  lifetime obligations of [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md)
  stop at the lexical block without saying what happens when the owning module is replaced.
  Rejected; the generation-lifetime rule and the single release gate are made explicit.
- **A2 — Promote ownership or lifetime at runtime, for example by moving a value into a
  reference-counted heap object when it crosses a generation boundary.** Trade-off: a value
  can outlive its generation without a migration contract, but it introduces runtime
  ownership state and shared ownership that no verifier obligation covers, contradicts the
  static-first stance and the D-13 rejection of in-place structural replacement, and leaves
  a value whose lifetime is decided by a runtime race. Rejected; such a swap is rejected
  fail-closed and runtime promotion is prohibited.
- **A3 — Free the generation arena by static escape analysis alone.** Trade-off: no runtime
  registry query and the release point is fixed at compile time, but the reachability set
  includes dynamic handle classes that a static analysis cannot see (external handles,
  registered callbacks and tasks created through effects), so the arena could be freed
  under a live frame or handle. Rejected; the reachability registry is the only release
  gate and static escape analysis alone is insufficient.
- **A4 — Generation-scoped arena with the reachability registry as the only release gate,
  lexical region blocks unchanged and no runtime ownership or reference-count promotion
  (chosen).** Trade-off: the release of a generation arena waits on the registry and a swap
  that would move an existing value across the generation boundary is refused, but every
  lifetime stays statically attributable to a lexical block or a generation, the release
  decision reuses the D-13 registry and its handle classes, and no ownership state has to
  be promoted at runtime. Accepted; §9 and §11.3 state the rule and the single gate.

## Test corpus

- Generation-arena fixtures: an L4 bytecode module with module-scoped storage allocated in
  its generation arena; a hot-swap to a new generation leaves the old arena alive while a
  live stack frame completes on the old generation and frees it only after the registry
  reports no reachable handle (reusing the D-13 corpus).
- Reachability handle-class fixtures, one per class: a stack frame, a callback, a thread, a
  task, a function reference and an external handle each reaching an old generation keeps
  the arena allocated; removing the last handle releases it.
- Negative swap fixtures: a swap whose new generation captures a value allocated in the old
  generation arena is rejected fail-closed; no promotion path, no reference-count path and
  no implicit allocation path exists to exercise.
- Static escape analysis negative fixture: a value whose escape is not statically provable
  does not make the arena releasable; the release waits for the registry.
- Lexical region fixture: a `region` or `arena` block inside a generation still ends at block
  exit and a value escaping the block is rejected with a stable diagnostic under
  [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md).
- Conformance test IDs: `LOAD-04` (unload only when the reachability registry confirms no
  frame, callback, thread, task, function reference or external handle), `LOAD-02` (two
  generations current and old with a live frame completing on the old one), `LOAD-03`
  (third load while the old generation is reachable fails closed), `VER-LIFE-01`
  (lifetime/region re-derivation from canonical TIR), `VER-OWN-01` (ownership re-derivation)
  and `VER-CELL-01` (absent/partial/unsupported/unknown matrix, an incomplete lifetime
  analysis is never reported as absent).
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`
  for the documentation surface of this decision; the runtime and verifier suites run from
  the repository root once the runtime exists.

## Agent task benchmark

`not_applicable`.

Reason: D-30 fixes the lifetime and release rule of a module generation's arena; it adds no
source syntax, no diagnostic and no repair surface of its own. The lexical region and arena
syntax is owned by [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md),
so no source-facing agent task benchmark exists. The evidence used instead is the
generation-arena and reachability handle-class fixtures and the D-13 runtime-evolution
corpus of Test corpus.

## Implementation cost

- Parser: none; D-30 adds no source syntax and the lexical `region`/`arena` form is
  unchanged.
- Compiler: attributes module-scoped storage to the arena of the module generation and
  records the region handle, generation identity and lifetime facts in canonical TIR so the
  verifier can re-derive them; no new source rule.
- Verifier: re-derives the lifetime and region obligations of
  [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md) for
  generation arenas from canonical TIR under record [DR-ASR-D03](DR-ASR-D03.md); an
  incomplete analysis is reported `unknown` or `unsupported`, never absent; the escape
  rejection of a cross-generation value is reported with a stable error code.
- Runtime: one arena per module generation, a query to the reachability registry of D-13
  before release, fail-closed rejection of a swap that would promote the lifetime of an
  existing value, and no reference-count field, no shared-ownership object and no implicit
  allocation.
- Estimated cost is measured by the generation-arena fixtures and the D-13 dispatch,
  reachability and hot-swap fixtures.

## Correctness and safety analysis

Test observation plus a static analysis of the lifetime rule, stated with scope and
assumptions. This is not a proof.

- Scope: the lifetime of a module generation's arena, the reachability registry as the only
  release gate, the fail-closed rejection of a lifetime-changing swap and the absence of
  reference counting in V1. Language-level region and allocator semantics remain owned by
  [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md).
- Observation: a generation arena stays allocated while any stack frame, callback, thread,
  task, function reference or external handle can reach the generation and is released only
  after the registry confirms none remains; a swap that would move an existing value across
  the generation boundary is rejected fail-closed; a value escaping a lexical region block
  is rejected statically; no reference-count or runtime promotion path exists.
- Static analysis: binding an arena to its generation makes the lifetime of module-scoped
  storage follow the generation identity already carried by every module of D-02 and D-13,
  so the release point is decided by the registry rather than by a static estimate that
  cannot observe external handles and tasks; prohibiting runtime promotion keeps every
  lifetime statically attributable to a lexical block or a generation and removes the need
  for runtime ownership state.
- Assumptions: the reachability registry and its handle classes are the ones fixed by
  D-13; the lifetime and region obligations are re-derived from canonical TIR by the
  independent verifier under DR-ASR-D03; module-scoped storage of a generation is allocated
  in that generation's arena; the two-generation contract of D-13 is unchanged.
- Failure modes controlled: an arena freed while a callback, task or external handle still
  reaches it; a value promoted in ownership or lifetime at runtime; an implicit resource
  acquisition through reference counting; a static escape analysis used as the sole release
  reason; a lifetime that becomes unverifiable after a swap.
- Evidence kinds: test observation and static analysis.

## Evidence link

- [Erlang/OTP code loading](https://www.erlang.org/doc/system/code_loading.html) — the two-generation current/old model and the precedent for keeping old code reachable until no process can execute it.
- [The Java Language Specification, Java SE 21 §12.7 Unloading of Classes and Interfaces](https://docs.oracle.com/javase/specs/jls/se21/html/jls-12.html#jls-12.7) — class unloading as the precedent for a reachability gate instead of an in-place lifetime change.
- [C++ Core Guidelines — R.11 Avoid calling new and delete explicitly](https://isocpp.github.io/CppCoreGuidelines/CppCoreGuidelines#r11-avoid-calling-new-and-delete-explicitly) — explicit ownership and scope-bound lifetimes over hidden reference counting or implicit allocation.
- Decision records [DR-ARCH-D13](DR-ARCH-D13.md) (runtime-evolution levels, swap contract and reachability registry), [DR-ARCH-D02](DR-ARCH-D02.md) (generation identity in bytecode) and [DR-ASR-D03](DR-ASR-D03.md) (verifier re-derivation of the lifetime/region obligation); [THEMIS-LANG-LDS-001 §6.4](../../spec/language/themis-language-design-spec.md) (regions and allocators); the [open decisions plan](../plan/open-decisions.md) §3 and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is
blocked by D-30. The decision fixes the lifetime rule of a module generation's arena and its
single release gate, so the reclamation fixture `LOAD-04` of the D-13 corpus and the
lifetime/region re-derivation `VER-LIFE-01` of DR-ASR-D03 can be exercised with a stated
rule; no later work package is blocked.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

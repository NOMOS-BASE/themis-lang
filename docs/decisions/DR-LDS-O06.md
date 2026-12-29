# DR-LDS-O06 — Region and allocator syntax: lexical region/arena blocks, static region-escape rejection, explicit allocator values

```text
Record ID: DR-LDS-O06
Decision ID: O-06
Owning specification: THEMIS-LANG-LDS-001 §6.4, §19.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if experiment E5 shows that an independent verifier cannot re-derive the region-escape obligation from TIR, if a standard-library or runtime surface cannot be served by a bulk-free arena over an explicit region block without unsafe per-object free, if the allocator-threading cost in agent-authored code exceeds the O-15 repair budget, if a later proposal adds an implicit default or hidden global allocator, or if the lifetime baseline of DR-LDS-O05 changes.
```

## Decision

Status change: OPEN -> DECIDED.

- **Explicit lexical `region` and `arena` blocks.** Allocation is scoped by a
  lexical block construct that introduces a named region handle. The block
  opens the region, the handle identifies it inside the block, and the region
  ends at block exit. An `arena` block is the same lexical region block with a
  bulk-free arena allocation strategy over it; it is not a different lifetime
  mechanism.
- **The named region handle is visible in signatures.** A function, method or
  type declaration that borrows from or allocates into a region names the region
  handle as a declared region parameter, visible at the call boundary, exactly as
  the reference lifetime baseline of [DR-LDS-O05](DR-LDS-O05.md) requires. A
  handle created inside a block is local to that block and cannot be reached from
  outside it.
- **Static rejection of region escape.** A value, reference or handle whose
  region is a block's region MUST NOT escape that region. The compiler rejects,
  statically and with a stable diagnostic naming the escaping value and the
  region: storing such a value into a global or a module-level static; returning
  it past the region block (through the block's result or through a function
  whose declared region parameter is an outer region); and passing it to a call
  whose declared region parameter is an outer region. Region escape is a
  compile-time error, not a runtime check. The obligation is recorded in TIR so
  an independent verifier can re-derive the region-escape result from TIR
  without trusting the compiler (cf. the verifier-obligation division, D-03).
- **Allocator value passed explicitly at every allocating operation.** Every
  operation that allocates takes an allocator value as an explicit parameter at
  the call site. There is no implicit default allocator, no fallback allocator,
  and no hidden global heap allocator in V1. An allocating operation that omits
  its allocator argument is rejected with a stable diagnostic.
- **Bulk-free arena is a standard-library arena over an explicit region block.**
  The arena/bump pattern (allocate many, free all at scope exit) is the standard
  library's arena value built on an explicit `arena`/`region` block over an
  explicit allocator value; block exit frees every allocation in the region at
  once. This is a library type over the language region block, not a hidden
  global allocator and not a separate lifetime mechanism. A general-purpose heap
  allocator type is not the only allocation surface and, when present, still
  takes the allocator value explicitly.
- **No hidden allocator state.** Allocator choice is data the program passes,
  visible in signatures, in TIR and in the call graph; no thread-local, global
  or ambient default allocator exists in the checked subset.

The owning specification §6.4 and §19.1, the Index §3 row O-06 and the open
decisions plan row O-06 are updated in the same change record.

## Alternatives

- **A1 — Library-only arena type without language syntax (no region block).**
  Trade-off: no new keywords, but a library type alone cannot make region
  lifetime lexical to a block, cannot express the region handle in a signature,
  and cannot statically reject escape into globals or outer returns; the
  guarantee would rest on convention. Rejected.
- **A2 — Explicit allocator parameter only, with no region concept.** Trade-off:
  matches Zig's explicit-`Allocator` convention and is simple to state, but an
  allocator parameter is not a lifetime checker and gives no region-escape rule;
  a freed arena can still be reached through a stored reference, which is the
  failure mode the region construct exists to reject. Rejected for V1.
- **A3 — Implicit global allocator (default allocator with no parameter).**
  Trade-off: shortest allocating call sites and familiar heap semantics, but it
  hides allocation behavior, conflicts with the locked no-GC explicit-allocator
  direction (L-09 and the architecture memory policy), and gives the verifier no
  visible allocator to check. Rejected; no implicit default allocator in V1.
- **A4 — General-purpose heap allocator as the only allocation surface.**
  Trade-off: uniform API, but it gives up the bulk-free arena pattern the
  runtime and standard library rely on and pushes per-object free and
  lifetime reasoning onto every caller. Rejected; the bulk-free arena over an
  explicit region block is the standard-library shape, with general heap
  allocation still taking an explicit allocator value.
- **A5 — Region inference (Tofte-Talpin-style) with no explicit region handle in
  signatures.** Trade-off: fewer annotations, but the region assignment is
  computed by an analysis rather than written by the author, so the signature an
  agent writes does not show the region obligation and a change in inference
  changes the recorded obligation. Rejected; explicitness and verifier
  re-derivation win for agent-authored code.
- **A6 — Non-lexical region extended to return or store outer values.** Trade-off:
  more flexible, but it removes the static escape rule that makes region
  lifetime checkable per block and turns region escape into a runtime
  use-after-free risk. Rejected; escape from the block is statically rejected.

## Test corpus

- Fixtures (created with the Stage B ownership suites): a positive fixture for a
  lexical region block with a named handle used in a callee signature; a
  positive fixture for an arena block bulk-freeing at scope exit; negative
  fixtures for region escape — return past the region through the block result,
  return through a function declaring an outer region, store into a global or
  module static, and pass to a callee declaring an outer region; a negative
  fixture for an allocating operation that omits its allocator argument; a
  negative fixture for an implicit/default allocator form (rejected as an
  unsupported V1 form); an independent-re-derivation fixture whose TIR region
  metadata is fed to the verifier to re-derive the escape rejection; a runtime
  and standard-library coverage fixture showing bulk-free arena coverage of the
  declared surfaces without unsafe per-object free.
- Conformance test IDs: `REG-BLOCK-01` (lexical region/arena block with a named
  handle visible in signatures), `REG-ESCAPE-01` (return past the region
  rejected), `REG-ESCAPE-02` (store into a global or module static rejected),
  `REG-ESCAPE-03` (pass to an outer-region callee rejected),
  `REG-ALLOC-01` (allocating operation without an explicit allocator argument
  rejected; no implicit default allocator), `REG-ARENA-01` (bulk-free arena over
  an explicit region block frees at block exit), `REG-REVERIFY-01` (independent
  verifier re-derives region escape from TIR), and the experiment `E5`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the region suites run from the repository root once the parser,
  type checker, verifier and TIR region metadata exist.

## Agent task benchmark

Source-facing: this decision makes every allocating call carry an allocator
value and every region-crossing signature carry a region handle, and it defines
the region-escape diagnostic an agent must repair, so it carries a benchmark
obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata, plus the
  realistic-signature set and the minimal TIR region-escape obligation set of
  `E5`, and the fixture set above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics (source-facing obligations, not measured yet): `E5` — the
  region-escape verifier prototype's re-derivation success when the independent
  verifier re-checks the escape result from TIR, and the annotation/allocator
  threading cost (tokens per allocating call site and per region-crossing
  signature); the per-feature agent first-pass rate and repair iterations for
  region and allocation tasks; bulk-free arena coverage of the runtime and
  standard-library surfaces; and the AC-12 metric set reported per feature.
- Status: `E5` runs on the verifier prototype; the corpus-level numbers run in
  the E18 pilot and are report-only until O-15 freezes the thresholds after the
  pilot. No threshold is fixed in this record.

## Implementation cost

- Parser: moderate. Two block forms (`region`, `arena`), a region-handle
  declaration and a region parameter list on declarations, and an allocator
  argument position on allocating operations.
- Compiler: moderate to high. Region scope resolution, region-parameter checking
  at call boundaries, the static region-escape check (global store, return,
  outer-region argument), allocator-argument presence and type checking, and TIR
  region and allocator metadata emission.
- Verifier: moderate. The verifier re-derives the region-escape obligation from
  TIR region scopes and region annotations rather than trusting the compiler
  result; this is the `E5` prototype obligation.
- Runtime: moderate. The standard-library arena over the region block frees the
  region's allocations at block exit; no unsafe per-object free is assumed by
  the arena path.
- Tooling: stable diagnostic codes for region escape (per escape form), missing
  allocator argument, unsupported implicit allocator and invalid region handle
  use, with region and declaration locations in the diagnostic.

## Correctness and safety analysis

Static analysis of the region-block, region-escape and allocator-explicitness
rules plus the planned test observation on the region fixtures and the `E5`
prototype, stated with scope and assumptions.

- Scope: explicit lexical `region`/`arena` blocks with a named region handle in
  signatures, static rejection of region escape (no global storage, no return
  past the region, no outer-region argument), explicit allocator values with no
  implicit default allocator, the stdlib arena over an explicit region block, and
  re-derivation of region escape from TIR. Lifetime syntax for references is
  governed by [DR-LDS-O05](DR-LDS-O05.md); the closed subset by
  [DR-LDS-O14](DR-LDS-O14.md); diagnostics by [DR-LDS-D12](DR-LDS-D12.md). The
  independent verifier obligation division (D-03) and the memory model (D-04)
  remain OPEN and are not fixed here.
- Observation: lexical region scope plus the named handle in signatures makes
  every reference's region mirror the block that owns the allocation; the static
  escape check rejects the three escape edges (global store, return, outer-region
  argument) before execution, so a reference to a block's region cannot outlive
  the block in checked code; and requiring the allocator value at each
  allocating operation leaves no ambient allocator a program could allocate
  from implicitly. Because the region scope and handle are recorded in TIR, the
  escape result is re-derivable by an independent verifier. Evidence kind:
  static analysis of the rules, with test observation planned on the region
  fixtures and the `E5` prototype.
- Assumptions: the block and signature forms are in the published grammar
  (O-01, OPEN) within the ASCII-only policy (L-03, DECIDED); allocating
  operations are so marked in the stdlib and runtime surface; TIR records region
  scopes, handle identities and the allocator argument; the verifier exists
  before the `E5` re-derivation claim is reported; the Tofte-Talpin-style region
  inference source is cited as background only.
- Failure mode controlled: a reference escaping its region into a global or
  outer return, an arena freed at block exit while a reachable handle survives,
  allocation through an implicit or hidden global allocator, and a library-only
  arena that leaves escape unprevented.

## Evidence link

- [Cyclone: A Safe Dialect of C](https://www.usenix.org/conference/2002-usenix-annual-technical-conference/cyclone-safe-dialect-c)
  — region-based memory management with explicit region annotations and
  intraprocedural checking.
- [Region-Based Memory Management in Cyclone](https://homes.cs.washington.edu/~djg/papers/cyclone_regions.pdf)
  — measured porting cost of explicit region annotations.
- [Zig documentation: Choosing an Allocator, Lifetime and Ownership](https://ziglang.org/documentation/master/)
  — explicit `Allocator` parameter convention and the bulk-free arena pattern;
  also states that explicit allocators are not by themselves a memory-safety
  proof.
- [Koka Book: Perceus reference counting](https://koka-lang.github.io/koka/doc/book.html)
  — no-GC alternative background for the no-hidden-allocator direction.
- [Region-Based Memory Management (Tofte and Talpin)](https://doi.org/10.1006/inco.1996.2613)
  — background for the rejected region-inference alternative A5 (DOI record;
  no figure cited).
- [DR-LDS-O05](DR-LDS-O05.md) — named lifetime/region parameter baseline that
  the region handle in signatures follows.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-06 blocked AC-03 and AC-10 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage B safety-foundation exit and the O-05 lifetime-syntax decision.
Closing O-06 unblocks those references: the lexical region/arena block with a
named handle in signatures, static region-escape rejection, explicit allocator
values with no implicit default allocator and the stdlib arena over an explicit
region block are fixed. The Stage B exit still requires the region suites above,
the `E5` verifier prototype and the AC-10 independent re-derivation fixture.
O-05 is closed by [DR-LDS-O05](DR-LDS-O05.md).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

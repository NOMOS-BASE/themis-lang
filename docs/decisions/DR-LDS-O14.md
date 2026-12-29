# DR-LDS-O14 — V1 supported subset (closed and frozen)

```text
Record ID: DR-LDS-O14
Decision ID: O-14
Owning specification: THEMIS-LANG-LDS-001 §19.1, §20
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if a per-feature conformance fixture cannot be written for a feature in the closed list, if the Stage B exit corpus needs a feature outside the list, if the reloadable-unit requirement changes the module or generation construct set, or if the O-15 benchmark pilot shows a subset feature that no agent arm can pass at the frozen threshold.
```

## Decision

Status change: OPEN -> DECIDED.

The V1 supported subset is **closed and frozen** to the list below. Every feature in
the list maps to at least one conformance suite and fixture under `tests/`; a program
that uses a construct outside the list is rejected with a registered diagnostic code.
The list merges the recommendations of the four language research briefs R13, R14,
R15 and R20 and the ruling that requires module, lifecycle and generation constructs
for the reloadable compiler and standard-library unit.

Supported in V1:

- **Closed keyword and operator set.** A finite keyword and operator set defined by
  the published grammar. No macros, no abbreviations and no user-defined operators
  or overloaded operator precedence. No implicit conversions.
- **Ownership, move and named-region borrowing.** Every value has one owner, moves
  are explicit, and borrows are named-region borrows checked before execution.
- **Lexical region and arena with an explicit allocator value.** Regions are lexical
  and an allocator is passed as an explicit value; there is no default global
  allocator.
- **Linear resources.** A linear value is consumed exactly once. A plain heap leak
  of a non-linear value is permitted, Rust-style; a leaked linear value is rejected.
- **One structured scope.** One structured task scope construct with cancellation
  and failure propagation; no detached tasks.
- **Two-tier atomics.** The two-tier atomic set (sequential consistency tier plus
  the relaxed tier) fixed by the memory-model decision; no full C++11 ordering set.
- **One declared aliasing model.** One declared aliasing model of the Tree Borrows
  family; no alternative aliasing models in V1.
- **Explicit effect sets, linear capabilities and boundary grants.** Effects are
  declared as explicit sets; capabilities are linear values; grants cross an
  explicit boundary. No user-defined effect handlers and no row-polymorphic or
  Boolean effect inference.
- **Bidirectional checking with local HM inference.** Bidirectional checking and
  synthesis, optional local Hindley-Milner-style inference inside function bodies,
  and annotations mandatory at module and signature boundaries; no whole-program
  inference.
- **Generics and traits with Rust-style coherence.** Monomorphized generics and
  traits with the orphan rule and overlap check. No specialization and no negative
  impls.
- **Bounded const evaluation.** Compile-time evaluation is bounded by declared,
  overridable budgets that name the limit or cycle in a diagnostic. No type-level
  programming.
- **Module, lifecycle and generation constructs.** Because the compiler and the
  standard library are reloadable units, V1 includes a stable module ID, a
  generation ID, a versioned export table, dispatch indirection and reachability
  fail-closed unload rules.

Excluded from V1:

- Refinement types and dependent types.
- Type-level programming beyond bounded const evaluation.
- Trait specialization and negative impls.
- User-defined effect handlers.
- Row-polymorphic or Boolean effect inference.
- Information-flow-control labels.
- Detached tasks.
- Implicit conversions, user-defined operators and overload precedence, macros and
  abbreviations.

Fixture commitment: the per-feature positive and negative fixture inventory is
created in WP-02 (grammar artifact and conformance suites) and extended in WP-07,
WP-08, WP-09, WP-10 and WP-15. Each feature carries at least one positive fixture
and one negative fixture for each excluded or rejected form.

Benchmark component: the closed subset is measured on the O-15 benchmark corpus in
the E18 pilot. Thresholds are frozen later in the O-15 decision record; until then
the benchmark is report-only. Per-feature agent first-pass rate and repair
measurement on the subset run through E15 and E18.

The owning specification §19.1 and §20 AC-03, AC-10 and AC-14, the Index §3 row
O-14 and the open decisions plan row O-14 are updated in the same change record.

## Alternatives

- **A1 — Broad V1 with optional features and feature flags.** Trade-off: more
  expressive in the first release, but a feature-flagged subset multiplies
  conformance fixtures, makes AC-03, AC-10 and AC-14 depend on a configuration and
  lets two agents generate programs that are not portable to each other. Rejected;
  one closed subset without flags.
- **A2 — Narrow core without a region construct.** Trade-off: a smaller checker, but
  L-09 already fixes ownership, borrowing, regions and explicit allocators, and
  removing regions leaves no lexical lifetime basis for the memory model. Rejected.
- **A3 — Include refinement and dependent types in V1.** Trade-off: stronger
  static guarantees, but the type checker needs an SMT solver or proof kernel in
  the trusted path, plus a large annotation burden, and the undecidability risk
  grows. Rejected for V1; left as a future additive extension.
- **A4 — Include type-level programming and specializations in V1.** Trade-off:
  familiar to Rust and C++ experts, but specialization and negative impls remain
  unstable in Rust, and unbounded type-level computation makes type checking
  undecidable. Rejected; bounded const evaluation only.
- **A5 — Omit module, lifecycle and generation constructs from the subset.**
  Trade-off: a simpler first compiler, but the compiler and standard library are
  reloadable units, and omitting the constructs means neither can be swapped or
  safely unloaded. Rejected; the reloadable-unit requirement is served by the
  stable module ID, generation ID, versioned export table, dispatch indirection and
  reachability fail-closed rules.
- **A6 — Row-polymorphic or Boolean effect inference, with user-defined effect
  handlers.** Trade-off: more concise effect declarations, but effect inference
  hides effect sets from the agent reader and user-defined handlers add a
  meta-level the first checker cannot verify. Rejected; explicit effect sets only.
- **A7 — Detached tasks and the full C++11 atomic ordering set.** Trade-off:
  flexible concurrency, but detached tasks break the structured-scope and
  cancellation story and the full ordering set multiplies the verified concurrency
  corpus. Rejected; one structured scope and two-tier atomics.
- **A8 — Allow implicit conversions, user-defined operators or macros as sugar.**
  Trade-off: shorter source, but sugar hides semantics, expands the grammar and
  makes repair diagnostics ambiguous. Rejected under the strict, no-magic design
  rule.

## Test corpus

- Fixtures: positive, negative, ambiguity and round-trip grammar fixtures per
  feature and per excluded form, created in WP-02; ownership, region and linear
  negative corpus; effect and capability negative corpus; coherence and conflicting
  implementation corpus; bounded const evaluation budget corpus; module, versioned
  export table, generation switch, dispatch and reachability unload fixtures.
- Conformance test IDs: `SUB-KW-01` (closed keyword and operator set; no macros,
  abbreviations, user-defined operators or implicit conversions), `SUB-OWN-01`
  (ownership, move and named-region borrowing), `SUB-REG-01` (lexical region and
  arena with an explicit allocator value), `SUB-LIN-01` (linear value consumed
  exactly once; plain heap leak permitted; leaked linear value rejected),
  `SUB-SCOPE-01` (one structured scope; detached task rejected), `SUB-ATOM-01`
  (two-tier atomic set), `SUB-ALIAS-01` (one declared aliasing model, Tree Borrows
  family), `SUB-EFF-01` (explicit effect sets; no user-defined handlers; no
  row-polymorphic or Boolean effect inference), `SUB-CAP-01` (linear capabilities
  and boundary grants), `SUB-INF-01` (bidirectional checking, local HM inside
  bodies, boundary annotations), `SUB-GEN-01` (monomorphized generics, traits and
  Rust-style coherence; no specialization or negative impls), `SUB-CONST-01`
  (bounded const evaluation with declared budgets), `SUB-MOD-01` (stable module ID,
  generation ID, versioned export table, dispatch indirection and reachability
  fail-closed unload), `SUB-EXCL-01` (one negative fixture for each excluded
  feature), and the Stage A and Stage B acceptance checks AC-03, AC-10 and AC-14.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the per-feature suites run from the repository root once the
  parser, type checker and verifier exist.

## Agent task benchmark

Subset-level benchmark on the O-15 corpus in the E18 pilot; thresholds frozen
later in the O-15 decision record.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics: the AC-12 metric set (first-pass parse rate, first-pass verification
  success, generation tokens, context size, repair iterations, regression rate,
  build time and verification cost) reported per subset feature, plus the
  per-feature first-pass rate and repair iterations of E15 and E18.
- Status: report-only until O-15 freezes the thresholds; per-feature positive and
  negative fixtures must exist in the WP-02 fixture inventory before the Stage A
  exit can be claimed.

## Implementation cost

- Parser: moderate. The closed keyword and operator set, no macros and no
  abbreviations keep the lexer and parser finite; the module, export-table and
  generation syntax adds a small grammar surface.
- Compiler: high. Ownership, move and named-region borrowing, lexical regions and
  explicit allocators, linear resource accounting, structured scope, two-tier
  atomics, the declared aliasing model, effect sets and linear capabilities,
  bidirectional checking with local HM inference, traits with coherence, bounded
  const evaluation and the module lifecycle constructs all live in the type
  checker and lowering.
- Verifier: moderate. The independent verifier re-checks the same closed subset
  from TIR; excluded features need no verifier rules, which bounds the verifier
  obligation set.
- Standard library and toolchain: the module and generation constructs add load,
  export-table and reachability checks to the runtime boundary; the fixture
  inventory is maintained from WP-02 onward.

## Correctness and safety analysis

Static analysis of the closed subset list and the workspace/orphan and effect
rules, plus the planned test observation on the per-feature fixtures, stated with
scope and assumptions.

- Scope: the V1 feature set that AC-03, AC-10 and AC-14 refer to. Surface syntax
  and punctuation are fixed separately by L-05 and O-01; concrete lifetime and
  region syntax by O-05 and O-06; coherence detail by O-04; the memory-model
  ordering set by D-04; capability grants by O-13.
- Observation: each supported feature has a positive fixture and each excluded or
  rejected form has a negative fixture mapped to the suite list above; a closed
  list makes the supported subset decidable for coverage, because the set of
  features that must be exercised is finite and named here. Coherence checked per
  module matches the separate-compilation and reload requirement; adding the
  generation ID to impl identity lets a reload that would create overlap be
  rejected at load time; reachability fail-closed rules prevent unloading code
  that a live frame, callback, thread or function reference can still execute.
- Assumptions: the WP-02 fixture inventory is produced as committed; the O-15
  corpus and E18 pilot are run on the fixed corpus and seeds; the module, lifecycle
  and generation constructs are implemented before the compiler and standard
  library are treated as reloadable units.
- Failure mode controlled: two agents generate different feature sets, an
  excluded feature silently accepted, an implicit conversion or sugar hiding a
  semantic change, a leaked linear value, an unsafe unload of live code, a reload
  that introduces coherence overlap, and unbounded compile-time evaluation.

## Evidence link

- [The Rust Reference: Implementations and coherence](https://doc.rust-lang.org/reference/items/implementations.html)
  — orphan rule and overlap check for the trait model in the subset.
- [Tree Borrows (PLDI 2025)](https://research.ralfj.de/papers/2025-pldi-tree-borrows.pdf)
  — the declared aliasing model of the Tree Borrows family.
- [Cyclone regions](https://homes.cs.washington.edu/~djg/papers/cyclone_regions.pdf)
  — lexical regions with explicit region and allocator values.
- [Austral: Linear types](https://austral-lang.org/tutorial/linear-types)
  — linear values consumed exactly once.
- [Koka language book](https://koka-lang.github.io/koka/doc/book.html)
  — explicit effect sets and effect handlers as the rejected alternative.
- [C++ draft: Data races](https://eel.is/c++draft/intro.races)
  — the full memory-ordering model that V1 narrows to two-tier atomics.
- [Bidirectional Typing (arXiv:1908.05839)](https://arxiv.org/abs/1908.05839)
  — bidirectional checking and synthesis with bounded inference.
- [The Rust Reference: Limits](https://doc.rust-lang.org/reference/attributes/limits.html)
  — declared numeric budgets for bounded compilation.
- [Refinement Types: A Tutorial (arXiv:2010.07763)](https://arxiv.org/abs/2010.07763)
  — cost evidence for excluding refinement and dependent types from V1.
- [Themis Architecture Specification §18 and §19](../../spec/architecture/themis-architecture-spec.md)
  and [DR-ARCH-D13](DR-ARCH-D13.md) — reloadable compiler and standard-library
  unit and the V1 runtime-evolution levels that the module constructs serve.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-14 blocked AC-03, AC-10 and AC-14 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
and both the Stage A exit and the Stage B exit. Closing O-14 unblocks them: the
supported subset list under §19 is closed and every feature maps to at least one
suite. The stage exits still require the suites themselves to pass.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

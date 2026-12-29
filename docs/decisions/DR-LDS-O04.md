# DR-LDS-O04 — Trait coherence: orphan rule, overlap check and generation-scoped impl identity

```text
Record ID: DR-LDS-O04
Decision ID: O-04
Owning specification: THEMIS-LANG-LDS-001 §4.1, §5.2, §5.3, §19.1
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if a per-feature conformance fixture cannot separate the orphan rule from the overlap check, if a hot reload in the two-generation runtime prototype can change the impl set visible to already-compiled code without a load-time rejection, if the O-15 benchmark pilot shows that the coherence diagnostics exceed the agent repair budget, or if a later proposal adds specialization or negative impls under a new decision record.
```

## Decision

Status change: OPEN -> DECIDED.

- **Rust-style coherence for V1.** A trait implementation is coherent only when
  both conditions hold: the orphan rule passes and no two impls overlap.
- **Orphan rule.** An impl is valid only if the trait or at least one type in the
  impl is defined in the current module (the unit that a module ID names). An impl
  with a foreign trait and only foreign types is rejected. The rule is the strict
  crate-style rule: relaxing it is not in V1.
- **Overlap check.** Two impls overlap when their impl heads can unify for some
  (type, trait) pair. Overlap is rejected for every pair, including impls written
  in the same module and impls from different modules of the same build. There is
  no partial-order selection and no "more specific wins" rule.
- **Fundamental-type list.** V1 fixes the fundamental-type list to the empty list
  and fixes it as a closed list. No type is fundamental in V1, so no generic
  wrapper changes locality. Adding a fundamental type later requires a new
  decision record, not an edit of this list.
- **Specialization and negative impls excluded from V1.** Trait specialization
  (RFC 1210) and negative impls are not part of V1. Both remain feature-gated in
  Rust and both add reasoning beyond checking each impl in isolation. They are
  left as a future additive extension that requires a new decision record; the
  invariant below is written so that the extension does not break existing
  source.
- **Unique impl selection invariant.** For every (type, trait) pair there is at
  most one selected impl. Two impls that overlap without an explicit specialization
  marker are rejected; there is no silent selection. This invariant is the
  upgrade path for a future specialization decision: a specialization marker
  would be a new, separately recorded surface form, never inferred from overlap.
- **Generation-scoped impl identity for hot reload.** The identity of an impl is
  (module ID, generation ID, trait ID, self type ID). A reload that would make two
  impls visible to the same program overlap, or that would introduce an orphan
  violation against the live generations, is rejected at load time before the new
  generation becomes current, with a stable diagnostic code that names the
  overlapping or orphan impl pair. Impl selection is checked against the live
  generation set, so a reload cannot silently change the impl selected for an
  already-compiled call. This extends the runtime-evolution contract of
  [DR-ARCH-D13](DR-ARCH-D13.md).
- **Selection is per module and deterministic.** Coherence is checkable per
  module for separate compilation, and the load-time check covers the
  cross-generation case. Two runs on the same input select the same impl and
  produce the same diagnostic code set.

The owning specification §4.1, §5.2, §5.3 and §19.1, the Index §3 row O-04 and
the open decisions plan row O-04 are updated in the same change record.

## Alternatives

- **A1 — Open-world model with no coherence, instance selected per program.**
  Trade-off: very flexible, but two modules can each supply an impl for the same
  (type, trait) pair and the program's meaning then depends on the link set; the
  agent cannot predict selection from the source it wrote, and the deterministic
  interpreter property (LDS P3) fails. Rejected.
- **A2 — Haskell-style global instance search without the orphan rule.**
  Trade-off: instances are convenient to write anywhere, but the search is
  non-local, error messages point at unrelated modules, and separate compilation
  and hot reload cannot decide which impl is in scope; a reload can silently
  change resolution. Rejected.
- **A3 — Coherence without an orphan rule (overlap check only).** Trade-off:
  simpler to state, but two independent modules can each define the same foreign
  impl and the overlap only appears when both are linked; with hot reload the
  overlap appears at load time with no local cause the author could see.
  Rejected; the orphan rule makes every impl locally attributable.
- **A4 — Include specialization (RFC 1210) in V1.** Trade-off: more performance
  freedom, but selection needs a partial order over impl heads, overlap stops
  being an error, and the feature is still unstable after a decade in Rust. It
  also needs coherence rules that a first checker cannot verify. Rejected for
  V1; the unique-selection invariant keeps the upgrade path open.
- **A5 — Include negative impls in V1.** Trade-off: enables auto-trait-style
  negative reasoning, but negative impls add a second form of non-local reasoning
  and must not overlap positive impls, so every positive impl needs a negative
  check. Rejected for V1; no V1 feature needs negative reasoning.
- **A6 — A non-empty fundamental-type list in V1.** Trade-off: generic wrappers
  such as a pointer-like type could make `Wrapper<Local>` count as local, but V1
  has no wrapper that requires this and a hard-coded list becomes a compatibility
  surface for no gain. Rejected; the list is empty, and adding an entry is a new
  record.
- **A7 — Generation-independent impl identity.** Trade-off: simpler identity
  key, but a reloaded module would keep the identity of an impl the old
  generation defined, so a live call could reach a different impl after reload
  with no diagnostic. Rejected; identity carries the generation ID.

## Test corpus

- Fixtures (created in WP-04): orphan-rejection fixtures with a foreign trait and
  only foreign types; local-trait and local-type acceptance fixtures; overlap
  fixtures with two impls whose heads unify, in one module and across two
  modules; a unique-selection fixture that asserts one selected impl per
  (type, trait) pair; a fundamental-type fixture asserting a generic wrapper does
  not make a foreign type local; specialization and negative-impl fixtures that
  must be rejected as unsupported V1 forms; an upgrade-path fixture with two
  overlapping impls and no specialization marker, rejected with no partial-order
  selection; a hot-reload coherence fixture that loads generation 2 with an
  overlapping impl while generation 1 code is live and expects load-time
  rejection with a stable code.
- Conformance test IDs: `COH-ORPHAN-01` (orphan impl rejected; local trait or
  local type impl accepted), `COH-OVERLAP-01` (overlapping impls rejected within a
  module and across modules), `COH-FUND-01` (fundamental-type list is empty and
  no wrapper makes a foreign type local), `COH-UNIQUE-01` (unique impl selection
  per (type, trait) pair; no silent selection), `COH-SPEC-NEG-01` (specialization
  marker rejected as unsupported in V1), `COH-NEGIMPL-01` (negative impl rejected
  as unsupported in V1), `COH-GEN-01` (generation-scoped impl identity; reload
  creating overlap rejected at load time with a stable diagnostic code), and the
  experiment `E16`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the coherence suites run from the repository root once the type
  checker and the two-generation runtime prototype exist.

## Agent task benchmark

Source-facing: this decision fixes the trait/coherence diagnostics that an agent
sees when it writes an impl, so it carries a benchmark obligation under the
experiment plan in [the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata, plus the
  coherence fixture set above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics: the experiment `E16` measurement (load-time rejection of overlapping
  impls across generations and a stable diagnostic code emitted), the per-feature
  agent first-pass rate and repair iterations for trait and impl tasks, and the
  AC-12 metric set (first-pass parse rate, first-pass verification success,
  generation tokens, context size, repair iterations, regression rate, build time
  and verification cost) reported per trait/coherence feature.
- Status: `E16` runs on the two-generation prototype; the corpus-level numbers
  run in the E18 pilot and are report-only until O-15 freezes the thresholds
  after the pilot. No threshold is fixed in this record.

## Implementation cost

- Parser: low. No new syntax beyond impl declarations already in the grammar;
  impl heads carry module and generation identity that the parser attaches.
- Compiler: moderate. The orphan check compares trait and type locality against
  the module table; the overlap check unifies impl heads; the unique-selection
  invariant makes the selection table one entry per (type, trait) pair. The
  generalization step for overlapping heads is the main work.
- Verifier: low. The verifier re-checks coherence from TIR module and impl
  metadata and rejects a selection table with two entries for one pair.
- Runtime: moderate. The load-time coherence check runs against the live
  generation set before a new generation becomes current, reusing the coherence
  checker with generation-scoped identity.
- Tooling: stable diagnostic codes for orphan, overlap and generation-overlap
  rejections, with the related impl pair in `related`.

## Correctness and safety analysis

Static analysis of the orphan, overlap and generation-scoped identity rules plus
the planned test observation on the coherence fixtures and the E16 prototype,
stated with scope and assumptions.

- Scope: the trait/impl coherence rules of V1 — orphan rule, overlap check, empty
  fundamental-type list, unique selection per (type, trait) pair, exclusion of
  specialization and negative impls, and generation-scoped impl identity across
  hot reload. Trait and impl surface syntax is governed by the grammar decision
  (O-01/O-02); the reload mechanics and generation contract by
  [DR-ARCH-D13](DR-ARCH-D13.md); trait-based error conversion by O-08.
- Observation: the orphan rule makes each impl attributable to a module, so a
  program cannot acquire an impl from a foreign module it did not name; the
  overlap check rejects every two impls whose heads unify, so selection is a
  function of (type, trait) and the unique-selection invariant holds; an empty
  fundamental-type list removes every wrapper locality exception, so locality is
  purely syntactic on the named types; generation-scoped identity plus a
  load-time check over the live generation set means a reload cannot introduce
  overlap or change selection for live code. Evidence kind: static analysis of
  the rules, with test observation planned on the listed fixtures.
- Assumptions: the module table names every module and its generation; the
  overlap check is run on every impl in the build before selection; the runtime
  load path calls the coherence check before switching the current generation;
  the E16 prototype exists in the two-generation runtime.
- Failure mode controlled: two modules supplying overlapping impls, a foreign
  impl claimed as local through a wrapper, an impl selected by link order,
  specialization or negative reasoning silently accepted, and a reload silently
  changing the impl selected for an already-compiled call.

## Evidence link

- [The Rust Reference: Implementations and coherence](https://doc.rust-lang.org/reference/items/implementations.html)
  — the orphan rule, the overlap check and the fundamental-type concept.
- [RFC 1023: Rebalancing Coherence](https://github.com/rust-lang/rfcs/blob/master/text/1023-rebalancing-coherence.md)
  — the coherence rebalancing record behind the rule shape.
- [RFC 1210: Impl Specialization](https://github.com/rust-lang/rfcs/blob/master/text/1210-impl-specialization.md)
  — the excluded specialization alternative and the upgrade path.
- [The Rust Unstable Book: negative_impls](https://doc.rust-lang.org/beta/unstable-book/language-features/negative-impls.html)
  — the excluded negative-impl alternative.
- [The Rust Unstable Book: specialization](https://doc.rust-lang.org/beta/unstable-book/language-features/specialization.html)
  — evidence that specialization remains unstable.
- [DR-ARCH-D13](DR-ARCH-D13.md) — runtime-evolution levels, generation ID and
  dispatch indirection that generation-scoped impl identity extends.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-04 blocked AC-02 and AC-05 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage A type-checker exit and the O-08 error-conversion decision. Closing
O-04 unblocks those references: the orphan rule, overlap check, empty
fundamental-type list, unique impl selection invariant and generation-scoped
impl identity are fixed. The Stage A exit still requires the coherence suites
above to pass.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

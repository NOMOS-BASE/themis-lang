# DR-LDS-O05 — Lifetime syntax: named lifetime parameters baseline, narrow mechanical elision, algorithm-independent syntax

```text
Record ID: DR-LDS-O05
Decision ID: O-05
Owning specification: THEMIS-LANG-LDS-001 §6.4, §6.6, §19.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if experiment E4 on the agent corpus shows the named-parameter baseline exceeds the O-15 repair budget or a single elision rule causes false rejection of correct agent-written code, if the borrow-check algorithm needs a surface-syntax change to be implemented, if the bounded Hylo-style mutable-value-semantics experiment is proposed as the core memory model, or if a later proposal changes the DECIDED region and allocator model of DR-LDS-O06.
```

## Decision

Status change: OPEN -> DECIDED.

- **Named lifetime/region parameters are the baseline for references.** A
  reference type and any function, type or trait declaration that takes or
  returns a reference names the region/lifetime explicitly as a declared
  parameter. The parameter is part of the originating declaration, and the
  reference type carries the parameter name. The named form is the canonical
  source form and is what canonical TIR records.
- **Narrow mechanical elision only where inference is total and unambiguous.**
  Elision is admitted only for the restricted Rust elision cases: a function
  signature with exactly one input reference lifetime and at most one output
  reference gives the output reference the input's lifetime; an associated or
  receiver-style parameter binds the output when the receiver is the only
  input lifetime; and a `static`/module-region lifetime needs no parameter.
  Every other missing lifetime parameter is a compile error with a stable
  diagnostic naming the declaration and the reference missing a lifetime. There
  is no whole-program lifetime inference and no inference that guesses between
  two input lifetimes.
- **Elision is a surface abbreviation, expanded before checking.** An elided
  form expands mechanically to the named form before the semantic obligation is
  checked; the expansion is deterministic and fully determined by the
  signature. The expanded named form is what TIR records, so an independent
  verifier never sees an unexpanded elision site.
- **Syntax is independent of the borrow-check algorithm.** The lifetime syntax
  and this expansion rule are defined by the surface design and the semantic
  obligation ("borrow and lifetime validity"), not by the inference rules of a
  particular borrow-check algorithm. Replacing or upgrading the borrow checker
  (non-lexical lifetimes, a next-generation analysis) MUST NOT change the
  surface syntax of named parameters, the restricted elision cases, or the
  expanded TIR form. A checker that is more permissive about *programs* may
  accept more programs, but it MUST NOT define new source syntax.
- **How the exact lexical spelling is fixed.** The punctuation and token
  spelling of the lifetime-parameter notation follow the closed keyword and
  operator set fixed by the grammar decision (O-01, OPEN) within the ASCII-only
  source policy (L-03, DECIDED, not reopened here). This record fixes the
  syntax *family* (named parameters, narrow elision, expansion before checking)
  and the semantic obligation; it does not pick punctuation tokens, which is the
  grammar decision's authority.
- **Hylo-style mutable value semantics is a bounded value-type experiment
  only.** Mutable value semantics with non-lexical binding lifetimes is NOT the
  core memory model. It is admitted only as a bounded experiment for value
  types (no reference taking, no self-referential data, no FFI-facing data) and
  remains outside the V1 supported subset until a separate decision record with
  expressiveness evidence admits it. Second-class references are not adopted as
  the memory model for references.

The owning specification §6.4, §6.6 and §19.1, the Index §3 row O-05 and the
open decisions plan row O-05 are updated in the same change record.

## Alternatives

- **A1 — Rust-style explicit lifetimes plus full elision.** Trade-off: familiar
  and less verbose, but full elision admits inference rules that are coupled to
  the borrow checker and change with it (Rust is still changing its borrow
  checker eight years after starting the next-generation effort); mandatory
  inference magic also conflicts with the no-magic directive for
  agent-authored code and makes edits at one signature silently change the
  inferred lifetimes of another. Rejected; only the total, mechanical cases are
  kept.
- **A2 — Austral-style mandatory named region parameters with no elision.**
  Trade-off: maximally local and explicit, but every reference-taking signature
  repeats a parameter even when the mapping is mechanical and unambiguous, which
  adds tokens to every signature on an agent corpus whose annotation cost is
  unmeasured. Rejected as the baseline; it is the strict end of the design space
  and the E4 baseline arm.
- **A3 — No lifetime syntax; Hylo-style second-class references and mutable
  value semantics as the memory model.** Trade-off: removes reference
  annotations and shortens signatures, but second-class references do not cover
  self-referential data, FFI-facing data or the systems surface of the closed
  V1 subset, and the expressiveness for those cases has no evidence. Rejected as
  the core model; retained only as a bounded value-type experiment.
- **A4 — Borrow-check algorithm defines the surface syntax (inference-first,
  annotate only on failure).** Trade-off: fewer annotations on simple code, but
  the source meaning would depend on a moving analysis, TIR could not carry a
  stable named obligation, and the independent verifier could not re-derive
  lifetime validity from the recorded form. Rejected; syntax is fixed
  independently of the algorithm.
- **A5 — Mojo-style last-use lifetimes with no declared parameters.** Trade-off:
  short signatures and ASAP destruction at last use, but lifetime is a property
  of the analysis rather than the declaration, so a change at a call site can
  change when a value is destroyed and the obligation is not visible in the
  signature an agent writes. Rejected for V1; the same information stays in the
  signature.

## Test corpus

- Fixtures (created with the Stage B ownership suites): a positive fixture for
  each named-parameter form (input-only, output reference tied to an input,
  receiver-tied, module/`static` region); a negative fixture per missing
  lifetime parameter that is not covered by a restricted elision case; positive
  and negative fixtures for each of the restricted elision cases (single input
  lifetime, receiver-only input lifetime); a negative fixture where two input
  lifetimes would leave an output lifetime ambiguous; an algorithm-independence
  fixture that checks the elided form expands to the same named TIR obligation
  under two checker analyses; a bounded-MVS experiment fixture set for value
  types with a negative fixture showing second-class references are rejected
  for reference-taking or FFI-facing data in V1.
- Conformance test IDs: `LIF-NAMED-01` (named lifetime parameter accepted and
  required), `LIF-ELIDE-01` (restricted mechanical elision accepted only in the
  total, unambiguous cases), `LIF-ELIDE-02` (ambiguous output lifetime rejected
  with a stable diagnostic), `LIF-EXPAND-01` (elided form expands
  deterministically to the named form in TIR), `LIF-ALGO-01` (surface syntax and
  expansion invariant across borrow-check analyses), `LIF-MVS-01` (MVS bounded
  value-type experiment only; second-class references rejected for
  reference-taking and FFI-facing data), and the experiment `E4`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the ownership suites run from the repository root once the
  parser, type checker and borrow checker exist.

## Agent task benchmark

Source-facing: this decision fixes the lifetime annotations an agent must write
or may omit on every reference-taking signature, so it carries a benchmark
obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata, plus the
  annotation corpus of `E4` (reference-taking signatures) and the fixture set
  above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15; the three
  syntax arms of `E4` are the Rust explicit-plus-narrow-elision arm, the
  Austral mandatory-named arm and the Hylo mutable-value-semantics arm.
- Metrics (source-facing obligations, not measured yet): `E4` annotation burden —
  tokens per reference-taking signature, first-pass verification rate and the
  false-rejection rate of the elision rules across the three syntax arms — and
  the AC-12 metric set (first-pass parse rate, first-pass verification success,
  generation tokens, context size, repair iterations, regression rate, build
  time and verification cost) reported per lifetime-syntax arm.
- Status: `E4` and the corpus-level numbers run in the E18 pilot and are
  report-only until O-15 freezes the thresholds after the pilot. No threshold is
  fixed in this record.

## Implementation cost

- Parser: low to moderate. Named lifetime parameters and reference lifetime
  arguments add a declaration-side and type-side parameter list; restricted
  elision is a short mechanical expansion pass over function signatures.
- Compiler: moderate. The type checker records the named parameters, runs the
  expansion before checking and rejects missing or ambiguous parameters with a
  stable diagnostic. The checker algorithm reads the expanded named form; it
  does not define syntax.
- Verifier: low. The verifier re-checks the recorded named obligation from TIR;
  because elision is expanded before TIR, no elision rule is re-implemented in
  the verifier.
- Tooling: stable diagnostic codes for missing lifetime parameter and ambiguous
  elided output lifetime, with the declaration and reference location in the
  diagnostic.

## Correctness and safety analysis

Static analysis of the named-parameter baseline, the restricted elision rule and
the expansion obligation, stated with scope and assumptions.

- Scope: lifetime syntax for references in the V1 supported subset — named
  parameters as baseline, narrow mechanical elision in the total unambiguous
  cases, expansion to the named form in TIR, syntax independence from the
  borrow-check algorithm, and the bounded value-type MVS experiment. Region
  blocks, region escape and allocators are governed by
  [DR-LDS-O06](DR-LDS-O06.md); the closed subset by
  [DR-LDS-O14](DR-LDS-O14.md); the diagnostics schema by
  [DR-LDS-D12](DR-LDS-D12.md); exact token spelling by O-01 (OPEN).
- Observation: because the named parameter is present or mechanically expanded
  from a single total case, every reference in TIR carries a lifetime name that
  the semantic obligation can check, so lifetime validity is a function of the
  recorded named obligation and not of an unrecorded inference. Restricted
  elision admits only cases with one possible assignment, so an elided form
  cannot be silently assigned different lifetimes under different algorithms;
  and the surface/expansion rule does not depend on the borrow-check algorithm,
  so an algorithm upgrade changes which programs pass, not what the source
  means. Evidence kind: static analysis of the rules, with test observation
  planned on the listed fixtures and the `E4` arms.
- Assumptions: the grammar decision fixes the token spelling of the parameter
  form without changing this syntax family; the checker always consumes the
  expanded named form; TIR records the named form and the region that owns each
  reference; the E4 annotation corpus and the O-15 seeds and baseline exist
  before thresholds are frozen.
- Failure mode controlled: a reference whose lifetime validity depends on an
  undeclared inference rule, an elided signature that changes meaning when the
  borrow-check algorithm changes, an ambiguous output lifetime silently bound to
  one of two inputs, and second-class references slipping into the core memory
  model through the value-type experiment.

## Evidence link

- [The Rust Reference: Lifetime elision](https://doc.rust-lang.org/reference/lifetime-elision.html)
  — the restricted elision cases this record keeps only in their total,
  mechanical form.
- [Rust blog: Enabling the next iteration of the borrow checker on nightly](https://blog.rust-lang.org/2026/08/04/enabling-polonius-alpha-on-nightly/)
  — evidence that the borrow-check algorithm is still changing, so syntax must
  not be defined by it.
- [RustBelt: Securing the Foundations of the Rust Programming Language](https://plv.mpi-sws.org/rustbelt/popl18/paper.pdf)
  — machine-checked soundness proof for ownership and borrowing, with the
  conditions it places on low-level libraries.
- [The Austral Language Specification](https://austral-lang.org/spec/spec.html)
  — mandatory named region parameters and borrow-in-region blocks (alternative
  A2 arm).
- [Hylo Language Specification](https://hylo-lang.org/docs/reference/specification/)
  — mutable value semantics, non-lexical binding lifetimes and the escapability
  rule (alternative A3, bounded experiment only).
- [The Mojo Manual: Introduction to ownership](https://docs.modular.com/mojo/manual/values/ownership/)
  — last-use lifetimes and ASAP destruction (alternative A5).
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-05 blocked AC-03 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage B safety-foundation exit, the O-06 region and allocator decision and
the AC-12 benchmark definition. Closing O-05 unblocks those references: the
named lifetime-parameter baseline, restricted mechanical elision, expansion
before checking, algorithm-independent syntax and the bounded value-type MVS
experiment are fixed. The Stage B exit still requires the lifetime suites above
and the `E4` measurement on the O-15 corpus. O-06 is closed by
[DR-LDS-O06](DR-LDS-O06.md).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

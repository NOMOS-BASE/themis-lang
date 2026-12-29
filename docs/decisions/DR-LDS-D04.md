# DR-LDS-D04 — V1 memory model: repaired RC11-style axiomatic model with DRF-SC, two-tier atomic ordering, Tree Borrows aliasing family and task-boundary classification

```text
Record ID: DR-LDS-D04
Decision ID: D-04
Owning specification: THEMIS-LANG-LDS-001 §10, §19.2
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if experiment E6 shows a litmus outcome that the declared axiom set cannot explain or that an optimizer pass relies on a guarantee the chosen aliasing model does not provide, if a low-level operation or FFI wrapper cannot be checked against the declared model and version, if the closed V1 subset changes the atomic ordering surface, if a new Tree Borrows version invalidates the recorded model identity, or if the independent verifier cannot re-derive the Send/Sync-like task-boundary classification from TIR.
```

## Decision

Status change: OPEN -> DECIDED.

- **A repaired axiomatic memory model of the RC11 family is the V1 memory
  model.** The original C++11 axiomatic axioms are rejected: their SC semantics
  are unsound for the Power compilation scheme and admit out-of-thin-air
  reads. The model is the repaired RC11-style axiomatic model with sequenced
  (sequentially consistent), acquire, release and relaxed accesses, the SC
  order, the happens-before relation and the no-thin-air constraint. The exact
  model identity and version, with its proof or model-check artifact, are
  recorded in the TCB manifest (the TCB composition decision D-06 is separate
  and remains OPEN; this record states what the TCB row must name).
- **DRF-SC is the contract.** Race-free verified code is sequentially
  consistent: when a verified program has no data race under the declared
  happens-before definition, its observable behaviour is an interleaving of
  its sequential semantics. The guarantee is scoped to checked code in the
  declared subset, under the model and assumptions recorded in the TCB.
- **A racy non-atomic access is rejected, not given semantics.** A conflicting
  pair of non-atomic evaluations where at least one is a write is a data race;
  a program in the verified subset that contains such a race is rejected by
  the compiler and by the independent verifier, with a stable diagnostic
  naming the conflicting accesses. The model does not define a behaviour for
  racy non-atomic data: race is an error, not an undefined-but-compiled
  outcome.
- **Two-tier atomic ordering set.** The safe application subset admits exactly
  `SeqCst`, `Acquire`, `Release` and `AcqRel`. `Relaxed` is opt-in only, and
  only inside the declared low-level subset: a low-level operation declares the
  model and ordering it is checked against, its contract, and the litmus and
  model-check evidence that discharge the obligation; relaxed accesses outside
  that declaration are rejected. The full C++11 ordering set is not exposed
  directly in the verified subset; standalone fence operations and their
  forms are not in the safe application subset and belong to the declared
  low-level subset when admitted with evidence. TIR records the ordering of
  every atomic operation and the synchronization identity of every
  synchronization operation.
- **A named aliasing model and version sits in the TCB.** The aliasing model
  for low-level operations is the **Tree Borrows** family, with the model and
  version recorded in the TCB manifest and in the assurance artifact; a
  change of model or version is a TCB change requiring a new record. Tree
  Borrows is chosen because it replaces the Stacked Borrows stack with a tree,
  has a mechanized proof, and in its evaluation on the 30,000 most widely used
  Rust crates rejected 54% fewer test cases than Stacked Borrows, so it admits
  more real-world low-level code while keeping a formal model. Every low-level
  operation declares which model and version it is checked against; the
  optimizer's aliasing assumptions (for example a noalias or load/store
  reordering pass) are aligned with the declared model per pass under
  experiment E6. A foreign-function boundary carries a per-foreign-function
  contract stating what the model assumes across the boundary.
- **Shared references are immutable unless a declared interior-mutability
  marker is present.** A shared reference allows read access only, except
  through a pointee type that carries a declared interior-mutability marker
  with its own synchronization contract. **Unique references are exclusive:**
  a unique reference admits no other alias while it is live, and mutable
  access is through unique references or a declared synchronization
  abstraction. Ownership, move and named-region borrowing follow
  [DR-LDS-O05](DR-LDS-O05.md) and [DR-LDS-O06](DR-LDS-O06.md).
- **A `Send`/`Sync`-like capability classification at task boundaries.** A value
  crosses a task boundary only when the boundary's declared classification
  admits it: shared-immutable crossing requires the value to be safely
  shareable across tasks (the `Sync`-like class), and transferred ownership
  requires the value to be safely sendable to another task (the `Send`-like
  class). The classification is declared with the type and its interior
  mutability and synchronization structure, and is re-derivable by the
  independent verifier from TIR rather than trusted from the compiler. The
  task boundary itself is the structured scope of
  [DR-LDS-O10](DR-LDS-O10.md).
- **Evidence is labelled by kind.** Static verification or proof discharges
  race-freedom and DRF-SC claims within the declared model and scope. Bounded
  model checking (GenMC-style, loom-style) and sampled dynamic checks (Miri,
  ThreadSanitizer) are test evidence only; they are never recorded as a proof
  of race freedom or memory safety. Static analysis results that are
  conservative are `checked_static`, not `proven_static`. The TIR-to-checker
  lowering used for any tool is itself a TCB assumption and is recorded.

The owning specification §10 and §19.2, the Index §3 row D-04 and the open
decisions plan row D-04 are updated in the same change record.

## Alternatives

- **A1 — Full C++11 ordering set directly in the verified subset.** Trade-off:
  the widest atomic surface, but it multiplies the verified concurrency corpus
  for every ordering combination and exposes relaxed accesses to application
  code without the evidence obligation; the two-tier set keeps the safe surface
  small and requires evidence for `Relaxed`. Rejected for the verified subset.
- **A2 — `SeqCst` only with no fences.** Trade-off: the simplest possible
  concurrency surface and a small axiomatic model, but it excludes the
  acquire/release synchronization patterns that locks, queues and channels
  need, so standard-library primitives could not be written in the subset
  without an unverified boundary. Rejected; `Acquire`, `Release` and `AcqRel`
  are in the safe subset.
- **A3 — Original C++11 axioms.** Trade-off: already standardised and familiar,
  but the SC semantics are unsound for the Power compilation scheme and the
  axioms admit out-of-thin-air reads; a repaired model exists. Rejected.
- **A4 — Leave racy non-atomic access with undefined semantics.** Trade-off:
  matches C/C++ practice and lets the compiler ignore races, but the verified
  subset promises checked code and gives a race no behaviour instead of
  rejecting it, which weakens AC-03 and AC-10. Rejected; racy non-atomic access
  is rejected and the model does not give it semantics.
- **A5 — Stacked Borrows only.** Trade-off: an earlier model with a Coq
  mechanization, but it rejects far more real-world low-level code (Tree
  Borrows rejected 54% fewer test cases on 30,000 crates) and its stack shape is
  less permissive on common patterns. Rejected; Tree Borrows family is chosen.
- **A6 — No aliasing model, define aliasing "in words".** Trade-off: no model
  to maintain, but an informal prohibition list cannot be a verifier rule; the
  Rust Reference itself says the aliasing rules are not determined and its
  undefined-behaviour list is non-exhaustive. Rejected; a named model and
  version are required in the TCB.
- **A7 — Test and interpreter evidence only (Miri, loom, ThreadSanitizer).**
  Trade-off: cheap dynamic evidence without a model, but dynamic tools sample
  executions of bounded kernels and cannot establish universal race freedom;
  Miri does not cover foreign functions. Rejected; dynamic tools are test
  evidence, never proof.
- **A8 — Pony-style reference capabilities as the concurrency type system.**
  Trade-off: an established capability-based concurrency discipline, but it
  replaces the ownership/borrow baseline fixed by L-09 and the
  ownership-and-borrowing syntax of DR-LDS-O05/O06 with a different reference
  taxonomy. Rejected for V1; the Send/Sync-like classification is layered on
  ownership and borrowing.
- **A9 — Unchecked benign data races.** Trade-off: keeps some lock-free idioms
  in source, but the §6.2 obligation forbids data races in checked code and a
  benign-race exception is not statically decidable in the subset. Rejected.

## Test corpus

- Fixtures (created with the Stage B concurrency suites): the litmus suite
  required by experiment E6 — store buffering (SB), load buffering (LB),
  independent reads of independent writes (IR-1), two reads and two writes
  (2+2W) and write-read coherence (WRC) — each run for the declared safe
  ordering subset and for the low-level `Relaxed` declaration; a positive
  fixture for each safe ordering (`SeqCst`, `Acquire`, `Release`, `AcqRel`); a
  negative fixture for a `Relaxed` access outside the declared low-level
  subset; a negative fixture for a standalone fence in the safe subset; a
  negative fixture for a well-formed data race on non-atomic data (rejected,
  not compiled to undefined semantics); a positive fixture for race-free code
  exhibiting only sequential-consistent outcomes (DRF-SC); a negative
  fixture for a shared reference mutated without a declared interior-mutability
  marker; a positive fixture for a declared interior-mutability marker with a
  shared reference; a negative fixture for aliasing a unique reference; a
  negative fixture for crossing a task boundary with a value whose Send/Sync-like
  classification does not admit it; a positive fixture for each admitted
  classification at a task boundary; a fixture set for the optimizer alignment
  per pass (load/store reordering, noalias) enumerating which model guarantee
  each rewrite uses; an FFI boundary fixture with a per-function contract; an
  independent-re-derivation fixture whose TIR ordering, synchronization
  identity and classification metadata are fed to the verifier.
- Conformance test IDs: `MM-DRFSC-01` (race-free verified code is sequentially
  consistent), `MM-RACE-01` (racy non-atomic access rejected; no semantics),
  `MM-TIER-01` (safe subset `SeqCst`/`Acquire`/`Release`/`AcqRel` only;
  `Relaxed` rejected outside the declared low-level subset), `MM-LITMUS-01`
  (litmus suite SB, LB, IR-1, 2+2W, WRC against the declared model),
  `MM-MODEL-01` (model identity, version and proof artifact recorded in the
  TCB), `MM-ALIAS-01` (Tree Borrows model and version declared; every low-level
  operation declares its model), `MM-ALIAS-02` (shared reference immutable
  unless a declared interior-mutability marker; unique reference exclusive),
  `MM-SYNC-01` (Send/Sync-like classification at task boundaries, re-derivable
  from TIR), `MM-EVID-01` (evidence labelled by kind; Miri/GenMC/loom/TSan
  runs recorded as test evidence only), `MM-OPT-01` (optimizer pass alignment
  per pass), `MM-FFI-01` (per-foreign-function aliasing contract), and the
  experiment `E6`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the memory-model and concurrency suites run from the repository
  root once the parser, type checker, verifier, TIR atomic metadata and the E6
  checker prototype exist.

## Agent task benchmark

Source-facing: this decision fixes which atomic orderings an agent may write
directly, which aliasing and interior-mutability rules a concurrent program
must satisfy, and which data-race and boundary diagnostics an agent must
repair, so it carries a benchmark obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus plus the O-15 concurrency
  stratum if the corpus later includes concurrent tasks (as a supplementary
  measurement), and the litmus suite, alias/synchronization fixtures and small
  optimizer pass set of `E6` and the fixture set above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics (source-facing obligations, not measured yet): `E6` — pass/fail per
  litmus test in the SB, LB, IR-1, 2+2W and WRC suite against the declared
  model, the per-pass optimizer model guarantee map (load/store reorder,
  noalias), and the model plus version plus proof artifact recorded in the TCB;
  plus the per-feature agent first-pass verification rate, repair iterations
  for data-race, aliasing and task-boundary diagnostics, and the AC-12 metric
  set reported for the concurrency arm. No threshold is fixed here.
- Status: `E6` runs with the bounded model checker and the optimizer pass set;
  the corpus-level numbers run in the E18 pilot and are report-only until O-15
  freezes the thresholds after the pilot. No threshold is fixed in this record.

## Implementation cost

- Parser: low. No new syntax beyond the atomic operation forms with ordering
  annotations and the declared low-level and interior-mutability markers; exact
  token spelling belongs to grammar decision O-01.
- Compiler: high. Data-race detection and rejection over the declared
  happens-before relation, two-tier ordering enforcement (including rejecting
  `Relaxed` outside the declared low-level subset), shared-reference
  immutability with interior-mutability markers, unique-reference exclusivity,
  Send/Sync-like classification derivation and task-boundary checks, TIR
  emission of ordering and synchronization identity, and optimizer alignment
  with the declared model per pass under E6.
- Verifier: high. The verifier re-derives the race-freedom and DRF-SC checks,
  the ordering tier of every atomic operation and the task-boundary
  classification from TIR without trusting the compiler; it checks that
  evidence is recorded with its kind and that the model, version and proof
  artifact are present in the TCB manifest.
- Tooling: stable diagnostic codes for a data race with conflicting access
  locations, `Relaxed` outside the low-level subset, an unsupported fence
  form, mutation through a shared reference without a marker, aliasing of a
  unique reference, and a task-boundary classification violation; plus evidence
  labels distinguishing proof, static analysis, bounded model check and dynamic
  test observation.

## Correctness and safety analysis

Static analysis of the model choice, the DRF-SC contract, race rejection, the
two-tier ordering rule and the aliasing and classification rules, with test
observation planned on the litmus suite and the E6/E18 experiments.

- Scope: V1 memory model (RC11-family repaired axiomatic model), DRF-SC
  contract, rejection of racy non-atomic access, two-tier atomic ordering
  (`SeqCst`/`Acquire`/`Release`/`AcqRel` safe; `Relaxed` opt-in in the declared
  low-level subset with evidence), Tree Borrows aliasing family with model and
  version in the TCB, shared references immutable unless a declared
  interior-mutability marker, unique references exclusive, Send/Sync-like
  classification at task boundaries, and evidence labelling by kind. Task syntax
  and cancellation are governed by [DR-LDS-O10](DR-LDS-O10.md); lifetime and
  region syntax by [DR-LDS-O05](DR-LDS-O05.md) and
  [DR-LDS-O06](DR-LDS-O06.md); panic and termination by
  [DR-LDS-O09](DR-LDS-O09.md); the closed subset by
  [DR-LDS-O14](DR-LDS-O14.md); diagnostics by [DR-LDS-D12](DR-LDS-D12.md). The
  TCB composition (D-06), the compiler preservation mechanism (D-05) and the
  exact proof-object format (D-17) remain OPEN and are not fixed here; ARCH,
  ASSUR and TRANSLATION are not edited by this record.
- Observation: using a repaired RC11-style model removes the known SC unsoundness
  and thin-air defects of the original C++11 axioms while retaining the DRF-SC
  guarantee; rejecting a racy non-atomic access turns a race from an
  undefined-but-compiled outcome into a rejected program, so verified code has
  only sequential-consistent behaviours; the two-tier rule keeps the safe
  surface to four orderings and forces `Relaxed` and fence forms into a declared
  low-level subset with litmus and model-check evidence; naming Tree Borrows and
  its version in the TCB gives the optimizer a specific aliasing contract to be
  aligned with per pass, rather than an informal rule; and classifying values at
  task boundaries makes cross-task sharing and transfer statically checkable and
  re-derivable by the independent verifier. Evidence kind: static analysis of
  the rules against the cited primary sources, and bounded model checking as
  test evidence planned in E6; Miri, GenMC, loom and ThreadSanitizer outcomes
  are recorded as test evidence only.
- Assumptions: the grammar provides ordering annotations and the low-level and
  interior-mutability declarations (O-01, OPEN, within L-03); TIR records the
  ordering of every atomic operation, synchronization identity and task-boundary
  classification; the independent verifier exists before re-derivation is
  claimed; the model checker and optimizer pass set of E6 exist; every FFI
  wrapper carries its per-foreign-function contract; lowering TIR to the
  external checker is a declared TCB assumption.
- Failure mode controlled: a data race admitted to semantics, out-of-thin-air
  reads and SC unsoundness from the original C++11 axioms, `Relaxed` or fence
  forms leaking into the safe application subset, an optimizer rewrite that
  relies on a guarantee the aliasing model does not give, mutation through a
  shared reference without a marker, aliasing of a unique reference, a value
  crossing a task boundary without the required classification, and dynamic test
  results recorded as proof.

## Evidence link

- [Repairing Sequential Consistency in C/C++11 (RC11)](https://plv.mpi-sws.org/scfix/paper.pdf)
  — identifies the SC unsoundness of the original C++11 axioms, restores the
  DRF-SC guarantee and avoids out-of-thin-air reads; basis for the model choice.
- [ISO C++ working draft: [intro.races] Data races](https://eel.is/c++draft/intro.races)
  — definition of a data race through conflicting non-atomic evaluations and
  happens-before.
- [Tree Borrows (PLDI 2025)](https://research.ralfj.de/papers/2025-pldi-tree-borrows.pdf)
  — tree-shaped aliasing model with mechanized proof and 54% fewer rejected test
  cases than Stacked Borrows on 30,000 crates; basis for the chosen aliasing
  family.
- [Stacked Borrows (POPL 2020)](https://plv.mpi-sws.org/rustbelt/stacked-borrows/paper.pdf)
  — the rejected aliasing alternative A5.
- [The Rust Reference: Behavior considered undefined](https://doc.rust-lang.org/reference/behavior-considered-undefined.html)
  — the aliasing rules are not determined and the UB list is non-exhaustive;
  basis for rejecting A6.
- [The Rust Reference: Memory model](https://doc.rust-lang.org/reference/memory-model.html)
  — the memory model is incomplete and not fully decided in the reference
  language; basis for naming a model and version here.
- [RustBelt: Securing the Foundations of the Rust Programming Language](https://plv.mpi-sws.org/rustbelt/popl18/paper.pdf)
  — ownership and borrowing soundness conditional on low-level library
  contracts; background for the TCB and FFI contract requirement.
- [GenMC: A Model Checker for Weak Memory Models](https://plv.mpi-sws.org/genmc/cav21-paper.pdf)
  — stateless model checker for RC11, IMM and LKMM; basis for the E6 litmus
  suite as bounded model-check evidence.
- [Tokio loom: concurrency permutation testing](https://raw.githubusercontent.com/tokio-rs/loom/master/README.md)
  — bounded permutation testing under the C11 memory model; test evidence only.
- [Rust Miri: Undefined Behavior detection tool](https://raw.githubusercontent.com/rust-lang/miri/master/README.md)
  — dynamic UB detection on executed paths; test evidence only.
- [ThreadSanitizer wiki](https://github.com/google/sanitizers/wiki/ThreadSanitizer)
  — dynamic data race detector; test evidence only.
- [A Study of Undefined Behavior Across Foreign Function Boundaries in Rust Libraries](https://arxiv.org/abs/2404.11671)
  — 46 UB instances in 37 libraries, Miri does not cover foreign functions;
  basis for the per-foreign-function contract and the evidence-kind rule.
- [DR-LDS-O10](DR-LDS-O10.md) — structured task scope and cancellation.
- [DR-LDS-O05](DR-LDS-O05.md) and [DR-LDS-O06](DR-LDS-O06.md) — borrowing and
  region baseline referenced by the aliasing rules.
- [DR-LDS-O14](DR-LDS-O14.md) — the closed V1 subset with two-tier atomics and
  one declared aliasing model.
- [DR-LDS-D12](DR-LDS-D12.md) — diagnostics schema for the stable codes.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, D-04 blocked AC-03 and AC-10 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage B safety-foundation exit, the O-10 task-syntax dependency and the E6
litmus/aliasing experiment. Closing D-04 unblocks the RC11-style model with the
DRF-SC contract, rejection of racy non-atomic access, two-tier atomic ordering,
the Tree Borrows aliasing family with model and version in the TCB, shared
reference immutability with declared interior-mutability markers, unique
reference exclusivity, the Send/Sync-like task-boundary classification and the
evidence-kind rule. The Stage B exit still requires the litmus suite above, the
optimizer pass-alignment map, the FFI contract fixtures, the independent
verifier re-derivation fixture and the E6 experiment. The TCB composition
(D-06), the compiler preservation mechanism (D-05) and the formal proof logic
(D-17) remain OPEN. ARCH, ASSUR and TRANSLATION are not edited by this record.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

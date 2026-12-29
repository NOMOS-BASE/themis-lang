# DR-LDS-O10 — Structured scope as the only task-creation form, cooperative cancellation through an explicit token, detached tasks excluded

```text
Record ID: DR-LDS-O10
Decision ID: O-10
Owning specification: THEMIS-LANG-LDS-001 §10, §19.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the E18 structured-concurrency prototype shows that the declared syntax cost exceeds the O-15 repair budget, if the scope tree cannot be made visible to control-flow analysis, if long-lived agent tasks or hot-reload cannot be served by a reified named scope object or a declared unverified boundary without breaking reachability fail-closed unload, if a later proposal adds implicit detach or implicit cancellation, or if the memory-model record DR-LDS-D04 changes in a way that changes task-boundary classification.
```

## Decision

Status change: OPEN -> DECIDED.

- **One structured scope/task-group construct is the only task-creation form in
  the verified subset.** There is exactly one task-creation construct: a lexical
  scope/task-group block. No other form creates a task in checked code. A child
  task is spawned explicitly inside that scope block; there is no implicit task
  creation, no implicit thread start and no background spawn outside a scope.
- **Join at scope exit.** The scope cannot exit while a child it spawned is still
  running: scope exit joins every child task. There is no spawn-and-forget in
  checked code. Every spawned child handle is owned by the scope; it cannot
  escape the scope block.
- **Failure policy and timeout are declared in syntax.** The scope declaration
  carries an explicit failure policy and an explicit timeout as part of its
  syntax, not as runtime configuration. The failure policy names what happens to
  siblings when a child fails (for example fail-fast cancel-siblings or collect
  all results); the timeout names the scope deadline and its failure outcome.
  Omitting either is rejected with a stable diagnostic; there is no default
  failure policy and no unbounded timeout.
- **Cancellation is cooperative through an explicit token.** Cancellation is
  requested only through an explicit cancellation token threaded through the
  declared effect set and capability set of the functions and scopes that can
  observe it. A callee that does not declare the cancellation effect cannot be
  cancelled except at a cancellation checkpoint declared in its own effect set.
  Cancellation takes effect only at declared cancellation checkpoints (the
  analogue of await/yield points): each checkpoint is an explicit control-flow
  edge, locals live at the checkpoint are cleaned up by the language-defined
  cleanup rule, and linear values and capabilities are consumed or released at
  that edge under the cleanup and panic rules of [DR-LDS-O09](DR-LDS-O09.md).
  There is no implicit cancellation, no asynchronous preemption and no
  cancellation delivered at an undeclared program point.
- **Detached tasks are excluded from the verified subset.** No spawn-and-forget
  form exists in the verified subset. A task that must outlive its lexical scope
  is admitted only through one of two explicit routes: a declared unverified
  boundary whose contract is recorded in the TCB, or a reified named scope
  object. A reified named scope object carries an explicit handle with the same
  declared failure policy, timeout and cancellation token, is created and
  destroyed explicitly, and its lifetime is visible to the verifier.
- **Long-lived agent tasks and hot-reload (reference note on ARCH §11.3).** A
  long-lived agent task or a hot-reload path may need a reified named scope
  object because its lifetime is not bounded by one lexical block; the safe
  reclamation rule of [THEMIS-ARCH-LANG-001 §11.3](../../spec/architecture/themis-architecture-spec.md)
  requires that no stack frame, callback, thread, task, function reference or
  external handle can reach a generation before unload, so a long-lived task
  holds a declared handle that the reachability registry can enumerate. A
  detached task admitted through a declared unverified boundary is recorded as
  a TCB assumption. The architecture specification is not edited by this record.
- **The scope tree is visible to control-flow analysis and recorded in TIR.**
  The lexical nesting of scopes, every child spawn, the join point at scope
  exit, the declared failure policy and timeout, and every cancellation
  checkpoint and cancellation-delivery edge are recorded in canonical TIR so
  the independent verifier and the error-path coverage inventory can re-derive
  the scope tree without trusting the compiler (the cancellation-checkpoint and
  sibling-cancellation path categories are the ones the error-path coverage
  definition needs).
- **No hidden concurrency.** Task creation, join, cancellation request and
  cancellation delivery are all explicit in semantics; the exact ASCII token
  spelling of the scope block, spawn form, failure-policy values, timeout form
  and cancellation token stays with grammar decision O-01 (OPEN) under the
  ASCII-only source policy (§3.2). This record fixes the syntax family and the
  semantic obligations only.

The owning specification §10 and §19.1, the Index §3 row O-10 and the open
decisions plan row O-10 are updated in the same change record.

## Alternatives

- **A1 — Explicit spawn plus join handle with no scope.** Trade-off: familiar
  thread/join API and fewer syntax forms, but nothing binds the task lifetime to
  a lexical scope, so a missed join lets a task outlive its parent, the scope
  tree is not visible to control-flow analysis, and failure propagation and
  cancellation have no owner. Rejected; the structured scope is the only
  task-creation form.
- **A2 — Full async/await with detached tasks.** Trade-off: the most flexible
  and widely known surface, but detached tasks let lifetime escape the scope,
  add a runtime supervision problem and hide the task tree from the verifier;
  long-lived tasks would need a separate supervision layer. Rejected for the
  verified subset; a reified named scope object covers the long-lived case
  without detach.
- **A3 — Go-style `go` statement.** Trade-off: minimal syntax and a small
  runtime, but the task created by `go` can outlive its creator and there is no
  join, no declared failure policy and no cancellation token; the structured
  concurrency analysis shows this is the failure mode a scope prevents.
  Rejected.
- **A4 — Structured scope with implicit cancellation and a default failure
  policy.** Trade-off: shorter scope declarations, but hiding the failure policy
  and the timeout inside defaults contradicts the explicit-semantics principle
  and leaves an agent without a visible failure contract to repair. Rejected;
  failure policy and timeout are declared in syntax.
- **A5 — Preemptive (asynchronous) cancellation at arbitrary program points.**
  Trade-off: faster shutdown, but cancellation can interleave at any point,
  including while a linear value is held mid-operation, and no local cleanup
  rule can promise which values were consumed; cooperative cancellation at
  declared checkpoints makes delivery an explicit control-flow edge. Rejected;
  cooperative only.
- **A6 — Detached tasks allowed with runtime supervision.** Trade-off: simpler
  long-lived background work, but a supervised detached task outlives its
  lexical scope, its lifetime is invisible to the verifier and its failure and
  cleanup paths cannot be enumerated. Rejected; detach is admitted only through
  a declared unverified boundary or a reified named scope object.
- **A7 — Reified named scope object as the only task-creation form.** Trade-off:
  covers long-lived tasks uniformly, but a named scope object can be stored,
  passed and dropped in ways that hide the lexical join point from control-flow
  analysis and adds object lifetime reasoning to every concurrent program.
  Rejected as the only form; the lexical scope is the default and the reified
  named scope is the declared route for lifetime that exceeds one block.

## Test corpus

- Fixtures (created with the Stage B concurrency suites): a positive fixture for
  a lexical scope block that spawns two children and joins at scope exit; a
  positive fixture for each declared failure-policy value; a negative fixture
  for a scope declaration that omits its failure policy; a positive fixture for
  a declared timeout and a negative fixture for an unbounded scope; a positive
  fixture for cooperative cancellation delivered at a declared checkpoint and a
  negative fixture for a cancellation site that is not a declared checkpoint; a
  negative fixture for a scope that tries to let a child handle escape; a
  negative fixture for a spawn outside any scope and for an implicit thread
  start; a negative fixture for a detached-task form in the verified subset; a
  positive fixture for a reified named scope object with its handle, failure
  policy, timeout and cancellation token; a positive fixture for a long-lived
  task admitted through a declared unverified boundary; a fixture for a linear
  resource released at a cancellation checkpoint and a negative fixture for a
  linear value left unconsumed at a checkpoint; a TIR fixture whose scope tree,
  join point and cancellation checkpoint edges are re-derived by the
  independent verifier; a control-flow analysis fixture showing the scope tree
  is visible.
- Conformance test IDs: `TASK-SCOPE-01` (only one structured scope construct
  creates tasks; explicit child spawn inside the scope), `TASK-JOIN-01` (scope
  exit joins every child; child handle cannot escape), `TASK-POLICY-01` (failure
  policy and timeout declared in syntax; missing policy or timeout rejected),
  `TASK-CANCEL-01` (cooperative cancellation through an explicit token in the
  effect/capability set), `TASK-CHECKPOINT-01` (cancellation delivered only at a
  declared checkpoint; checkpoint is a control-flow edge), `TASK-CLEANUP-01`
  (cleanup rule and linear-resource handling at a cancellation checkpoint),
  `TASK-NO-DETACH-01` (detached tasks rejected in the verified subset),
  `TASK-BOUNDARY-01` (long-lived task only through a declared unverified
  boundary), `TASK-REIFIED-01` (reified named scope object with declared handle,
  policy, timeout and token), `TASK-TIR-01` (scope tree, join point and
  cancellation edges recorded in TIR and re-derived by the verifier), plus the
  structured-concurrency prototype of experiment E18.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the concurrency suites run from the repository root once the
  parser, type checker, verifier and TIR concurrency metadata exist.

## Agent task benchmark

Source-facing: this decision fixes the only task-creation form, the required
scope declaration fields (failure policy and timeout) and the cancellation
checkpoint vocabulary an agent must write and repair, so it carries a benchmark
obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata, plus the
  structured-concurrency prototype corpus with cancellation and
  failure-propagation tasks and the fixture set above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics (source-facing obligations, not measured yet): the structured
  concurrency prototype's cancellation and failure-propagation corpus pass
  rate; the syntax cost of the scope declaration (tokens per scope block for the
  failure policy, timeout and cancellation token); first-pass verification rate
  and repair iterations for concurrent tasks on the corpus; visibility of the
  scope tree in control-flow analysis; and the AC-12 metric set reported for the
  concurrency arm. No threshold is fixed here.
- Status: the prototype runs before the corpus-level numbers; the
  corpus-level runs occur in the E18 pilot and are report-only until O-15
  freezes the thresholds after the pilot. No threshold is fixed in this record.

## Implementation cost

- Parser: moderate. One scope/task-group block form with a declared failure
  policy, timeout and cancellation token, an explicit child-spawn form, a
  cancellation-checkpoint form and a reified named-scope declaration; exact
  token spelling belongs to grammar decision O-01.
- Compiler: high. Scope-tree construction, child-handle ownership and
  escape rejection, join-at-exit enforcement, failure-policy and timeout
  validation, cancellation effect/capability threading, checkpoint placement and
  cleanup at checkpoints, linear-resource handling across checkpoint edges,
  detection of detached-task and implicit-spawn forms, and TIR scope-tree
  emission.
- Verifier: high. The verifier re-derives the scope tree, the join point, the
  declared failure policy and timeout, the cancellation checkpoint edges and
  the checkpoint cleanup obligation from TIR without trusting the compiler.
- Tooling: stable diagnostic codes for a missing failure policy or timeout, a
  spawn outside a scope, an escaping child handle, a detached task, a
  cancellation site that is not a declared checkpoint, a missing cancellation
  effect or capability, and an unconsumed linear value at a checkpoint.

## Correctness and safety analysis

Static analysis of the structured-scope and cooperative-cancellation rules,
stated with scope and assumptions, with test observation planned on the
fixtures and the E18 prototype.

- Scope: the single task-creation form, explicit spawn and join-at-scope-exit,
  failure policy and timeout declared in syntax, cooperative cancellation
  through an explicit token and declared checkpoints, exclusion of detached
  tasks, reified named scope objects and declared unverified boundaries,
  scope-tree visibility in TIR. Atomic ordering and the memory model are
  governed by [DR-LDS-D04](DR-LDS-D04.md); panic and cleanup on the panic path
  by [DR-LDS-O09](DR-LDS-O09.md); regions and allocators by
  [DR-LDS-O06](DR-LDS-O06.md); the closed subset by
  [DR-LDS-O14](DR-LDS-O14.md); diagnostics by [DR-LDS-D12](DR-LDS-D12.md). The
  architecture specification is not edited here.
- Observation: because a child can be created only inside a scope block and the
  scope cannot exit before joining every child, no child task outlives its
  scope in checked code; because cancellation is delivered only at declared
  checkpoints, delivery is an explicit control-flow edge that the verifier and
  the control-flow analysis can enumerate, and cleanup and linear-resource
  consumption at that edge are checkable; because failure policy and timeout
  are declared in syntax, the failure and timeout paths exist in the scope
  declaration rather than in a runtime default; and because detached tasks are
  excluded, the only routes for a longer lifetime are a declared unverified
  boundary recorded in the TCB or a reified named scope object whose handle the
  reachability registry can enumerate. Evidence kind: static analysis of the
  rules, with test observation planned on the listed fixtures and the E18
  prototype.
- Assumptions: the grammar provides the scope block, spawn, failure-policy,
  timeout, cancellation-checkpoint and reified-scope forms (O-01, OPEN, within
  L-03); the effect and capability system can carry the cancellation token
  (the capability revocation model O-13 remains OPEN and is not fixed here);
  TIR records the scope tree, checkpoint edges and cleanup obligations; the
  independent verifier and the reachability registry of
  [DR-ARCH-D13](DR-ARCH-D13.md) exist before the re-derivation and unload
  claims are reported; the structured-concurrency prototype and corpus exist
  before thresholds are frozen in O-15.
- Failure mode controlled: a task outliving its creator, a spawn-and-forget
  form in checked code, a missing or defaulted failure policy or timeout, a
  cancellation delivered at an undeclared point or through an undeclared
  effect, a linear value left unconsumed at a cancellation checkpoint, and a
  scope tree hidden from control-flow analysis.

## Evidence link

- [Notes on structured concurrency, or: Go statement considered harmful](https://vorpus.org/blog/notes-on-structured-concurrency-or-go-statement-considered-harmful/)
  — why a task must not outlive its creator and how a lexical scope binds
  child lifetime; basis for the rejected alternative A3 and the structured
  scope.
- [Trio reference core: nurseries and cancel scopes](https://raw.githubusercontent.com/python-trio/trio/main/docs/source/reference-core.rst)
  — nurseries as the structured scope and cancel scopes with documented
  checkpoints: only a checkpoint can deliver cancellation.
- [Swift Evolution SE-0304: Structured Concurrency](https://github.com/swiftlang/swift-evolution/blob/main/proposals/0304-structured-concurrency.md)
  — parent task scope owns its children; cancellation is fully cooperative and
  synchronous and has no effect unless a task checks for it.
- [Tokio task module: cancellation at await points](https://raw.githubusercontent.com/tokio-rs/tokio/master/tokio/src/task/mod.rs)
  — cancellation takes effect at a yield/await point where local variables are
  destroyed; tasks that cannot be aborted. Basis for checkpoint cleanup and for
  the cancellation-point obligations.
- [THEMIS-ARCH-LANG-001 §11.3](../../spec/architecture/themis-architecture-spec.md)
  — safe reclamation requires that no thread, task or handle can reach a
  generation before unload; basis for the reified named scope reference note.
- [DR-LDS-O09](DR-LDS-O09.md) — panic and termination semantics and the
  cleanup-path obligations referenced at cancellation checkpoints.
- [DR-LDS-D04](DR-LDS-D04.md) — memory model, two-tier atomics and task-boundary
  classification.
- [DR-LDS-O14](DR-LDS-O14.md) — the closed V1 subset that excludes detached
  tasks.
- [DR-LDS-D12](DR-LDS-D12.md) — diagnostics schema for the stable codes.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-10 blocked AC-03 and AC-04 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage B safety-foundation exit, the O-10 structured-concurrency experiment
and dependency D-04. Closing O-10 unblocks the task-creation form, spawn and
join rule, failure policy and timeout declaration, cooperative cancellation
token and checkpoint vocabulary, detached-task exclusion, reified named scope
object and scope-tree visibility in TIR. The Stage B exit still requires the
concurrency suites above, the disclosed control-flow analysis fixture, the
independent verifier re-derivation fixture and the E18 structured-concurrency
prototype.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

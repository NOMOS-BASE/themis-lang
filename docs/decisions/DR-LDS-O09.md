# DR-LDS-O09 — Panic and termination semantics: three panic classes, abort by default, unwind only at declared boundary opt-in, live-linear panic rejected at compile time

```text
Record ID: DR-LDS-O09
Decision ID: O-09
Owning specification: THEMIS-LANG-LDS-001 §7.2, §19.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if experiment E18 shows strict option (b) forces a stdlib API count beyond the O-15 budget, if a runtime or FFI boundary cannot be served without mixing abort and unwind, if a later proposal widens the panic classes beyond three, or if an ASSUR revision changes the cleanup-path or runtime-check vocabulary this record supplies.
```

## Decision

Status change: OPEN -> DECIDED.

- **CLOSED panic classification with exactly three classes:** invariant
  violation, resource exhaustion, and explicit abort. No other panic cause is
  admitted; an implementation MUST NOT invent a fourth panic class.
- **ABORT IS THE DEFAULT termination behavior.** On a panic the process
  terminates without unwinding: the default path runs no user destructors, drops
  no linear values and releases no capabilities; resource release on the abort
  path falls to the host/OS. This matches the whole-unit property of the rustc
  `-C panic=abort` style.
- **Unwind is ONLY an explicit opt-in boundary contract.** A boundary (a module,
  an entry point, an FFI boundary or a declared panic-safety boundary) declares
  unwind as its boundary contract opt-in. There is no implicit unwinding and no
  catch/re-raise of the ordinary `Result` channel. Panic is never reachable from
  ordinary `Result` handling and is never carried on the `Result`/`Option`
  channel: panic and `Result` are disjoint paths; `Result` is expected failure,
  panic is a bug or an unrecoverable fault.
- **On the panic path no destructor cleanup is promised for linear values or
  capabilities.** With abort, release falls to the host/OS.
- **STRICT OPTION (b) IS SELECTED: a panic site reachable while a linear value or
  capability is live is a COMPILE-TIME ERROR**, statically rejected with a
  stable diagnostic naming the live linear value or capability and the panic
  site. This lifts Austral's return rule to the panic path. The declared-leak
  variant is NOT admitted and is explicitly rejected.
- **Every panic site and every runtime check has a declared termination behavior**
  (abort default, or the declared unwind boundary contract) and a traceable
  identifier. This gives the vocabulary ASSUR §14 requires for the "failure
  result or termination behavior" field without unwinding. ASSUR obligations are
  recorded here as reference notes only; ASSUR is not edited by this record.
- **Module/FFI boundary coherence rule** (the analogue of the rustc crate-graph
  abort rule): if any unit in the linked program or module graph is compiled or
  declared with abort termination, the whole program's termination behavior is
  abort. Mixing abort and unwind across a boundary is rejected at load time; the
  rule is declared and checked at module boundaries.
- **Runtime check failures (ASSUR §14).** Each runtime check names its failure
  result or termination behavior. Where a runtime check could fail with a live
  linear value, the check is statically made unreachable by rule or must exit
  through a non-panicking `Result` path. The count of V1 standard-library APIs
  needing `Result` instead of panic is measured in E18; it is an obligation and
  not a fixed number here.
- **Q-MEM-07 / ASSUR §5.1 cleanup-path dependence (reference note only).** The
  "statically knowable resource cleanup paths" property depends on this record:
  cleanup paths are knowable only for normal return and declared unwind opt-in
  boundaries. The abort path is documented as releasing nothing. This is a
  reference note only, with no edit to ASSUR.

The owning specification §7.2 and §19.1, the Index §3 row O-09 and the open
decisions plan row O-09 are updated in the same change record.

## Alternatives

- **A1 — Unwind-by-default Rust-style with destructor cleanup.** Trade-off:
  cleanup on panic, but cleanup can be broken by panicking destructors, invariant
  violations would run complex user code, and it is unsafe for a language with
  linear capabilities; rejected.
- **A2 — Backend decides termination strategy per build.** Trade-off: no source
  policy, but an agent cannot reason about program meaning and source semantics
  become non-deterministic across builds; rejected.
- **A3 — Allow panic while a linear value is live as a declared leak.** Trade-off:
  simpler stdlib, but leaks become reachable from panic and break the ASSUR §5.1
  statically knowable cleanup-path property; rejected as the declared-leak
  alternative to strict option (b).
- **A4 — Ordered cleanup pass before abort.** Trade-off: guaranteed cleanup on
  the panic path, but cleanup code itself runs in a possibly corrupted invariant
  state and needs its own panic-safety proof; rejected.
- **A5 — Exception channel carrying panic on `Result`.** Trade-off: one error
  channel, but LDS §7.1 keeps exceptions out and panic must never share the
  `Result` channel; rejected.

## Test corpus

- Fixtures (created with the Stage B termination suites): a negative corpus for a
  panic site reachable while a linear value is live; a negative corpus for a
  panic site reachable while a capability is live; negative fixtures for panic
  reachable through a branch and through a loop site; a positive fixture for a
  panic class in each of the three admitted classes and a negative fixture for an
  invented fourth class; an abort-default fixture asserting no unwinding and no
  destructor or drop run; an unwind fixture for a declared opt-in boundary
  contract and a negative fixture for implicit unwind; a fixture asserting panic
  never appears on the `Result`/`Option` channel; a boundary mixing fixture where
  abort and unwind are mixed across a module or FFI boundary and rejected at load
  time; a runtime-check attribution fixture asserting every runtime check names a
  failure result or termination behavior with a traceable identifier; a
  cleanup-path fixture showing cleanup is promised only on normal return and
  declared unwind opt-in boundaries.
- Conformance test IDs: `PAN-CLASS-01` (only three panic classes admitted),
  `PAN-ABORT-01` (abort default; no unwinding, no destructor/drop run),
  `PAN-UNWIND-01` (unwind only at declared opt-in boundary contract),
  `PAN-NO-RESULT-01` (panic never on the `Result`/`Option` channel),
  `PAN-LINEAR-01` (panic site reachable with live linear value or capability
  rejected at compile time), `PAN-CLEANUP-01` (no destructor cleanup promised on
  panic path), `PAN-BOUNDARY-01` (module/FFI abort coherence: mixing abort and
  unwind rejected at load time), `PAN-RTCHECK-01` (every runtime check names
  failure result or termination behavior with traceable identifier), plus the
  E18 API-count measurement.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the termination suites run from the repository root once the
  parser, type checker and TIR exist.

## Agent task benchmark

Source-facing: this decision fixes which panic sites are compile-time rejected
and which fallible APIs agents must handle through `Result`, so it carries a
benchmark obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus plus the panic/termination
  negative corpus and the fixture set above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics (source-facing obligations, not measured yet): the count of V1 and
  baseline library APIs that must return `Result` instead of a panic site under
  strict option (b), runtime-check failure attribution coverage, and the AC-12
  metric set. No threshold is fixed here.
- Status: the runs occur in the E18 pilot and are report-only until O-15 freezes
  the thresholds after the pilot. No threshold is fixed in this record.

## Implementation cost

- Parser: low. Three panic class names or forms and an optional declared boundary
  contract annotation on a module, entry point or FFI boundary.
- Compiler: moderate to high. Static reachability check for a panic site while a
  linear value or capability is live, abort/unwind boundary contract checking
  across the module graph, panic-class closed-set check, and runtime-check
  attribution with traceable identifiers.
- Verifier: moderate. The verifier re-derives the live-linear panic rejection and
  the abort/unwind boundary coherence from TIR and module metadata, and checks
  that panic never flows through the `Result`/`Option` channel.
- Tooling: stable diagnostic codes for live-linear panic, capability-live panic,
  invalid panic class, implicit unwind, abort/unwind boundary mixing and
  unattributed runtime check, naming the live value or capability, the panic site
  and the boundary (schema per [DR-LDS-D12](DR-LDS-D12.md)).

## Correctness and safety analysis

Static analysis of the closed panic classification, abort default, opt-in unwind
boundaries, strict option (b) and boundary coherence, stated with scope and
assumptions.

- Scope: panic classification, termination behavior (abort default, declared
  unwind opt-in), disjointness of panic and the `Result`/`Option` channel,
  compile-time rejection of panic with a live linear value or capability, runtime
  check termination vocabulary and module/FFI boundary coherence. Propagation and
  conversion are governed by [DR-LDS-O07](DR-LDS-O07.md) and
  [DR-LDS-O08](DR-LDS-O08.md); the closed subset by
  [DR-LDS-O14](DR-LDS-O14.md); diagnostics by [DR-LDS-D12](DR-LDS-D12.md);
  lifetime and region syntax by [DR-LDS-O05](DR-LDS-O05.md) and
  [DR-LDS-O06](DR-LDS-O06.md). ASSUR is not edited here.
- Observation: with abort as the default and no cleanup promised on the panic
  path, termination behavior is a whole-program property that needs no destructor
  guarantees; restricting unwind to declared boundary contracts removes implicit
  unwinding and keeps panic off the `Result` channel; and rejecting panic sites
  reachable with a live linear value or capability at compile time makes the
  linear guarantee hold on every path, including panic. Every runtime check names
  a failure result or termination behavior with a traceable identifier, so the
  ASSUR §14 field can be filled without unwinding. The abort coherence rule over
  the linked graph prevents a mixed abort/unwind program from claiming a cleanup
  promise it cannot keep. Evidence kind: static analysis of the rules, with test
  observation planned on the listed fixtures and the E18 measurement.
- Assumptions: the grammar provides the panic class forms and the boundary
  contract annotation; the type checker can compute whether a linear value or
  capability is live at a panic site; the module graph and linked units carry
  their declared termination behavior into TIR and module metadata; the E18
  runtime-check attribution fixtures and the API-count measurement exist before
  thresholds are frozen.
- Failure mode controlled: a fourth panic class invented by an implementation, an
  implicit unwind running destructors, panic carried on the `Result`/`Option`
  channel, a panic site reachable with a live linear value or capability, a
  mixed abort/unwind boundary, an unattributed runtime check, and cleanup promised
  on the abort path.

## Evidence link

- [The Rustonomicon: Unwinding](https://doc.rust-lang.org/nomicon/unwinding.html)
  — unwinding, abort and exception safety background for A1 and this record.
- [The Rustonomicon: Exception Safety](https://doc.rust-lang.org/nomicon/exception-safety.html)
  — why destructor cleanup on the panic path needs its own safety proof
  (alternative A1/A4).
- [Rustc: Codegen options](https://doc.rust-lang.org/rustc/codegen-options/index.html)
  — `-C panic` and the `panic=abort` whole-unit property (abort default and the
  boundary coherence rule).
- [The Austral Language Specification](https://austral-lang.org/spec/spec.html)
  — linear values cannot return while unconsumed; the return rule lifted to the
  panic path by strict option (b).
- [PanicFI: Understanding and Improving Panic Bugs](https://arxiv.org/abs/2408.03262)
  — evidence that panic paths carry bugs, background for the closed three-class
  classification and strict option (b).
- [Rust standard library: Panic](https://doc.rust-lang.org/std/panic/index.html)
  — `catch_unwind` and `resume_unwind`, background for the declared unwind
  boundary opt-in.
- [DR-LDS-O05](DR-LDS-O05.md) — lifetime/region syntax baseline referenced by
  the cleanup-path scope.
- [DR-LDS-O06](DR-LDS-O06.md) — region blocks and allocator values referenced by
  the cleanup-path scope.
- [DR-LDS-O07](DR-LDS-O07.md) — propagation desugaring, disjoint from panic.
- [DR-LDS-O08](DR-LDS-O08.md) — error conversion relation, disjoint from panic.
- [DR-LDS-O14](DR-LDS-O14.md) — V1 supported subset.
- [DR-LDS-D12](DR-LDS-D12.md) — diagnostics schema for the stable codes.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-09 blocked AC-06 and AC-09 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
(native execution terminates coherently), the Stage B exit, and the ASSUR §5.1
cleanup-path definition. Closing O-09 unblocks AC-06 and the Stage B error-model
exit, and fixes the vocabulary for runtime check termination behavior required by
ASSUR §14. The conformance suites, the E18 runtime-check attribution and the
stdlib API-count measurement are still required. ASSUR itself is not edited
here.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

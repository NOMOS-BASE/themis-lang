# DR-ARCH-D13 — Runtime-evolution levels in V1, swap contract and reloadable units

```text
Record ID: DR-ARCH-D13
Decision ID: D-13
Owning specification: THEMIS-ARCH-LANG-001 §11, §18, §19; THEMIS-LANG-LDS-001 §12, §19.2
Status: DECIDED
Gate: GATE-A (pulled from GATE-F)
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the two-generation prototype shows that the module boundary cannot carry the compiler, if the measured dispatch-indirection cost on ARM64 is not acceptable against the recorded threshold, or if the reachability registry cannot name every handle class that can reach a generation.
```

## Decision

Status change: OPEN -> DECIDED.

- All three levels, **hot-load, hot-reload and hot-swap**, belong to **V1**; no level is
  deferred to post-V1.
- The generation and swap contract is frozen from Slice 1: generation ID format, an
  external supervisor that observes generations, durable metadata for the current
  generation and the rollback target, and a migration contract that declares `forward`,
  `reverse` or `irreversible`.
- Slice 1 delivers hot-load and hot-reload with two generations `current` and `old`, an
  explicit generation ID and dispatch indirection.
- Hot-swap execution (process-generation replacement, state migration and the external
  supervisor) is implemented inside V1 at Slice 4, before V1 acceptance.
- Code and metadata are unloaded only when the reachability registry confirms that no
  stack frame, callback, thread, task, function reference or external handle can reach
  the old generation. Loading a third generation while the old one is still reachable
  fails closed; a purge-and-kill policy is prohibited.
- Change classification, body-only versus layout, export or signature change, is checked
  by the verifier and rejected with a stable error code rather than trusted from the
  compiler.
- The compiler and every standard-library module delivered in V1 are reloadable units
  under the same model.

The owning specification §18 and §19, the Index §2 and §3 rows and the open decisions
plan row D-13 are updated in the same change record. The standard-library cluster
delivery scope that D-13 also named is fixed by the V1 standard-library list of
[THEMIS-ARCH-LANG-001 §14](../../spec/architecture/themis-architecture-spec.md); every
module delivered in V1 is a reloadable unit.

## Alternatives

- **A1 — Only hot-load in V1, with reload and swap later.** Trade-off: the smallest
  runtime-evolution surface, but it contradicts the require-all-three direction and leaves
  the compiler unable to replace its own modules in the process. Rejected.
- **A2 — Hot-load and hot-reload in V1, with process-generation replacement after the
  core runtime.** Trade-off: the contract could be frozen while the execution waits, but
  the V1 profile would then ship without hot-swap and the generation-three behaviour and
  rollback target would stay untested until after V1. Rejected.
- **A3 — Hoist every runtime-evolution mechanism after the core runtime.** Trade-off: the
  core runtime is simpler, but generation IDs and dispatch indirection cannot be added to
  the ABI and TIR later without a breaking change. Rejected.
- **A4 — A BEAM-style purge on the third load, terminating processes still in old code.**
  Trade-off: a simple and proven code server, but it unloads code that is still reachable
  and violates the code-lifetime rule. Rejected.
- **A5 — Hot-replace structural changes in the same generation.** Trade-off: fewer
  generations coexist, but field, layout, export and signature changes cannot be
  validated or migrated safely in place; the JVM redefinition limits are the precedent.
  Rejected; such changes require a migration contract or a process-generation
  replacement.

## Test corpus

- Fixtures: a prototype with two active generations; small and large module signatures
  for the dispatch-indirection measurement; a migration-change corpus; a fattened frame
  and blocked-thread policy fixture; a rollback-after-migrated-state fixture; two module
  versions with overlapping implementations for the load-time coherence check.
- Conformance test IDs: `LOAD-01` (module loading with stable module ID, generation ID and
  versioned export table), `LOAD-02` (two generations current and old: a new call goes
  to the new generation while a live frame completes on the old one), `LOAD-03` (third
  load while old is reachable fails closed, no purge-kill), `LOAD-04` (unload only when
  the reachability registry confirms no frame, callback, thread, task, function reference
  or external handle), `LOAD-05` (body-only versus layout, export and signature change is
  rejected by the verifier with a stable error code), `MIG-01` (migration contract
  forward, reverse and irreversible validation before traffic moves), `SUP-01`
  (external supervisor process-generation replacement and rollback, with
  process-termination fault injection).
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of this
  decision; the runtime suites run from the repository root once the runtime exists.

## Agent task benchmark

`not_applicable`.

Reason: D-13 fixes the runtime-evolution levels of the V1 profile and the module, swap and
generation contract; it is measured by prototype microbenchmarks and the migration
corpus, and it adds no source syntax, diagnostic or repair surface of its own (the source
surface of module and generation constructs is governed by O-14). No source-facing agent
task benchmark exists, so the evidence used instead is the dispatch, reachability and
migration measurements and the load, coherence and rollback fixtures of Test corpus.

## Implementation cost

- Parser: none directly; the module, generation and export-table constructs are part of
  the supported-subset list under O-14.
- Compiler: every compiler pass and the compiler build itself sit behind the module
  boundary with a versioned export table and dispatch indirection; the dispatch load is
  one indirection per call site instead of a direct call.
- Verifier: a change-classification rule (body-only versus layout, export, signature)
  with stable error codes, and validation of the migration contract before traffic moves.
- Runtime: reachability registry, generation-ID allocator, module loader, migration
  contract validator and the external supervisor enter the trusted computing base and are
  listed in the TCB manifest.

## Correctness and safety analysis

Test observation on the prototype plus a static analysis of the swap contract, stated
with scope and assumptions.

- Scope: runtime-evolution levels in the V1 profile, the module and generation contract,
  safe reclamation, change classification and state migration. Language semantics of the
  three levels remain owned by [THEMIS-LANG-LDS-001 §12](../../spec/language/themis-language-design-spec.md).
- Observation: two generations with dispatch indirection let new calls enter the new
  generation while existing frames finish on the old one; a reachability registry that
  must confirm before unload removes the purge-kill failure mode; a verifier-checked
  change classification rejects structural changes instead of trusting the compiler; a
  declared `irreversible` flag keeps rollback fail-closed where reverse migration does
  not exist.
- Assumptions: every handle class that can reach a generation registers with the
  reachability registry; rollback cannot reverse arbitrary external side effects; the
  prototype measurement of dispatch indirection on Apple Silicon ARM64 is the threshold
  basis.
- Failure mode controlled: code is reclaimed while a frame, callback, thread, task,
  function reference or external handle can still execute it; a structural change is
  hot-reloaded in place; a third load silently terminates live users of the old
  generation.

## Evidence link

- [Erlang/OTP code loading](https://www.erlang.org/doc/system/code_loading.html) and the
  [kernel `code` module](https://www.erlang.org/doc/apps/kernel/code.html) — the two
  generation current and old model and the purge-kill warning.
- [JVM TI specification](https://docs.oracle.com/en/java/javase/21/docs/specs/jvmti.html)
  and [JEP 159](https://openjdk.org/jeps/159) — redefinition limits and per-kind
  unsupported-redefinition error codes.
- [Jvolve, PLDI 2009](https://www.cs.umd.edu/~mwh/papers/jvolve.pdf) and
  [Kitsune, OOPSLA 2012](https://cs.umd.edu/~mwh/papers/kitsune.pdf) — dynamic software
  updating, update points and the share of changes that needed a transform.
- [Hazard pointers](https://www.eecg.toronto.edu/~amza/ece1747h/papers/hazard_pointers.pdf)
  and [Read-Copy Update](https://www.eecg.toronto.edu/~amza/ece1747h/papers/rcu.pdf) —
  safe reclamation without a tracing collector.
- [Erlang/OTP supervisor behaviour](https://www.erlang.org/doc/system/sup_princ.html) —
  restart intensity and period, escalation to a parent supervisor.
- [Blue-green deployment, M. Fowler](https://martinfowler.com/bliki/BlueGreenDeployment.html)
  — traffic switch, rollback limits and schema compatibility.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is
blocked by D-13. The decision unblocks the Stage A1 runtime-evolution foundation and the
Stage F supervisor, process-generation replacement and state migration work packages, and
removes the GATE-F block on the compiler self-replacement goal.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.

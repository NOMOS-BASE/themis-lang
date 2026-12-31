# Themis Language Standard Library, version 0.0.1

## Companion artifact: part 1, the six foundation clusters of the V1 standard library

**Document ID:** THEMIS-STDLIB-001  
**Version:** 0.0.1  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §11 and THEMIS-ARCH-LANG-001 §14 (part 1: foundation clusters)  
**Date:** 31 December 2026  
**Owner:** Language Design and Architecture ([THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md))  
**Decision records:** [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md), [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md), [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md), [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md), [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md)  
**Work package:** WP-22 of the [build plan](../../docs/plan/build-plan.md)

## 0. Authority and scope

This document is the versioned normative companion artifact for the standard library required by [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) and divided into clusters by [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md). The requirement source is the list of core primitives that the standard library MUST provide in [THEMIS-LANG-LDS-001 §11] (bullets "Core types and collections" through "Networking and HTTP"), and the cluster division is the thirteen-cluster list of [THEMIS-ARCH-LANG-001 §14]. The reloadable-unit rule for every standard-library module delivered in V1 is stated by [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) and repeated by [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md).

Version 0.0.1 is **part 1** of this artifact and covers exactly the six foundation clusters assigned to WP-22 by the build plan:

- **§2** Core and collections.
- **§3** Memory and allocators.
- **§4** Sync and task.
- **§5** Time.
- **§6** Logging and tracing.
- **§7** Test and introspection.

Scope limits of part 1:

- Part 1 does **not** define the API of the remaining seven clusters: Filesystem, Process and OS, Crypto (WP-23); Network transport, Network protocols, HTTP framework (WP-24); and Agent SDK (WP-25). Those clusters are published by later parts of this same artifact and this version MUST NOT be read as an API definition for them. The network API MUST set of [THEMIS-LANG-LDS-001 §11] (streaming, cancellation, timeouts, pooling, body limits, certificate verification by default, graceful shutdown) is out of scope of part 1.
- Part 1 defines no source syntax, no TIR field, no diagnostic record and no machine-readable schema file. Module identifiers, error codes and conformance IDs defined here are normative names for implementation and fixtures; the companion artifact owns them.
- Where this artifact and an owning specification differ, the owning specification wins. In particular, language semantics remain owned by [THEMIS-LANG-LDS-001], the cluster division and runtime evolution remain owned by [THEMIS-ARCH-LANG-001], the capability model remains owned by [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), and the system error diagnostic registry remains owned by [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md).

Authority boundaries:

- [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) owns the reloadable-unit model: module ID, generation ID, two-generation `current` and `old` contract, dispatch indirection, reachability-guarded unload and the conformance IDs `LOAD-01` to `LOAD-05`. This artifact applies that model to standard-library modules and defines no second module model.
- [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) owns the requirement that the standard library provides the core primitives named above. Delivery phasing is owned by the build plan work packages WP-22 to WP-25, not by §11.
- [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) owns the capability grant, attenuation and revocation model; [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md) owns the aliasing model, the atomic ordering set and the verified concurrency subset; [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) owns the structured task scope; [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md) owns region and allocator syntax; [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md) owns the generation-scoped arena lifetime and the prohibition of runtime ownership and reference counting. This artifact consumes that vocabulary and does not redefine it.
- [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) owns the closed diagnostic code registry. The error codes of §2 to §7 are standard-library result codes returned through `Result`, not compiler diagnostic codes, and MUST NOT collide with the registry.

## 1. Common conventions for every standard-library module

These conventions apply to every module listed in §2 to §7. Every MUST in this section traces to one of [THEMIS-LANG-LDS-001 §11], [THEMIS-ARCH-LANG-001 §14, §18] or [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md); a rule that is a choice of this artifact is labelled "design choice of this artifact" with its reason and reopening condition.

### 1.1 Module identity and metadata

- Every standard-library module is identified by a stable module ID (§1.2), a generation ID and a versioned export table, and is a reloadable unit under the model of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) (DR-ARCH-D13 line 35: "The compiler and every standard-library module delivered in V1 are reloadable units under the same model."; repeated in [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md)).
- A module MUST carry the three metadata facts `module_id`, `generation_id` and `export_table` at load time, because `LOAD-01` of DR-ARCH-D13 is the conformance ID for module loading with a stable module ID, a generation ID and a versioned export table.
- The export table is versioned per module; a reload or swap of a standard-library module follows the two-generation `current` and `old` contract and the change classification of DR-ARCH-D13. A body-only change is reloadable in place; a layout, export or signature change MUST be rejected with a stable error code by the verifier rather than hot-reloaded in place. This artifact does not restate the contract of DR-ARCH-D13.
- Every module is delivered as a reloadable unit in the sense that it passes the `LOAD-01` to `LOAD-05` fixture expectations of §1.5 and of DR-ARCH-D13.

### 1.2 Module and API naming

- Design choice of this artifact: a module ID has the form `std.<area>.<name>` where `<area>` and `<name>` are lower_snake_case segments that match the canonical identifier naming policy of [DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md). Reason: a dotted path keeps the standard-library namespace separate from package modules and makes the cluster readable from the name. Reopening condition: an implementation finding that the module path form conflicts with the module identifier rules of the TIR schema or of the package manifest.
- Design choice of this artifact: exported functions and types use lower_snake_case and an exported operation name states its failure in the return type. Reason: consistent with the identifier policy and the explicit `Result` and `Option` error model of [THEMIS-LANG-LDS-001 §7.1](../language/themis-language-design-spec.md). Reopening condition: a language-level naming rule that supersedes DR-LDS-O02.
- The `std.` prefix is reserved to this artifact. No other artifact, package or application module may define a module ID under `std.`.

### 1.3 Error-code convention

- Standard-library error codes are a closed namespace owned by this artifact: `STD-E-<AREA>-NN`, where `<AREA>` is the cluster code of §2 to §7 (`COR`, `MEM`, `SYN`, `TIM`, `LOG`, `TST`) and `NN` is a two-digit ordinal. Codes are unique within the artifact and additive-only across artifact versions; a code is never reused with a different meaning.
- Design choice of this artifact: standard-library failures are returned as explicit `Result` values with one of these codes, never as a panic. Reason: the explicit `Result` and `Option` error model of [THEMIS-LANG-LDS-001 §7.1] and the rule that panic is reserved to the three panic classes of [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md). Reopening condition: a panic-class assignment for a standard-library failure chosen by a later decision record.
- The `STD-E-` namespace MUST NOT overlap the diagnostic code registry of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md). Cross-check: the `codes[].code` set of `spec/diagnostics/registry.json` (registry version 0.0.4, 120 codes) shares no code with the `STD-E-*` codes of this artifact. The check is a set intersection in the conformance review of this artifact.
- Every cluster section carries the closed error table `CODE | meaning | condition`. A condition that is not listed returns the closest matching listed code or is a defect.

### 1.4 Capability and effect declaration

- A foundation module of part 1 declares **no OS capability requirement**. Read against the capability model of [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), a module that needs a host service (a clock reading, a log sink, an allocator backing store) receives it as an explicit parameter or an explicit grant passed by the caller; the module performs no ambient acquisition.
- Design choice of this artifact: no foundation module requires an OS capability because the host-facing clusters (Filesystem, Process and OS, Crypto, Network) arrive in WP-23 and WP-24 and are the first clusters expected to request capabilities. Reopening condition: an implementation finding that a foundation primitive cannot be supplied by an explicit parameter without an ambient capability; the exception is then recorded in the affected cluster section and reported to the owning decision record.
- Every module MUST declare its effect set and capability requirements explicitly in its load-time metadata. A module whose metadata omits the declaration is not a valid reloadable unit of this artifact.
- An operation that allocates takes an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)). An operation that waits on or cancels tasks uses the structured scope, timeout and cancel token of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md).

### 1.5 Conformance IDs and fixture rule

- Conformance IDs follow the scheme `STD-<AREA>-NN`, where `<AREA>` is the cluster code (`COR`, `MEM`, `SYN`, `TIM`, `LOG`, `TST`) and `NN` is a two-digit ordinal. Design choice of this artifact: the scheme mirrors the error-code area codes so that a fixture and its expected error code stay in the same cluster namespace. Reopening condition: a cross-artifact conformance-ID registry introduced by a later decision record.
- Every module of §2 to §7 MUST have at least one positive fixture, at least one negative fixture and at least one reloadable-unit fixture. This is the WP-22 exit criterion of the [build plan](../../docs/plan/build-plan.md) (WP-22 exit criteria: every module has at least one positive fixture and at least one negative fixture, and passes `LOAD-01` to `LOAD-05`).
- The reloadable-unit fixture expectation for every module is the five fixtures `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md): `LOAD-01` load with stable module ID, generation ID and versioned export table; `LOAD-02` two generations `current` and `old` with a new call entering the new generation while a live frame completes on the old one; `LOAD-03` a third load while the old generation is still reachable fails closed with no purge-kill; `LOAD-04` unload only when the reachability registry confirms no frame, callback, thread, task, function reference or external handle reaches the old generation; `LOAD-05` a layout, export or signature change is rejected by the verifier with a stable error code.
- A negative fixture asserts that the declared error code in the cluster error table is returned, not a trap. A positive fixture asserts the happy path and its result shape.

### 1.6 Traceability of MUST statements

Every MUST in this artifact cites its source: a section and bullet of [THEMIS-LANG-LDS-001 §11], [THEMIS-ARCH-LANG-001 §14] or [§18], or [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md). A rule that is not required by those sources is marked "design choice of this artifact" with its reason and reopening condition (§1.2 to §1.5). No MUST is invented outside those sources without that label.

## 2. Core and collections

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Core types and collections"; [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Core and collections".

### 2.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.core.types` | Core and collections | Core value types, conversions and comparison primitives over the core types of [THEMIS-LANG-LDS-001 §4.1](../language/themis-language-design-spec.md) | none | yes |
| `std.core.collections` | Core and collections | Sequence, map and set collections with an explicit allocator parameter | none | yes |

### 2.2 API surface requirements

- MUST provide the core types and the collection primitives named by the bullet "Core types and collections" of [THEMIS-LANG-LDS-001 §11]. The concrete collection families are fixed by this artifact as sequence, map and set (design choice of this artifact; reason: the minimal families that satisfy the LDS bullet and can be fully exercised in part 1; reopening condition: an owning specification that names additional families).
- MUST make every collection operation that allocates take an explicit allocator parameter ([THEMIS-LANG-LDS-001 §6.4]; [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)). No collection acquires memory ambiently.
- MUST return failure as an explicit `Result` value with a code of §2.3, and MUST NOT abort on a bounds or allocation failure (tie to [THEMIS-LANG-LDS-001 §7.1] error model; design choice of this artifact for the exact failure channels; reopening condition: a panic-class assignment of a later decision record).
- MUST expose a length and an emptiness query and an indexed access returning `Option` or `Result` on every sequence family (design choice of this artifact; reason: needed to make the out-of-range negative fixture of §2.5 observable; reopening condition: none recorded).

### 2.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-COR-01` | collection index out of bounds | indexed access with index at or beyond the collection length |
| `STD-E-COR-02` | allocation failed | the caller-supplied allocator reports that it cannot satisfy the request |
| `STD-E-COR-03` | key not found | lookup of an absent key in a map or set |
| `STD-E-COR-04` | invalid range | a slice or subrange with start after end or end beyond the length |

### 2.4 Capability and effect requirements

No OS capability is required (§1.4). The modules declare no capability requirement; the allocator is an explicit parameter. An operation that reads or writes a collection takes its memory effects from the allocator and region parameters of its signature.

### 2.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-COR-01` | positive: core type conversions and comparisons over the core types |
| `STD-COR-02` | positive: sequence, map and set operations with an explicit allocator |
| `STD-COR-03` | negative: out-of-bounds index returns `STD-E-COR-01`, absent key returns `STD-E-COR-03`, invalid range returns `STD-E-COR-04` |
| `STD-COR-04` | reloadable: both modules pass `LOAD-01` to `LOAD-05` of DR-ARCH-D13 |

## 3. Memory and allocators

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Memory and allocators"; [THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md); [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Memory and allocators".

### 3.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.mem.allocator` | Memory and allocators | Explicit allocator interface and the caller-supplied allocator types used by collections | none | yes |
| `std.mem.region` | Memory and allocators | Region and arena handles with generation-scoped lifetime | none | yes |

### 3.2 API surface requirements

- MUST provide an explicit allocator interface (allocation and release of a sized and aligned block) that collection operations consume, carrying the explicit-allocator model of [THEMIS-LANG-LDS-001 §6.4] and [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md).
- MUST provide region and arena allocation handles whose lifetime is the lexical region or the module generation, under the generation-scoped arena lifetime of [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md). The reachability registry of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) is the only release gate; this artifact defines no release API that bypasses it.
- MUST NOT introduce runtime ownership, reference counting or a tracing garbage collector (L-10 of [THEMIS-LANG-LDS-001 §18]; [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md)). No allocator or region handle carries a reference-count operation.
- MUST report allocation and region failure as an explicit `Result` value with a code of §3.3 (design choice of this artifact; reason: the explicit error model of [THEMIS-LANG-LDS-001 §7.1]; reopening condition: none recorded).
- Design choice of this artifact: a swap that would change the lifetime of an existing value across a generation boundary is rejected fail-closed by the allocator metadata check as well as by the verifier; reason: [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md) and `LOAD-05` of DR-ARCH-D13; reopening condition: a later decision record on generation-boundary lifetime.

### 3.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-MEM-01` | allocation failed | the backing allocator cannot satisfy the requested size |
| `STD-E-MEM-02` | invalid alignment | a requested alignment is not supported by the allocator |
| `STD-E-MEM-03` | handle no longer live | use of a region or arena handle after release or outside its generation |
| `STD-E-MEM-04` | region capacity exceeded | the allocation would exceed the declared region or arena limit |

### 3.4 Capability and effect requirements

No OS capability is required (§1.4); the backing store is supplied by the caller as an explicit allocator. The effect declaration names allocation and region effects only.

### 3.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-MEM-01` | positive: allocate and release through the allocator interface with a valid alignment |
| `STD-MEM-02` | positive: region and arena allocation with the lexical and generation lifetime |
| `STD-MEM-03` | negative: unsupported alignment returns `STD-E-MEM-02`, exhausted region returns `STD-E-MEM-04`, use after release returns `STD-E-MEM-03` |
| `STD-MEM-04` | reloadable: both modules pass `LOAD-01` to `LOAD-05`, including the fail-closed refusal of a third load while the old generation is reachable |

## 4. Sync and task

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Synchronization and tasks"; [THEMIS-LANG-LDS-001 §6.2; §10](../language/themis-language-design-spec.md); [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md); [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Sync and task".

### 4.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.sync.atomic` | Sync and task | Two-tier atomic operations and the closed atomic ordering set of the memory model | none | yes |
| `std.sync.task` | Sync and task | Structured task scope, child task spawn and join, cancel token and timeout | none | yes |

### 4.2 API surface requirements

- MUST provide the synchronization primitives over the two-tier atomic operations and the atomic ordering set of [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md); the ordering set is owned by DR-LDS-D04 and not restated here ([THEMIS-LANG-LDS-001 §6.2; §10]).
- MUST provide the structured task scope with failure policy, timeout, cancel token, child task and join marker of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) (the grammar v1.1 structured scope syntax).
- MUST let a value cross a task boundary only when the declared `Send`/`Sync`-like classification admits it, with the classification re-derivable from TIR ([THEMIS-LANG-LDS-001 §6.2], aliasing and cross-task classification).
- MUST observe cancellation at declared cancellation points and report cancellation, timeout and child failure as explicit `Result` codes of §4.3 (design choice of this artifact; reason: explicit error model of [THEMIS-LANG-LDS-001 §7.1] and the cancel token of DR-LDS-O10; reopening condition: a later decision on the task runtime).
- Design choice of this artifact: the task runtime surface in part 1 is the structured scope only; detached tasks and an executor configuration are left to a later part. Reason: [THEMIS-LANG-LDS-001 §10] fixes the structured scope family and states that the exact async surface beyond it remains open; reopening condition: closure of the open async surface item.

### 4.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-SYN-01` | operation cancelled | a wait or task operation observes a cancelled cancel token |
| `STD-E-SYN-02` | child task failed | a joined child task ended in failure and the scope failure policy propagates it |
| `STD-E-SYN-03` | scope timeout expired | a scope or wait exceeds its declared timeout |
| `STD-E-SYN-04` | task boundary rejected | a value crosses a task boundary without the declared `Send`/`Sync`-like classification |
| `STD-E-SYN-05` | try-lock would block | a non-blocking acquisition cannot proceed at this point |

### 4.4 Capability and effect requirements

No OS capability is required (§1.4); the task runtime is supplied by the host runtime and selected by the caller. The effect declaration names the concurrency effects of the module; the verified concurrency subset is owned by [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md).

### 4.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-SYN-01` | positive: atomic operations across the declared ordering set |
| `STD-SYN-02` | positive: structured scope with spawn, join, cancel token and timeout |
| `STD-SYN-03` | negative: cancelled token returns `STD-E-SYN-01`, scope timeout returns `STD-E-SYN-03`, rejected cross-task value returns `STD-E-SYN-04` |
| `STD-SYN-04` | reloadable: both modules pass `LOAD-01` to `LOAD-05`; a live frame on the old generation completes while new calls enter the new generation |

## 5. Time

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Time and clocks"; [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Time".

### 5.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.time.clock` | Time | Durations, monotonic instants, wall-clock readings and deadline arithmetic | none | yes |

### 5.2 API surface requirements

- MUST provide a duration type, a monotonic clock reading and a wall-clock reading, satisfying the bullet "Time and clocks" of [THEMIS-LANG-LDS-001 §11].
- MUST NOT let the monotonic clock go backwards; elapsed time is measured only on the monotonic clock (design choice of this artifact; reason: a monotonic reading is the only basis for timeouts and deadlines of [THEMIS-LANG-LDS-001 §11] network MUST set; reopening condition: an owning specification that fixes clock semantics).
- MUST express deadlines as an instant plus a duration so that the structured task scope timeout of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) and later network timeouts consume the same time types (design choice of this artifact; reason: one time vocabulary across clusters; reopening condition: none recorded).
- MUST report clock unavailability and arithmetic overflow as explicit `Result` codes of §5.3 (design choice of this artifact; reason: explicit error model; reopening condition: none recorded).

### 5.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-TIM-01` | clock unavailable | the host clock supplied to the module cannot provide a reading |
| `STD-E-TIM-02` | invalid duration | a negative duration or a duration outside the supported range |
| `STD-E-TIM-03` | deadline overflow | deadline or elapsed-time arithmetic overflows the instant range |

### 5.4 Capability and effect requirements

No OS capability is required (§1.4); the clock is supplied by the caller as an explicit parameter. The effect declaration names the clock-reading effect only.

### 5.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-TIM-01` | positive: monotonic reading and duration arithmetic without regression |
| `STD-TIM-02` | negative: clock unavailable returns `STD-E-TIM-01`, negative duration returns `STD-E-TIM-02`, overflow returns `STD-E-TIM-03` |
| `STD-TIM-03` | reloadable: the module passes `LOAD-01` to `LOAD-05` |

## 6. Logging and tracing

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Logging and tracing"; [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Logging and tracing".

### 6.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.log.trace` | Logging and tracing | Structured log records, trace spans and a caller-supplied sink | none | yes |

### 6.2 API surface requirements

- MUST provide structured log records (severity, event, fields) and trace span records, satisfying the bullet "Logging and tracing" of [THEMIS-LANG-LDS-001 §11].
- MUST take the log sink as an explicit parameter or explicit grant; no global or ambient sink exists (design choice of this artifact; reason: the no-ambient-capability rule of §1.4; reopening condition: a decision record that introduces a runtime sink).
- MUST scope a trace span to a structured task scope and propagate span context explicitly across task boundaries (design choice of this artifact; reason: [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) structured scope and the cross-task classification of [THEMIS-LANG-LDS-001 §6.2]; reopening condition: none recorded).
- MUST report a rejected record, an invalid field name or a closed span as explicit `Result` codes of §6.3 (design choice of this artifact; reason: explicit error model; reopening condition: none recorded).

### 6.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-LOG-01` | sink rejected record | the supplied sink reports that it cannot accept the record |
| `STD-E-LOG-02` | invalid log record | an invalid severity or a malformed field name in the record |
| `STD-E-LOG-03` | span not active | a span operation on a span that was never started or is already closed |

### 6.4 Capability and effect requirements

No OS capability is required (§1.4); the sink is supplied by the caller as an explicit parameter. The effect declaration names the logging and tracing effects only.

### 6.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-LOG-01` | positive: structured log record and trace span through a caller-supplied sink |
| `STD-LOG-02` | negative: rejecting sink returns `STD-E-LOG-01`, invalid record returns `STD-E-LOG-02`, closed span returns `STD-E-LOG-03` |
| `STD-LOG-03` | reloadable: the module passes `LOAD-01` to `LOAD-05` |

## 7. Test and introspection

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Testing and introspection"; [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Test and introspection".

### 7.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.test.introspect` | Test and introspection | Test case declaration, assertions with structured outcomes, and module metadata introspection | none | yes |

### 7.2 API surface requirements

- MUST provide test case declaration and assertion primitives whose outcomes are structured records, alongside introspection of module metadata, satisfying the bullet "Testing and introspection" of [THEMIS-LANG-LDS-001 §11].
- MUST let a failed assertion report `expected`, `actual` and the assertion location in a structured result rather than aborting the process (design choice of this artifact; reason: an agent-facing test surface must be machine-readable; reopening condition: none recorded).
- MUST expose read-only introspection of the `module_id`, `generation_id` and `export_table` metadata of a loaded module required by §1.1 and [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) (design choice of this artifact; reason: introspection must observe the reloadable-unit metadata of the same module model; reopening condition: none recorded).
- MUST report assertion failure, invalid test declaration and unavailable introspection as explicit `Result` codes of §7.3 (design choice of this artifact; reason: explicit error model; reopening condition: none recorded).

### 7.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-TST-01` | assertion failed | an assertion on expected and actual values does not hold |
| `STD-E-TST-02` | invalid test declaration | a test case with a duplicate name or an unsupported declaration form |
| `STD-E-TST-03` | module metadata unavailable | introspection of a module that is not loaded or whose generation is not reachable |

### 7.4 Capability and effect requirements

No OS capability is required (§1.4). Introspection reads the load-time metadata declared in §1.1 only; it acquires no host service.

### 7.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-TST-01` | positive: passing assertion and read-only module metadata introspection over `module_id`, `generation_id` and `export_table` |
| `STD-TST-02` | negative: failed assertion returns `STD-E-TST-01`, invalid declaration returns `STD-E-TST-02`, unavailable metadata returns `STD-E-TST-03` |
| `STD-TST-03` | reloadable: the module passes `LOAD-01` to `LOAD-05` |

## 8. Limitations and open items

Part 1 limitations and open items are stated here; no open decision row is created in [THEMIS-INDEX-001 §3](../documentation-index.md).

- **Cluster coverage.** Part 1 covers the six foundation clusters only. The seven clusters of WP-23 (Filesystem, Process and OS, Crypto), WP-24 (Network transport, Network protocols, HTTP framework) and WP-25 (Agent SDK) are published by later parts of this artifact; this version defines no API for them and MUST NOT be cited for them.
- **Module inventory is additive-only.** The concrete module list of §2 to §7 (nine modules) is a design choice of part 1 with the minimum fixed by the WP-22 exit criterion "every cluster has at least one module" ([build plan](../../docs/plan/build-plan.md)). Later versions may add modules to a foundation cluster without changing a published module ID or error code; removing or renaming a published module ID requires a new version with a recorded compatibility note.
- **Collection family list.** The collection families fixed in §2.2 (sequence, map, set) are a design choice of this artifact; the owning specification names only "core types and collections".
- **Clock semantics.** The monotonic and wall-clock rules of §5.2 are a design choice of this artifact; no owning specification fixes clock semantics beyond the bullet "Time and clocks" of [THEMIS-LANG-LDS-001 §11].
- **Task runtime surface.** The task runtime surface is limited to the structured scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md); the exact async surface beyond the scope family and the concrete task runtime implementation remain open in [THEMIS-LANG-LDS-001 §10] and [§19](../language/themis-language-design-spec.md), and are left for a later part.
- **No machine-readable record.** Part 1 publishes no JSON schema file and no check tool: no machine-readable record is defined in this version. A later part decides whether a machine-readable module-inventory or error-code record is published.
- **Error codes are result codes.** The `STD-E-*` codes are returned through `Result`; they are not compiler diagnostic codes and are not added to the diagnostic registry of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md).
- **Gate status.** Publishing part 1 of this artifact does not pass GATE-13; GATE-13 passes only when every exit criterion of WP-22, WP-23, WP-24 and WP-25 passes with tracked evidence ([build plan](../../docs/plan/build-plan.md)).

## 9. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication: part 1 of THEMIS-STDLIB-001 covering the six foundation clusters of WP-22 (Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection); common conventions for module metadata, naming, error codes, capability rules and conformance IDs; nine modules; closed error-code table per cluster; conformance IDs `STD-COR-01` to `STD-TST-03`; traceability to THEMIS-LANG-LDS-001 §11, THEMIS-ARCH-LANG-001 §14 and DR-ARCH-D13. | THEMIS-STDLIB-001 |

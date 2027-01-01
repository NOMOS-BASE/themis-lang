# Themis Language Standard Library, version 0.0.9

## Companion artifact: parts 1, 2, 3 and 4, the thirteen foundation, system, network and Agent SDK clusters of the V1 standard library

**Document ID:** THEMIS-STDLIB-001  
**Version:** 0.0.9  
**Status:** Normative companion artifact to THEMIS-LANG-LDS-001 §11 and THEMIS-ARCH-LANG-001 §14 (part 1: foundation clusters; part 2: system-layer clusters; part 3: network-layer clusters; part 4: Agent SDK cluster)  
**Date:** 31 December 2026  
**Owner:** Language Design and Architecture ([THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md))  
**Decision records:** [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md), [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md), [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md), [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md), [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md), [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md), [DR-LDS-D31](../../docs/decisions/DR-LDS-D31.md)  
**Work packages:** WP-22, WP-23, WP-24 and WP-25 of the [build plan](../../docs/plan/build-plan.md)

## 0. Authority and scope

This document is the versioned normative companion artifact for the standard library required by [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) and divided into clusters by [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md). The requirement source is the list of core primitives that the standard library MUST provide in [THEMIS-LANG-LDS-001 §11] (bullets "Core types and collections" through "Networking and HTTP"), and the cluster division is the thirteen-cluster list of [THEMIS-ARCH-LANG-001 §14]. The reloadable-unit rule for every standard-library module delivered in V1 is stated by [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) and repeated by [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md).

Version 0.0.9 is **part 1, part 2, part 3 and part 4** of this artifact. Part 1 covers the six foundation clusters assigned to WP-22 by the build plan:

- **§2** Core and collections.
- **§3** Memory and allocators.
- **§4** Sync and task.
- **§5** Time.
- **§6** Logging and tracing.
- **§7** Test and introspection.

Part 2 covers the three system-layer clusters assigned to WP-23 by the build plan:

- **§8** Filesystem.
- **§9** Process and OS.
- **§10** Crypto.

Part 3 covers the three network-layer clusters assigned to WP-24 by the build plan:

- **§11** Network transport.
- **§12** Network protocols.
- **§13** HTTP framework.

Part 4 covers the Agent SDK cluster assigned to WP-25 by the build plan:

- **§14** Agent SDK.

Scope limits of this version:

- This version covers all thirteen clusters of the list of [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md): the six foundation clusters of WP-22, the three system-layer clusters of WP-23, the three network-layer clusters of WP-24 and the Agent SDK cluster of WP-25. It does **not** pass GATE-13: no standard-library module or fixture exists in code at this version, and GATE-13 passes only when every exit criterion of WP-22 to WP-25 passes with tracked evidence ([build plan](../../docs/plan/build-plan.md)). Publishing the normative text is required before implementation and is not an implementation claim.
- **Scope guard for the Agent SDK cluster.** The Agent SDK cluster defined in §14 is a standard-library layer **inside a Themis program** that exposes the program's operations to an external agent caller as structured tools with typed inputs and capability policies. It is **not** the compiler agent interface of [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) (WP-14): it defines no semantic query, no typed patch, no semantic diff and no TIR validation or canonicalization operation, and it changes nothing of §5.1.
- The network API MUST set of [THEMIS-LANG-LDS-001 §11] ("Network APIs MUST expose streaming, cancellation, timeouts, pooling, body limits, certificate verification by default and graceful shutdown") is in scope of this version: it is stated as MUST text in §11.2, §12.2 and §13.2 and mapped item by item to fixture rows in §11.6. The statement "HTTP is a standard-library capability, not exclusively a third-party framework" of [THEMIS-LANG-LDS-001 §11] and the sentence of [THEMIS-ARCH-LANG-001 §14] on the HTTP standard-library API are stated as MUST text in §12.2.
- This artifact defines no source syntax, no TIR field, no diagnostic record and no machine-readable schema file. Module identifiers, error codes and conformance IDs defined here are normative names for implementation and fixtures; the companion artifact owns them.
- Where this artifact and an owning specification differ, the owning specification wins. In particular, language semantics remain owned by [THEMIS-LANG-LDS-001], the cluster division and runtime evolution remain owned by [THEMIS-ARCH-LANG-001], the capability model remains owned by [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), and the system error diagnostic registry remains owned by [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md).

Authority boundaries:

- [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) owns the reloadable-unit model: module ID, generation ID, two-generation `current` and `old` contract, dispatch indirection, reachability-guarded unload and the conformance IDs `LOAD-01` to `LOAD-05`. This artifact applies that model to standard-library modules and defines no second module model.
- [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) owns the requirement that the standard library provides the core primitives named above. Delivery phasing is owned by the build plan work packages WP-22 to WP-25, not by §11.
- [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) owns the capability grant, attenuation and revocation model; [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md) owns the aliasing model, the atomic ordering set and the verified concurrency subset; [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) owns the structured task scope; [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md) owns region and allocator syntax; [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md) owns the generation-scoped arena lifetime and the prohibition of runtime ownership and reference counting. This artifact consumes that vocabulary and does not redefine it.
- [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) owns the closed diagnostic code registry. The error codes of §2 to §14 are standard-library result codes returned through `Result`, not compiler diagnostic codes, and MUST NOT collide with the registry.

## 1. Common conventions for every standard-library module

These conventions apply to every module listed in §2 to §14. Every MUST in this section traces to one of [THEMIS-LANG-LDS-001 §11], [THEMIS-ARCH-LANG-001 §14, §18] or [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md); a rule that is a choice of this artifact is labelled "design choice of this artifact" with its reason and reopening condition.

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

- Standard-library error codes are a closed namespace owned by this artifact: `STD-E-<AREA>-NN`, where `<AREA>` is the cluster code of §2 to §14 (`COR`, `MEM`, `SYN`, `TIM`, `LOG`, `TST`, `FS`, `OS`, `CRY`, `NET`, `PRO`, `HTT`, `AGT`) and `NN` is a two-digit ordinal. Codes are unique within the artifact and additive-only across artifact versions; a code is never reused with a different meaning.
- Design choice of this artifact: standard-library failures are returned as explicit `Result` values with one of these codes, never as a panic. Reason: the explicit `Result` and `Option` error model of [THEMIS-LANG-LDS-001 §7.1] and the rule that panic is reserved to the three panic classes of [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md). Reopening condition: a panic-class assignment for a standard-library failure chosen by a later decision record.
- The `STD-E-` namespace MUST NOT overlap the diagnostic code registry of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md). Cross-check: the `codes[].code` set of `spec/diagnostics/registry.json` (registry version 0.0.4, 120 codes) shares no code with the `STD-E-*` codes of this artifact. The check is a set intersection in the conformance review of this artifact.
- Every cluster section carries the closed error table `CODE | meaning | condition`. A condition that is not listed returns the closest matching listed code or is a defect.

### 1.4 Capability and effect declaration

- A foundation module of part 1 declares **no OS capability requirement**. Read against the capability model of [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), a module that needs a host service (a clock reading, a log sink, an allocator backing store) receives it as an explicit parameter or an explicit grant passed by the caller; the module performs no ambient acquisition.
- Design choice of this artifact: no foundation module requires an OS capability because the host-facing clusters (Filesystem, Process and OS, Crypto, Network) are the clusters that declare capability requirements on their operations, and the Agent SDK cluster of §14 holds no capability of its own and evaluates a capability policy over the capability value supplied at dispatch; the exception is then recorded in the affected cluster section and reported to the owning decision record.
- The system-layer modules of §8 to §10 declare their capability requirements in their load-time metadata and in every operation signature: the Filesystem modules require a capability of class `filesystem` ([THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md) capability classes; [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md)); the process module requires a `process_control` non-attenuable root grant with an audit marker ([DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md)); the Crypto modules require no capability value in V1. The network-layer modules of §11 to §13 declare their capability requirements the same way: every operation that performs network access requires a capability of class `network`, an attenuable class of [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) whose rights are a subset of `call`, `read`, `write` and `attenuate` ([THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md) rights), and the pure routing, middleware and codec modules require no capability. Each cluster section states its requirement and its source.
- Every module MUST declare its effect set and capability requirements explicitly in its load-time metadata. A module whose metadata omits the declaration is not a valid reloadable unit of this artifact.
- An operation that allocates takes an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)). An operation that waits on or cancels tasks uses the structured scope, timeout and cancel token of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md).

### 1.5 Conformance IDs and fixture rule

- Conformance IDs follow the scheme `STD-<AREA>-NN`, where `<AREA>` is the cluster code (`COR`, `MEM`, `SYN`, `TIM`, `LOG`, `TST`, `FS`, `OS`, `CRY`, `NET`, `PRO`, `HTT`, `AGT`) and `NN` is a two-digit ordinal. Design choice of this artifact: the scheme mirrors the error-code area codes so that a fixture and its expected error code stay in the same cluster namespace. Reopening condition: a cross-artifact conformance-ID registry introduced by a later decision record.
- Every module of §2 to §14 MUST have at least one positive fixture, at least one negative fixture and at least one reloadable-unit fixture. This is the WP-22, WP-23, WP-24 and WP-25 exit criterion of the [build plan](../../docs/plan/build-plan.md) (WP-22, WP-23, WP-24 and WP-25 exit criteria: every module has at least one positive fixture and at least one negative fixture, and passes `LOAD-01` to `LOAD-05`; the WP-24 exit criterion adds that each network API MUST of [THEMIS-LANG-LDS-001 §11] has at least one fixture that passes, and the WP-25 exit criterion adds a refusal fixture for a tool call outside its capability policy). A negative fixture asserts the declared error code in the cluster error table; where a cluster module requires a capability, the cluster section also names the capability refusal fixture, which asserts a compile and verification rejection and not a standard-library result code.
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
| `STD-COR-03` | negative: out-of-bounds index returns `STD-E-COR-01`, absent key returns `STD-E-COR-03`, invalid range returns `STD-E-COR-04`, and an allocator that reports that it cannot satisfy the request returns `STD-E-COR-02` |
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
| `STD-MEM-03` | negative: unsupported alignment returns `STD-E-MEM-02`, exhausted region returns `STD-E-MEM-04`, use after release returns `STD-E-MEM-03`, and a backing allocator that cannot satisfy the requested size returns `STD-E-MEM-01` |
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
| `STD-SYN-03` | negative: cancelled token returns `STD-E-SYN-01`, scope timeout returns `STD-E-SYN-03`, rejected cross-task value returns `STD-E-SYN-04`, a joined child task that ended in failure returns `STD-E-SYN-02`, and a non-blocking acquisition on a held lock returns `STD-E-SYN-05` |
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

## 8. Filesystem

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Filesystem"; [THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [THEMIS-LANG-LDS-001 §8.2](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Filesystem"; [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md); [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md).

### 8.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.fs.path` | Filesystem | Path values, lexical validation, join and parent and name queries over the V1 path form | none | yes |
| `std.fs.file` | Filesystem | File handles with open, read, write, seek, close and metadata query | `filesystem` capability (class `filesystem`; `read` and `write` rights) | yes |
| `std.fs.dir` | Filesystem | Directory listing, directory create and remove and entry metadata | `filesystem` capability (class `filesystem`; `read` and `write` rights) | yes |

### 8.2 API surface requirements

- MUST provide path, file-handle and directory primitives satisfying the bullet "Filesystem" of [THEMIS-LANG-LDS-001 §11].
- MUST declare the capability requirement explicitly on every file and directory operation: the operation takes a capability value of class `filesystem`, one of the closed capability classes of grammar v1.1 ([THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md)), as an explicit parameter, with the grant at a declared boundary, attenuation as a rights subset and revocation at the end of the lexical scope stated by [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md). No file or directory operation acquires authority ambiently, and an operation whose capability is not present on the call path is rejected at compile and verification time ([THEMIS-LANG-LDS-001 §8.2]). A read operation requires the `read` right and a write operation requires the `write` right (design choice of this artifact; reason: the closed rights set `read`, `write`, `call`, `attenuate` of grammar v1.1; reopening condition: a decision record that assigns filesystem-specific rights).
- MUST make every operation that allocates take an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)); path join, directory listing and buffer operations acquire no ambient heap.
- MUST return every filesystem failure as an explicit `Result` value carrying a code of §8.3 (design choice of this artifact; reason: the explicit `Result` error model of [THEMIS-LANG-LDS-001 §7.1] and the panic classes of [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md); reopening condition: a panic-class assignment of a later decision record).
- Design choice of this artifact: a path is a `text` value validated lexically (non-empty, no NUL byte, separator `/`); reason: the source policy is ASCII and no owning specification or ABI profile defines a path type; reopening condition: an owning specification or ABI profile that fixes a path type.
- Design choice of this artifact: path syntax and host filesystem behavior follow the macOS behavior of the V1 profile, which [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md) fixes as macOS on Apple Silicon ARM64; no Linux or Windows path rule is defined; reopening condition: a platform added to [THEMIS-ARCH-LANG-001 §18].
- Design choice of this artifact: **direct-into file and directory-name reads** (ABI 0.6.0): `std.fs.file/file_read_into(handle, heap, buf)` reads directly into the caller-owned `Text` buffer `buf` through `_themis_rt_fs_read` with a `text` buffer binding (closed capacity 1..1048576; outside returns `STD-E-FS-04` without a host call; the `heap` parameter is kept for source compatibility and ignored on the direct path), and `std.fs.dir/dir_entry_name_into(token, heap, buf)` copies the entry-name bytes directly into `buf` through `_themis_rt_fs_dir_name_into` (any positive capacity; a too-small buffer returns `STD-E-FS-04` without a partial write). The host borrows `(ptr, len)` for the call only, creates no host buffer and retains no pointer; on success only `[0, n)` is initialized. The ABI 0.5.0 host-buffer producers and `buf_len`/`buf_copy`/`buf_release` accessors remain the compatibility and length-query fallback. The V1 type system does not enforce that `buf` is fresh and unaliased while the call runs; that is the caller initialization obligation of the ABI direct-into convention. Reopening condition: a mutable or borrowed buffer type with static uniqueness/borrow checking.

### 8.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-FS-01` | invalid path | an empty path, an embedded NUL byte or a path outside the V1 path form |
| `STD-E-FS-02` | path not found | the host reports that the file or directory does not exist |
| `STD-E-FS-03` | permission denied | the host refuses the operation on the granted path |
| `STD-E-FS-04` | I/O failure | the host reports a read or write failure other than not found or permission denied |
| `STD-E-FS-05` | handle closed | use of a file handle after close |
| `STD-E-FS-06` | operation not supported on object kind | a directory operation on a file or a file operation on a directory |

### 8.4 Capability and effect requirements

`std.fs.file` and `std.fs.dir` require a capability of class `filesystem` and declare the effect `filesystem` of [THEMIS-LANG-LDS-001 §8.1]; the capability is attenuable and revoked lexically with the scope that granted it ([DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md)). `std.fs.path` requires no capability and declares no host effect. Capability refusal is a compile and verification rejection under [DR-LDS-O13] and [THEMIS-LANG-LDS-001 §8.2]; it is not a standard-library result code.

### 8.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-FS-01` | positive: path validation and join, file open, read, write, seek, close and metadata query, and directory listing and create and remove under a granted `filesystem` capability and an explicit allocator |
| `STD-FS-02` | negative: an empty or malformed path returns `STD-E-FS-01`, an absent path returns `STD-E-FS-02`, a refused path returns `STD-E-FS-03`, a host I/O failure returns `STD-E-FS-04`, use of a closed handle returns `STD-E-FS-05`, a directory operation on a file returns `STD-E-FS-06` |
| `STD-FS-03` | capability: a file or directory operation with no `filesystem` capability on the call path is rejected at compile and verification time, an attenuated capability with only the `read` right rejects a write operation (statically with `CAP-RIGHT-ABSENT` through the `requires read`/`requires write` annotations and at runtime by the host capability check on the handle derived by `attenuate` / `capability_derive`), and a capability that escapes the scope that granted it is rejected (lexical revocation) |
| `STD-FS-04` | reloadable: all three modules pass `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) |

## 9. Process and OS

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Process and OS interfaces"; [THEMIS-LANG-LDS-001 §8.1; §8.2](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Process and OS"; [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md); [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md).

### 9.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.os.process` | Process and OS | Process arguments, environment variables, process identity, exit status and termination request | `process_control` root grant (class `process_control`, non-attenuable, with audit marker) | yes |
| `std.os.system` | Process and OS | Mapping of a caller-supplied host system error value to the closed error codes, and reporting of the V1 platform profile | none | yes |

### 9.2 API surface requirements

- MUST provide process arguments, environment variables, exit status and system error mapping, satisfying the bullet "Process and OS interfaces" of [THEMIS-LANG-LDS-001 §11].
- MUST declare the capability requirement explicitly on every operation that reads process arguments or environment, reports process identity or requests termination: the operation takes a `process_control` capability as an explicit parameter under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md). Process control is one of the three non-attenuable root-grant classes of [DR-LDS-O13]; the grant originates at a declared boundary, carries the audit marker, and a derived capability of that root grant is rejected ([DR-LDS-O13]; [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md)).
- Design choice of this artifact: the process and OS surface is split across the two modules of §9.1 by authority. `std.os.process` provides the capability-gated host operations (process argument and environment query, process identity and termination) and the pure status-to-code mapping helpers behind the `process_control` grant; `std.os.system` is pure source with no capability and provides exit-status validation (`exit_status_valid` over 0 to 255), the caller-supplied host-error mapping (`system_error_map` over 1 to 6, any other value `STD-E-OS-06`) and the V1 platform-profile report (`platform_profile`). Neither module hides an ungated operation: no process argument, environment, identity or termination access exists in `std.os.system`, and no exit-status or host-error mapping operation acquires a capability; the termination status mapping of `std.os.process` maps host status 1..3 to `STD-E-OS-04` and host status 4 and any other nonzero status to `STD-E-OS-06`; reason: the vocabulary of THEMIS-LANG-LDS-001 §11 separates process access from pure error mapping and the V1 grant model gates only host process access; reopening condition: a decision record that moves exit-status validation or error mapping behind a capability.
- Design choice of this artifact: process arguments and environment access are gated by the same `process_control` root grant; reason: grammar v1.1 declares the `environment` effect with no capability class in V1; reopening condition: a decision record that introduces an environment capability class.
- Design choice of this artifact: the cluster defines behavior for the V1 profile only, macOS on Apple Silicon ARM64 ([THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md)); no Linux or Windows process or environment rule is defined. A process or environment operation outside the V1 profile returns `STD-E-OS-04` rather than approximating another platform; reopening condition: a platform added to [THEMIS-ARCH-LANG-001 §18].
- MUST report an absent environment variable, an out-of-range argument index, an invalid variable name, an unavailable process operation, an invalid exit status and an unmappable host error as explicit `Result` codes of §9.3, and MUST NOT panic ([THEMIS-LANG-LDS-001 §7.1]; [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)).
- Design choice of this artifact: an exit status is an integer in the range 0 to 255 and maps to the host exit status under the `_themis_main` exit-status rule of [THEMIS-ABI-001](../abi/themis-abi-arm64.md); reason: the V1 profile host is macOS and the ABI profile fixes the entry boundary; reopening condition: an ABI revision that defines a different exit-status range.

### 9.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-OS-01` | environment variable not present | a query of an environment variable that is not set |
| `STD-E-OS-02` | argument index out of range | a process argument query with an index at or beyond the argument count |
| `STD-E-OS-03` | invalid environment variable name | an empty name or a name containing `=` or a NUL byte |
| `STD-E-OS-04` | process operation unavailable | the host refuses the process operation or the operation is outside the V1 profile |
| `STD-E-OS-05` | invalid exit status | an exit status outside the range 0 to 255 of the V1 profile |
| `STD-E-OS-06` | system error not mappable | a host system error value outside the mapping of the module |

### 9.4 Capability and effect requirements

`std.os.process` requires a `process_control` capability as a non-attenuable root grant with an audit marker at a declared boundary and declares the effects `process_control` and `environment` of [THEMIS-LANG-LDS-001 §8.1]; a derived capability of that root grant is rejected under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md). `std.os.system` requires no capability: it maps a host error value supplied by the caller. Capability refusal is a compile and verification rejection under [DR-LDS-O13] and is not a standard-library result code.

### 9.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-OS-01` | positive: process arguments and environment query, exit-status value and system error mapping under a granted `process_control` root grant with an audit marker |
| `STD-OS-02` | negative: an absent environment variable returns `STD-E-OS-01`, an out-of-range argument index returns `STD-E-OS-02`, an invalid environment variable name returns `STD-E-OS-03`, a refused or out-of-profile process operation returns `STD-E-OS-04`, an exit status outside 0 to 255 returns `STD-E-OS-05`, an unmappable host error returns `STD-E-OS-06` |
| `STD-OS-03` | capability: a process operation with no `process_control` capability on the call path is rejected, a `process_control` root grant without the audit marker is rejected, and an attenuated capability of that root grant is rejected ([DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md)) |
| `STD-OS-04` | reloadable: both modules pass `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) |

## 10. Crypto

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Cryptography"; [THEMIS-LANG-LDS-001 §8.1; §8.2](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Crypto"; [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md).

### 10.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.crypto.digest` | Crypto | Cryptographic hash and keyed message authentication over caller-supplied byte slices, and tag verification | none | yes |
| `std.crypto.random` | Crypto | Random byte generation from a caller-supplied entropy source | none in V1 (explicit entropy source parameter; effect `random`) | yes |

### 10.2 API surface requirements

- MUST provide cryptography primitives satisfying the bullet "Cryptography" of [THEMIS-LANG-LDS-001 §11].
- Design choice of this artifact: the primitive families provided are cryptographic hash, keyed message authentication, authentication-tag verification and random byte generation, and this version fixes no concrete algorithm, standard or key-size suite of its own; reason: no owning specification or decision record names an algorithm or a standard, and naming one here would invent a normative requirement; reopening condition: a decision record or an owning specification section that fixes algorithm suites, key sizes and parameters. That reopening condition is satisfied for the cryptographic hash and keyed message authentication families by [DR-LDS-D31](../../docs/decisions/DR-LDS-D31.md) (see the next item); the random byte generation family remains without a fixed algorithm.
- Algorithm suite fixed by [DR-LDS-D31](../../docs/decisions/DR-LDS-D31.md): in V1 the cryptographic hash primitive of `std.crypto.digest` is SHA-256 (FIPS 180-4) and the keyed message authentication primitive is HMAC-SHA-256 (RFC 2104) over the 64-byte block of SHA-256 with inner pad `0x36` and outer pad `0x5c`; the primitive selectors of the module are closed to that one suite, the key length accepted is 0 to 64 bytes and the authentication tag length is exactly 32 bytes; any other selector returns `STD-E-CRY-01`, a key outside the accepted range returns `STD-E-CRY-02` and a tag of a different length returns `STD-E-CRY-03`. `std.crypto.digest` stays a pure-source module with no host symbol, no capability value and no host effect.
- MUST make every random operation take an explicit entropy source parameter supplied from a declared boundary and declare the effect `random` of [THEMIS-LANG-LDS-001 §8.1]; a caller that calls a random operation without `random` in its declared effect set is rejected ([THEMIS-LANG-LDS-001 §8.1]). Design choice of this artifact: the entropy source is an explicit parameter and not a capability value, because grammar v1.1 declares the `random` effect with no capability class in V1; reopening condition: a decision record that introduces a capability class for randomness.
- Design choice of this artifact: authentication-tag verification compares tags in constant time and returns a code of §10.3 rather than aborting; reason: no owning specification states a side-channel requirement and a tag mismatch is an expected result; reopening condition: a decision record or assurance obligation that fixes side-channel requirements.
- MUST make every operation that allocates take an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)); no primitive acquires memory or entropy ambiently.
- MUST return failures as explicit `Result` values carrying a code of §10.3 and MUST NOT panic ([THEMIS-LANG-LDS-001 §7.1]; [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)).

### 10.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-CRY-01` | unsupported primitive | a requested primitive or parameter set not offered by the module |
| `STD-E-CRY-02` | invalid key | a key whose length is outside the accepted range of the selected primitive |
| `STD-E-CRY-03` | invalid input length | an input or output buffer length not accepted by the selected primitive |
| `STD-E-CRY-04` | entropy source unavailable | the caller-supplied entropy source returns failure |
| `STD-E-CRY-05` | authentication tag mismatch | authentication-tag verification does not match |

### 10.4 Capability and effect requirements

No module of this cluster requires a capability value in V1: grammar v1.1 attaches no capability class to the `random` effect, so the entropy source is an explicit parameter supplied at a declared boundary under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); the random operations declare the effect `random`, and no ambient entropy acquisition is permitted. `std.crypto.digest` declares no host effect.

### 10.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-CRY-01` | positive: hash, keyed message authentication, tag verification and random byte generation from a caller-supplied entropy source with an explicit allocator |
| `STD-CRY-02` | negative: an unsupported primitive returns `STD-E-CRY-01`, an invalid key length returns `STD-E-CRY-02`, an invalid input or output length returns `STD-E-CRY-03`, a failing entropy source returns `STD-E-CRY-04`, a mismatching authentication tag returns `STD-E-CRY-05`; a caller without `random` in its declared effect set is rejected |
| `STD-CRY-03` | reloadable: both modules pass `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) |

The algorithm suite fixed by [DR-LDS-D31](../../docs/decisions/DR-LDS-D31.md) applies to the positive fixture expectation of `STD-CRY-01`: the hash primitive returns the SHA-256 digest of the input and the keyed message authentication primitive returns the HMAC-SHA-256 tag, checked against the published FIPS 180-4 and RFC 4231 test vectors; a matching 32-byte tag is accepted and a tag with a flipped bit returns `STD-E-CRY-05`.

## 11. Network transport

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Networking and HTTP", layer "Transport: TCP, UDP, TLS, DNS" and the network API MUST set; [THEMIS-LANG-LDS-001 §8.1; §8.2](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Network transport"; [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md); [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md); [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md).

### 11.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.net.socket` | Network transport | TCP listener and connection, stream read and write, and UDP datagram send and receive over an explicit connection timeout, cancel token and allocator | `network` capability (class `network`; `call`, `read` and `write` rights) | yes |
| `std.net.tls` | Network transport | TLS handshake over a transport connection with certificate verification by default, an explicit trust anchor parameter and an explicit entropy source | `network` capability (class `network`; `call`, `read` and `write` rights); effect `random` with an explicit entropy source | yes |
| `std.net.dns` | Network transport | Host name resolution to a bounded address list and address formatting | `network` capability (class `network`; `call` and `read` rights) | yes |

### 11.2 API surface requirements

- MUST provide the transport primitives for TCP, UDP, TLS and DNS, satisfying the layer "Transport: TCP, UDP, TLS, DNS" of the network layering and the bullet "Networking and HTTP" of [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) and the cluster "Network transport" of [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md). Design choice of this artifact: the cluster is carried by three modules, `std.net.socket` for TCP connection and listener and UDP datagram send and receive, `std.net.tls` for the TLS handshake and `std.net.dns` for name resolution; reason: the division states the socket operation, the handshake policy and the resolver parameter set once each; reopening condition: an owning specification that names a different module division.
- MUST declare the capability requirement explicitly on every transport operation: the operation takes a capability value of class `network`, one of the closed capability classes of [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md), as an explicit parameter, with the grant at a declared boundary, attenuation as a rights subset and revocation at the end of the lexical scope stated by [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) and [THEMIS-LANG-LDS-001 §8.2](../language/themis-language-design-spec.md). No transport operation acquires authority ambiently, and an operation whose capability is not present on the call path is rejected at compile and verification time. Design choice of this artifact: a connect, listen, accept, resolve or TLS handshake requires the `call` right, a receive requires the `read` right and a send requires the `write` right, all from the closed rights set of [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md); reason: the four-member rights set with this mapping lets a caller hold a send-only or receive-only transport capability through attenuation; reopening condition: a decision record that assigns network-specific rights.
- MUST expose **timeouts** on every transport operation that can block (connect, listen, accept, receive, send, name resolution and TLS handshake): each such operation takes an explicit timeout parameter of the duration and deadline types of §5 and returns `STD-E-NET-03` when the declared timeout expires. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("Network APIs MUST expose streaming, cancellation, timeouts, pooling, body limits, certificate verification by default and graceful shutdown"). Design choice of this artifact: the timeout is an explicit parameter of each blocking operation rather than a module-level default; reason: no ambient configuration exists in the capability model of [DR-LDS-O13] and the timeout of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) is declared at the scope; reopening condition: a decision record that fixes a default timeout.
- MUST support **cancellation**: every transport operation observes the cancel token of the structured task scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) at a declared cancellation checkpoint and returns `STD-E-NET-04` when the token is cancelled. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("cancellation") and [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md).
- MUST expose **streaming** over TCP and TLS: a connection exposes an ordered byte stream that is read and written incrementally in caller-supplied buffers with a declared buffer bound, and no operation requires the whole payload to fit in one buffer. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("streaming").
- MUST perform **certificate verification by default** on every TLS handshake: the default configuration verifies the peer certificate chain against the supplied trust anchors and the requested server name and returns `STD-E-NET-07` on a verification failure; verification can be disabled only by an explicit opt-in parameter value supplied at the call boundary, and a configuration that would disable verification without that explicit opt-in value is rejected. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("certificate verification by default") and [THEMIS-ARCH-LANG-001 §14] ("TLS verification"). Design choice of this artifact: the opt-out exists because the MUST requires verification by default and not verification at all times; policy and reason: a caller that pins one certificate or that connects to a local development endpoint may declare the opt-in explicitly, and the opt-in is visible at the call site; reopening condition: a decision record that forbids disabling verification or that fixes the permitted situations for it.
- Design choice of this artifact: the trust anchors are an explicit parameter value (a bounded set of trust anchor certificates) supplied at a declared boundary; `std.net.tls` holds no capability of class `filesystem` and performs no filesystem read, and a caller that loads a trust anchor file from the host does so under its own `filesystem` capability of §8. An empty or malformed trust anchor set while verification is active returns `STD-E-NET-09`. Reason: the operation that performs a host access carries the capability class of that access under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), and the network module must not acquire a second capability class; reopening condition: a decision record that defines a host trust store service or a capability class for trust stores.
- Design choice of this artifact: the randomness of the TLS handshake is supplied by an explicit entropy source parameter at a declared boundary and `std.net.tls` declares the effect `random`; reason: grammar v1.1 attaches no capability class to the `random` effect, the same design choice as §10.2 and §10.4; reopening condition: a decision record that introduces a capability class for randomness.
- Design choice of this artifact: connection pooling is a responsibility of the protocol layer (§12.2), and a transport connection exposes a release operation returning a reusable connection handle so that the pool of §12.2 can keep and reuse it; reason: a pool is meaningful only over a protocol whose connection lifetime is known, so the pool parameters are stated with the protocol; reopening condition: a decision record that places pooling at the transport layer.

- Design choice of this artifact: **real TLS provider**: `std.net.tls` performs a real TLS 1.2 handshake through the host runtime's macOS Security.framework SecureTransport/SecTrust provider (ABI 0.5.0). Verification is by default against the explicit trust anchors only (system roots are disabled) with a server-name policy; a rejected chain or server-name mismatch returns `STD-E-NET-07`, an empty or malformed anchor blob `STD-E-NET-09`, and any other handshake failure `STD-E-NET-08`. The explicit opt-in pair (`verify_mode` 2 with `opt_in` 1) is the only path that disables verification. A successful handshake returns a TLS connection handle usable by the send and receive operations; `tls_accept` is the blocking listener-based in-process server peer and `tls_loopback` is the documented local loopback peer that runs a real client and server handshake over a loopback TCP pair for single-threaded fixtures (ABI 0.5.0, test/local-peer scope). Neither peer ever fabricates a completed handshake. Reopening condition: a decision record that fixes a different TLS provider or protocol version policy.
- Design choice of this artifact: **observable receive bytes and direct-into zero-copy reads** (ABI 0.5.0 host-buffer convention, direct-into extension in ABI 0.6.0): receive, file-read and directory-name bytes are observable in module code. In V1 the **primary** path for `net_recv_bytes`, `net_udp_recv_bytes`, `tls_recv_bytes`, `file_read_into` and `dir_entry_name_into` is a direct host read into the caller-owned module `Text` buffer through `_themis_rt_net_recv_into`, `_themis_rt_net_udp_recv_into`, `_themis_rt_fs_read` (text-buffer binding) and `_themis_rt_fs_dir_name_into`: the host borrows `(ptr, len)` for the call only, creates no host buffer and retains no pointer; on success only `[0, n)` is initialized and the returned count is the length. The closed capacity is 1..1048576 for network and file reads (outside returns `STD-E-NET-10` or `STD-E-FS-04` without a host call) and any positive capacity for directory names (a too-small buffer returns `STD-E-FS-04` without a partial write). The host-buffer producers and `_themis_rt_buf_len`/`_themis_rt_buf_copy`/`_themis_rt_buf_release` accessors remain the compatibility and length-query fallback: a host buffer is allocated from the operation's explicit allocator handle, its length is read with `themis_rt_buf_len`, its bytes are copied whole into a caller buffer with `themis_rt_buf_copy` (no partial copy) and it is released with `themis_rt_buf_release` or at `_themis_rt_fini`. The count-only receive operations are kept for compatibility. The direct-into caller buffer is a nominally immutable `Text` value initialized by the call; the caller must pass a fresh or quiescent buffer that is not aliased while the call runs, a V1 caller obligation that the type system does not enforce (the same initialization convention the copy path relies on). Reopening condition: a mutable or borrowed buffer type with static uniqueness/borrow checking.
- Design choice of this artifact: **DNS address formatting**: `std.net.dns` keeps the bounded address count API and adds `dns_resolve_addr`, which writes the formatted address text (IPv4 dotted quad or canonical compressed IPv6) of the 0-based resolved element directly into the caller-owned `Text` buffer through `_themis_rt_net_resolve_addr_into` (ABI 0.6.0; any positive capacity, at most 45 bytes written, a too-small buffer returns `STD-E-NET-10` without a partial write and no host buffer is allocated); the ABI 0.5.0 `_themis_rt_net_resolve_addr` host-buffer form remains the compatibility fallback; the address list remains bounded to the eight-address cap. Reopening condition: none recorded.
- Design choice of this artifact: **static operation rights**: the network grant parameters carry `requires` annotations with the operation's required right (`call` for bind, listen, accept, connect, resolve, handshake and serve; `read` for receive and body read; `write` for send and body write). A capability attenuated to a rights subset that lacks a required right is rejected statically with `CAP-RIGHT-ABSENT` under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); the host runtime additionally enforces the same masks at run time. Reopening condition: a decision record that assigns a different network rights mapping.
- MUST make every transport operation that allocates take an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)); no operation acquires heap ambiently.
- MUST return every transport failure as an explicit `Result` value carrying a code of §11.3 and MUST NOT panic ([THEMIS-LANG-LDS-001 §7.1]; [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)).
- Design choice of this artifact: address and name forms and transport behavior follow the V1 platform profile of [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md), macOS on Apple Silicon ARM64 only; a requested parameter outside the offered set, such as a protocol version or address family the module does not offer, returns `STD-E-NET-10`; reopening condition: a platform added to [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md).

### 11.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-NET-01` | connection failed | a connect or accept that the host refuses or cannot reach |
| `STD-E-NET-02` | bind failed | a listener cannot bind the requested address because it is in use or not local |
| `STD-E-NET-03` | operation timeout | a blocking transport operation exceeds its declared timeout |
| `STD-E-NET-04` | operation cancelled | a transport operation observes a cancelled cancel token at a declared cancellation checkpoint |
| `STD-E-NET-05` | invalid address or name | a malformed address literal, a port outside the range 0 to 65535, or an invalid host name |
| `STD-E-NET-06` | name resolution failed | a name resolution returns no address for the requested host name |
| `STD-E-NET-07` | certificate verification failed | a TLS handshake rejects the peer certificate chain or server name under the verification policy |
| `STD-E-NET-08` | handshake failed | a TLS handshake fails for a reason other than certificate verification |
| `STD-E-NET-09` | trust anchors missing or invalid | verification is active and the supplied trust anchor set is empty or malformed |
| `STD-E-NET-10` | unsupported transport parameter | a requested parameter such as a protocol version or address family is not offered by the module |

### 11.4 Capability and effect requirements

`std.net.socket`, `std.net.tls` and `std.net.dns` require a capability of class `network` on every operation that performs network access and declare the effect `network` of [THEMIS-LANG-LDS-001 §8.1](../language/themis-language-design-spec.md). The class `network` is one of the closed capability classes of [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md); it is not one of the three non-attenuable root-grant classes (`process_control`, `ffi`, `device`) of [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), so a derived capability of class `network` with a rights subset is admitted and a superset or an added right is rejected. `std.net.tls` additionally declares the effect `random` and takes an explicit entropy source parameter supplied at a declared boundary; grammar v1.1 attaches no capability class to the `random` effect, so the entropy source is an explicit parameter and not a capability value (§10.2 and §10.4). No module of this cluster requests a `device` capability or a `filesystem` capability: the transport device is reached through the class `network` grant and the trust anchors of §11.2 are a parameter value. Capability refusal is a compile and verification rejection under [DR-LDS-O13] and [THEMIS-LANG-LDS-001 §8.2]; it is not a standard-library result code.

### 11.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-NET-01` | positive: under a granted `network` capability with the `call`, `read` and `write` rights and an explicit allocator, a TCP listener accepts a connection, the connection sends and receives bytes as a stream, a UDP socket sends and receives a datagram, a host name resolves to a bounded address list, and a TLS connection completes a handshake with certificate verification by default against the supplied trust anchors and an explicit entropy source |
| `STD-NET-02` | negative: a refused or unreachable connection returns `STD-E-NET-01`, a bind on an occupied address returns `STD-E-NET-02`, an expired timeout returns `STD-E-NET-03`, a cancelled cancel token returns `STD-E-NET-04`, a malformed address or out-of-range port or invalid host name returns `STD-E-NET-05`, an unresolved host name returns `STD-E-NET-06`, an untrusted peer chain returns `STD-E-NET-07`, a failed handshake returns `STD-E-NET-08`, an empty or malformed trust anchor set returns `STD-E-NET-09`, and an unoffered transport parameter returns `STD-E-NET-10` |
| `STD-NET-03` | capability: a transport operation with no `network` capability on the call path is rejected at compile and verification time, an attenuated `network` capability with only the `read` right rejects connect, send, resolve and handshake, an attenuation step that adds a right is rejected, a `network` capability that escapes the scope that granted it is rejected (lexical revocation), and a TLS handshake with no explicit trust anchor parameter is rejected |
| `STD-NET-04` | network API MUST: timeouts on connect, accept, receive, send, resolve and handshake return `STD-E-NET-03` at expiry; cancellation of the cancel token of a structured scope returns `STD-E-NET-04` at a declared cancellation checkpoint; certificate verification by default rejects an untrusted chain with `STD-E-NET-07`, and the explicit opt-in parameter value is the only path that disables verification |
| `STD-NET-05` | reloadable: all three modules pass `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) |

### 11.6 Network API MUST coverage of part 3

The seven items of the network API MUST set of [THEMIS-LANG-LDS-001 §11] are stated in this artifact as follows and each has at least one fixture row, which is the WP-24 exit criterion and the GATE-13 rule on the network layer ([build plan](../../docs/plan/build-plan.md)).

| Network API MUST item | MUST statement | Fixture rows |
|---|---|---|
| `streaming` | §11.2, §12.2 | `STD-PRO-01`, `STD-PRO-04` |
| `cancellation` | §11.2, §12.2, §13.2 | `STD-NET-04`, `STD-PRO-04`, `STD-HTT-04` |
| `timeouts` | §11.2, §12.2, §13.2 | `STD-NET-04`, `STD-PRO-04`, `STD-HTT-04` |
| `pooling` | §11.2, §12.2 | `STD-PRO-01`, `STD-PRO-04` |
| `body limits` | §12.2 | `STD-PRO-04` |
| `certificate verification by default` | §11.2 | `STD-NET-01`, `STD-NET-04` |
| `graceful shutdown` | §13.2 | `STD-HTT-01`, `STD-HTT-04` |

## 12. Network protocols

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Networking and HTTP", layer "Protocol: HTTP, WebSocket and codecs", the sentence on HTTP and the network API MUST set; [THEMIS-LANG-LDS-001 §8.1; §8.2](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Network protocols"; [THEMIS-ARCH-LANG-001 §17](../architecture/themis-architecture-spec.md); [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md); [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md).

### 12.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.proto.http` | Network protocols | HTTP request and response, streaming request and response bodies, connection pool parameter and body limit parameter | `network` capability (class `network`; `call`, `read` and `write` rights) | yes |
| `std.proto.websocket` | Network protocols | WebSocket upgrade handshake, streaming frames and close handshake over a transport connection | `network` capability (class `network`; `call`, `read` and `write` rights) | yes |
| `std.proto.codec` | Network protocols | Bounded encode and decode of a value to and from caller-supplied byte slices | none | yes |

### 12.2 API surface requirements

- MUST provide HTTP, WebSocket and codec primitives, satisfying the layer "Protocol: HTTP, WebSocket and codecs" of the network layering and the bullet "Networking and HTTP" of [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) and the cluster "Network protocols" of [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md).
- MUST provide HTTP as a standard-library capability and not exclusively as a third-party layer: this module provides the HTTP protocol primitives of the protocol layer over the transport layer of §11. Source: [THEMIS-LANG-LDS-001 §11] states "HTTP is a standard-library capability, not exclusively a third-party framework.", and [THEMIS-ARCH-LANG-001 §14] states "HTTP is part of the standard library. The API must expose streaming, cancellation, timeouts, pooling, TLS verification, limits and graceful shutdown."
- MUST expose **streaming** on HTTP request and response bodies and on WebSocket frames: a body or a frame is read or written incrementally in caller-supplied buffers with a declared buffer bound, and no operation requires the whole body to fit in one buffer. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("streaming") and [THEMIS-ARCH-LANG-001 §14] ("streaming").
- MUST expose **pooling** on the HTTP client: every HTTP client operation takes an explicit connection pool parameter with a declared maximum connection count and a declared idle timeout, reuses a released connection before opening a new one, and returns `STD-E-PRO-06` when the declared maximum is reached and no connection becomes available within the declared wait. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("pooling") and [THEMIS-ARCH-LANG-001 §14] ("pooling"). Design choice of this artifact: the pool is an explicit parameter value and there is no module-level or process-wide pool; reason: no ambient configuration exists in the capability model of [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); reopening condition: a decision record that defines a shared runtime pool.
- MUST enforce **body limits** on every HTTP message: a request and a response each take an explicit body limit parameter (the maximum body size in bytes), and a message whose body exceeds the limit returns `STD-E-PRO-02`; a body stream fails closed at the limit and MUST NOT buffer beyond it. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("body limits"), [THEMIS-ARCH-LANG-001 §14] ("limits") and the requirements "Bounded parsing and decoding" and "Resource limits" of [THEMIS-ARCH-LANG-001 §17](../architecture/themis-architecture-spec.md).
- MUST expose **timeouts** on every protocol operation that can block (request, response body read, WebSocket frame read and write, codec operation over a stream): each such operation takes an explicit timeout parameter of the duration and deadline types of §5 and returns `STD-E-PRO-04` when the declared timeout expires. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("timeouts") and [THEMIS-ARCH-LANG-001 §14] ("timeouts").
- MUST support **cancellation**: every protocol operation observes the cancel token of the structured task scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) at a declared cancellation checkpoint and returns `STD-E-PRO-05` when the token is cancelled. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("cancellation") and [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md).
- MUST declare the capability requirement explicitly on every HTTP and WebSocket operation: the operation takes a capability value of class `network` as an explicit parameter, with grant at a declared boundary, attenuation as a rights subset and lexical revocation stated by [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) and [THEMIS-LANG-LDS-001 §8.2](../language/themis-language-design-spec.md); a request or upgrade requires the `call` right, a receive requires the `read` right and a send requires the `write` right (design choice of this artifact, the same mapping as §11.2; reason: one rights mapping for the whole network layer; reopening condition: a decision record that assigns network-specific rights). No HTTP or WebSocket operation acquires authority ambiently.
- MUST bound WebSocket: the upgrade handshake is verified and a frame carries a declared maximum frame size; a rejected upgrade or a frame outside the declared frame rule returns `STD-E-PRO-09` (source: requirements "Bounded parsing and decoding" and "Resource limits" of [THEMIS-ARCH-LANG-001 §17](../architecture/themis-architecture-spec.md)).
- MUST provide the codec module as a bounded pure function over caller-supplied byte slices: an encode or a decode takes declared input and output limits and returns `STD-E-PRO-08` on an input outside the valid form of the selected codec, and it requires no capability and declares no host effect (§12.4). Design choice of this artifact: this version fixes no concrete codec family, no wire format, no HTTP protocol version and no WebSocket revision number; reason: no owning specification or decision record names one, and naming one here would invent a normative requirement; reopening condition: a decision record or an owning specification section that fixes protocol versions, media types and codec families.
- Design choice of this artifact: **WebSocket accept and frame codec**: `std.proto.websocket` derives `Sec-WebSocket-Accept` in pure source (SHA-1 over the client key concatenated with the RFC 6455 GUID, base64 of the 20-byte digest), encodes masked client frames and unmasked server frames with 7-bit and 16-bit length forms (payload masking over the byte primitives), decodes complete frames returning the unmasked payload, and runs an upgrade + masked frame + close handshake exchange over loopback where server-to-client frame bytes are observed through the ABI 0.6.0 direct-into receive path (the ABI 0.5.0 host-buffer convention remains the fallback). Bounded decode accepts payloads up to 256 bytes and returns `STD-E-PRO-03` for the unsupported 64-bit length form. Reopening condition: none recorded.
- Design choice of this artifact: **codec encode side**: `std.proto.codec` encodes fixed-width little/big-endian u16/u32/u64 words and unsigned LEB128 varints over the predeclared Bytes primitives (`byte_text`, `bytes_from_text`, `bytes_concat`) with an explicit allocator and a declared `out_limit`; an encoding longer than `out_limit` or a negative varint returns `STD-E-PRO-08`, an unsupported selector or max_bytes `STD-E-PRO-03`. An encode/decode round trip is a pure computation (`text_from_bytes` views the encoded bytes for the decode side). Because the module is a bounded pure function over caller-supplied byte slices (§12.4), it exposes no blocking stream operation and no timeout/cancel parameter of its own; the timeout/cancel parameter shape of this section applies to the protocol stream operations (`http_stream_read`, `http_stream_write`, WebSocket streaming bounds and the server lifecycle). Reopening condition: a decision record that gives the codec module a host effect.
- Design choice of this artifact: **HTTP loopback exchange and streaming body write**: `std.proto.http` binds the loopback listener/accept symbols and the ABI 0.6.0 direct-into receive symbol (`_themis_rt_net_recv_into`; the host-buffer receive symbols remain the fallback) so a fixture runs a client request through `http_client_send` against a bound loopback listener and observes the request head + body and the response bytes; `http_serialize_request` allocates its result through the explicit allocator; `http_stream_write` writes one bounded body chunk with the admission rules of `http_stream_chunk_ok` and the explicit timeout/cancel pair. Reopening condition: none recorded.
- MUST make every operation that allocates take an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)); no operation acquires heap ambiently.
- MUST return every protocol failure as an explicit `Result` value carrying a code of §12.3 and MUST NOT panic ([THEMIS-LANG-LDS-001 §7.1]; [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)).

### 12.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-PRO-01` | malformed message | a request line, status line, header block or frame header fails bounded parsing |
| `STD-E-PRO-02` | body limit exceeded | a request or response body exceeds the declared body limit |
| `STD-E-PRO-03` | unsupported protocol or parameter | a requested protocol version, method form or codec parameter is not offered by the module |
| `STD-E-PRO-04` | operation timeout | a blocking protocol operation exceeds its declared timeout |
| `STD-E-PRO-05` | operation cancelled | a protocol operation observes a cancelled cancel token at a declared cancellation checkpoint |
| `STD-E-PRO-06` | connection pool exhausted | the declared pool maximum is reached and no released connection becomes available within the declared wait |
| `STD-E-PRO-07` | stream closed | a read or write on a body stream that is closed or already consumed |
| `STD-E-PRO-08` | codec failure | a codec encode or decode fails on input outside the valid form of the selected codec or beyond a declared limit |
| `STD-E-PRO-09` | websocket handshake or frame rejected | a WebSocket upgrade is rejected or a frame violates the declared frame rule |
| `STD-E-PRO-10` | invalid header or field name | a header or field name outside the declared valid name form or in a forbidden position |

### 12.4 Capability and effect requirements

`std.proto.http` and `std.proto.websocket` require a capability of class `network` on every operation that performs network access and declare the effect `network` of [THEMIS-LANG-LDS-001 §8.1](../language/themis-language-design-spec.md); the class is attenuable under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md), and an operation whose `network` capability is absent from the call path is rejected at compile and verification time ([THEMIS-LANG-LDS-001 §8.2]). `std.proto.codec` requires no capability and declares no host effect: an encode or a decode is a pure function over caller-supplied byte slices (design choice of this artifact; reason: a codec performs no host access and needs no authority under [DR-LDS-O13]; reopening condition: a codec that calls an external service). The operations of this cluster that wait on a timeout or observe a cancel token declare the effects `task_control` and `cancel` of grammar v1.1 where they spawn a scope child or observe the token of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md). No module of this cluster declares the effect `random`: TLS randomness belongs to `std.net.tls` of §11.

### 12.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-PRO-01` | positive: over a granted `network` capability and an explicit allocator, an HTTP request and response are exchanged with streaming request and response bodies, connection pooling within a declared pool maximum reuses a released connection, a declared body limit admits a body at the limit, a WebSocket handshake and frame exchange complete, and a codec round trip encodes and decodes a value |
| `STD-PRO-02` | negative: a malformed request or frame returns `STD-E-PRO-01`, a body above the declared body limit returns `STD-E-PRO-02`, an unoffered protocol or codec parameter returns `STD-E-PRO-03`, an expired timeout returns `STD-E-PRO-04`, a cancelled cancel token returns `STD-E-PRO-05`, a request at the pool maximum with no released connection returns `STD-E-PRO-06`, a use of a closed body stream returns `STD-E-PRO-07`, a codec input outside the valid form returns `STD-E-PRO-08`, a rejected upgrade or frame returns `STD-E-PRO-09`, and an invalid header or field name returns `STD-E-PRO-10` |
| `STD-PRO-03` | capability: an HTTP or WebSocket operation with no `network` capability on the call path is rejected at compile and verification time, an attenuated `network` capability with only the `read` right rejects a request, an upgrade, a send and a connect, and a codec operation requires no capability value |
| `STD-PRO-04` | network API MUST: streaming bodies read and write incrementally with a declared buffer bound; pooling reuses a released connection and returns `STD-E-PRO-06` at the pool maximum; body limits return `STD-E-PRO-02` for a body above the declared limit; timeouts return `STD-E-PRO-04`; and cancellation returns `STD-E-PRO-05` |
| `STD-PRO-05` | reloadable: all three modules pass `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) |

## 13. HTTP framework

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) bullet "Networking and HTTP", layer "Framework: routing, middleware, server lifecycle" and the network API MUST set; [THEMIS-LANG-LDS-001 §8.1; §8.2](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "HTTP framework" and the sentence on the HTTP standard-library API; [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md); [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md); [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md).

### 13.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.http.router` | HTTP framework | Route registration and request dispatch over a declared pattern form and method set | none | yes |
| `std.http.middleware` | HTTP framework | Ordered middleware chain over a request and response value with explicit short-circuit | none | yes |
| `std.http.server` | HTTP framework | Server lifecycle: start, accept, serve within a structured scope and graceful shutdown with a declared drain timeout | `network` capability (class `network`; `call`, `read` and `write` rights) | yes |

### 13.2 API surface requirements

- MUST provide routing, middleware and server lifecycle, satisfying the layer "Framework: routing, middleware, server lifecycle" of the network layering and the bullet "Networking and HTTP" of [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) and the cluster "HTTP framework" of [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md).
- MUST expose **graceful shutdown** on the server lifecycle: a shutdown request stops accepting new connections, refuses a new request with `STD-E-HTT-09`, lets in-flight requests complete within a declared drain timeout, returns `STD-E-HTT-08` when the drain timeout expires, and the server scope joins its child tasks at scope exit under [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md). Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("graceful shutdown") and [THEMIS-ARCH-LANG-001 §14] ("graceful shutdown").
- MUST expose **timeouts** on the server lifecycle and on the handler: a handler runs under a declared handler timeout and returns `STD-E-HTT-10` when it expires, and the graceful shutdown drain is bounded by the declared drain timeout. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("timeouts") and [THEMIS-ARCH-LANG-001 §14] ("timeouts").
- MUST support **cancellation**: the server runs inside the structured task scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md), and a cancelled cancel token cancels an in-flight request at a declared cancellation checkpoint. Source: the network API MUST set of [THEMIS-LANG-LDS-001 §11] ("cancellation") and [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md).
- MUST keep routing and middleware pure: routing and middleware operate on a request and a response value, declare no capability and declare no host effect (design choice of this artifact; reason: the framework layer is a request and response computation over the protocol layer of §12, and the host access belongs to `std.http.server`; reopening condition: a middleware that performs a host access, which then takes its own module and its own capability declaration under §1.4).
- MUST declare the capability requirement explicitly on the server lifecycle: start, accept and serve take a capability value of class `network` as an explicit parameter with grant at a declared boundary, attenuation as a rights subset and lexical revocation under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) and [THEMIS-LANG-LDS-001 §8.2](../language/themis-language-design-spec.md); a start, accept or serve requires the `call` right, a receive requires the `read` right and a send requires the `write` right (design choice of this artifact, the same mapping as §11.2; reason: one rights mapping for the whole network layer; reopening condition: a decision record that assigns network-specific rights).
- MUST close the route table: route registration rejects a pattern outside the declared pattern form with `STD-E-HTT-03` and a second route for the same method and pattern with `STD-E-HTT-04`; dispatch returns `STD-E-HTT-01` when no route matches the path and `STD-E-HTT-02` when a route matches the path and no registered route admits the method. Design choice of this artifact: the declared pattern form is an exact or parameterized path-segment pattern and the admitted method set is the closed method set of the selected protocol version; reason: dispatch must be deterministic and testable; reopening condition: an owning specification that fixes a route pattern grammar.
- MUST keep the middleware chain ordered and explicit: a middleware runs in the declared registration order and returns either the next result or a short-circuit failure that returns `STD-E-HTT-05`; a handler failure returns `STD-E-HTT-06`. Design choice of this artifact: a short-circuit is a returned failure value and not an exception; reason: the explicit `Result` error model of [THEMIS-LANG-LDS-001 §7.1]; reopening condition: none recorded.
- MUST reject a lifecycle call in the wrong state: a start on a server already started, or a stop or await on a server that was never started, returns `STD-E-HTT-07` (design choice of this artifact; reason: the server lifecycle of [THEMIS-ARCH-LANG-001 §14] needs a declared state rule to make fixture `STD-HTT-02` observable; reopening condition: none recorded).
- Design choice of this artifact: a failure reported by the transport layer of §11 or the protocol layer of §12 is returned as the `STD-E-NET-*` or `STD-E-PRO-*` code of the layer that reported it through the `Result` value and is not restated in §13.3; reason: one code per condition with a closed table per cluster under §1.3; reopening condition: a decision record that requires a single unified code set across the network layer.
- Design choice of this artifact: **received wire head, dynamic responses and concurrent drain** (ABI 0.5.0): `server_serve_drain` receives up to 1284 head bytes directly into its fixed heap head buffer through the ABI 0.6.0 direct-into receive symbol (the host-buffer API remains the fallback), parses the received wire head with the in-file bounded parser and routes it with the inline route table, builds the response body at runtime for the matched handler tag through the explicit allocator (`server_serialize_response`), sets the structured-scope deadline to the earlier of the handler timeout and the drain budget, spawns the handler body as a real child task on a host thread (real task runtime), requests shutdown while the child is in flight and joins it: completion within the budget finishes the drain, expiry of the handler timeout returns `STD-E-HTT-10`, expiry of the drain budget returns `STD-E-HTT-08` and a cancelled scope returns `STD-E-NET-04`. The closed static response table of `server_serve_one` is kept for compatibility. Reopening condition: none recorded.
- Design choice of this artifact: **handler function values in routing and middleware** (TIR 0.0.9 closure, WP-28): a handler is a first-class function value `fn (route_request) -> Result <route_response, Text>` in `std.http.router` and `fn (mw_request) -> Result <mw_response, Text>` in `std.http.middleware`. `route_register` stores the handler value in the route slot and `route_dispatch` calls the matched handler directly with the request value (`{ method, path }`) through the TIR 0.0.9 `fn_ref`/`call_indirect` indirect-call lowering, returning the handler's `Result` unchanged; no handler is called when no route matches (STD-E-HTT-01) or the method is not admitted (STD-E-HTT-02). `middleware_run` calls the application handler directly with the request value only after every slot passes; a short-circuiting slot or malformed chain returns STD-E-HTT-05 without calling the handler, `ok(response)` is returned unchanged and a handler `err` maps to STD-E-HTT-06. The `fn` type of grammar v1.1 carries no effect annotation: handlers used with these pure modules are `effects none` values and an application that routes effectful handlers declares those effects on its own enclosing functions. The closed middleware tag set 1..4 (tag 4 custom-hook as a pass-through ordering marker) and the declared route pattern form and caps are unchanged. Reopening condition: none recorded.
- MUST make every operation that allocates take an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)); no operation acquires heap ambiently.
- MUST return every framework failure as an explicit `Result` value carrying a code of §13.3 and MUST NOT panic ([THEMIS-LANG-LDS-001 §7.1]; [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)).

### 13.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-HTT-01` | route not found | no registered route matches the request path |
| `STD-E-HTT-02` | method not allowed | a route matches the path and no registered route admits the request method |
| `STD-E-HTT-03` | invalid route pattern | a route pattern outside the declared pattern form |
| `STD-E-HTT-04` | duplicate route | a second route registered for a method and pattern that already has a registered route |
| `STD-E-HTT-05` | middleware rejected request | a middleware short-circuits the chain with a failure for the request |
| `STD-E-HTT-06` | handler failed | the matched handler returns a failure |
| `STD-E-HTT-07` | lifecycle state invalid | a start on a started server or a stop or await on a server that was never started |
| `STD-E-HTT-08` | shutdown timeout | graceful shutdown does not complete within the declared drain timeout |
| `STD-E-HTT-09` | shutdown in progress | a new request arrives or a new connection is accepted after shutdown was requested |
| `STD-E-HTT-10` | handler timeout | a handler exceeds its declared timeout |

### 13.4 Capability and effect requirements

`std.http.server` requires a capability of class `network` for its start, accept and serve operations and declares the effects `network`, `task_control` and `cancel` of [THEMIS-LANG-LDS-001 §8.1](../language/themis-language-design-spec.md): `task_control` and `cancel` are declared because the server runs inside the structured task scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md) and observes its cancel token. The class `network` is attenuable under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) and an operation whose `network` capability is absent from the call path is rejected at compile and verification time ([THEMIS-LANG-LDS-001 §8.2]). `std.http.router` and `std.http.middleware` require no capability and declare no host effect: they are pure computations over request and response values (design choice of this artifact; reason: §13.2; reopening condition: a middleware that performs a host access). Capability refusal is a compile and verification rejection under [DR-LDS-O13] and is not a standard-library result code.

### 13.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-HTT-01` | positive: under a granted `network` capability and an explicit allocator, a route table registers routes, dispatch matches a method and path, the middleware chain runs in order and calls the handler, and the server starts, serves within a structured scope, and completes a graceful shutdown that stops accepting new connections and waits for in-flight requests within the declared drain timeout |
| `STD-HTT-02` | negative: an unmatched path returns `STD-E-HTT-01`, a matched path with an unadmitted method returns `STD-E-HTT-02`, a pattern outside the declared form returns `STD-E-HTT-03`, a duplicate route returns `STD-E-HTT-04`, a middleware short-circuit returns `STD-E-HTT-05`, a handler failure returns `STD-E-HTT-06`, a lifecycle call in the wrong state returns `STD-E-HTT-07`, a drain above the declared drain timeout returns `STD-E-HTT-08`, a request after shutdown was requested returns `STD-E-HTT-09`, and a handler above its declared timeout returns `STD-E-HTT-10` |
| `STD-HTT-03` | capability: a server start, accept or serve with no `network` capability on the call path is rejected at compile and verification time, an attenuated `network` capability with only the `read` right rejects start and serve, a `network` capability that escapes the scope that granted it is rejected (lexical revocation), and routing and middleware require no capability value |
| `STD-HTT-04` | network API MUST: graceful shutdown drains in-flight requests within the declared drain timeout and returns `STD-E-HTT-08` when the drain timeout expires, a request during shutdown returns `STD-E-HTT-09`, timeouts on a handler return `STD-E-HTT-10`, and cancellation of the server scope cancels an in-flight handler at a declared cancellation checkpoint |
| `STD-HTT-05` | reloadable: all three modules pass `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) |

## 14. Agent SDK

Source: [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) layer "Agent SDK: structured tools, typed inputs and capability policies"; [THEMIS-LANG-LDS-001 §7.1; §8.1; §8.2](../language/themis-language-design-spec.md); [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) cluster "Agent SDK"; [THEMIS-ARCH-LANG-001 §17; §18](../architecture/themis-architecture-spec.md); [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md); [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md); [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md).

Scope guard. This cluster is a standard-library layer **inside a Themis program** that exposes the program's operations to an external agent caller as structured tools with typed inputs and capability policies. It is **not** the compiler agent interface of [THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) (WP-14): semantic query, typed patch, semantic diff, TIR validation and TIR canonicalization are not defined or changed by this cluster. Design choice of this artifact: the Agent SDK cluster is stated as a first-class standard-library layer distinct from the compiler agent interface; reason: the two are named differently in [THEMIS-LANG-LDS-001 §11] ("Agent SDK: structured tools, typed inputs and capability policies") and [THEMIS-ARCH-LANG-001 §5.1] (agent interface to the compiler), and conflating them would place compiler operations under the standard library; reopening condition: an owning specification section that merges the two surfaces.

### 14.1 Module inventory

| Module ID | Cluster | Purpose | Capabilities required | Reloadable unit |
|---|---|---|---|---|
| `std.agent.tool` | Agent SDK | Structured tool declaration (name, typed parameter type, result type, declared effect set and capability policy), closed tool table registration and deterministic dispatch by name under the structured task scope of DR-LDS-O10 | none of its own; each tool declares its own capability policy evaluated at dispatch (§14.2, §14.4) | yes |
| `std.agent.policy` | Agent SDK | Capability policy declaration over the closed capability class and rights sets of grammar v1.1 and evaluation of a supplied capability value against a policy | none | yes |

Design choice of this artifact: the cluster is carried by two modules, `std.agent.tool` for the tool declaration, the closed tool table and dispatch, and `std.agent.policy` for the capability policy declaration and evaluation; reason: the tool surface and the policy evaluation are separate export tables and the policy evaluation is a pure computation over a capability value and a policy; reopening condition: an owning specification or a later decision record that names a different module division.

### 14.2 API surface requirements

- MUST provide **structured tools**: a tool declaration names the tool (a bounded ASCII identifier), its typed parameter type, its result type, the effect set of its handler and its capability policy; a closed tool table registers declarations and a dispatch invokes the tool selected by name. The tool table is closed and dispatch is deterministic: registration of a duplicate tool name returns `STD-E-AGT-01`, a tool name outside the declared name form returns `STD-E-AGT-02`, a dispatch for a name with no registered tool returns `STD-E-AGT-03`, and the same table and name select the same tool. Source: the layer "Agent SDK: structured tools, typed inputs and capability policies" of [THEMIS-LANG-LDS-001 §11] and the cluster "Agent SDK" of [THEMIS-ARCH-LANG-001 §14]. Design choice of this artifact: the declaration form (name, typed parameter type, result type, declared effect set and capability policy) and the closed table are fixed here because [THEMIS-LANG-LDS-001 §11] states this cluster in one line only; reason: dispatch must be deterministic, total over a closed table and testable; reopening condition: a decision record or owning specification that fixes a tool description schema or a tool wire format.
- MUST enforce **typed inputs**: an invocation carries an input value of the tool's declared parameter type; the value is validated against that declared type before the handler runs. An input that is not of the declared parameter type returns `STD-E-AGT-04`, a missing required argument or field returns `STD-E-AGT-05`, a scalar value outside its declared range or a text value outside its declared length bound returns `STD-E-AGT-06`, and an encoded invocation input whose byte size exceeds the declared input size limit returns `STD-E-AGT-07`. A rejected input returns an explicit `Result` failure carrying the code and MUST NOT panic, abort or invoke the handler. Source: the layer "typed inputs" of [THEMIS-LANG-LDS-001 §11]; the explicit `Result` and `Option` error model of [THEMIS-LANG-LDS-001 §7.1]; panic reserved to the three classes of [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md); the requirements "Bounded parsing and decoding" and "Resource limits" of [THEMIS-ARCH-LANG-001 §17](../architecture/themis-architecture-spec.md). Design choice of this artifact: the exact validation conditions and their codes; reason: the one-line LDS statement names typed inputs and no validation taxonomy; reopening condition: a decision record that fixes an input validation taxonomy or a shared input-code set.
- MUST bound the typed input: an invocation takes an explicit declared maximum encoded input size in bytes and every text input field takes an explicit declared maximum length; both limits are parameters of the dispatch call or the tool declaration, and no default numeric value is fixed by this version. Source: the requirements "Bounded parsing and decoding" and "Resource limits" of [THEMIS-ARCH-LANG-001 §17](../architecture/themis-architecture-spec.md). Design choice of this artifact: explicit limit parameters rather than module or process defaults, the same choice as §11.2 and §12.2; reason: no ambient configuration exists under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); reopening condition: a decision record that fixes default limits.
- MUST enforce a **capability policy** on every tool call: every tool declaration carries a capability policy that names, from the closed capability class set of [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md) (`filesystem`, `network`, `process_control`, `ffi`, `device`, or the default attenuable generic class when the class is omitted; [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md)) and the closed rights set (`read`, `write`, `call`, `attenuate`), the capability classes and rights the tool requires. A policy that names a capability class or a right outside those closed sets, or that names one of the three non-attenuable root-grant classes (`process_control`, `ffi`, `device`) without an audit marker on the grant, is rejected at declaration with `STD-E-AGT-09`. Source: the layer "capability policies" of [THEMIS-LANG-LDS-001 §11]; [THEMIS-LANG-LDS-001 §8.2]; [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md). Design choice of this artifact: the policy is a declaration over the closed grammar v1.1 class and rights sets and a policy outside the closed sets is a standard-library declaration failure; reason: a policy must be expressible in the closed vocabulary of the capability model; reopening condition: a decision record that adds a capability class or a right.
- MUST distinguish two capability refusal points, and both MUST exist:
  - Static refusal: a tool whose handler declares a capability requirement that is not present on the call path is rejected at compile and verification time under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) and [THEMIS-LANG-LDS-001 §8.2](../language/themis-language-design-spec.md). This refusal is not a standard-library result code, the same rule as §8.4, §9.4, §11.4 and §13.4.
  - Runtime dispatch refusal: the dispatch takes an explicit capability value supplied at the declared call boundary and evaluates it against the tool's declared capability policy; when the supplied value does not satisfy the policy (a policy-required class is absent, a policy-required right is missing, or the value is an attenuation whose rights do not cover the policy rights), dispatch refuses the call closed with `STD-E-AGT-08` and MUST NOT invoke the handler. No runtime check substitutes for a failed static authority obligation of [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); the dispatch refusal is an additional closed gate at the tool boundary where an external agent request enters. Design choice of this artifact: the dispatch refusal is a standard-library `Result` failure code because the WP-25 exit criterion requires a refusal fixture for a tool call outside its capability policy, and a compile and verification rejection alone cannot be observed as a fixture result; reason: the tool boundary accepts an external request and a policy evaluated over the capability value supplied at that boundary is observable at runtime; reopening condition: a decision record that moves policy enforcement wholly to compile and verification or that defines a runtime capability representation.
- MUST NOT grant authority ambiently: the Agent SDK modules hold no capability of their own and perform no host access; the effects and capability requirements of a tool handler belong to the handler's own declaration. A handler that calls the network layer of §11 to §13 or the filesystem layer of §8 does so with its own declared effects and its own explicit capability parameters, not with a capability acquired by the SDK. Source: [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md); [THEMIS-LANG-LDS-001 §8.1; §8.2](../language/themis-language-design-spec.md).
- The shipped `std.agent.tool` module realises typed inputs over the closed scalar kinds Int, Bool and Text, a bounded two-field record (Int + Text) and a bounded list (0 to 4 Int elements), with an explicit maximum encoded input size and scalar/text bounds; it dispatches both closed built-in handler tags (`tool_invoke`) and application handler function values (`tool_invoke_handler`, a first-class `fn (tool_decl, tool_args) -> Result <tool_result, Text>` value carried through TIR `fn_ref`/`call_indirect`). The shipped `std.agent.policy` and `std.agent.tool` evaluate a capability value supplied at the declared boundary grant or supplied explicitly to the value-taking APIs (`policy_check_value`, `tool_invoke_value`, `tool_invoke_handler_value`) through the host capability class query (`_themis_rt_capability_class`) and rights check (`_themis_rt_capability_check`), so a policy-required class that is absent or a supplied attenuation whose rights do not cover the policy is refused closed with `STD-E-AGT-08`. This is an additive implementation statement; the transport, tool wire schema and invocation serialization format remain unfixed by this version.
- MUST run an invocation under the structured task scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md): the dispatch takes an explicit invocation timeout parameter, observes the cancel token at a declared cancellation checkpoint, returns `STD-E-AGT-10` when the declared invocation timeout expires, and returns `STD-E-AGT-11` when the token is cancelled. Source: [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md).
- Design choice of this artifact: a tool handler failure is returned through the dispatch `Result` value unchanged and is not restated in §14.3; reason: the same error delegation rule as §13.2, one code per condition with a closed table per cluster under §1.3; reopening condition: a decision record that requires a unified Agent SDK error set.
- Design choice of this artifact: this version fixes no concrete tool transport (in-process call, remote procedure call, HTTP or standard input), no tool description wire schema, no invocation serialization format and no concrete parameter type family; reason: no owning specification or decision record names one and naming one would invent a normative requirement; reopening condition: a decision record or an owning specification section that fixes a tool wire schema, a transport or a serialization format.
- MUST make every operation that allocates take an explicit allocator or region parameter ([THEMIS-LANG-LDS-001 §6.4](../language/themis-language-design-spec.md); [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md)); no operation acquires heap ambiently.
- MUST return every Agent SDK failure as an explicit `Result` value carrying a code of §14.3 and MUST NOT panic ([THEMIS-LANG-LDS-001 §7.1]; [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)).

### 14.3 Error codes

| CODE | meaning | condition |
|---|---|---|
| `STD-E-AGT-01` | duplicate tool name | registration of a tool whose name is already registered in the tool table |
| `STD-E-AGT-02` | invalid tool name | a tool name outside the declared name form of a bounded ASCII identifier |
| `STD-E-AGT-03` | tool not found | a dispatch for a name with no registered tool |
| `STD-E-AGT-04` | input type mismatch | an input value that is not of the tool's declared parameter type |
| `STD-E-AGT-05` | input missing required argument | a required argument or field is absent from the invocation input |
| `STD-E-AGT-06` | input value outside declared bound | a scalar input outside its declared range or a text input outside its declared length bound |
| `STD-E-AGT-07` | input size exceeds limit | the encoded invocation input exceeds the declared maximum input size in bytes |
| `STD-E-AGT-08` | capability policy denied | the capability value supplied at dispatch does not satisfy the tool's declared capability policy (a required class absent or a required right missing) and the call is refused without invoking the handler |
| `STD-E-AGT-09` | invalid capability policy declaration | a policy naming a capability class or a right outside the closed grammar v1.1 sets, or naming a non-attenuable root-grant class without a grant audit marker |
| `STD-E-AGT-10` | invocation timeout | an invocation exceeds its declared invocation timeout |
| `STD-E-AGT-11` | invocation cancelled | an invocation observes a cancelled cancel token at a declared cancellation checkpoint |

### 14.4 Capability and effect requirements

`std.agent.tool` and `std.agent.policy` hold no capability of their own and declare no host access: `std.agent.policy` is a pure evaluation over a capability value and a declared policy and declares no effect; `std.agent.tool` declares the effects `task_control`, `cancel` and `clock` of [THEMIS-LANG-LDS-001 §8.1](../language/themis-language-design-spec.md) because dispatch runs inside the structured task scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md), observes its cancel token and measures the elapsed invocation timeout against the declared timeout using the monotonic clock and the structured-scope deadline setter. The modules bind the host capability primitives `_themis_rt_capability_class` (closed class-tag query of a live capability), `_themis_rt_capability_check` (liveness and rights mask) and, in `std.agent.tool`, `themis_rt_task_checkpoint`, `themis_rt_task_cancel`, `themis_rt_task_set_deadline` and `themis_rt_clock_monotonic`; they hold no filesystem host symbol and perform no host access themselves. The capability class tag observed through `_themis_rt_capability_class` must equal the policy `class_tag` and the rights mask must be carried by the supplied capability handle; runtime attenuation through `attenuate` lowers to `_themis_rt_capability_derive` and produces a handle with the narrowed rights mask, and `capability_revoke` lowers to `_themis_rt_capability_revoke`. In V1 the compiler emits `capability_revoke` itself at the exit of the lexical scope that derived a capability through `attenuate` for non-composite handles derived by `capability_derive` in straight-line code of a function body, region, task or `scope` statement (after the scope's task joins), and not returned or forwarded and not placed in a composite. Automatic revocation is deliberately conservative and sound: a derived capability returned to the caller, directly or through `let`/`move` aliases, is transferred and not revoked; a capability-typed call result is NOT auto-revoked (it may alias a provisioned root grant or an outer-owned handle) and stays live for program lifetime unless a new derived handle is created from it; handles derived inside `if`/`match` branches are opaque and not auto-revoked because they do not dominate the join; handles embedded in or extracted through composites (record, `Option`, tuple or composite call result) are outside ownership tracking and are never auto-revoked; and root grants are never auto-revoked. A non-composite straight-line derived handle revoked this way is dead and fails `_themis_rt_capability_class` and `_themis_rt_capability_check`, so a later policy evaluation on it would be refused closed with `STD-E-AGT-08`; no standard-library fixture observes such a dead handle because a source-observable escaping capability is composite-carried or a capability-typed call result and is kept live. The value-taking policy and dispatch APIs carry the supplied capability value in their receipt; no distinct runtime capability value representation is introduced in V1 (reopening condition: a decision record that defines one). Every tool declaration names a capability policy over the closed capability class and rights sets of [THEMIS-GRAMMAR-001](../grammar/themis-grammar-v1.md) ([DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md)); the classes `process_control`, `ffi` and `device` are the three non-attenuable root-grant classes of [DR-LDS-O13] and a policy that names one requires the grant audit marker. A policy restricts; it grants nothing: the capability value satisfying it is supplied explicitly at the dispatch boundary and is a linear value under [DR-LDS-O13]. Every effect and capability requirement of a tool handler belongs to the handler's own declaration and is not acquired through the SDK; a handler that performs network or filesystem access declares the `network` or `filesystem` class and the effects of §11 to §13 or §8 itself. Capability refusal at compile and verification is a rejection under [DR-LDS-O13] and [THEMIS-LANG-LDS-001 §8.2] and is not a standard-library result code; the runtime dispatch refusal is the standard-library result code `STD-E-AGT-08` of §14.3.

### 14.5 Conformance IDs and fixture expectations

| Conformance ID | Fixture expectation |
|---|---|
| `STD-AGT-01` | positive: a closed tool table registers a structured tool declaration with a typed parameter, a result type, a handler effect set and a capability policy, and a dispatch by tool name with a valid typed input value, a capability value that satisfies the declared capability policy, an invocation timeout and an explicit allocator returns the handler result |
| `STD-AGT-02` | negative: a duplicate tool name returns `STD-E-AGT-01`, a tool name outside the declared name form returns `STD-E-AGT-02`, a dispatch for an unregistered tool name returns `STD-E-AGT-03`, an input value not of the declared parameter type returns `STD-E-AGT-04`, a missing required argument returns `STD-E-AGT-05`, a value outside its declared range or length bound returns `STD-E-AGT-06`, an encoded input above the declared input size limit returns `STD-E-AGT-07`, a policy naming a capability class or right outside the closed grammar v1.1 sets returns `STD-E-AGT-09`, an expired invocation timeout returns `STD-E-AGT-10`, and a cancelled cancel token returns `STD-E-AGT-11`; no case panics and no rejected call invokes the handler |
| `STD-AGT-03` | capability: a tool whose handler requires a capability class that is not present on the call path is rejected at compile and verification time, an attenuation step that adds a right is rejected, a capability value that escapes the scope that granted it is rejected (lexical revocation), automatic revocation covers only non-composite straight-line `attenuate`-derived handles not returned or forwarded and not placed in a composite while a returned derived capability transfers to the caller, a capability carried in a returned composite (record, Option, tuple or composite call result) keeps its handle live, capability-typed call results and root grants are never auto-revoked, handles derived in `if`/`match` branches and handles embedded in or extracted through composites are outside ownership tracking and are never auto-revoked, a read-only attenuation whose rights do not cover a policy requiring `read` is rejected statically with `CAP-RIGHT-ABSENT` (and a narrowing `attenuate` executes with the reduced rights mask), and a policy declaration on a non-attenuable root-grant class without an audit marker returns `STD-E-AGT-09` |
| `STD-AGT-04` | capability refusal: a tool call outside its capability policy is refused at runtime dispatch with `STD-E-AGT-08` when the capability value supplied at the dispatch boundary lacks a policy-required class (observed through `_themis_rt_capability_class`) or a policy-required right (observed through `_themis_rt_capability_check`) or is an attenuation whose rights do not cover the policy, the handler is not invoked, and a tool call whose handler capability requirement is absent from the call path is refused at compile and verification time |
| `STD-AGT-05` | reloadable: both modules pass `LOAD-01` to `LOAD-05` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) |
| `STD-AGT-06` | requirement coverage: the three components of the Agent SDK line of [THEMIS-LANG-LDS-001 §11](../language/themis-language-design-spec.md) each have MUST text and at least one fixture row as mapped in §14.6 (structured tools, typed inputs, capability policies) |

### 14.6 Agent SDK requirement coverage of part 4

The three components of the Agent SDK line of [THEMIS-LANG-LDS-001 §11] are stated in this artifact as follows and each has at least one fixture row, which is the WP-25 exit criterion and the GATE-13 rule on the Agent SDK cluster ([build plan](../../docs/plan/build-plan.md)).

| Agent SDK component | MUST statement | Fixture rows |
|---|---|---|
| `structured tools` | §14.2 | `STD-AGT-01`, `STD-AGT-02` |
| `typed inputs` | §14.2 | `STD-AGT-01`, `STD-AGT-02` |
| `capability policies` | §14.2, §14.4 | `STD-AGT-03`, `STD-AGT-04` |

## 15. Limitations and open items

Limitations and open items of this artifact are stated here; no open decision row is created in [THEMIS-INDEX-001 §3](../documentation-index.md).

- **Cluster coverage.** This version 0.0.5 covers all thirteen clusters of [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) across parts 1, 2, 3 and 4: the six foundation clusters of WP-22 (§2 to §7), the three system-layer clusters of WP-23 (§8 Filesystem, §9 Process and OS, §10 Crypto), the three network-layer clusters of WP-24 (§11 Network transport, §12 Network protocols, §13 HTTP framework) and the Agent SDK cluster of WP-25 (§14 Agent SDK).
- **Module inventory is additive-only.** The concrete module list of §2 to §14 (twenty-seven modules: nine foundation modules, three Filesystem, two Process and OS, two Crypto, three Network transport, three Network protocols, three HTTP framework, two Agent SDK) is a design choice of this artifact with the minimum fixed by the WP-22, WP-23, WP-24 and WP-25 exit criteria "every cluster has at least one module" ([build plan](../../docs/plan/build-plan.md)). Later versions may add modules without changing a published module ID or error code; removing or renaming a published module ID requires a new version with a recorded compatibility note.
- **Collection family list.** The collection families fixed in §2.2 (sequence, map, set) are a design choice of this artifact; the owning specification names only "core types and collections".
- **Clock semantics.** The monotonic and wall-clock rules of §5.2 are a design choice of this artifact; no owning specification fixes clock semantics beyond the bullet "Time and clocks" of [THEMIS-LANG-LDS-001 §11].
- **Task runtime surface.** The task runtime surface is limited to the structured scope of [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md); the exact async surface beyond the scope family and the concrete task runtime implementation remain open in [THEMIS-LANG-LDS-001 §10] and [§19](../language/themis-language-design-spec.md), and are left for a later part.
- **Filesystem path form and platform behavior.** The path form of §8.2 (a validated `text` value with separator `/`) and the host filesystem behavior of the V1 profile are design choices of this artifact; no owning specification or ABI profile fixes a path type, and [THEMIS-ARCH-LANG-001 §18](../architecture/themis-architecture-spec.md) fixes the platform as macOS on Apple Silicon ARM64 only.
- **Process capability for environment access.** Gating process arguments and environment variables with the `process_control` root grant of §9 is a design choice of this artifact, because grammar v1.1 declares the `environment` effect with no capability class in V1; reopening condition: a decision record that introduces an environment capability class.
- **Exit-status range.** The 0 to 255 exit-status range of §9.2 is a design choice of this artifact over the `_themis_main` exit-status rule of [THEMIS-ABI-001](../abi/themis-abi-arm64.md).
- **Crypto primitive families and algorithms.** The primitive families of §10.2 (hash, keyed message authentication, tag verification, random byte generation) are a design choice of this artifact. The cryptographic hash and keyed message authentication algorithms are fixed for V1 to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) by [DR-LDS-D31](../../docs/decisions/DR-LDS-D31.md), which is the decision record satisfying the reopening condition of §10.2; the random byte generation family still fixes no concrete algorithm, standard or key size. The explicit entropy-source parameter standing in place of a capability class and the constant-time tag comparison are design choices of this artifact, with the reasons and reopening conditions stated in §10.2 and §10.4.
- **Network module division and rights mapping.** The three-module division of each network-layer cluster (§11.1, §12.1, §13.1) and the rights mapping of §11.2, §12.2 and §13.2 (`call` for connect, listen, accept, resolve, handshake, request, upgrade, start and serve; `read` for a receive; `write` for a send) are design choices of this artifact; no owning specification fixes a module division or a network-specific rights set, and the closed rights set of grammar v1.1 has the four members `read`, `write`, `call` and `attenuate`.
- **Network trust store and TLS verification opt-out.** The trust anchors of §11.2 are an explicit parameter value and the TLS module holds no `filesystem` capability; certificate verification is the default and may be disabled only by an explicit opt-in parameter value visible at the call site. Both are design choices of this artifact, with the policy, reason and reopening conditions stated in §11.2. No owning specification defines a host trust store service or a trust-store capability.
- **Network randomness, pooling and limits parameters.** The explicit entropy source of `std.net.tls` (§11.2, §11.4) follows the §10.2 precedent because grammar v1.1 attaches no capability class to the `random` effect. The connection pool of §12.2 is a protocol-layer explicit parameter value and not a shared runtime pool; the timeouts, body limits and drain timeout of §11.2, §12.2 and §13.2 are explicit parameters of each operation rather than module or process defaults. No default numeric value for a timeout, a pool maximum, an idle timeout, a body limit, a buffer bound or a drain timeout is fixed by this version, because no owning specification or decision record names one; a later part or a decision record may fix defaults.
- **Network protocol versions and codec families.** This version fixes no concrete HTTP protocol version, WebSocket revision number, codec family, wire format, route pattern grammar or method set; the reasons and reopening conditions are stated in §12.2 and §13.2.
- **Network framework error delegation.** A transport or protocol failure surfaced through the framework layer is returned as the `STD-E-NET-*` or `STD-E-PRO-*` code of the layer that reported it and is not restated in §13.3; this is a design choice of this artifact (reason and reopening condition in §13.2).
- **Agent SDK module division and declaration form.** The two-module division of §14.1 (`std.agent.tool`, `std.agent.policy`), the tool declaration form (name, typed parameter type, result type, handler effect set and capability policy), the closed tool table and the deterministic dispatch by name of §14.2 are design choices of this artifact; [THEMIS-LANG-LDS-001 §11] states this cluster in one line only ("Agent SDK: structured tools, typed inputs and capability policies") and no owning specification or decision record fixes a module division, a tool schema or a wire format.
- **Agent SDK typed input validation and bounds.** The validation conditions and codes `STD-E-AGT-04` to `STD-E-AGT-07` of §14.2 and §14.3, the explicit maximum encoded input size and text length limits, and the rule that a rejected input returns a `Result` failure without panic or handler invocation are design choices of this artifact, traced to the error model of [THEMIS-LANG-LDS-001 §7.1], the panic classes of [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md) and the bounded parsing and resource limits of [THEMIS-ARCH-LANG-001 §17](../architecture/themis-architecture-spec.md). No default numeric limit is fixed.
- **Agent SDK capability policy and refusal points.** The capability policy declaration over the closed capability class and rights sets of grammar v1.1, the area code `AGT`, and the two refusal points of §14.2 are design choices of this artifact: a static compile and verification rejection under [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md) and [THEMIS-LANG-LDS-001 §8.2] for a handler capability requirement absent from the call path, and a runtime dispatch refusal returning `STD-E-AGT-08` when the capability value supplied at the dispatch boundary does not satisfy the tool's declared capability policy. The runtime refusal is required because the WP-25 exit criterion asks for a refusal fixture for a tool call outside its capability policy and a static rejection alone is not observable as a fixture result; it is an additional closed gate and does not substitute for the static authority obligation. Reopening condition for the whole cluster: a decision record or owning specification section that fixes the Agent SDK cluster in detail, a tool wire schema, a transport, a parameter type family or a runtime capability representation.
- **Host-buffer and direct-into read limits (ABI 0.6.0).** The direct-into read family removes the host-buffer allocation and the host-to-module copy for file, TCP/TLS, UDP, DNS and directory-name reads, but a kernel/provider read into the destination buffer and the copy/format from a host-owned directory name or DNS string remain unavoidable. The direct path is implemented for the macOS arm64 V1 profile and returns the existing refusal ordinals on other targets. Network and file direct reads accept a buffer capacity of 1..1048576; DNS and directory names accept any positive capacity (a too-small buffer is refused without a partial write). The caller buffer is a nominally immutable `Text` value initialized by the call; V1 does not statically enforce that it is fresh and unaliased while the call runs (caller obligation; reopening condition: a mutable or borrowed buffer type). The ABI 0.5.0 host-buffer producers and `themis_rt_buf_len`/`themis_rt_buf_copy`/`themis_rt_buf_release` remain the length-query and fallback path and are not zero-copy. Host status `-11` (resource or quota failure of a host allocation-backed read path) maps to `STD-E-MEM-01` in the read error mappings; direct-into reads allocate nothing, call no allocator and consume no runtime resource budget on their direct path.
- **No machine-readable record.** This version publishes no JSON schema file and no check tool: no machine-readable record is defined. A later part decides whether a machine-readable module-inventory or error-code record is published.
- **Error codes are result codes.** The `STD-E-*` codes are returned through `Result`; they are not compiler diagnostic codes and are not added to the diagnostic registry of [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md).
- **Gate status.** Publishing part 4 of this artifact does not pass GATE-13; GATE-13 passes only when every exit criterion of WP-22, WP-23, WP-24 and WP-25 passes with tracked evidence ([build plan](../../docs/plan/build-plan.md)). All thirteen clusters now have normative text, but no module or fixture exists in code: WP-22, WP-23, WP-24 and WP-25 remain `Not started` on the technical roadmap because their modules and fixtures do not exist in code yet and GATE-13 remains `Not passed`; this version publishes only the normative API text.

## 16. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 31 December 2026 | Initial publication: part 1 of THEMIS-STDLIB-001 covering the six foundation clusters of WP-22 (Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection); common conventions for module metadata, naming, error codes, capability rules and conformance IDs; nine modules; closed error-code table per cluster; conformance IDs `STD-COR-01` to `STD-TST-03`; traceability to THEMIS-LANG-LDS-001 §11, THEMIS-ARCH-LANG-001 §14 and DR-ARCH-D13. | THEMIS-STDLIB-001 |
| 0.0.2 | 31 December 2026 | Part 2 published additively: the three system-layer clusters of WP-23 (Filesystem §8, Process and OS §9, Crypto §10) with seven new modules (`std.fs.path`, `std.fs.file`, `std.fs.dir`, `std.os.process`, `std.os.system`, `std.crypto.digest`, `std.crypto.random`), seventeen new closed error codes (`STD-E-FS-01` to `STD-E-CRY-05`) and eleven new conformance IDs (`STD-FS-01` to `STD-CRY-03`); scope, common conventions, limitations and counts updated (sixteen modules, thirty-nine error codes, thirty-two conformance IDs); the negative fixture expectations completed for the four part-1 codes `STD-E-COR-02`, `STD-E-MEM-01`, `STD-E-SYN-02` and `STD-E-SYN-05`; no published module ID, error code or conformance ID of part 1 removed or renamed. | THEMIS-STDLIB-001 |
| 0.0.3 | 31 December 2026 | Part 3 published additively: the three network-layer clusters of WP-24 (Network transport §11, Network protocols §12, HTTP framework §13) with nine new modules (`std.net.socket`, `std.net.tls`, `std.net.dns`, `std.proto.http`, `std.proto.websocket`, `std.proto.codec`, `std.http.router`, `std.http.middleware`, `std.http.server`), thirty new closed error codes (`STD-E-NET-01` to `STD-E-HTT-10`) and fifteen new conformance IDs (`STD-NET-01` to `STD-HTT-05`); the network API MUST set of THEMIS-LANG-LDS-001 §11 covered by MUST text and by at least one fixture row for each of its seven items (streaming, cancellation, timeouts, pooling, body limits, certificate verification by default, graceful shutdown) and mapped in §11.6; HTTP stated as a standard-library capability; the `network` capability class declared on every network access, attenuable under DR-LDS-O13; common conventions, scope, limitations and counts updated (twenty-five modules, sixty-nine error codes, forty-seven conformance IDs); Limitations and Revision history renumbered to §14 and §15 to keep the clusters in publication order; no published module ID, error code or conformance ID of parts 1 and 2 removed or renamed. | THEMIS-STDLIB-001 |
| 0.0.4 | 31 December 2026 | Part 4 published additively: the Agent SDK cluster of WP-25 (Agent SDK §14) with two new modules (`std.agent.tool`, `std.agent.policy`), eleven new closed error codes (`STD-E-AGT-01` to `STD-E-AGT-11`) and six new conformance IDs (`STD-AGT-01` to `STD-AGT-06`); the three components of the Agent SDK line of THEMIS-LANG-LDS-001 §11 (structured tools, typed inputs, capability policies) stated as MUST text with at least one fixture row each and mapped in §14.6; a capability policy over the closed capability class and rights sets of grammar v1.1 with a static compile and verification refusal and a runtime dispatch refusal returning `STD-E-AGT-08`; the WP-25 refusal fixture for a tool call outside its capability policy stated as `STD-AGT-04`; the scope guard distinguishing the Agent SDK cluster from the compiler agent interface of THEMIS-ARCH-LANG-001 §5.1 recorded in §0 and §14; common conventions, scope, limitations and counts updated (twenty-seven modules, eighty error codes, fifty-three conformance IDs); Limitations and Revision history renumbered to §15 and §16 to keep the clusters in publication order; no published module ID, error code or conformance ID of parts 1, 2 and 3 removed or renamed. | THEMIS-STDLIB-001 |
| 0.0.5 | 31 December 2026 | PATCH, additive traceability: the cryptographic hash and keyed message authentication algorithms of §10.2 are fixed for V1 to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) by record DR-LDS-D31, with a closed primitive selector, a key length accepted of 0 to 64 bytes, a 32-byte authentication tag and the error-code mapping of §10.3; added the algorithm item in §10.2, the fixture sentence in §10.5, the traceability in §15 and the record in the header list; the random byte generation family and the constant-time tag comparison design choice are unchanged; no MUST text, published module ID, error code, conformance ID or capability rule changed. | THEMIS-STDLIB-001 |
| 0.0.6 | 1 January 2027 | MINOR, additive closure (WP-28): recorded the real TLS provider (TLS 1.2 through macOS Security.framework SecureTransport/SecTrust, verification by default against explicit trust anchors only, explicit opt-in disable as the only disable path, `STD-E-NET-07`/`08`/`09` mapping, TLS connection handles usable by send/receive, in-process server peer `tls_accept` and local loopback peer `tls_loopback`), the ABI 0.5.0 host-buffer convention for observable receive bytes (socket/TLS/HTTP/WebSocket/file/directory bytes, whole-value copy, explicit allocator, count-only APIs kept), DNS address formatting (`dns_resolve_addr`, bounded eight-address cap), static operation-right `requires` annotations with `CAP-RIGHT-ABSENT`, the WebSocket accept/frame codec and byte observability, the codec encode side over the Bytes primitives with `out_limit` (and the bounded pure codec having no blocking stream operation), the HTTP loopback exchange with streaming body write/read, and the HTTP server wire-head parse, dynamic response bodies and genuine concurrent in-flight drain through the structured task scope and deadline setter. No published module ID, error code, conformance ID or capability rule changed. | THEMIS-STDLIB-001 |
| 0.0.7 | 1 January 2027 | PATCH, additive traceability (WP-28 router/middleware handler closure): recorded that a handler in `std.http.router` and `std.http.middleware` is a first-class function value (TIR 0.0.9 `fn_ref`/`call_indirect`): `route_register` stores the handler value and `route_dispatch` calls the matched handler directly with the request value returning its Result unchanged; `middleware_run` takes the application handler function value, calls it only after every slot passes and maps a handler err to STD-E-HTT-06; a short-circuiting slot or malformed chain returns STD-E-HTT-05 without calling the handler; handler errors in the router propagate as the handler value. No published module ID, error code, conformance ID or capability rule changed. | THEMIS-STDLIB-001 |
| 0.0.8 | 1 January 2027 | MINOR, additive closure (WP-29 system and Agent SDK closure): recorded the capability class query `_themis_rt_capability_class` and closed class tags (0 generic default, 1 filesystem, 2 network, 3 process_control, 4 ffi, 5 device; -1 not live) with the policy class-identity refusal of `STD-E-AGT-08`; runtime capability attenuation (`attenuate` / TIR `capability_derive` lowering to `_themis_rt_capability_derive`, narrowed rights mask enforced by the host) and `capability_revoke` lowering to `_themis_rt_capability_revoke`, with the value-taking policy and dispatch APIs (`policy_check_value`, `tool_invoke_value`, `tool_invoke_handler_value`) that return a receipt carrying the decision and the supplied capability value; `std.agent.tool` dispatch effects `task_control`, `cancel` and `clock` for the elapsed invocation timeout; typed input realised over scalar Int/Bool/Text, a bounded two-field record and a bounded list, and application handler function values through `tool_invoke_handler`; the Agent SDK capability class-identity and runtime-attenuated-rights clauses of `STD-AGT-03`/`STD-AGT-04` are executable. No published module ID, error code, conformance ID or capability rule changed; the transport, wire schema and serialization format remain unfixed. | THEMIS-STDLIB-001 |
| 0.0.9 | 1 January 2027 | MINOR, additive closure (AV1 zero-copy host-buffer reads, ABI 0.6.0): recorded the direct-into read family for `std.fs.file/file_read_into` (`_themis_rt_fs_read` through a text-buffer binding), `std.fs.dir/dir_entry_name_into` (`_themis_rt_fs_dir_name_into`), `std.net.socket/net_recv_bytes`, `std.net.tls/tls_recv_bytes` and the protocol/server receive helpers (`_themis_rt_net_recv_into`), `net_udp_recv_bytes` (`_themis_rt_net_udp_recv_into`) and `std.net.dns/dns_resolve_addr` (`_themis_rt_net_resolve_addr_into`): the host borrows the caller-owned module `Text` buffer for the call only, creates no host buffer and retains no pointer, initializes `[0, n)` on success, writes nothing on a too-small DNS/directory-name buffer, accepts capacity 1..1048576 for network/file and any positive capacity for DNS/directory names, and leaves the ABI 0.5.0 host-buffer producers and accessors as the compatibility/length-query fallback; recorded that host status `-11` maps to `STD-E-MEM-01` in the read error mappings. Recorded the V1 caller-uniqueness/immutability obligation for the nominally immutable buffer and the host-owned directory-name/DNS copy as a limitation. No published module ID, error code or conformance ID changed. | THEMIS-STDLIB-001 |

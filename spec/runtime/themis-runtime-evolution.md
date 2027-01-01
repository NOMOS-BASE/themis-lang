# Themis Runtime Evolution and Supervisor, version 0.1.0

## Companion artifact: reloadable units and generations, reachability registry, state migration contract, external supervisor contract, LOAD fixtures and runtime evidence

**Document ID:** THEMIS-REVEVO-001  
**Version:** 0.1.0  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §5.9, §9, §11, §12 and §19 Stage F; §18  
**Date:** 1 January 2027  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001](../architecture/themis-architecture-spec.md))  
**Decision records:** [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md), [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md), [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md), [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md), [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)  
**Schema file:** [`spec/runtime/themis-runtime-evolution.schema.json`](themis-runtime-evolution.schema.json)  
**Record kinds:** `themis.reloadable_unit_manifest.v1`, `themis.reachability_handle.v1`, `themis.reachability_report.v1`, `themis.quiescence_record.v1`, `themis.state_migration_contract.v1`, `themis.migration_validation.v1`, `themis.supervisor_health_request.v1`, `themis.supervisor_health_response.v1`, `themis.supervisor_restart_policy.v1`, `themis.generation_archive.v1`, `themis.supervisor_state.v1`, `themis.deployment_record.v1`, `themis.runtime_evidence.v1`  
**Record schema version:** `1.1` for every record kind of this version  
**Examples:** [`spec/runtime/fixtures/`](fixtures/)

## 0. Authority and scope

This document is the versioned normative companion artifact for the runtime-evolution work package WP-19 ("Runtime evolution and external supervisor") of the [build plan](../../docs/plan/build-plan.md) and for GATE-08 of the same plan. It publishes the concrete contracts that [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) (D-13) fixes for the V1 runtime-evolution profile, that [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md) (D-29) fixes for the tier boundary, that [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md) (D-30) fixes for the generation arena, and that [THEMIS-ARCH-LANG-001 §5.9, §9, §11, §12, §18 and §19 Stage F](../architecture/themis-architecture-spec.md) state as the architecture obligations of the supervisor, safe reclamation, state migration and process-generation replacement.

It also carries the state of Stage A1 of [THEMIS-ARCH-LANG-001 §19](../architecture/themis-architecture-spec.md): module loading, dispatch indirection, generation IDs, the compiler as a swappable module and the fail-closed reachability registry are delivered there first; Stage F keeps the supervisor, process-generation replacement and state migration in full. Both stages are expressed against the same contracts of this document.

Authority boundaries:

- [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) owns the runtime-evolution levels (hot-load, hot-reload and hot-swap all in V1), the frozen generation and swap contract (generation ID format, the two generations `current` and `old`, the external supervisor observing generations, durable metadata for the current generation and the rollback target, the migration contract declaring `forward`, `reverse` or `irreversible`), the reachability handle classes (stack frame, callback, thread, task, function reference, external handle), the rule that code and metadata are unloaded only when the reachability registry confirms no handle can reach the old generation, the fail-closed rejection of a third load while the old generation is reachable, the prohibition of a purge-and-kill policy, the verifier-checked change classification, the rule that the compiler and every standard-library module delivered in V1 are reloadable units, and the conformance test IDs `LOAD-01` to `LOAD-05`, `MIG-01` and `SUP-01`.
- [DR-ARCH-D29](../../docs/decisions/DR-ARCH-D29.md) owns the two-tier execution model at the change-frequency boundary (L0-L4), the role of bytecode as the carrier of the dynamic tier L4, the interpreter as tier 0, and the rule that the hot-swap contract of D-13 is unchanged. This artifact reads the tier table from D-29 and does not restate a different tier boundary.
- [DR-ARCH-D30](../../docs/decisions/DR-ARCH-D30.md) owns the generation-scoped arena lifetime, the reachability registry as the only release gate for a generation arena, the prohibition of static escape analysis alone as a release reason, the fail-closed rejection of a swap that would change the lifetime of an existing value across a generation boundary, and the prohibition of runtime ownership or reference-count promotion.
- [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md) owns the compiler as a reloadable unit from the first implementation slice and the reservation of generation ID and versioned export fields in the first TIR schema version.
- [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md) and [THEMIS-BYTECODE-001 §1.2 and §16](../bytecode/themis-bytecode.md) own the bytecode container header (`module_id`, `generation_id`, `tir_hash`, `format_version`), the loader rules `BC-GEN-IDENTITY`, `BC-GEN-THIRD-LOAD` and `BV-GEN-MISMATCH` and the rule that `generation_id` is carried opaquely; the concrete generation-ID allocation format is fixed by §1.2 of this artifact as D-13 records.
- [THEMIS-TIR-SCHEMA-001 §1.2](../tir/themis-tir-schema.md) owns the TIR module fields `module_id`, `generation_id`, `export_table`, `source_revision` and the `dispatch` instruction; this artifact consumes them and does not change any TIR field.
- [THEMIS-ABI-001 §7.1](../abi/themis-abi-arm64.md) owns the `themis.module_meta.v1` record and the `dispatch_slots` item shape `{export_name, slot_symbol, target_symbol}`; §1.3 of this artifact reuses that item shape unchanged.
- [THEMIS-ASSURANCE-SPEC-001 §5.10](../assurance/themis-assurance-spec.md) and [THEMIS-ARCH-LANG-001 §5.10](../architecture/themis-architecture-spec.md) own the authority boundary: the runtime supervisor writes runtime evidence only and reads module metadata only; it reads policy and the promotion decision record and does not write them. The policy engine owns promotion.
- [THEMIS-ARCH-LANG-001 §22](../architecture/themis-architecture-spec.md) owns the evidence vocabulary. The runtime evidence record of §5 is a `Test` class record: an empirical observation of executions. It is not a proof, a static analysis verdict or an assurance status.

If this artifact and an owning specification differ, the owning specification wins.

Scope reconciliation note for the fixture definitions: the five `LOAD` fixtures of D-13 are quoted verbatim in §6.1. The fixture titles of the WP-19 planning input phrase the same behaviours with different numbering (a replacement while a stack frame is active, an unload with a callback outstanding, a replacement across threads, a task or function reference still reachable, and an invalid migration leading to rollback). Where that shorthand and the D-13 text differ, the D-13 text governs because D-13 is the DECIDED owning record and §6.1 quotes it. §6.3 gives the explicit mapping from each shorthand behaviour to the D-13 conformance test ID that exercises it; the invalid-migration-rollback behaviour is the D-13 `MIG-01` fixture, not `LOAD-05`.

Scope limits of version 0.1.0 are stated in §9.

## 1. Reloadable unit and generation model

### 1.1 Reloadable unit and tier

A **reloadable unit** is one module together with one generation of that module. Every module delivered in V1 is a reloadable unit: the compiler and every standard-library module delivered in V1 are reloadable units under the same model (D-11, D-13). A unit carries a stable `module_id`, a `generation` ID, a versioned export table and dispatch indirection (D-11, D-13).

The tier of a unit is the change-frequency tier of D-29. The tier table is read from D-29 and not redefined here:

| Tier | Modules (D-29) | Execution mode (D-29) | Carrier of the unit | Replacement mechanism (D-29) |
|---|---|---|---|---|
| L0-L1 | Boot and core, runtime services | AOT native (LLVM), immutable | Native object with `themis.module_meta.v1` | Blue-green replacement (process-generation replacement) |
| L2-L3 | Standard library, framework | AOT native, versioned | Native object with `themis.module_meta.v1` | Blue-green deployment or version switch |
| L4 | Business logic | Validated bytecode on the verified VM interpreter (tier 0) | Bytecode container `THEMIS-BYTECODE-001` format 0.0.2 | Hot-load, hot-reload and hot-swap under the two generations `current` and `old` |

A unit at L4 MUST be carried as bytecode validated at load time by the load-time validator of THEMIS-BYTECODE-001 before any instruction executes (D-02, D-29). A unit at L0-L3 MUST be delivered AOT native. No JIT, no deoptimization and no in-place swap is part of V1; the generation replacement of §1 and §2 is the only replacement mechanism (D-29).

Version 0.1.0 implements the runtime-side loader of the L0-L3 native tiers. The loader accepts a decoded native object for an `aot_native` unit, and `themis-runtime` executes its dispatch slots through the object's native symbol table. A native object carries the module and generation identity (`module_id`, `generation_id`, `tir_hash`), the ABI profile and the symbol table `{symbol -> {params, result, implementation}}`; the `target_symbol` of every dispatch slot MUST resolve to a symbol of the table. The supported native object format version is `0.0.1`; an object in any other format version is an unsupported native asset and fails closed with `REVO-ERR-TIER`.

A native symbol implementation is one of: a constant (deterministic fixture), a host-bound function pointer (the host adapter binds the code), or a **native executable** produced from the unit by the native toolchain. The executable bridge is the process-isolated machine-code path of version 0.1.0: `themis-runtime` spawns the executable directly (no shell), waits for it and maps its exit status to the `i64` result of the symbol. The executable entry point is the nullary `themis_main () -> i64` of `themis-build` executable mode; an executable-backed symbol that declares parameters or a non-`i64` result is an unsupported native asset (`REVO-ERR-TIER`). The OS truncates the exit status to its platform range (0..=255 on Unix); the bridge exposes that status verbatim. A spawn failure or a termination without an exit status fails closed with `REVO-ERR-VM`. In-process loading of Mach-O code (`dlopen`/FFI) is outside `themis-runtime`'s `#![forbid(unsafe_code)]`, std-only boundary; this is the DECIDED limitation of §9.3 item 8. The executable bridge is the feasible machine-code path and is exercised against real LLVM-generated executables built by `themis-build` in the runtime-evolution suite.

### 1.2 Generation identity

A **generation** is one immutable build of one module. A generation ID is the string:

```text
<module_id>@g<n>
```

with these rules:

- `<module_id>` is the stable `module_id` of the module, verbatim.
- `<n>` is a decimal positive integer allocated monotonically per `module_id` inside one process lifetime, starting at `1`. The first load of a `module_id` in a process allocates `@g1`, the next `@g2`, and so on.
- A generation ID is never reused after reclamation. A rollback switches the current generation back to the retained generation ID; it does not allocate a new ID.
- The closed form is `^[A-Za-z0-9._-]+@g[1-9][0-9]*$` and is recorded in the schema of §7.
- The generation ID is the value carried opaquely as `generation_id` in every TIR module ([THEMIS-TIR-SCHEMA-001 §1.2](../tir/themis-tir-schema.md)), in every bytecode container header ([THEMIS-BYTECODE-001 §1.2](../bytecode/themis-bytecode.md)) and in `themis.module_meta.v1` ([THEMIS-ABI-001 §7.1](../abi/themis-abi-arm64.md)). This artifact fixes the allocation format; it does not change those field definitions.
- At most two generations of one `module_id` are loaded at once: `current` and `old`. Loading a third generation while `old` is still reachable MUST fail closed with `BC-GEN-THIRD-LOAD` (bytecode loader) or an equivalent loader rejection for the native tiers; a purge-and-kill policy is prohibited (D-13).

### 1.3 Reloadable-unit manifest record

The manifest record `themis.reloadable_unit_manifest.v1` is the authoritative description of one reloadable unit. It is a closed object; the schema of §7 validates it.

| Field | Type | Required | Rule |
|---|---|---|---|
| `record_kind` | string | yes | Constant `themis.reloadable_unit_manifest.v1`. |
| `schema_version` | string | yes | `1.0` for this artifact version. |
| `module_id` | string | yes | Stable module identifier; MUST equal the TIR `module_id` and the bytecode header `module_id`. Pattern `^[A-Za-z0-9][A-Za-z0-9._-]*$`. |
| `generation` | string | yes | Generation ID of §1.2; MUST equal the TIR `generation_id` and the bytecode header `generation_id`. |
| `tier` | string | yes | One of `L0`, `L1`, `L2`, `L3`, `L4` per §1.1. |
| `carrier` | string | yes | `bytecode` when the unit is carried as a bytecode container; `aot_native` when the unit is a native object. An L4 unit MUST be `bytecode`; an L0-L3 unit MUST be `aot_native`. |
| `tir_hash` | object | yes | The D-01 hash record `{canonicalization_version, hash_algorithm, digest}` of the canonical TIR the unit was produced from ([THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md)); a bare digest is rejected. |
| `bytecode_version` | string or null | yes | Format version of THEMIS-BYTECODE-001 when `carrier` is `bytecode` (`"0.0.2"` in this release, the `format_version` the `themis-bytecode` reader implements; the manifest value MUST equal the container header `format_version`); `null` when `carrier` is `aot_native`. |
| `abi_profile` | object | yes | `{abi_profile_version, target_triple, structures}`. `abi_profile_version` is `"0.0.1"` for V1 ([THEMIS-ABI-001](../abi/themis-abi-arm64.md)); `target_triple` is `"arm64-apple-macosx14.0.0"` for the V1 target. |
| `abi_profile.structures` | array | yes | Sorted list of the ABI structure classes the unit relies on, from the closed set `scalar`, `fat_value`, `handle`, `record`, `tuple`, `array`, `sum`, `slice`, `linear`, `atomic`, `borrow`, `fn`. `scalar` covers the integer, floating-point, boolean and zero-sized kinds of [THEMIS-ABI-001 §2.1](../abi/themis-abi-arm64.md); `handle` covers allocator, region, arena and capability handles; `sum` covers enum, result and option. Duplicates are rejected. |
| `field_layout` | array or omitted | no | Sorted list of `{record, field, offset, size, type}` entries giving the per-record field layout of the generation. `offset` and `size` are byte counts; `type` is one of the 21 non-`param` TIR kinds of [THEMIS-ABI-001 §2.1](../abi/themis-abi-arm64.md). Entries are sorted by `record` then `field` and unique. When present it is the authoritative field-level layout for the `LOAD-05` ABI check; when omitted only the structure-class, export and signature checks apply (§9.3 item 7). |
| `dispatch_slots` | array | yes | Sorted by `export_name`; one `{export_name, slot_symbol, target_symbol}` item per export table entry of kind `fn`, reusing the item shape of `themis.module_meta.v1` ([THEMIS-ABI-001 §7.1](../abi/themis-abi-arm64.md)). Empty only when the module exports no function. |

Loading a manifest that disagrees with the TIR module `module_id`, `generation_id` or `tir_hash`, or that names an `abi_profile_version` other than `0.0.1`, fails closed with `REVO-ERR-MANIFEST`.

### 1.4 Loading order

A loader MUST perform these steps in order and MUST stop at the first failure:

1. Decode and validate the artifact: for a bytecode carrier, the decoder and load-time validator of [THEMIS-BYTECODE-001 §16](../bytecode/themis-bytecode.md) run before any instruction executes; for a native carrier, the object is decoded into its module identity, ABI profile and native symbol table.
2. Validate the manifest of §1.3 against the artifact identity (`module_id`, `generation`, `tir_hash`, `bytecode_version`, `abi_profile`): a bytecode manifest agrees with the container header, and a native manifest agrees with the native object's `module_id`, `generation_id` and `tir_hash` and resolves every dispatch `target_symbol` in the object's symbol table. Failure: `REVO-ERR-MANIFEST`.
3. Classify the tier of §1.1 and check the carrier discipline (`L4` requires bytecode; `L0-L3` requires native). A bytecode manifest with a native artifact, an `aot_native` manifest with a bytecode artifact, a native object in an unsupported format version, an executable-backed symbol that is not a nullary `i64` entry point, and a generation that changes the tier or carrier of the module's current generation fail here. Failure: `REVO-ERR-TIER`.
4. Check the generation sequence of §1.2 and the two-generation bound. A third generation loaded while `old` is reachable fails closed with `BC-GEN-THIRD-LOAD` or the native-tier loader rejection; no purge-and-kill occurs.
5. Check the change class of the new generation against the current generation by the verifier: a body-only change is reloadable; an export entry or function signature change MUST be rejected with the stable code `TIR-CHANGE-CLASS-01` ([THEMIS-DIAG-REG-001 §3.9](../diagnostics/themis-diagnostics-registry.md); D-13 `LOAD-05`).
6. Validate the ABI and capability compatibility of the new generation with the loaded generations: `abi_profile_version`, `target_triple`, `structures`, the per-record `field_layout` (`record`, `field`, `offset`, `size` and `type` of every entry), export signatures and capability requirements. Failure: `REVO-ERR-ABI`. A `field_layout` difference is rejected even when the total record size is unchanged, and an incoming generation that omits `field_layout` while the current generation carries it is rejected. A native object whose ABI profile disagrees with its manifest is rejected with `REVO-ERR-ABI` as well.
7. Register the new generation as `old` = previous `current` and `current` = new generation, write the durable metadata of §4.5, and switch the dispatch slots atomically (§1.5). The call-site code is never patched ([THEMIS-ABI-001 §3.3](../abi/themis-abi-arm64.md)).
8. Quiesce and drain the previous `current` generation by §1.5 and reclaim it by §2.3 only when the reachability registry confirms no handle can reach it.

For hot-load of a module not yet loaded in the process, steps 1, 3, 4 (as `@g1`), 6 and 7 apply and the module becomes `current` with no `old` generation. For hot-reload of a module already loaded, step 5 classifies the change and step 7 replaces the dispatch targets while existing invocations complete on the old generation.

### 1.5 Quiesce and drain rules

- **Quiesce.** A quiesce request for a generation stops new entries into that generation: every dispatch through a dispatch slot checks the slot's current generation and enters the new generation, and an external `call` naming the old export resolves through the current export table. In-flight execution on the old generation continues to completion.
- **Drain.** Drain is complete only when a registry query of §2.2 reports `reachable_resources` empty for the old generation. An elapsed time, a thread count or a static escape analysis MUST NOT be used as the drain condition (D-30).
- **Quiescence acceptance.** The loader records a `themis.quiescence_record.v1` (§2.4) with `accepted` true only after the empty `reachable_resources` report is observed. A quiescence record with `accepted` true and a non-empty `reachable_resources` array is rejected (`REVO-ERR-QUIESCE`).
- **Rollback is a switch.** Rolling back to the retained previous generation is a switch of the `current` generation back to the retained generation ID; it does not invalidate a generation that is still reachable and does not allocate a new generation ([THEMIS-ARCH-LANG-001 §19 Stage A1](../architecture/themis-architecture-spec.md)).

## 2. Reachability registry

### 2.1 Handle categories

The reachability registry is the single gate that tracks every handle that can reach a module generation. The category set is closed at six members; a handle that does not fit one of them MUST NOT reach a generation, and the registry refuses an unclassified handle (`REVO-ERR-HANDLE-CATEGORY`). The six categories are those of D-13 and D-30.

| Category | Meaning | Registration event | Removal event |
|---|---|---|---|
| `stack_frame` | A live stack frame executing or returning into the generation, or holding a return address or value owned by the generation | The frame enters a function of the generation | The frame returns or unwinds |
| `callback` | A registered callback or continuation whose code or owned data belongs to the generation | The callback is registered with a runtime or external API | The callback is invoked to completion, cancelled or deregistered |
| `thread` | A thread whose entry point, thread-local state or current frame belongs to the generation | The thread starts in or enters the generation | The thread exits or leaves the generation |
| `task` | A structured task (scope task, joinable task) whose code or state belongs to the generation | The task is spawned | The task completes, is cancelled or is joined |
| `function_reference` | A first-class function reference (`fn` value), dispatch slot value or closure-free code pointer of the generation held in a value, table or message | The reference is created or stored where it can outlive a frame | The last holder releases, overwrites or drops the reference |
| `external_handle` | A handle registered outside the runtime process (host table, effect handle, OS registration, external call back into the generation) | The handle is registered with the external owner | The external owner deregisters it and the runtime records the removal |

Registration and removal are the only two registry operations. Every handle is registered before its first use and removed only when it can no longer reach the generation. The registry records each handle in a `themis.reachability_handle.v1` record (schema of §7): `handle_id`, `module_id`, `generation`, `category`, `owner`, `state` (`held` or `released`), monotonic `registration_seq` and `released_seq` (null while `held`).

### 2.2 Queries and report

A registry query for a `(module_id, generation)` returns a `themis.reachability_report.v1` record:

| Field | Type | Rule |
|---|---|---|
| `record_kind` | string | Constant `themis.reachability_report.v1`. |
| `schema_version` | string | `1.0`. |
| `module_id`, `generation` | string | The queried module and generation. |
| `query_seq` | integer | Monotonic query sequence number, at least 1. |
| `reachable_resources` | array | Every `held` handle of that generation as `{handle_id, category}`, in registration order; empty means no category can reach the generation. |
| `reclaimable` | boolean | True only when `reachable_resources` is empty. A report with `reclaimable` true and a non-empty array is rejected (`REVO-ERR-REPORT`). |

### 2.3 Unload rule and reclamation timing

- **Unload prohibition.** Code, metadata and the generation arena of a module generation MUST NOT be reclaimed while any resource is reachable from any of the six registry categories. The normative rule is: the runtime MUST NOT reclaim a resource reachable from any registry category (`stack_frame`, `callback`, `thread`, `task`, `function_reference`, `external_handle`).
- **Single gate.** The reachability registry is the only release gate for code, metadata and the generation arena (D-13, D-30). Static escape analysis alone MUST NOT be used to free the arena.
- **Reclamation timing.** Reclamation of a resource may occur only after both conditions hold for its generation: (a) the registry reports `reachable_resources` empty, and (b) a quiescence acceptance of §1.5 (`themis.quiescence_record.v1` with `accepted` true) is recorded for the generation. The generation arena of a module generation is freed through the same gate (D-30), and a swap that would change the lifetime of an existing value across a generation boundary is rejected fail-closed.
- **Fail closed.** If the registry cannot answer, if a handle is unclassified, or if the report is not empty, reclamation MUST NOT occur. A purge-and-kill policy, a timed unload, a thread-count heuristic or a static-only release reason is prohibited. A loader that cannot guarantee the rule refuses the replacement.
- **Third load.** Loading a third generation while `old` is still reachable fails closed with no purge-and-kill (D-13; `BC-GEN-THIRD-LOAD`, `BV-GEN-MISMATCH`).
- **No promotion.** The runtime does not add reference counting or shared ownership and does not promote ownership or lifetime at runtime (D-30); no runtime path exists to do so.

### 2.4 Quiescence levels by tier

The quiescence level names the boundary at which the replacement of a generation is observed. It is derived from the D-29 tier table of §1.1 and is recorded in `themis.quiescence_record.v1` (`quiescence_level` in `process`, `version` or `generation`):

| Quiescence level | D-29 tier | Replacement boundary | Quiescence accepted when |
|---|---|---|---|
| `process` | L0, L1 | Process-generation replacement (blue-green); the old process is quiesced at the process boundary | The supervisor reports the old process stopped and no external handle remains registered to it |
| `version` | L2, L3 | Version switch of a versioned native module inside a running process | The registry of the module generation reports `reachable_resources` empty |
| `generation` | L4 | Hot-swap of a bytecode generation under the two generations `current` and `old` | The registry of the module generation reports `reachable_resources` empty and the drain of §1.5 completed |

The `themis.quiescence_record.v1` record carries `module_id`, `generation`, `tier`, `quiescence_level`, `accepted`, `reachable_resources` and `accepted_after_seq` (null when not accepted). Reclamation requires `accepted` true and an empty `reachable_resources` array; every level uses the same registry gate and differs only in the boundary that is quiesced.

Version 0.1.0 loads L0-L3 `aot_native` units, so a `themis.quiescence_record.v1` is produced for every tier: `process` for L0 and L1, `version` for L2 and L3, and `generation` for L4. Every level uses the same registry gate; the level names the replacement boundary that is quiesced, not a different unload rule.

## 3. State migration contract

### 3.1 Contract record

State migration requires an explicit versioned migration contract ([THEMIS-ARCH-LANG-001 §11.4](../architecture/themis-architecture-spec.md); D-13). The contract is the `themis.state_migration_contract.v1` record:

| Field | Type | Required | Rule |
|---|---|---|---|
| `record_kind` | string | yes | Constant `themis.state_migration_contract.v1`. |
| `schema_version` | string | yes | `1.0`. |
| `migration_id` | string | yes | Stable identifier of the migration contract. |
| `from_generation` | string | yes | Generation ID the state is migrated from. |
| `to_generation` | string | yes | Generation ID the state is migrated to. |
| `state_schema_before` | string | yes | Versioned identifier of the state schema before migration. |
| `state_schema_after` | string | yes | Versioned identifier of the state schema after migration. |
| `direction` | string | yes | Closed set `forward`, `reverse` or `irreversible` (D-13). `forward` declares that a forward transform exists; `reverse` declares that the forward transform has a declared reverse transform; `irreversible` declares that no reverse transform exists and that rollback after migration is not available. |
| `transform_rules` | array of strings | yes | Ordered rules that define the transform from the before state to the after state. Every field of the before schema is covered by a rule or appears in `incompatible_fields`. |
| `validation_checks` | array | yes | `{check_id, description}` items that the validator runs before traffic shift. |
| `incompatible_fields` | array of strings | yes | Fields of the before schema with no representation in the after schema. A non-empty list with `direction` `forward` is rejected (`REVO-ERR-MIGRATION`); such a contract MUST declare `irreversible` or pair the field with a declared reverse transform. |

### 3.2 Validation before traffic shift and failure behaviour

- **Validated before traffic shift.** The migration contract MUST be validated before traffic is moved to the new generation ([THEMIS-ARCH-LANG-001 §11.4](../architecture/themis-architecture-spec.md)). Validation runs every `validation_checks` item against the declared state; its result is the `themis.migration_validation.v1` record `{migration_id, validated, checks[{check_id, outcome in pass|fail|skipped}], failing_check_ids, action}`.
- **Migration fail.** A migration whose validation fails (`validated` false or any check `fail`) MUST abort the replacement and keep the old generation as `current`. `action` MUST be `abort_keep_old_generation`; traffic MUST NOT shift. A record with `validated` false and `action` `proceed` is rejected (`REVO-ERR-MIGRATION-VALIDATION`).
- **State incompat.** A state incompatibility (an `incompatible_fields` entry, a state schema disagreement or a failed compatibility check) rejects the switch and rolls back to the old generation: `action` is `reject_switch_rollback`. The old generation is retained and the rollback target of §4.5 remains valid.
- **Irreversible.** A contract with `direction` `irreversible` declares that no reverse transform exists. After the traffic shift of an irreversible migration has committed, rollback MUST fail closed: the rollback event records `result` `failed_not_available` with `state_migration` `irreversible_no_reverse`, and no reverse transform is attempted or invented.
- **Cross-generation value.** A swap that would change the lifetime of an existing value, that is a value escaping across a generation boundary, is rejected fail-closed (D-30). Such a value MUST be carried across the boundary only by a declared migration contract, not by a runtime pointer move or ownership promotion.
- **Assurance of the before-state.** Validation runs on the declared state schemas of the contract; it does not claim that arbitrary external state is covered. State outside the declared schema is recorded as not covered and the migration fails closed.

### 3.3 Replacement sequence

Process-generation replacement follows the seven steps of [THEMIS-ARCH-LANG-001 §11.5](../architecture/themis-architecture-spec.md): (1) start a candidate generation; (2) validate runtime and module compatibility (steps 1-6 of §1.4 and the `themis.migration_validation.v1` record of §3.2); (3) run health and assurance checks (the health protocol of §4.2); (4) transfer eligible state under the contract of §3.1; (5) shift traffic under policy; (6) observe the candidate; (7) commit or roll back. Steps 2 and 4 MUST complete with a validated result before step 5 shifts traffic. Every replacement and rollback appends an event to the runtime evidence of §5.

## 4. Supervisor contract

### 4.1 External process boundary

The runtime supervisor is a process external to the runtime it supervises ([THEMIS-ARCH-LANG-001 §5.9 and §12](../architecture/themis-architecture-spec.md)). The runtime process and its supervisor MUST have separate failure domains; in-process code cannot recover from arbitrary process termination. The supervisor monitors process and runtime generations, manages health checks, coordinates safe generation replacement, retains rollback artifacts, records runtime evidence and restarts failed generations under policy. Under the authority matrix of [THEMIS-ARCH-LANG-001 §5.10](../architecture/themis-architecture-spec.md), the supervisor writes runtime evidence only, reads module metadata only, reads policy and the promotion decision record, and writes the runtime generation.

### 4.2 Health-check protocol

The health-check protocol has two message records.

`themis.supervisor_health_request.v1`: `{supervisor_id, probe_seq, target_process_id, target_generation}`.

`themis.supervisor_health_response.v1`: `{supervisor_id, probe_seq, target_process_id, generation, status, last_heartbeat_seq, durable_state_checkpoint, observed_replacements, detail}`.

| Field | Rule |
|---|---|
| `status` | Closed set `healthy`, `degraded`, `unhealthy`, `unreachable`. A response carries the status observed at that probe. |
| `last_heartbeat_seq` | Monotonic sequence of the last heartbeat the worker recorded before answering; 0 means none. |
| `durable_state_checkpoint` | Reference to the durable state checkpoint the worker has committed; must be the same checkpoint the supervisor durable metadata of §4.5 names for a healthy commit. |
| `observed_replacements` | Number of committed replacements the worker has observed since start. |
| `detail` | Optional free-text detail; null when absent. |

A response MUST echo the request `supervisor_id`, `probe_seq` and `target_process_id`; a mismatched echo is rejected (`REVO-ERR-HEALTH-ECHO`). The probe interval, the heartbeat interval and the threshold that turns a missing heartbeat into `unreachable` are supplied by the restart policy of §4.3 (policy-declared); version 0.1.0 fixes no numeric interval and requires a policy record to declare them. A probe that gets no response is recorded as `unreachable` with `observed_replacements` carried from durable state.

### 4.3 Restart policy

The restart policy is the `themis.supervisor_restart_policy.v1` record:

| Field | Type | Rule |
|---|---|---|
| `policy_id`, `policy_source` | string | Stable identifier and the policy decision record that declares the values. |
| `max_restarts` | integer | Maximum restarts allowed within `period_seconds`; `0` means no restart is permitted and a failure escalates immediately. |
| `period_seconds` | integer | Length of the restart counting period, at least 1. |
| `restart_on` | array | Unique subset of `unreachable`, `unhealthy`, `process_exit`; the conditions on which the supervisor restarts the failed generation. |
| `escalation` | string | `parent_supervisor` when a restart intensity above the declared bound escalates to a parent supervisor; `fail_closed_stop` when it stops the system and leaves the record for human decision. |

The numeric values are declared by the policy source; this artifact fixes the record shape and the fail-closed behaviour: a missing or invalid policy record MUST stop restart attempts rather than restart without a bound (`REVO-ERR-RESTART-POLICY`). A restart MUST restart the generation named by the durable metadata of §4.5, not an unrecorded generation.

### 4.4 Retained rollback artifacts

The supervisor retains one `themis.generation_archive.v1` record per retained generation: `{module_id, generation, tier, carrier, tir_hash, bytecode_version, abi_profile, artifacts[{artifact_kind, artifact_digest}], retained_for_rollback}`. `artifact_kind` is one of `bytecode_container`, `native_object`, `module_meta` or `tir`; every digest is the D-01 hash record of §1.3. At minimum the supervisor retains the current generation, the old generation while it is reachable or retained, and the generation named as the rollback target in the durable metadata. An archive is released only after the replacement is committed and the retention policy releases it; the archive named as the rollback target MUST NOT be released while it remains the rollback target. A rollback target archive that is missing, unreadable or fails its digest comparison makes rollback fail closed (`REVO-ERR-ARCHIVE`).

### 4.5 Durable state requirements

Durable metadata is the `themis.supervisor_state.v1` record: `{supervisor_id, current_generation{module_id, generation}, rollback_target{module_id, generation, archive_digest}, durable_state_ref, committed_replacement_id, pending_replacement_id, write_seq}`. Rules:

- The record MUST be written durably before the traffic shift of step 5 of §3.3, with `pending_replacement_id` naming the replacement in progress, `current_generation` the old generation and `rollback_target` the old generation with its archive digest. Traffic MUST NOT shift while the durable record still names an earlier `write_seq`.
- On commit (step 7), the record is written durably with `current_generation` the new generation, `rollback_target` the previous generation and `pending_replacement_id` null. On abort or rollback it is written durably back to the previous values.
- `write_seq` is monotonic; a durable record with a lower `write_seq` than the last write MUST be rejected as stale.
- After a supervisor restart or a worker fault injection, the supervisor reads the durable record and recovers `current_generation` and `rollback_target` from it; required durable state is recovered from `durable_state_ref` and the committed generation, never reconstructed from process memory alone.
- `durable_state_ref` names a durable state store that survives worker and supervisor process termination; the supervisor MUST verify the store is readable before treating recovery as complete.

### 4.6 Fault-injection points and recovery behaviour

| Fault-injection point | Injection | Expected recovery behaviour |
|---|---|---|
| Supervisor process termination | `SIGKILL` the supervisor process | A parent supervisor or restart unit restarts the supervisor; it reads `themis.supervisor_state.v1`, recovers `current_generation` and `rollback_target`, checks health and continues with no committed replacement lost |
| Worker process termination outside a replacement | `SIGKILL` the worker process | Supervisor observes `unreachable` or `process_exit`, applies the restart policy of §4.3, restarts the generation named by durable metadata and restores durable state from `durable_state_ref` |
| Worker process termination during a pending replacement | `SIGKILL` the worker after the durable pending write and before the shift commits | Supervisor discards the pending replacement, keeps the old generation as current, clears `pending_replacement_id` and records `abort_keep_old_generation` |
| Supervisor termination during observation | `SIGKILL` the supervisor during step 6 | Restarted supervisor reads the durable record; a pending replacement is aborted or completed under policy, never left half-committed; runtime evidence records the fault and recovery event |

Every injection and recovery appends `fault_injection` and `recovery` events to the runtime evidence of §5. Required durable state MUST be intact after a failed recovery; a lost required state is a GATE-08 failure.

### 4.7 Rollback limitation

Rollback restores the previous process generation and the reverse-migrated durable state under the contract of §3.1; it cannot reverse arbitrary external side effects ([THEMIS-ARCH-LANG-001 §11.5](../architecture/themis-architecture-spec.md)). A side effect external to the runtime process (a payment capture, an external message, an irreversible write to an external system) is NOT rolled back by the rollback of the process generation. The deployment record `themis.deployment_record.v1` MUST document that limitation for every deployment:

| Field | Rule |
|---|---|
| `deployment_id`, `build_artifact_hash` | Stable deployment identifier and the D-01 hash record of the artifact deployed. |
| `current_generation`, `rollback_target` | Generation refs of the deployment and its rollback target; `rollback_target` carries `archive_digest`. |
| `external_side_effects` | Array of `{side_effect_id, target, mechanism, compensated}`. `mechanism` is the closed set `transaction`, `idempotency_key`, `durable_log`, `outbox`, `compensating_action` or `none`. `compensated` is true only when the mechanism is proven to reverse or neutralise the effect; `none` with `compensated` true is rejected (`REVO-ERR-DEPLOYMENT`). |
| `rollback_limitation_documented` | Must be `true`: a deployment record that does not document the limitation is rejected. |
| `rollback_limitation` | Non-empty statement of the limitation and the compensating mechanism for each uncompensated side effect. |

Rollback is fail-closed where the limitation is not documented or where the migration is irreversible: the supervisor MUST NOT present a rollback as an undo of external side effects.

## 5. Runtime evidence

Runtime evidence is the `themis.runtime_evidence.v1` record written by the supervisor (authority: runtime evidence only, [THEMIS-ARCH-LANG-001 §5.10](../architecture/themis-architecture-spec.md)). It is the runtime input to promotion policy and is the input record for the policy rule `POL-ROLLBACK-READINESS` described below.

| Field | Type | Required | Rule |
|---|---|---|---|
| `record_kind` | string | yes | Constant `themis.runtime_evidence.v1`. |
| `schema_version` | string | yes | `1.0`. |
| `runtime_evidence_version` | string | yes | `0.0.1` for this artifact version (unchanged in artifact versions 0.0.2 and 0.1.0); a consumer rejects an unsupported version. |
| `evidence_class` | string | yes | Closed set `test`: the record is an empirical observation of executions ([THEMIS-ARCH-LANG-001 §22](../architecture/themis-architecture-spec.md)). It is not a proof, a static analysis verdict or an assurance status. |
| `build_artifact_hash` | object | yes | The D-01 hash record of the deployed build artifact the evidence binds to. |
| `module_generations` | array | yes | For each module generation observed: `{module_id, generation, tier, carrier, state, tir_hash}`, `state` in `current`, `old`, `reclaimed`, `quarantined`. |
| `replacement_events` | array | yes | Each replacement as `{event_id, module_id, from_generation, to_generation, migration_id, outcome, rejection_code}`, `outcome` in `committed`, `aborted`, `rolled_back`, `rejected_third_generation`. `rejection_code` carries the stable code of a rejected load or switch and is null on a commit. |
| `rollback_events` | array | yes | Each rollback as `{event_id, module_id, from_generation, to_generation, result, state_migration}`, `result` in `succeeded`, `failed_not_available`, `failed_validation`; `state_migration` in `none`, `reverse_applied`, `irreversible_no_reverse`. |
| `supervisor_events` | array | yes | Each supervisor event as `{event_id, supervisor_id, event, detail}`, `event` in `health_probe`, `restart`, `escalation`, `fault_injection`, `recovery`, `generation_archive_retained`, `durable_state_restored`. |

**Policy input `POL-ROLLBACK-READINESS`.** A promotion policy that requires rollback readiness of a deployment consumes `themis.runtime_evidence.v1` as its runtime input. Readiness requires, fail-closed: a supported `runtime_evidence_version`; `build_artifact_hash` equal to the artifact under evaluation; a `module_generations` entry with state `current` and a retained entry for the `rollback_target`; at least one `replacement_events` entry for the current generation; a rollback readiness observation in `rollback_events` whose `result` is `succeeded` or, for an irreversible migration, `failed_not_available` with `state_migration` `irreversible_no_reverse`; and `supervisor_events` covering the fault-injection and recovery of the deployment. Missing, stale, mismatched or unsupported input fails the rule closed. This artifact supplies the input and the readiness conditions; the policy engine owns the decision and [THEMIS-ASSURANCE-SPEC-001 §17](../assurance/themis-assurance-spec.md) owns the policy. The rule identifier `POL-ROLLBACK-READINESS` is a policy rule identifier and does not open a decision row.

## 6. LOAD fixtures (D-13)

### 6.1 D-13 conformance test text (verbatim)

[DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) Test corpus states:

> - Conformance test IDs: `LOAD-01` (module loading with stable module ID, generation ID and
>   versioned export table), `LOAD-02` (two generations current and old: a new call goes
>   to the new generation while a live frame completes on the old one), `LOAD-03` (third
>   load while old is reachable fails closed, no purge-kill), `LOAD-04` (unload only when
>   the reachability registry confirms no frame, callback, thread, task, function reference
>   or external handle), `LOAD-05` (body-only versus layout, export and signature change is
>   rejected by the verifier with a stable error code), `MIG-01` (migration contract
>   forward, reverse and irreversible validation before traffic moves), `SUP-01`
>   (external supervisor process-generation replacement and rollback, with
>   process-termination fault injection).

The same record's Decision states:

> - Code and metadata are unloaded only when the reachability registry confirms that no
>   stack frame, callback, thread, task, function reference or external handle can reach
>   the old generation. Loading a third generation while the old one is still reachable
>   fails closed; a purge-and-kill policy is prohibited.

### 6.2 Fixture definitions

Each fixture below names purpose, setup, trigger and expected behaviour, and binds to the record kinds of §7.

| ID | Purpose | Setup | Trigger | Expected behaviour |
|---|---|---|---|---|
| `LOAD-01` | Module loading with stable module ID, generation ID and versioned export table (D-13) | A module with `module_id` `fixture.revevo.order`, canonical TIR and a `themis.reloadable_unit_manifest.v1` with generation `fixture.revevo.order@g1`, a versioned export table and dispatch slots | Load the module as generation 1 | The manifest validates; `module_id`, `generation` and `tir_hash` agree across TIR, bytecode header and manifest; the export table and dispatch slots are installed; generation 1 is `current`; the runtime evidence records `current` |
| `LOAD-02` | Two generations `current` and `old`: a new call goes to the new generation while a live frame completes on the old one (D-13) | Generation `@g1` with a live stack frame holding a `stack_frame` handle and paused inside a function of `@g1`; a body-only generation `@g2` passes the change class `LOAD-05` | Load `@g2` as a hot-reload while the frame is live | `@g2` becomes `current`; a new call through the dispatch slot enters `@g2`; the live frame completes on `@g1`; a registry report for `@g1` lists the live `stack_frame` and `reclaimable` false; `@g1` is not reclaimed. The fixture is executed twice: once with L4 bytecode units on the verified VM (`quiescence_level` `generation`) and once with L2 `aot_native` units through the native symbol table (`quiescence_level` `version`) |
| `LOAD-03` | Third load while the old generation is reachable fails closed, no purge-and-kill (D-13) | `@g1` and `@g2` loaded with `@g2` current and a `stack_frame` handle held on `@g1`; a body-only generation `@g3` available | Request the load of `@g3` | The load fails closed with `BC-GEN-THIRD-LOAD`; the runtime evidence records a `rejected_third_generation` replacement event with the stable rejection code; no code is reclaimed, no thread or task is killed, and the live frame on `@g1` continues to completion. The fixture is executed on both the L4 bytecode VM path and the L2 `aot_native` native path |
| `LOAD-04` | Unload only when the reachability registry confirms no frame, callback, thread, task, function reference or external handle (D-13) | A generation `@g1` replaced by `@g2`, with one held handle per category in six sub-cases: `stack_frame`, `callback`, `thread`, `task`, `function_reference`, `external_handle`. Each sub-case removes the exercise's handles one by one | Query the registry after each removal and request reclamation only when the registry reports empty | While any of the six categories holds a handle, the report lists it in `reachable_resources` and reclamation does not occur; after the last handle of the last category is released the report is empty, the quiescence record is accepted and code, metadata and the generation arena are reclaimed; a static escape analysis result never triggers reclamation on its own. The fixture is executed on both the L4 bytecode VM path and the L2 `aot_native` native path |
| `LOAD-05` | Body-only versus layout, export and signature change is rejected by the verifier with a stable error code (D-13) | Two TIR documents of the same `module_id`: pair A differs only in function bodies; pair B differs in a layout (record field layout), in an export entry, or in a function signature | Submit each pair to the verifier module load-time change-class check and the loader ABI compatibility check | Pair A is accepted as a reloadable body-only change and proceeds under `LOAD-02`. For pair B: a difference in an export entry or in a function signature is rejected by the change-class check of §1.4 step 5 with `TIR-CHANGE-CLASS-01`; a difference in `abi_profile.structures` (the sorted ABI structure-class set of the manifest, §1.3) is rejected by the ABI compatibility check of §1.4 step 6 with `REVO-ERR-ABI`; a difference in the per-record `field_layout` of the manifest (`record`, `field`, `offset`, `size` or `type` of any entry) is rejected by the same ABI compatibility check with `REVO-ERR-ABI`, including a change that keeps the total record size, field count and field types unchanged (for example two equal-size fields exchanging offsets). An incoming generation that omits `field_layout` while the current generation carries it is rejected with `REVO-ERR-ABI`; no replacement is made in any case. When a manifest omits `field_layout` on both generations, only `abi_profile.structures`, the export table and the function signatures are compared (§9.3 item 7) |
| `MIG-01` | Migration contract forward, reverse and irreversible validation before traffic moves (D-13) | Three state-migration contracts: a `forward` contract, a `reverse` contract with a declared reverse transform, and an `irreversible` contract; a fourth invalid contract whose validation check fails | Validate each contract against declared state and attempt a traffic shift | `forward`, `reverse` and `irreversible` are each validated by a `themis.migration_validation.v1` record before any traffic shift; the invalid contract yields `validated` false and `action` `abort_keep_old_generation`, traffic does not shift and the old generation stays `current`; after a committed `irreversible` migration a rollback records `failed_not_available` with `irreversible_no_reverse`; a state incompatibility records `reject_switch_rollback` |
| `SUP-01` | External supervisor process-generation replacement and rollback, with process-termination fault injection (D-13) | An external supervisor process with its `themis.supervisor_state.v1` durable metadata and retained generation archives; a worker process on generation `@g1`; a candidate generation `@g2` with a validated migration contract | Run steps 1-7 of §3.3, then `SIGKILL` the worker during observation, and perform a rollback | The supervisor restarts the worker from the generation named by durable metadata, restores `durable_state_ref`, aborts or completes the pending replacement under policy without a half-committed state, rolls back to the recorded `rollback_target` with its archive digest verified, and appends `fault_injection` and `recovery` events to the runtime evidence; required durable state is intact |

The L0-L3 native path is exercised at two levels in version 0.1.0. The `LOAD-02`, `LOAD-03` and `LOAD-04` fixtures execute their native path with L2 `aot_native` units through the decoded native symbol table. In addition, the runtime-evolution suite builds real Mach-O executables from canonical TIR with `themis-build` (LLVM backend, executable mode) and executes them through the native executable bridge for a load, hot-replace, live-frame, third-load, reclaim, reload and rollback sequence; the test decodes the `themis.module_meta.v1` identity embedded in each executable into the native object, so the loader's manifest/native-object validation compares the manifest with the real artifact identity. The same scenario is a crate integration test (`compiler/crates/runtime/tests/native_exec.rs`) on macOS ARM64.

### 6.3 Mapping of the WP-19 planning shorthand to D-13 IDs

| Behaviour phrased in the WP-19 planning input | D-13 conformance test ID and fixture |
|---|---|
| Replace while a stack frame is active | `LOAD-02` (the live frame completes on `old` while a new call goes to `current`) |
| Unload with a callback outstanding | `LOAD-04` (the `callback` category sub-case) |
| Replacement across threads | `LOAD-03` (third generation while an old handle is reachable) and `LOAD-04` (`thread` category sub-case) |
| Task or function reference still reachable | `LOAD-04` (`task` and `function_reference` category sub-cases) |
| Migration invalid leads to rollback | `MIG-01` (validation failure aborts the replacement; state incompatibility rejects the switch and rolls back); `LOAD-05` is the change-class fixture |

## 7. Schema and record examples

The machine-readable schema of every record of this artifact is [`spec/runtime/themis-runtime-evolution.schema.json`](themis-runtime-evolution.schema.json), a JSON Schema draft 2020-12 closed-world document with one definition per record kind and a root `oneOf`. Every object is closed (`additionalProperties` false); an unknown member is rejected. A bare digest string where a D-01 hash record is required is rejected. Every example under [`spec/runtime/fixtures/`](fixtures/) validates against exactly one branch of the root `oneOf`. Version 0.1.0 carries record schema version `1.1`; every example record carries `schema_version` `1.1`, and the manifest example carries a `field_layout` array.

| Example file | Record kind |
|---|---|
| [`fixtures/reloadable-unit-manifest.json`](fixtures/reloadable-unit-manifest.json) | `themis.reloadable_unit_manifest.v1` |
| [`fixtures/reachability-handle.json`](fixtures/reachability-handle.json) | `themis.reachability_handle.v1` |
| [`fixtures/reachability-report.json`](fixtures/reachability-report.json) | `themis.reachability_report.v1` |
| [`fixtures/quiescence-record.json`](fixtures/quiescence-record.json) | `themis.quiescence_record.v1` |
| [`fixtures/state-migration-contract.json`](fixtures/state-migration-contract.json) | `themis.state_migration_contract.v1` |
| [`fixtures/migration-validation.json`](fixtures/migration-validation.json) | `themis.migration_validation.v1` |
| [`fixtures/supervisor-health-request.json`](fixtures/supervisor-health-request.json) | `themis.supervisor_health_request.v1` |
| [`fixtures/supervisor-health-response.json`](fixtures/supervisor-health-response.json) | `themis.supervisor_health_response.v1` |
| [`fixtures/supervisor-restart-policy.json`](fixtures/supervisor-restart-policy.json) | `themis.supervisor_restart_policy.v1` |
| [`fixtures/generation-archive.json`](fixtures/generation-archive.json) | `themis.generation_archive.v1` |
| [`fixtures/supervisor-state.json`](fixtures/supervisor-state.json) | `themis.supervisor_state.v1` |
| [`fixtures/deployment-record.json`](fixtures/deployment-record.json) | `themis.deployment_record.v1` |
| [`fixtures/runtime-evidence.json`](fixtures/runtime-evidence.json) | `themis.runtime_evidence.v1` |

## 8. Stable error codes

The runtime-evolution crate (`themis-runtime`) and the supervisor crate (`themis-supervisor`) use the following stable codes. The table is closed over every code either crate returns; a code outside this table MUST NOT be returned by either crate. Codes already owned elsewhere are reused and not redefined: `BC-GEN-IDENTITY`, `BC-GEN-THIRD-LOAD` and `BV-GEN-MISMATCH` ([THEMIS-BYTECODE-001 §3.2 and §16](../bytecode/themis-bytecode.md)); `TIR-CHANGE-CLASS-01` ([THEMIS-DIAG-REG-001 §3.9](../diagnostics/themis-diagnostics-registry.md)). The supervisor reuses `BC-GEN-THIRD-LOAD` for a third generation while the rollback target is retained (§1.2), `REVO-ERR-MIGRATION` for a replacement whose target generation equals the current generation, and `REVO-ERR-MIGRATION-VALIDATION` for a replacement whose migration validation did not pass.

`REV-E-MIGRATION` is not an error code: it is the message prefix of the `REVO-ERR-MIGRATION` and `REVO-ERR-MIGRATION-VALIDATION` errors. `REV-E-REACHABLE` is both the code of the unload rejection and the prefix of its message.

| Code | Raised by | Condition |
|---|---|---|
| `REVO-ERR-MANIFEST` | manifest loader | Manifest disagrees with TIR, bytecode or native object identity, misses a required member, carries an unknown member, names an unsupported `abi_profile_version`, has an invalid `field_layout` shape, or names a native dispatch target symbol absent from the native object |
| `REVO-ERR-TIER` | loader | Carrier discipline of §1.1 violated (`L4` not bytecode or `L0-L3` not native, or the artifact carrier disagrees with the manifest carrier), a generation changes the tier or carrier of the module's current generation, or an unsupported native object asset (format version other than `0.0.1`, or an executable-backed symbol that is not a nullary `i64` entry point) |
| `REVO-ERR-ABI` | loader | ABI profile, per-record `field_layout`, export signature or capability compatibility check failed, including a native object ABI profile that disagrees with its manifest |
| `REVO-ERR-HANDLE-CATEGORY` | reachability registry | A handle is not one of the six categories or is registered without a category |
| `REVO-ERR-REPORT` | reachability report | `reclaimable` true with a non-empty `reachable_resources`, or report shape invalid |
| `REVO-ERR-QUIESCE` | loader | Quiescence accepted with a non-empty reachable set, or accepted before an empty report |
| `REVO-ERR-MIGRATION` | migration contract validator | Contract misses a required member, covers not every before field, or declares `incompatible_fields` with `forward` |
| `REVO-ERR-MIGRATION-VALIDATION` | migration validator | Validation failed but `action` is `proceed`, or validation absent before a traffic shift |
| `REVO-ERR-UNKNOWN-MODULE` | runtime evolution engine | The `module_id` is not loaded (dispatch, report, handle registration, quiesce, unload, rollback) |
| `REVO-ERR-UNKNOWN-EXPORT` | runtime evolution engine | The `export_name` has no dispatch slot in the generation (call, frame entry) |
| `REVO-ERR-UNKNOWN-GENERATION` | runtime evolution engine | The generation name is not the active `current` or `old` generation of the module, or the module has no current generation |
| `REVO-ERR-INVALID-HANDLE` | reachability registry | A handle id is unknown or already released, or the handle-id or sequence counter space is exhausted |
| `REVO-ERR-INVALID-CONTAINER` | loader | The bytecode container is rejected by decode or by load-time validation under THEMIS-BYTECODE-001 |
| `REVO-ERR-ROLLBACK-UNAVAILABLE` | rollback | Rollback requested while the module has no old generation or no current generation |
| `REVO-ERR-ROLLBACK-IRREVERSIBLE` | rollback | Rollback requested after a committed `irreversible` migration; the rollback event records `failed_not_available` with `irreversible_no_reverse` |
| `REVO-ERR-INVALID-STATE` | runtime evolution engine, runtime evidence | Lifecycle or record-shape violation: unload of the current generation; a generation ID that is stale, reused, skips or is exhausted; an empty handle owner; a state field not covered by the transform; an unsupported `runtime_evidence_version` or `evidence_class`; an invalid hash record member |
| `REVO-ERR-VM` | runtime dispatch | The VM, a native symbol or the native executable bridge returned an error while executing the generation function: a host symbol failure, a native executable that cannot be spawned or terminates without an exit status, or a result that disagrees with the declared type; the message carries the VM diagnostic, native failure or process failure |
| `REV-E-REACHABLE` | runtime unload gate | Unload of an old generation refused because the reachability registry reports at least one held handle in one of the six categories; the message begins `REV-E-REACHABLE:` and lists `reachable_resources`, and the error carries the reachable resources |
| `REVO-ERR-HEALTH-ECHO` | supervisor | Health response does not echo the request identifiers |
| `REVO-ERR-RESTART-POLICY` | supervisor | Restart policy missing, invalid or exceeded without escalation |
| `REVO-ERR-ARCHIVE` | supervisor | Rollback target archive missing, unreadable or digest mismatch |
| `REVO-ERR-DEPLOYMENT` | supervisor | Deployment record does not document the rollback limitation, or declares `none` mechanism with `compensated` true |
| `REVO-ERR-STALE` | supervisor | Durable record `write_seq` lower than the last write, or evidence version unsupported |
| `REVO-ERR-DURABLE-STATE` | supervisor | Durable state store cannot be created, read or written, fails the restore check during recovery, or no initial generation archive is supplied when no durable state exists |
| `REVO-ERR-PROTOCOL` | supervisor | Malformed protocol message or durable record member, an unexpected worker response, or an invalid supervisor invocation |
| `REVO-ERR-WORKER-SPAWN` | supervisor | The worker process cannot be spawned |

## 9. Versioning, compatibility and scope limits

### 9.1 Versioning

This artifact is versioned under [THEMIS-VERSION-001](../compatibility/versioning-policy.md). Version 0.0.1 is the initial publication. Version 0.0.2 is an additive PATCH-class revision: it registers in §8 every error code the runtime-evolution crate and the supervisor crate return, and states the layout change-detection scope of `LOAD-05` in §6.2 and §9.3 item 7; no existing code, meaning, field, rule or closed-set member of version 0.0.1 is removed or changed. Version 0.1.0 is an additive MINOR revision: it adds the optional `field_layout` member to `themis.reloadable_unit_manifest.v1`, registers the runtime-side `aot_native` loader for L0-L3 and the `field_layout` change-detection basis of `LOAD-05`, and moves the record schema version to `1.1`; no existing member, meaning, rule or closed-set member is removed or changed. The record schema version is separate from the artifact version: every record kind of this artifact carries `schema_version` `1.1` in version 0.1.0 (it was `1.0` in 0.0.1 and 0.0.2). An additive record kind or an additive optional field is a MINOR bump of this artifact and of the schema version; a change to an existing field, closed set, rule or generation-ID format is a MAJOR-class change under the `0.y.z` house rule. The record field shapes that other artifacts own (`themis.module_meta.v1`, TIR module fields, bytecode header) are consumed unchanged; a change to one of them is a change in its owning artifact, not here.

### 9.2 Compatibility

Version 0.1.0 is compatible with: [THEMIS-ARCH-LANG-001 §5.9, §9, §11, §12, §18, §19](../architecture/themis-architecture-spec.md); [THEMIS-TIR-SCHEMA-001 §1.2](../tir/themis-tir-schema.md) schema version 0.0.8; [THEMIS-BYTECODE-001](../bytecode/themis-bytecode.md) format version 0.0.2 and schema version 0.0.2, the versions the `themis-bytecode` reader implements; [THEMIS-ABI-001](../abi/themis-abi-arm64.md) version 0.3.0, ABI profile version 0.0.1; [THEMIS-STDLIB-001](../stdlib/themis-stdlib.md) version 0.0.5 (the reloadable-unit rule and `LOAD-01` to `LOAD-05` per-module fixture rule). No owning specification, decision value or decision status is changed by this publication; the `field_layout` member and the runtime-side native symbol-table contract are defined by this artifact for its own manifest record and consume the TIR kind names of THEMIS-ABI-001 §2.1 unchanged.

### 9.3 Scope limits of version 0.1.0

1. This artifact defines contracts, record kinds, rules and fixture definitions. It does not implement the runtime, the reachability registry, the supervisor process, the migration validator or any compiler crate; WP-19 implementation and GATE-08 evidence follow.
2. Numeric policy values (health probe and heartbeat intervals, restart bounds, retention counts) are policy-declared records; version 0.1.0 fixes their shapes and fail-closed behaviour, not their values.
3. The healthy runtime evidence record is limited to `evidence_class` `test`; other evidence classes are not introduced here.
4. External side effects are not rolled back; §4.7 documents the limitation and requires the deployment record to state it.
5. The dynamic tier L4 is bytecode; no JIT, deoptimization, in-place swap, reference counting or runtime ownership promotion exists in V1 (D-29, D-30).
6. `POL-ROLLBACK-READINESS` is a policy rule identifier; the promotion policy and decision record schema remain owned by [THEMIS-ASSURANCE-SPEC-001 §17](../assurance/themis-assurance-spec.md).
7. Layout change detection reads both layout-bearing members of the unit manifest: `abi_profile.structures`, the sorted set of ABI structure classes (`scalar`, `fat_value`, `handle`, `record`, `tuple`, `array`, `sum`, `slice`, `linear`, `atomic`, `borrow`, `fn`), and the optional per-record `field_layout` array of `{record, field, offset, size, type}` entries. A change in `abi_profile.structures`, or in `field_layout` (including a same total size change such as two equal-size fields exchanging offsets, a field rename, or a same-size field type change), is rejected by the ABI compatibility check of §1.4 step 6 with `REVO-ERR-ABI`; a change in an export entry or a function signature is rejected by the change-class check of §1.4 step 5 with `TIR-CHANGE-CLASS-01`. An incoming generation that omits `field_layout` while the current generation carries it is rejected with `REVO-ERR-ABI`. A manifest that omits `field_layout` on both generations is compared on `abi_profile.structures`, the export table and the function signatures only; the fixtures of this artifact carry `field_layout`.
8. **DECIDED limitation (WP-34 machine-code boundary).** `themis-runtime` is std-only and `#![forbid(unsafe_code)]`; it does not load Mach-O/AArch64 code into its own address space (no `dlopen`/FFI, no JIT, no in-process symbol binding). The L0-L3 machine-code execution path is therefore process-isolated: a decoded native object binds each dispatch symbol to a native executable produced from the unit by the native toolchain (`themis-build` executable mode, `themis_main () -> i64`), and `themis-runtime` runs that executable as a child process and maps its exit status to the `i64` result. An executable-backed symbol MUST be a nullary `i64` entry point; multi-export units, argument-passing entry points and in-process symbol binding are not supported by this bridge. The native toolchain is owned by `compiler/crates/llvm` (`themis-build`, `themis-llc`) and `compiler/crates/host-runtime`; `themis-runtime` consumes a decoded `NativeObject` (the host adapter extracts the `themis.module_meta.v1` identity embedded in the artifact) and does not build native code. L4 bytecode continues to execute on the verified VM of THEMIS-BYTECODE-001. This limitation is decided for version 0.1.0; lifting it requires a safe host-owned loader API (for example `host-runtime` opening a Mach-O object and resolving a symbol behind a safe wrapper) or a launcher protocol emitted by the native toolchain.

## 10. Revision history

| Version | Date | Change | Document ID |
|---|---|---|---|
| 0.1.0 | 1 January 2027 | Additive MINOR revision for the V1.1/V1.2 runtime-evolution closure (WP-34). §1.1: the runtime-side `aot_native` loader for L0-L3 is registered: a decoded native object carries the module identity, ABI profile and native symbol table, dispatch slots resolve `target_symbol` in that table, and the supported native object format version is `0.0.1`; a symbol executes from a constant, a host-provided function pointer or a native executable (the process-isolated machine-code bridge, `themis_main () -> i64` exit status as result). §1.3: the manifest gains the optional `field_layout` member (`record`, `field`, `offset`, `size`, `type`), sorted by record then field; the bytecode manifest `bytecode_version` follows the `themis-bytecode` format version `0.0.2` and MUST equal the container header `format_version`. §1.4: step 2/3 cover native identity and carrier discipline (`REVO-ERR-TIER` only for an unsupported tier/asset, a carrier/artifact mismatch, an executable-backed symbol that is not a nullary `i64` entry point, or a generation that changes the module's tier or carrier), step 5 covers export and signature change class, and step 6 compares `field_layout` entry by entry with `REVO-ERR-ABI`, including same-total-size changes and an omitted layout while the current generation carries one. §2.4: quiescence records are produced for all tiers. §6.2: `LOAD-02`, `LOAD-03` and `LOAD-04` run on both the L4 bytecode VM path and the L2 `aot_native` native path, `LOAD-05` adds the field-level layout rejection, and a paragraph records the real LLVM-generated executable bridge scenario; §9.3 item 7 is replaced by the field-level detection rule and item 8 states the DECIDED machine-code boundary (process-isolated native executable bridge; no in-process Mach-O loading in `themis-runtime`). §8 refines the `REVO-ERR-MANIFEST`, `REVO-ERR-TIER`, `REVO-ERR-ABI` and `REVO-ERR-VM` conditions without adding a code row. Record schema version moves from `1.0` to `1.1`; every record kind and example carries `schema_version` `1.1`. No record kind, existing member meaning or decision value changed. | THEMIS-REVEVO-001 |
| 0.0.2 | 31 December 2026 | Additive PATCH revision for the GATE-08 spec-to-implementation findings. §8: the stable code table is now closed over every code the `themis-runtime` and `themis-supervisor` crates return and gains thirteen rows (`REVO-ERR-UNKNOWN-MODULE`, `REVO-ERR-UNKNOWN-EXPORT`, `REVO-ERR-UNKNOWN-GENERATION`, `REVO-ERR-INVALID-HANDLE`, `REVO-ERR-INVALID-CONTAINER`, `REVO-ERR-ROLLBACK-UNAVAILABLE`, `REVO-ERR-ROLLBACK-IRREVERSIBLE`, `REVO-ERR-INVALID-STATE`, `REVO-ERR-VM`, `REV-E-REACHABLE`, `REVO-ERR-DURABLE-STATE`, `REVO-ERR-PROTOCOL`, `REVO-ERR-WORKER-SPAWN`), records the supervisor reuse of `BC-GEN-THIRD-LOAD`, `REVO-ERR-MIGRATION` and `REVO-ERR-MIGRATION-VALIDATION`, and records that `REV-E-MIGRATION` is a message prefix and not a code. §6.2 `LOAD-05` and §9.3 item 7: state the layout change-detection basis (`abi_profile.structures` of the manifest rejected with `REVO-ERR-ABI` by the §1.4 step 6 ABI compatibility check; export entries and function signatures rejected with `TIR-CHANGE-CLASS-01` by the §1.4 step 5 change-class check) and the explicit limitation that a field-level record layout change is detected only when it also changes `abi_profile.structures`, an export entry or a function signature. No record kind, record shape, schema version or existing code meaning changed. | THEMIS-REVEVO-001 |
| 0.0.1 | 31 December 2026 | Initial publication of THEMIS-REVEVO-001 under `spec/runtime/` for WP-19 and Stage F: reloadable unit and tier table read from D-29; generation identity format `<module_id>@g<n>`; reloadable-unit manifest record `themis.reloadable_unit_manifest.v1`; loading order and quiesce/drain rules; reachability registry with the six closed handle categories of D-13 and D-30, registration and removal, the unload prohibition and the single release gate for code, metadata and the generation arena, `reachable_resources[]` report and quiescence levels `process`, `version` and `generation`; state migration contract `themis.state_migration_contract.v1` with `forward`, `reverse` and `irreversible`, validation before traffic shift, abort on failure, reject-switch-rollback on state incompatibility and fail-closed irreversible rollback; external supervisor contract with health-check request and response, restart policy, retained generation archives, durable supervisor state, fault-injection points and recovery, and the rollback limitation recorded in a deployment record; runtime evidence `themis.runtime_evidence.v1` and the `POL-ROLLBACK-READINESS` input conditions; D-13 fixtures `LOAD-01` to `LOAD-05`, `MIG-01` and `SUP-01` quoted and defined; stable `REVO-ERR-*` code table; JSON Schema `spec/runtime/themis-runtime-evolution.schema.json` and thirteen example records under `spec/runtime/fixtures/`. | THEMIS-REVEVO-001 |

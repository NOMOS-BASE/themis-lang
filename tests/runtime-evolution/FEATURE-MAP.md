# Runtime-evolution suite: requirement to case map

Sources: `spec/runtime/themis-runtime-evolution.md` (THEMIS-REVEVO-001),
`spec/runtime/themis-runtime-evolution.schema.json`, DR-ARCH-D13 (D-13),
DR-ARCH-D29 (D-29), DR-ARCH-D30 (D-30),
`spec/policy/themis-promotion-policy.md` (POL-ROLLBACK-READINESS), and the
card F3 acceptance criteria.

| Requirement | Case ids |
|---|---|
| LOAD-01 module load with stable module ID, generation ID, export table (D-13) | C01 |
| LOAD-02 two generations current/old, live frame completes on old, on both VM and native paths | C02, C15 |
| LOAD-03 third load while old reachable fails closed, no purge-kill, on both VM and native paths | C03, C38, C55 |
| LOAD-04 unload only when reachability registry empty (six categories), on both VM and native paths | C04, C15-C20 |
| LOAD-05 body-only vs layout/export/signature change: export/signature `TIR-CHANGE-CLASS-01`, `abi_profile.structures` `REVO-ERR-ABI`, field-level `field_layout` change (offsets/sizes/types per field) `REVO-ERR-ABI`, same-size change detected | C05, C53, C56 |
| Native L0-L3 generations: load/register, dispatch slots, reachability, replace/rollback/unload, evidence carrier | C10-C13, C55 |
| Native machine-code execution: LLVM-generated Mach-O executables from `themis-build` executed through the process-isolated executable bridge (exit status -> i64); real `themis-build --lib` object module_meta and export symbol | C58, `compiler/crates/runtime/tests/native_exec.rs` |
| DECIDED machine-code boundary: no in-process Mach-O loading in `themis-runtime` (`#![forbid(unsafe_code)]`, std-only); executable bridge is nullary `themis_main () -> i64` | C58 (spec assertion), stage_f `native_executable_bridge_*` |
| `REVO-ERR-TIER` only for genuinely unsupported tiers/assets (L4 native, L0-L3 bytecode, artifact carrier mismatch, tier/carrier change on reload, unsupported native object format) | C56 (crate test assertion), stage_f `native_unsupported_assets_keep_revo_err_tier`, `native_tier_or_carrier_change_on_reload_rejected_tier` |
| Record schema version 1.1, manifest `field_layout` schema member | C44, C53 |
| MIG-01 forward/reverse/irreversible validation before traffic shift | C06, C09 |
| MIG-01 invalid contract aborts, keeps old generation, traffic continues | C07, C37 |
| MIG-01 state incompatibility reject_switch_rollback | C08 |
| MIG-01 irreversible rollback failed_not_available/irreversible_no_reverse | C09, C36 |
| Reachability registry: six closed categories register to reachable list | C04, C15-C20 |
| Unload while reachable rejected REV-E-REACHABLE | C02, C15-C20 |
| Unload without quiescence rejected REVO-ERR-QUIESCE | C22 |
| Unload of current generation rejected | C23 |
| Quiesce levels L0-L4 (D-29), at least one case per level, accepted records for native tiers | C10, C11, C12, C13, C14, C55 |
| Quiesce not accepted while reachable; accepted record schema | C24, C02 |
| Reclaim only after not reachable and accepted quiescence | C04, C15-C20, C22 |
| Rollback is a switch to retained generation, dispatch swapped | C25, C32 |
| Rollback artifact retained and verified (digest over record and payloads) | C32, C31, C57 |
| Native L2 `aot_native` generation archive retained, verified and rolled back | C57 |
| Rollback limitation: external side effect not undone (documented) | C33, C36 |
| Supervisor health probe and graceful stop | C27 |
| Supervisor health timeout to bounded restart and recovery | C28 |
| Supervisor max_restarts exhausted to fail-closed stop | C29 |
| Supervisor worker SIGKILL recovery, durable state intact | C30 |
| Supervisor SIGKILL restart resilience from durable dir | C31 |
| Worker death during pending replacement aborts keep old generation | C39 |
| Crash with pending replacement on disk aborts on recovery | C40 |
| Migration contract direction outside closed set forward/reverse/irreversible rejected REVO-ERR-MIGRATION before durable write | C49 |
| Crash window recovery: state pending flag without pending.json aborts with evidence | C50 |
| Crash window recovery: pending.json without state flag aborts with evidence | C51 |
| Supervisor slow-start readiness within worker_start_timeout_ms, one bounded restart | C52 |
| Section 8 stable error code table closed over suite codes; REV-E-MIGRATION is a prefix | C54 |
| Negative: unknown generation | C21 |
| Negative: stale durable write_seq REVO-ERR-STALE | C26 |
| Negative: stale/tampered rollback artifact REVO-ERR-ARCHIVE | C41, C42 |
| Negative: missing rollback artifact REVO-ERR-ARCHIVE | C42 |
| Deployment record documents rollback limitation (REVO-ERR-DEPLOYMENT) | C33, C34, C35 |
| Runtime evidence record validates against schema | C44, C01, C27, C43 |
| Runtime evidence deterministic across identical runs | C43 |
| Runtime evidence usable as policy input (POL-ROLLBACK-READINESS) | C45, C46, C47, C48 |
| ASCII/English tracked, python3 stdlib runner | suite files are ASCII; runner imports stdlib only (checked by inspection) |

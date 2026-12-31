# themis-runtime

Stage F runtime-evolution engine (THEMIS-REVEVO-001, DR-ARCH-D13) layered over
the prototype L4 bytecode loader. Rust std-only: no external crates, no
`unsafe`.

## Files

- `src/lib.rs` - module registry, monotonic generation ids, export tables,
  two active generations (`current` and `old`) and the base runtime.
- `src/evolution.rs` - reloadable unit manifest, ABI profile, change-class
  and ABI compatibility checks, state migration contracts/transforms,
  reachability handles and reports, runtime evidence, and the
  `EvolutionRuntime` replace/rollback/unload engine.
- `src/load_fixtures.rs` - fixture builders for manifests, bytecode
  containers and units used by tests.
- `src/sha256.rs` - SHA-256 helper for evidence digests.
- `src/bin/runtime_demo.rs` - demo binary.
- `tests/stage_a1.rs`, `tests/stage_f.rs` - Stage A1 and Stage F tests.

Record kinds (closed shapes):

- `themis.reloadable_unit_manifest.v1` - unit manifest with generation, tier,
  carrier, `tir_hash`, bytecode version, `abi_profile` and dispatch slots.
- `themis.reachability_handle.v1` - reachability handle.
- `themis.reachability_report.v1` - reachability report.
- `themis.state_migration_contract.v1` - state migration contract.
- `themis.runtime_evidence.v1` - runtime evidence record.

## Known limitations

- The loader carries only L4 bytecode; L0-L3 `aot_native` units are rejected
  with `REVO-ERR-TIER`.
- LOAD-05 change class: export names and export signatures are compared and
  rejected with `TIR-CHANGE-CLASS-01`; an `abi_profile` difference (version,
  `target_triple`, `structures`) is rejected with `REVO-ERR-ABI` by the ABI
  compatibility check. Record field layout (field names, order, types,
  offsets) is not present in `themis.reloadable_unit_manifest.v1` or the
  v0.0.1 bytecode module payload, so a field-level record layout change that
  leaves `abi_profile.structures`, the export table and the function
  signatures unchanged is not detectable by the runtime change-class check
  and is accepted as a body-only change. This is the explicit limitation of
  THEMIS-REVEVO-001 section 6.2 LOAD-05 and section 9.3 item 7; the
  `tests/runtime-evolution` FEATURE-MAP text is aligned in the follow-up QA
  card.
- Crate-local error codes (`REV-E-REACHABLE`, `REVO-ERR-UNKNOWN-GENERATION`,
  `REVO-ERR-INVALID-STATE`, `REVO-ERR-UNKNOWN-MODULE`, `REVO-ERR-UNKNOWN-EXPORT`,
  `REVO-ERR-INVALID-HANDLE`, `REVO-ERR-INVALID-CONTAINER`, `REVO-ERR-VM`,
  `REVO-ERR-ROLLBACK-UNAVAILABLE`, `REVO-ERR-ROLLBACK-IRREVERSIBLE`) are
  registered in THEMIS-REVEVO-001 section 8 (artifact version 0.0.2).

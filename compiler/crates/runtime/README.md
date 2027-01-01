# themis-runtime

Stage F runtime-evolution engine (THEMIS-REVEVO-001 0.1.0, DR-ARCH-D13)
covering the L4 bytecode loader and the runtime-side L0-L3 `aot_native`
loader. Rust std-only: no external crates, no `unsafe`.

## Files

- `src/lib.rs` - module registry, monotonic generation ids, export tables,
  two active generations (`current` and `old`) and the base runtime.
- `src/evolution.rs` - reloadable unit manifest (including the optional
  per-record `field_layout`), ABI profile, change-class and ABI
  compatibility checks, the `aot_native` object/symbol-table carrier, state
  migration contracts/transforms, reachability handles and reports, runtime
  evidence, and the `EvolutionRuntime` replace/rollback/unload engine.
- `src/load_fixtures.rs` - fixture builders for manifests, bytecode
  containers, native objects and units used by tests; `LOAD-02`, `LOAD-03`
  and `LOAD-04` execute on both the L4 bytecode VM path and the L2
  `aot_native` native path.
- `src/sha256.rs` - SHA-256 helper for evidence digests.
- `src/bin/runtime_demo.rs` - demo binary.
- `tests/stage_a1.rs`, `tests/stage_f.rs` - Stage A1 and Stage F tests.
- `tests/native_exec.rs` - macOS ARM64 integration test that builds real
  Mach-O executables from canonical TIR with `themis-build` and executes them
  through the native executable bridge; it also builds a `themis-build --lib`
  library object and checks its embedded `themis.module_meta.v1` identity and
  exported mangled symbol (the exact surface a future in-process loader would
  bind).

Record kinds (closed shapes):

- `themis.reloadable_unit_manifest.v1` - unit manifest with generation, tier,
  carrier, `tir_hash`, bytecode version, `abi_profile`, optional
  `field_layout` and dispatch slots.
- `themis.reachability_handle.v1` - reachability handle.
- `themis.reachability_report.v1` - reachability report.
- `themis.state_migration_contract.v1` - state migration contract.
- `themis.runtime_evidence.v1` - runtime evidence record.

## Tier support and LOAD-05 layout detection

- `L4` units are carried as bytecode and execute on the verified VM of
  `themis-vm`. `L0`-`L3` units are carried as `aot_native`; the loader
  accepts a decoded native object (`NativeObject`) whose `module_id`,
  `generation_id` and `tir_hash` agree with the manifest and whose native
  symbol table resolves every dispatch `target_symbol`. Native dispatch
  executes the symbol table entry and enforces the declared parameter and
  result types; a host symbol failure is `REVO-ERR-VM`.
- A native symbol implementation is `Constant` (fixture), `Host` (host-bound
  function pointer) or `Executable` (the process-isolated machine-code
  bridge). An `Executable` symbol points at a native executable produced from
  the unit by the native toolchain (`themis-build` executable mode,
  `themis_main () -> i64`); the runtime spawns it directly (no shell), waits
  and maps the OS exit status to `Value::I64`. The bridge requires a nullary
  `i64` symbol; a spawn failure or signal termination is `REVO-ERR-VM`.
  `tests/native_exec.rs` builds three Mach-O executables (g1/g2/g3 returning
  1/2/3), decodes the embedded `themis.module_meta.v1` identity, and runs a
  load/replace/live-frame/third-load/reclaim/reload/rollback sequence through
  the bridge; the runtime-evolution suite runs the same scenario when the
  pinned macOS ARM64 toolchain is available.
- `REVO-ERR-TIER` is reserved for genuinely unsupported tiers/assets: an L4
  unit that is not bytecode, an L0-L3 unit that is not `aot_native`, an
  artifact whose carrier disagrees with the manifest carrier, a native object
  whose format version is not `0.0.1`, an executable-backed symbol that is
  not a nullary `i64` entry point, and a reload that changes the module's
  tier or carrier.
- LOAD-05 change class: export names and export signatures are compared and
  rejected with `TIR-CHANGE-CLASS-01`. An `abi_profile` difference (version,
  `target_triple`, `structures`) or a per-record `field_layout` difference
  (`record`, `field`, `offset`, `size`, `type`) is rejected with
  `REVO-ERR-ABI` by the ABI compatibility check. A same-size field-layout
  change such as two equal-size fields exchanging offsets is detected; an
  incoming generation that omits `field_layout` while the current
  generation carries it is rejected with `REVO-ERR-ABI`. A manifest that
  omits `field_layout` on both generations is compared on
  `abi_profile.structures`, the export table and the function signatures.
  `tests/runtime-evolution/probe` scenario `layout-change` and
  `tests/stage_f.rs` cover these cases.

## Known limitations

- **DECIDED limitation (WP-34 machine-code boundary).** `themis-runtime` is
  std-only and `#![forbid(unsafe_code)]`, so it does not load Mach-O/AArch64
  code into its own address space (no `dlopen`/FFI, no in-process symbol
  binding; no JIT, deoptimization or in-place swap). The L0-L3 machine-code
  path is process-isolated: an `Executable`-backed symbol runs a
  `themis-build`-produced executable and maps its exit status to the `i64`
  result. The bridge is nullary and single-entry (`themis_main () -> i64`):
  argument-passing entry points, multi-export units and in-process symbol
  binding are not supported. The native toolchain is owned by
  `compiler/crates/llvm` (`themis-build`, `themis-llc`) and
  `compiler/crates/host-runtime`; `themis-runtime` consumes a decoded
  `NativeObject` (the host adapter extracts the `themis.module_meta.v1`
  identity embedded in the artifact) and does not build native code. Lifting
  this limitation needs either a safe host-owned loader API in
  `host-runtime` (open a Mach-O object and resolve a symbol behind a safe
  wrapper) or a launcher protocol emitted by the native toolchain for
  arguments and multiple exports.
- The Stage A1 `Runtime` in `src/lib.rs` remains the bytecode prototype; the
  LOAD fixtures and the evolution engine use `EvolutionRuntime`.
- Crate-local error codes (`REV-E-REACHABLE`, `REVO-ERR-UNKNOWN-GENERATION`,
  `REVO-ERR-INVALID-STATE`, `REVO-ERR-UNKNOWN-MODULE`, `REVO-ERR-UNKNOWN-EXPORT`,
  `REVO-ERR-INVALID-HANDLE`, `REVO-ERR-INVALID-CONTAINER`, `REVO-ERR-VM`,
  `REVO-ERR-ROLLBACK-UNAVAILABLE`, `REVO-ERR-ROLLBACK-IRREVERSIBLE`) are
  registered in THEMIS-REVEVO-001 section 8 (artifact version 0.1.0; the
  codes were registered in 0.0.2 and retained).

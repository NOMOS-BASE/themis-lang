# Runtime-evolution and supervisor conformance suite (Stage F, WP-19)

Independent black-box suite for the Stage F runtime-evolution profile
(THEMIS-REVEVO-001) and the external supervisor crate (`themis-supervisor`).

The runner drives the released `themis-runtime-demo` binary, the external
`themis-supervisor` binary with its stub worker over real child processes
(including `SIGKILL` fault injection), and a small QA probe under
`tests/runtime-evolution/probe/` that calls the public library API of
`themis-runtime` and `themis-supervisor` for behaviour the demo binary does
not expose (per-tier native load and quiesce mapping, native generation
lifecycle, field-layout detection, single handle categories, unknown
generation, unload gates, rollback switch, stale durable write sequence).

It validates every emitted record against
`spec/runtime/themis-runtime-evolution.schema.json` with a small in-file
JSON Schema validator (draft 2020-12 subset used by that schema) and
evaluates the `POL-ROLLBACK-READINESS` input conditions of
`spec/runtime/themis-runtime-evolution.md` section 5 (reasons aligned with
`spec/policy/themis-promotion-policy.md`). It never modifies compiler
sources, specs or recorded evidence.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/runtime-evolution/run_runtime_evolution_suite.py
```

No third-party packages, no network. Python 3 standard library only (the
probe needs cargo, which the runner also uses to build missing binaries).
The runner builds `themis-runtime-demo`, `themis-supervisor` and
`themis-supervisor-stub` in `compiler/target/debug` when missing and builds
the probe into a temporary target directory. All durable directories, archive
specs, scripts and temporary builds live under one temporary root removed at
exit.

A passing run prints one line per case and `ALL 58 CASES PASS`; any failure
prints `N/58 CASES PASS, K FAILED` and exits 1. `RESULTS.json` and
`RESULTS.md` are deterministic (no timestamps, durations, absolute paths or
process ids); two consecutive runs produce byte-identical files.

## Layout

```text
tests/runtime-evolution/run_runtime_evolution_suite.py   runner, schema validator, policy evaluator
tests/runtime-evolution/probe/Cargo.toml                  QA probe manifest (path deps only)
tests/runtime-evolution/probe/src/main.rs                 QA probe scenarios (public API only)
tests/runtime-evolution/RESULTS.json                      recorded per-case checks
tests/runtime-evolution/RESULTS.md                        recorded run summary and case table
tests/runtime-evolution/FEATURE-MAP.md                    requirement to case map
tests/runtime-evolution/README.md                         this file
```

## Cases

58 cases, C01-C58:

- C01-C05: D-13 `LOAD-01`..`LOAD-05` through `themis-runtime-demo`, including
  replace while a stack frame is active, third load fail-closed with no
  purge-kill, the unload gate over all six handle categories, and the
  change-class check `TIR-CHANGE-CLASS-01`. `LOAD-02`, `LOAD-03` and
  `LOAD-04` each execute twice: once on the L4 bytecode VM path and once on
  the L2 `aot_native` native path; C02-C04 assert both detail streams and
  both carriers. `LOAD-05` adds the field-layout rejection with
  `REVO-ERR-ABI`.
- C06-C09: D-13 `MIG-01` split into forward switch, invalid contract abort,
  state incompatibility `reject_switch_rollback`, and irreversible rollback
  fail-closed with the declared reverse transform.
- C10-C14: D-29 quiescence levels for tiers L0, L1 (process), L2, L3
  (version) and L4 (generation) via the QA probe. L0-L3 `aot_native` units
  load, execute through the native symbol table and produce an accepted
  `themis.quiescence_record.v1` at the mapped level; L4 executes on the
  VM and produces the `generation`-level record.
- C15-C20: one independent case per reachability category (`stack_frame`,
  `callback` outstanding, `thread`, `task`, `function_reference`,
  `external_handle`): unload rejected with `REV-E-REACHABLE`, no reclamation
  while held, reclamation only after release and accepted quiescence.
- C21-C26: negative and gate cases: unknown generation on report/register/
  unload/call, unload without accepted quiescence (`REVO-ERR-QUIESCE`),
  unload of current generation, quiesce blocked while reachable, rollback
  switch with dispatch swap, stale durable `write_seq` (`REVO-ERR-STALE`).
- C27-C33: supervisor health probe and graceful stop; health timeout to
  one bounded restart and recovery; unhealthy worker exhausting
  `max_restarts` to fail-closed exit 3; worker `SIGKILL` recovery with durable
  state intact; supervisor `SIGKILL` then restart from the same durable
  directory; replace plus rollback through the verified retained archive;
  rollback limitation (external side effect not undone, documented in the
  deployment record and the evidence recovery event).
- C34-C42: supervisor negatives: undocumented limitation and
  `mechanism=none` with `compensated=true` (`REVO-ERR-DEPLOYMENT`),
  irreversible rollback, invalid migration validation abort, third load
  `BC-GEN-THIRD-LOAD`, worker death during a pending replacement, crash with
  a pending replacement on disk, tampered and missing rollback archive
  (`REVO-ERR-ARCHIVE`).
- C43-C44: determinism of stdout and evidence across two identical runs;
  schema validation of the 13 example records and every emitted record.
- C45-C48: `POL-ROLLBACK-READINESS` evaluation: ready on succeeded rollback
  evidence, ready on irreversible evidence via
  `failed_not_available`/`irreversible_no_reverse`, and fail-closed on
  missing conditions, unsupported evidence version and mismatched artifact
  hash.
- C49-C54 (after F4a/F4b): migration `direction` outside the closed set
  `forward|reverse|irreversible` rejected with `REVO-ERR-MIGRATION` before
  any durable state write; crash-window recovery for both on-disk rows (state
  flag without `pending.json`, and `pending.json` without the state flag) with
  abort evidence entries and schema-valid evidence; supervisor slow-start
  readiness inside `worker_start_timeout_ms` (one bounded restart, no
  escalation); LOAD-05 layout scope (`field_layout` schema member, spec and
  runtime README updated, record schema version 1.1); and the closed
  section 8 error code table of THEMIS-REVEVO-001 0.1.0.
- C55-C57: L0-L3 native lifecycle via the QA probe (load, dispatch, live
  native frame, third-load `BC-GEN-THIRD-LOAD`, registry-gated unload,
  reload, rollback and evidence carriers); LOAD-05 field-level layout
  detection (same-size offset swap, field type and name changes, omitted
  `field_layout` all rejected `REVO-ERR-ABI`); and an external supervisor
  replace/rollback over retained L2 `aot_native` generation archives
  (`native_object` artifact, null `bytecode_version`).
- C58: the native machine-code bridge. With the pinned macOS ARM64 toolchain
  available the runner builds three real Mach-O executables from canonical
  TIR with `themis-build` (g1/g2/g3 returning 1/2/3 through the OS exit
  status), runs them directly, and drives a load/replace/live-frame/
  third-load/reclaim/reload/rollback sequence through the QA probe's
  `native-executable` scenario. On a host without that toolchain the case
  records the documented platform skip and asserts the crate integration
  test (`compiler/crates/runtime/tests/native_exec.rs`) and the spec's
  DECIDED limitation text. The crate integration test also builds a
  `themis-build --lib` native library object and checks its embedded
  `themis.module_meta.v1` identity and mangled export symbol.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- The loader carries L4 bytecode on the verified VM and L0-L3 `aot_native`
  units through a runtime-side native object and symbol table. `REVO-ERR-TIER`
  is returned only for genuinely unsupported tiers/assets: an L4 unit that is
  not bytecode, an L0-L3 unit that is not `aot_native`, an artifact whose
  carrier disagrees with the manifest carrier, or a native object whose
  format version is not `0.0.1`. Binding native symbols to AArch64 machine
  code produced by the LLVM backend remains the native toolchain boundary
  (`compiler/crates/llvm` and `compiler/crates/host-runtime`) and is not
  wired to this runtime engine as an in-process loader. The machine-code
  path is process-isolated: an `Executable`-backed native symbol runs a real
  Mach-O executable built by `themis-build` (`themis_main () -> i64`) and
  maps its exit status to the `i64` result. C58 exercises that bridge with
  actual LLVM-generated executables; C55 and the `LOAD-02`..`LOAD-04` native
  paths exercise the symbol-table bridge. In-process `dlopen`/FFI is the
  DECIDED limitation of THEMIS-REVEVO-001 section 9.3 item 8
  (`themis-runtime` is std-only and `#![forbid(unsafe_code)]`); the bridge is
  nullary and single-entry, so argument-passing entry points, multi-export
  units and in-process symbol binding need a safe host-owned loader API or
  a launcher protocol from the native toolchain.
- Every error code asserted by this suite is a row of the THEMIS-REVEVO-001
  section 8 stable code table (artifact version 0.1.0) or one of the reused
  codes it names (`BC-GEN-THIRD-LOAD`, `TIR-CHANGE-CLASS-01`).
  `REV-E-MIGRATION` is a message prefix and not an error code. C54 asserts
  this closure against the spec text; no expected code is kept outside the
  table.
- LOAD-05 layout detection reads `abi_profile.structures` and the optional
  per-record `field_layout` member of the manifest (record, field, offset,
  size, type). A change in either is rejected with `REVO-ERR-ABI` (C53, C56);
  an export or signature change is rejected with `TIR-CHANGE-CLASS-01` (C05).
  A same-total-size field-layout change (two equal-size fields exchanging
  offsets, a renamed field, a same-size type change) is detected, and an
  incoming generation that omits `field_layout` while the current generation
  carries it is rejected `REVO-ERR-ABI`. A manifest that omits `field_layout`
  on both generations is compared on `abi_profile.structures`, exports and
  signatures only (THEMIS-REVEVO-001 section 6.2 LOAD-05 and section 9.3
  item 7).
- Supervisor archive verification failure records one rollback event with
  `result` `failed_validation` for a tampered archive and `failed_not_available`
  for a missing archive, never `succeeded`; the current generation stays
  unchanged and the script exits 3. Source:
  `compiler/crates/supervisor/src/supervisor.rs` archive check in `request_rollback`.
- A rejected deployment record stops the run before the worker starts: exit 2
  with `REVO-ERR-DEPLOYMENT`, no `--evidence-out` file, empty replacement
  events and no health probes. The supervisor still creates its durable
  directory skeleton (state, marker, archive for the init generation) in the
  same invocation.
- The supervisor is exercised with `themis-supervisor-stub` because the F1
  runtime host adapter is not integrated yet (F2 handoff decision). The stub
  speaks the same health and control protocol over newline-delimited JSON.
- `POL-ROLLBACK-READINESS` is evaluated by this suite in Python from the
  conditions of THEMIS-REVEVO-001 section 5 because the policy engine owns the
  promotion decision; the rule identifier does not open a decision row.
- `python3 scripts/check-docs.py` reports 12/12 rules at the time of writing;
  the card expected 11/11 rules, the extra rule is live repository state.
- The record schema version is `1.1` in THEMIS-REVEVO-001 0.1.0 (the
  `field_layout` member is an additive optional field); every fixture and
  emitted record carries `schema_version` `1.1`.
- C58 requires the macOS ARM64 native toolchain (`themis-build` with pinned
  Apple clang 21.0.0 and the embedded host-runtime archive), like
  `tests/native`. On other hosts the runner records the platform skip; the
  machine-code bridge itself is covered on macOS ARM64 by
  `cargo test -p themis-runtime --test native_exec`.

## Notes for replay

- `LOAD-04` emits only the final reachability report record (`query_seq` 7)
  for each execution path; the intermediate reports are asserted through the
  fixture detail lines and the `REV-E-REACHABLE` error text listing all six
  resources in registration order.
- `LOAD-02`, `LOAD-03` and `LOAD-04` emit one report/quiescence/evidence
  record set per execution path (L4 VM, then L2 native); the suite selects
  records by record kind and carrier rather than by position.
- `MIG-01` emits one evidence record per sub-case module; the suite selects
  the evidence record by module id instead of record position.

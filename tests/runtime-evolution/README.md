# Runtime-evolution and supervisor conformance suite (Stage F, WP-19)

Independent black-box suite for the Stage F runtime-evolution profile
(THEMIS-REVEVO-001) and the external supervisor crate (`themis-supervisor`).

The runner drives the released `themis-runtime-demo` binary, the external
`themis-supervisor` binary with its stub worker over real child processes
(including `SIGKILL` fault injection), and a small QA probe under
`tests/runtime-evolution/probe/` that calls the public library API of
`themis-runtime` and `themis-supervisor` for behaviour the demo binary does
not expose (tier-to-quiesce mapping, single handle categories, unknown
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

A passing run prints one line per case and `ALL 54 CASES PASS`; any failure
prints `N/54 CASES PASS, K FAILED` and exits 1. `RESULTS.json` and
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

54 cases, C01-C54:

- C01-C05: D-13 `LOAD-01`..`LOAD-05` through `themis-runtime-demo`, including
  replace while a stack frame is active, third load fail-closed with no
  purge-kill, the unload gate over all six handle categories, and the
  change-class check `TIR-CHANGE-CLASS-01`.
- C06-C09: D-13 `MIG-01` split into forward switch, invalid contract abort,
  state incompatibility `reject_switch_rollback`, and irreversible rollback
  fail-closed with the declared reverse transform.
- C10-C14: D-29 quiescence levels for tiers L0, L1 (process), L2, L3
  (version) and L4 (generation) via the QA probe, including the L4 accepted
  `themis.quiescence_record.v1` and the F1 loader's `REVO-ERR-TIER` rejection
  for native tiers.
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
  escalation); LOAD-05 layout scope (`abi_profile.structures` change rejected
  `REVO-ERR-ABI`, field-level record layout limitation asserted from the spec
  and runtime README); and the closed section 8 error code table of
  THEMIS-REVEVO-001 0.0.2.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- F1 loader only carries L4 bytecode. Loading an L0-L3 native manifest
  fails closed with `REVO-ERR-TIER` ("native carrier is out of scope for the
  F1 bytecode loader", `compiler/crates/runtime/src/evolution.rs:1870`).
  Quiescence level mapping for L0-L4 is verified through
  `quiescence_level_for_tier`; quiescence records are only produced for L4.
- Every error code asserted by this suite is a row of the THEMIS-REVEVO-001
  section 8 stable code table (artifact version 0.0.2) or one of the reused
  codes it names (`BC-GEN-THIRD-LOAD`, `TIR-CHANGE-CLASS-01`).
  `REV-E-MIGRATION` is a message prefix and not an error code. C54 asserts
  this closure against the spec text; no expected code is kept outside the
  table.
- LOAD-05 layout detection is limited to the layout-bearing manifest member
  `abi_profile.structures`: a change in it is rejected with `REVO-ERR-ABI`
  (C53), an export or signature change with `TIR-CHANGE-CLASS-01` (C05). A
  field-level record layout change (names, order, types, offsets) is not
  carried by the manifest or the bytecode v0.0.1 module payload and is
  accepted as a body-only change (THEMIS-REVEVO-001 section 6.2 LOAD-05 and
  section 9.3 item 7; C53 asserts the documented limitation).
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

## Notes for replay

- `LOAD-04` emits only the final reachability report record (`query_seq` 7);
  the intermediate reports are asserted through the fixture detail lines and
  the `REV-E-REACHABLE` error text listing all six resources in registration
  order.
- `MIG-01` emits one evidence record per sub-case module; the suite selects
  the evidence record by module id instead of record position.

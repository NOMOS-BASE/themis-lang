# tests/runtime-resources

Conformance suite for the application runtime resource manager:
`themis-run` (package `themis-runner`) and its policy, detection, environment
contract, configuration, run record, watchdog and signal handling, plus the
R1 native host-runtime memory-quota slice (budget/ledger, explicit checked
allocator, implicit fail-fast and the five stdlib allocator bindings).

- `run_runtime_resources_suite.py` builds the release `themis-run`,
  `themis-run-probe` and `themis-build` binaries and runs 26 checks:
  16 wrapper checks against the probe fixture and 10 native R1 checks that
  compile real Themis fixtures with `--host-bindings std/host-bindings.json`
  and link the host runtime.
- Native R1 fixtures append a `themis_main` driver to the real
  `std.mem.allocator`, `std.mem.region`, `std.core.collections`,
  `std.fs.file` and `std.crypto.random` modules, so the published module ids
  and host bindings are exercised as shipped. The implicit-allocation fixture
  `fixtures/implicit_text.themis` takes an `Allocator` parameter (the only way
  a language program can obtain one); the runner compiles it as a library
  object and links a small generated launcher that passes default heap handle
  0, because `themis_main` is nullary. That launcher prints a line before the
  failing doubling loop without flushing it, proving the runtime fail-fast
  preserves already-written stdout.
- `FEATURE-MAP.md` maps the owner requirement and
  [`docs/design/runtime-resource-manager.md`](../../docs/design/runtime-resource-manager.md)
  sections to checks; the R1 `res_native_*` cases cover explicit
  `STD-E-MEM-01/02/03/04` paths, arena and host-buffer credits, producer
  `HOST-E-RESOURCE` (`-11`) refusal, implicit `text_concat` exit 70 with
  diagnostic and preserved stdout, and the default policy.
- `RESULTS.md` / `RESULTS.json` record the run
  (`python3 tests/runtime-resources/run_runtime_resources_suite.py --write-results`).

**S33b host-memory preflight (not rerun here).** The wrapper gained a
launch-time host-memory preflight after the S33 incident: `--memory-preflight
off|warn|refuse` (default `off`), ambient wrapper-only
`THEMIS_RESOURCE_HOST_PREFLIGHT`, config `host_memory_preflight`, thresholds
`--host-min-free-percent` (default 15) and `--host-min-swap-free-mb` (default
256, applied only while available host memory is below 25% of total),
`RES-E-HOST-MEMORY` exit 73 with no child in `refuse` mode,
`RES-W-HOST-MEMORY` warning in `warn` mode, and the additive `preflight` run
record object (`requested.host_memory_preflight` plus host
available/free/total/swap samples and reasons). It is documented in
[`docs/design/runtime-resource-manager.md`](../../docs/design/runtime-resource-manager.md)
section 3.6. This Python suite was **not rerun** for that slice on the
recovering 16 GiB host (the runner builds `themis-build` and links native
fixtures), so `RESULTS.md`/`RESULTS.json` remain at the recorded **26 checks**
and the Python cases do not yet exercise the preflight flags. That slice is
covered by `cargo test -p themis-runner` instead: **77 library unit tests and
27 black-box `tests/runner.rs` tests** (was 53 + 20 before the preflight).

The Rust unit and black-box tests of the wrapper are run separately:
`cargo test -p themis-runner`. The full host-runtime crate test suite is:

```
cargo test -p themis-host-runtime
```

After task-42 (R3 memory accounting slice) this is **152/152** passing: 28 lib
unit tests (12 resources + 16 scheduler), 53 `host_runtime`, 16 `network`, 14
`network_closure`, 17 `resource_limits`, 8 `resource_stress` (low-cap/soak
target), 1 `resources`, 1 `scheduler_env`, 1 `scheduler_flags`, 3
`scheduler_global` and 10 `zero_copy`. `cargo test -p themis-llvm --test
host_bindings` is 13/13, including `host_runtime_archive_exports_exact_abi_names`
with all 69 ABI 0.6.0 symbols.

R2 slot `363eb07` landed in-process CPU budget/rate enforcement and live
task/thread admission in the host runtime (scheduler `d30d838` wired the worker
pool/queue to `resources::config()`); `tests/runtime-tasks` runs six commands
(including the CPU budget/rate and task/thread limit target) and the
host-runtime suite is 136/136. That evidence lives in `tests/runtime-tasks`,
`docs/design/runtime-resource-manager.md` and `tests/runtime-resources` does not
duplicate it. Zero-copy slot `ccd4054` landed the four direct-into reads, the
stdlib read mappings of `-11` to `STD-E-MEM-01` and 9 read bindings
(`std/host-bindings.json` now 149 bindings), preserving the five R1 allocator
rebindings and producer `-11` behavior; its evidence lives in
`tests/stdlib`/`tests/zero-copy`.

The task-30 CPU-budget contract is enforced at the wrapper boundary: when the
effective absolute budget is `0` (no cap) the wrapper writes
`THEMIS_RESOURCE_CPU_BUDGET_US=auto` (all nine contract variables remain
present), and ambient `THEMIS_RESOURCE_CPU_BUDGET_US=0` or a negative value is
rejected as `RES-E-CPU-BUDGET-FORMAT` exit 2. The host runtime rejects explicit
`0` and accepts absent/`auto`/empty as no-cap. The run record still reports the
numeric `cpu_budget_us: 0` for no cap.

R3 slice (`faf76e7`, task-32; extended by `ff04900`, task-42) landed the native
low-cap/soak stress and the VM/post/dist resource-contract/memory slice:
`tests/resource_stress.rs` (8 tests: 16/17/64 MiB matrix, below-minimum exit 2,
clean implicit exit 70 with preserved stdout/no signal, output-sink
charge/refusal, 400-iteration zero-drift soak), VM/post runtime contract
validation and CPU-budget fail-fast exit 71 (post also enforces
`MAX_TASKS`/`MAX_THREADS` detached caps), and dist node ambient-contract
validation (usage exit 2) plus CPU overrun mapped to `DIST-ERR-RESOURCE` while
the node stays alive. Task-42 adds conservative VM/post memory accounting, dist
request/result payload accounting, host-runtime memory-pressure decisions
(`resources::tests::memory_pressure_decision_is_bounded`, 250 ms sampling only
with explicit memory env and >=75% capacity), `try_reserve` on host-runtime
`process_init`/handle-table growth, and low-cap exit-70 tests for VM/post/dist
(`small_module_fits_16mib_contract_and_releases_charges`,
`small_program_fits_16mib_contract_and_releases_charges`,
`low_cap_invocation_refused_with_dist_err_resource_and_node_stays_alive`).
Shared safe contract/CPU reader lives in `themis-runner::runtime_contract`
(runner 47 lib + 16 integration tests); VM 35 (resource_contract 9), post 23
(resource_contract 10), dist 49 tests are green; detached suite 28/28.
`tests/runtime-resources` remains at **26 checks** by agreement: the Rust
stress/VM/post/dist evidence is in `tests/resource_stress.rs`, the VM/post/dist
test targets and `docs/design/runtime-resource-manager.md` sections 9.2-9.4,
10.2, 11 and 12; this suite does not duplicate it.

Remaining R3 gaps (recorded in the design section 11 and 12): VM/post memory is
conservative estimated accounting (module/frame/env/value estimates; inactive
without an explicit memory contract; BTreeMap/allocator slack/temporaries
estimated; post replay traces/task records/parser/report and reassignment growth
unaccounted; VM has no task target); dist accounts only request/result payloads
(parsed JSON/HTTP buffers bounded by `max_body_bytes`; temporaries unaccounted;
per-invocation overrides/refusal record fields remain open); real low-system-
memory pressure is unit-tested only; exact per-allocation `try_reserve` in
VM/post/dist maps/values remains a gap; distributed spec/design wording for
`DIST-ERR-RESOURCE` and the `themis-runner` dependency; low-cap/soak matrix
extensions across VM/post/dist; and the unaccounted-Rust-allocation residual.
CPU budget/rate and task/thread admission are implemented in the native host
runtime (R2 `363eb07` + R3 `faf76e7`) and are covered by `tests/runtime-tasks`,
`tests/resource_stress.rs` and the host-runtime tests.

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

The Rust unit and black-box tests of the wrapper are run separately:
`cargo test -p themis-runner`. The full host-runtime crate test suite is:

```
cargo test -p themis-host-runtime
```

At the post-zero-copy record this is 120/120 passing (22 lib unit + 53
host_runtime + 16 network + 14 network_closure + 1 resources + 1 scheduler_env
+ 1 scheduler_flags + 3 scheduler_global + 9 zero_copy). `cargo test -p
themis-llvm --test host_bindings` is 13/13, including
`host_runtime_archive_exports_exact_abi_names` with all 69 ABI 0.6.0 symbols.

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

R2/R3 items not claimed by this record: low-cap and swap-exclusion stress, VM /
`themis-post-run` / distributed quota enforcement, and the unaccounted-Rust-
allocation residual. CPU budget/rate and task/thread admission are implemented
in the native host runtime (R2, `363eb07`) and are covered by
`tests/runtime-tasks` and the host-runtime tests.

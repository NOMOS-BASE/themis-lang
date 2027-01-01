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
`cargo test -p themis-runner`. The host-runtime crate tests are run with:

```
cargo test -p themis-host-runtime --lib --test resources --test host_runtime --test network --test network_closure
```

That command intentionally excludes the scheduler test targets
(`scheduler_env`, `scheduler_flags`, `scheduler_global`), which belong to the
scheduler slot and are expected to compile once that slot wires the scheduler
module into `lib.rs`.

R2/R3 items not claimed by this record: CPU budget/rate enforcement at runtime
checkpoints, task/thread admission, low-cap and swap-exclusion stress, VM/post/
dist quota, the stdlib read mappings of `-11` to `STD-E-MEM-01` and the four
direct-into zero-copy functions (zero-copy rebase). The expected
`host_runtime_archive_exports_exact_abi_names` failure (65 of 69 symbols until
those four functions land) is not an R1 regression.

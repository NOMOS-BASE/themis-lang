# tests/runtime-perf -- runtime and compiler performance baseline

Deterministic suite plus a clearly separated non-normative measurement snapshot
for the runtime and stage0 compiler performance work (task-24, task-43, task-56, task-66, task-67). The design and
investigation are in
[`docs/design/runtime-performance-plan.md`](../../docs/design/runtime-performance-plan.md);
the recorded baseline is in
[`docs/design/runtime-performance-baseline.md`](../../docs/design/runtime-performance-baseline.md).

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/runtime-perf/run_runtime_perf_suite.py
```

The runner builds the release stage0 tools
(`themis-build`, `themis-lower`, `themis-check`, `tir-check`, `themis-run`) and
the standalone Rust benchmark fixture, runs 28 deterministic checks, and prints
one line per check. `--write-results` rewrites `RESULTS.json` / `RESULTS.md`;
`--write-baseline` rewrites the non-normative `BASELINE.json` / `BASELINE.md`;
`--no-build` reuses existing release stage0 binaries (the Rust fixture is still
built).

The suite targets the reference macOS arm64 host: the pinned clang and TLS
provider are macOS arm64, and the selfhost stage1 build uses the C launcher and
host-runtime archive.

## Records

- `RESULTS.json` / `RESULTS.md`: deterministic checks only (schema, counters,
  artifact-identity hashes, resource-policy arithmetic, validation exit codes
  and help text). No timings, RSS, timestamps, host paths or revision are
  written there; two runs on the same source produce the same record.
- `BASELINE.json` / `BASELINE.md`: tracked **non-normative** measurement
  snapshot with revision, dirty-tree state, host, date, wall times and peak
  RSS. These values are environment-dependent run evidence and are excluded
  from `RESULTS.json`, artifact hashes and build provenance. `.json` holds the
  individual samples, host/toolchain identities and the exact workload
  parameters; `.md` is the readable summary. `BASELINE-before-task56.json`
  (`2cda6c5`) and `BASELINE-task56-after.json` (`801bc5a`) preserve the clean
  same-source v0.5.0 captures used for the stage0 build before/after
  comparison; `BASELINE-before.json` preserves the earlier task-24 snapshot.
  The generated `BASELINE.md` includes the task-56 stage0 before/after table and
  the task-66 parallel admission section; `BASELINE.json` also records
  `parallel_admission` timings/RSS (non-normative).

## Workloads

| Area | Workload | Deterministic checks | Measured in baseline |
| --- | --- | --- | --- |
| Compiler stage0 | `themis-lower --json selfhost/compiler.themis`; `themis-build --lib --tir` (patched bootstrap recursion budget, host bindings) -> stage1 object | exit 0, TIR schema, object exists; `perf_stage0_build_output_identity` asserts stage1 object/IR/provenance/span-table/source-map match the recorded expected digests for the current selfhost source | wall time, peak RSS, output/object bytes and SHA-256; v0.5.0 before/after and current capture comparison in `BASELINE.md` |
| Compiler selfhost | link stage1 launcher + host-runtime archive; `stage1 --memory-limit 3072 --jobs 2 selfhost/compiler.themis <out.tir>` | link/run exit 0, non-empty TIR, digest | wall time, peak RSS, output bytes/SHA-256 (`4b6c87a6...` in the current capture; digest recorded at runtime) |
| Stage0 resource flags | `themis-build`/`themis-lower`/`themis-check`/`tir-check` with `--jobs`, `--memory-limit`, `--resource-report`; default 85% policy report; 12 negative cases; help | report JSON shape/arithmetic, explicit values, summary line, exit 2 + `RES-E-*`, help flags, artifacts byte-identical across limits | not timed (behavioral) |
| Stage0 watchdog | default auto policy report arms the 50 ms own-process RSS watchdog at effective 85% limit; `themis-lower`/`themis-build --lib`/`themis-check` on selfhost source under `--memory-limit 64MiB` | default report `watchdog` fields match effective budget; 64 MiB runs exit ordinary 70 with `RES-E-COMPILER-MEMORY` (no signal) | low-cap time-to-fail recorded in BASELINE.json `compiler.watchdog_low_cap` |
| Host-runtime archive build | `compiler/crates/llvm/build.rs` and `scripts/selfhost-bootstrap.sh` use `-C opt-level=2 -C codegen-units=1`; archive rebuilt twice; `nm` symbol count | production archive repeat-build byte-identical in the recorded environment (archive bytes can vary across build environments), 69 `_themis_rt_*` symbols, differs from opt0 | archive build time/size in `BASELINE.json` `archive_runtime.archive` |
| Archive-linked before/after | C ABI benchmark `fixtures/archive_bench.c` linked directly to opt0 and production archives: scheduler, allocator, fs direct/fallback, TLS loopback, TCP loopback | counters verified for both archives; opt0 vs opt2 both exit 0 | `archive_runtime.before_opt0` vs `after_opt2_cgu1` + `speedups` |
| Selfhost archive equivalence | same stage1 object linked with opt0 and opt2+cgu1 archives; selfhost self-compile run with each | both exit 0 and produce byte-identical TIR; `perf_selfhost_stage1_compile` checks production output | `compiler.selfhost_stage1_compile` vs `_opt0_archive` + `selfhost_archive_speedup` |
| Parallel workspace | `themis-build --workspace fixtures/workspace_parallel --separate --emit-module-objects` at `--jobs 1` vs `--jobs 3` | 3 module objects + executable byte-identical; 3 objects present | median wall time, speedup, peak RSS for each job count |
| Parallel admission (task-66) | tiny budget on the 3-module fixture (`--jobs 3 --memory-limit 64MiB`); generated 10-module chain at `--jobs 8 --memory-limit 256MiB`; generated 2000-function module at `--jobs 3 --memory-limit 256MiB` | `perf_parallel_admission_tiny_budget` (deterministic `RES-W-MEMORY-PRESSURE` warning, outputs identical to 256MiB); `perf_parallel_admission_many_modules` (warning, 10 objects/executable identical to jobs=1); `perf_parallel_admission_refusal` (`RES-E-UNIT-TOO-LARGE` exit 1, no output/object paths, deterministic repeat, report primary code) | `parallel_admission.tiny_budget`, `many_modules`, `refusal` (non-normative wall/RSS and admission fields) |
| App runtime memory/allocator | native Themis fixtures built from `std.mem.allocator`: 64 MiB allocate/release (`hold_64mib`) and 512 x 4 MiB churn | both exit 0; direct and `themis-run`-wrapped churn exit 0 | median wall time, peak RSS, allocation ops/s, wrapper overhead |
| Scheduler | host-runtime public task ABI: 262144 explicit tasks in 64-task batches, `THEMIS_RESOURCE_JOBS=8`, `THEMIS_RESOURCE_MAX_TASKS=256` | all tasks spawned+joined, refused=0, bad_join=0 | tasks/s, wall time, peak RSS |
| Zero-copy large reads | `themis_rt_fs_read` direct 1 MiB chunks vs `themis_rt_fs_read_bytes` host-buffer fallback 64 KiB chunks, cached 8 MiB file, 2 GiB each | bytes_read and EOF counts match; both modes exit 0 | MiB/s, wall time, peak RSS, direct/fallback speedup |
| TLS | 512 `themis_rt_tls_loopback` handshakes with the committed local test certs | 512 handshakes, exit 0 | handshakes/s, wall time, peak RSS |
| Network | 1 GiB loopback TCP transfer in 64 KiB chunks (`net_send` + `net_recv_into`) | bytes_sent == bytes_received == 1 GiB, exit 0 | MiB/s, wall time, peak RSS |
| Exec-bridge floor | 30 isolated spawns of the tiny `min_app` executable (context for `themis-dist` process bridge; not a dist test) | all 30 exit 0 | median per-spawn ms, samples |

Fast runtime workloads use the median of three samples; compiler stages run
once. `BASELINE.json` keeps individual samples so variance is inspectable.

## Fixtures

- `fixtures/runtime_bench/` -- standalone Rust crate (`runtime-bench`) linking
  the public `themis-host-runtime` crate; subcommands `scheduler`, `fs`, `tls`,
  `tcp`. It prints one JSON counter line; the Python runner measures wall time
  and peak RSS with `os.wait4` (per-child rusage, not a running maximum).
- `fixtures/min_app.themis` -- nullary `themis_main` fixture for stage0 flag
  and report checks.
- `fixtures/workspace_parallel/` -- three-module import chain (base -> middle ->
  app) for `--separate` determinism/speedup and tiny-budget admission checks.
- Admission checks also generate temporary workspaces under the suite work
  directory: a 10-module import chain for shared-budget admission and a
  2000-function module plus app for the over-capacity refusal; nothing is added
  under tracked fixtures.
- App allocator fixtures are generated from the live
  `std/mem/allocator.themis` with an appended `themis_main` driver (module id
  `std.mem.allocator` so `std/host-bindings.json` binds the allocator
  intrinsics), mirroring the `tests/runtime-resources` native tests.

## Non-claims

- Timings/RSS are measured snapshots, not CI thresholds; no pass/fail depends
  on a timing value. The deterministic checks assert counters, exit statuses,
  byte identity and policy arithmetic only.
- The scheduler benchmark measures spawn/join overhead with an empty child, not
  application work; the fs benchmark reads a page-cached file and measures host
  path/copy overhead, not disk bandwidth; the TCP loopback benchmark is a
  single-host memory copy through the kernel, not a physical network.
- Stage0 `--memory-limit` (or the default 85% effective budget) is enforced on
  the compiler **driver process** by a 50 ms own-process RSS watchdog: a breach
  emits `RES-E-COMPILER-MEMORY` and exits 70 (ordinary status, no abort). The
  watchdog samples the driver only; `clang`/linker child processes are not
  sampled, no `RLIMIT`/driver-reserve admission is set, and partial outputs/no
  report are possible on asynchronous watchdog exit (see
  `docs/design/compiler-resource-manager.md` section 5.7). `--jobs` bounds the
  parallel `--separate` module-object pool; task-66 admission may reduce
  effective concurrency below `--jobs` or refuse a single module above
  `memory_limit - driver_reserve` (exit 1 `RES-E-UNIT-TOO-LARGE`, no clang child
  or output/object path). Single-file tools have effective concurrency 1 and no
  admission yet.
- Task-66 admission estimates are `32 MiB + 80 * TIR JSON bytes + 32 *
  source-span bytes` per module (`res-estimates-v1`; TIR ratio calibrated from
  the stage0 selfhost build) against the effective compiler budget
  (`--memory-limit` or default 85 percent; compiler policy has no ambient
  environment override). It is a reservation model, not a physical cap: clang
  child RSS is not sampled, the link step is not reserved, and measured
  feedback/cancellation remain R2/R3. TCB C9c manifests were refreshed for the
  task-66 `llvm/src` change (digest `43d86024...`).
- Production host-runtime archive flags are `-C opt-level=2 -C codegen-units=1`
  (archive build ~2 s, ~19.7 MB at this record). Byte determinism is scoped to
  **repeat builds in the recorded environment** for the fixed
  `libthemis_host_runtime.a` basename; build.rs/OUT_DIR and bootstrap launcher
  use that basename. It is **not** an absolute cross-environment archive
  byte-identity claim: archive bytes can vary across build environments (the
  same flags rebuilt at `5da600a` produced 19,663,504 B / sha256 `bdfa1334...`,
  versus 19,663,496 B / `9f078a23...` at `a6963c1`; the task-66 clean capture at
  `f83bf78` recorded 19,663,784 B / `b20b6662...` after task-67's host-runtime
  change). Use the 69-symbol export,
  archive-linked counters and same-environment selfhost TIR equivalence as the
  behavioral checks; measured values remain non-normative. Changing archive
  bytes changes linked Themis executable hashes; `tests/native/RESULTS.json`
  `stable_hashes` (e2e/opt/wp27 exe hashes) are the known tracked pins to
  refresh, while TIR and stage1/stage2 object digests are unchanged. Other
  harnesses that build their own archive at opt0 (tests/selfhost runners,
  stdlib harness, runtime-resources suite, run_macho_backend.py) are
  intentionally separate debug/verification builds and are listed as residual
  refresh sites in `docs/design/runtime-performance-plan.md`;
  `tests/runtime-perf` uses the production flags for archive-linked checks.
- Stage0 build optimization (task-56): `themis-build --lib --tir` validates and
  lowers the TIR once (patching a same-length placeholder provenance global in
  the emitted IR) and skips the redundant probe assembly pass when
  `prepare_assembly` reports no `.loc` events and leaves the assembly text
  unchanged. The clean same-source v0.5.0 before/after evidence is preserved in
  `BASELINE-before-task56.json` and `BASELINE-task56-after.json` (36.485 s ->
  19.759 s, 1.85x, byte-identical object/IR/provenance/span-table/source-map
  digests at `2cda6c5` and `801bc5a`). Task-52 later changed the selfhost source
  (current clean capture `79a8e95`: 20.387 s, larger object); the output
  identity check pins the expected digests for the current selfhost source, so
  refresh those constants together with `BASELINE.json`/`RESULTS.json` if the
  selfhost source or pinned toolchain changes. Timings are non-normative; the
  optimized build still spends most of its time in the required clang `-S` and
  single `-c` passes.
- PGO/LTO/SIMD/async and process-isolated exec-bridge analysis is in the plan
  document; implemented low-risk wins are the parallel `--separate` worker pool
  plus task-66 admission, stage0 resource flags, task-43 archive flags,
  task-55 adaptive exec poll, task-56 stage0 build optimization and task-67
  poll-based accept/TCP_NODELAY (network evidence in
  `docs/design/network-io-performance.md`). Task-67's `host-runtime/src/macos.rs`
  change alters archive/linked-executable bytes, so `tests/native/RESULTS.json`
  executable pins need their owner refresh.

# Runtime-performance suite feature map

Maps the task-24 requirements to the deterministic checks in
`run_runtime_perf_suite.py`, the non-normative measurement record
`BASELINE.json`/`BASELINE.md`, and the design/investigation in
[`docs/design/runtime-performance-plan.md`](../../docs/design/runtime-performance-plan.md)
and
[`docs/design/runtime-performance-baseline.md`](../../docs/design/runtime-performance-baseline.md).

| Requirement | Deterministic checks / evidence | Measured in BASELINE.json | Status |
| --- | --- | --- | --- |
| Deterministic suite with JSON results and no unstable timing in the tracked record (or clearly separated) | `RESULTS.json` schema `themis.runtime_perf.result.v1`, checks only; `BASELINE.json` schema `themis.runtime_perf.baseline.v1` explicitly `non_normative: true`, with revision/dirty/host/date; README workflow | entire BASELINE.json | implemented: timings/RSS separated from deterministic RESULTS |
| Compiler stage0 compile time + peak RSS | `perf_selfhost_source_current`, `perf_stage0_lower_selfhost`, `perf_stage0_build_stage1_object`, `perf_selfhost_stage1_launcher_linked` | `compiler.stage0_lower_selfhost`, `compiler.stage0_build_stage1_object` (wall seconds, peak RSS, output/object bytes + sha256) | implemented on settled revision |
| Selfhost compile time + peak RSS | `perf_selfhost_stage1_compile` (stage1 launcher, `--memory-limit 3072 --jobs 2`, selfhost source -> TIR; non-empty output + digest) | `compiler.selfhost_stage1_compile` | implemented |
| App runtime memory/allocator | `perf_app_allocator_build`, `perf_app_allocator_runs` (hold 64 MiB + 512x4 MiB churn, direct and `themis-run` wrapper) | `app_runtime.allocator_hold_64mib`, `allocator_churn_512x4mib`, `wrapper_themis_run_churn_512x4mib` | implemented |
| Task scheduler throughput (explicit tasks) | `perf_scheduler_explicit_tasks` (262144 explicit spawn/join tasks, 8 workers, batch 64) | `scheduler.tasks_per_second`, wall seconds, peak RSS, samples | implemented via public task ABI |
| Zero-copy large reads | `perf_zero_copy_large_read` (2 GiB direct 1 MiB chunks vs 2 GiB host-buffer fallback 64 KiB chunks; counters and EOF verified) | `zero_copy.direct`, `zero_copy.fallback`, `direct_vs_fallback_speedup` | implemented |
| TLS/network | `perf_tls_loopback_handshakes` (512 TLS loopback handshakes), `perf_network_tcp_loopback` (1 GiB loopback TCP) | `tls.handshakes_per_second`, `network.mib_per_second`, wall/RSS | implemented |
| Stage0 compiler resource manager R1: `--jobs`/`-j`, `--memory-limit`, default 85%, report effective values | `perf_stage0_build_flags_and_report` (default policy report arithmetic from detected values, explicit `--jobs 3 --memory-limit 64MiB`, summary line, artifacts/provenance byte-identical), `perf_stage0_lower_check_tir_flags`, `perf_stage0_flags_validation`, `perf_stage0_flags_help`; runner unit tests `compiler_resource::tests::*`; design `docs/design/compiler-resource-manager.md` | stage0 flag checks are behavioral; no timing metric | implemented for `themis-build`, `themis-lower`, `themis-check`, `tir-check`; memory enforcement/default sidecar deferred R2 |
| Low-risk parallel win: bounded `--jobs` for workspace `--separate` module objects | `perf_parallel_separate_build` (3 module objects + executable byte-identical across `--jobs 1` vs `--jobs 3`) | `workspace_parallel.jobs_1_seconds`, `jobs_3_seconds`, `speedup`, samples, peak RSS | implemented; measured speedup recorded |
| PGO/LTO/SIMD/backend pass tuning investigation | `docs/design/runtime-performance-plan.md` sections 4-5; toolchain capability probe and optional LTO/PGO measurements; `--opt O0/O1/O2` existing opt-in | measured where run (see plan/baseline notes) | investigated; no default build-profile/TCB change adopted |
| Async/non-blocking I/O investigation | `docs/design/runtime-performance-plan.md`; TLS/TCP/fs baseline provides before numbers | `tls`, `network`, `zero_copy` | investigated/plan; no async rewrite (host-runtime/std out of scope) |
| Process-isolated exec bridge overhead investigation | `perf_exec_bridge_spawn_floor` (30 isolated spawns of the tiny Themis executable exit 0); `docs/design/runtime-performance-plan.md` section 5.2 (spawn + 5 ms poll analysis); `--separate` cross-process clang comparison in `perf_parallel_separate_build` | `exec_bridge.spawns`, `median_per_spawn_ms`, samples | investigated and spawn floor measured; no dist change |
| Reproducibility/TCB/ABI safety of any optimization | artifact byte-identity across resource flags (`perf_stage0_build_flags_and_report`), object/executable identity across `--jobs` (`perf_parallel_separate_build`), closed provenance unchanged; plan records rejected non-reproducible options (`target-cpu=native`, default PGO/LTO profile changes) | - | implemented checks; plan documents limits |

## Not covered / non-claims

- Timing/RSS values are non-normative and environment-dependent; no check fails
  on a timing threshold. Burn-in/soak and cross-host comparison are future work.
- Stage0 `--memory-limit` does not yet cap in-process allocations or clang
  children (no `RLIMIT`/admission enforcement); `--jobs` applies to the
  `--separate` worker pool, and single-module tools report effective
  concurrency 1.
- The scheduler benchmark uses an empty child body (scheduling overhead, not
  application work); the fs benchmark reads page-cached data; TCP loopback is a
  single-host kernel copy, not a physical network.
- Async/non-blocking I/O, PGO/LTO profile adoption, SIMD target tuning and
  exec-bridge changes are investigated in the plan but not implemented; the
  measured low-risk wins are the stage0 resource flags and bounded parallel
  `--separate` object builds.
- VM/post/dist performance is outside this suite.

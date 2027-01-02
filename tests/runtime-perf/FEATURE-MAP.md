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
| Stage0 `themis-build --lib --tir` optimization (task-56): single validation/lowering with provenance patch and redundant clang probe pass elimination | `perf_stage0_build_output_identity` (stage1 object, IR, provenance, span-table and source map match recorded expected digests for the current selfhost source); `themis-llvm` unit test `provenance_patch_is_equivalent_to_second_validated_lowering`; same-source snapshots `BASELINE-before-task56.json` and `BASELINE-task56-after.json` | `compiler.stage0_build_stage1_object` before/after (v0.5.0 source) plus current capture in `BASELINE.md`; plan/baseline section for profile and residual split | implemented: 36.485 s -> 19.759 s (1.85x) on clean v0.5.0 worktrees with byte-identical artifact digests; current capture at `79a8e95` is 20.387 s with the larger task-52 selfhost TIR and refreshed expected digests; C9c TCB manifests refreshed; native 147/147 with identical stable hashes in the same worktree/archive environment |
| Selfhost compile time + peak RSS | `perf_selfhost_stage1_compile` (stage1 launcher, `--memory-limit 3072 --jobs 2`, selfhost source -> TIR; non-empty output + digest) | `compiler.selfhost_stage1_compile` | implemented |
| App runtime memory/allocator | `perf_app_allocator_build`, `perf_app_allocator_runs` (hold 64 MiB + 512x4 MiB churn, direct and `themis-run` wrapper) | `app_runtime.allocator_hold_64mib`, `allocator_churn_512x4mib`, `wrapper_themis_run_churn_512x4mib` | implemented |
| Task scheduler throughput (explicit tasks) | `perf_scheduler_explicit_tasks` (262144 explicit spawn/join tasks, 8 workers, batch 64) | `scheduler.tasks_per_second`, wall seconds, peak RSS, samples | implemented via public task ABI |
| Zero-copy large reads | `perf_zero_copy_large_read` (2 GiB direct 1 MiB chunks vs 2 GiB host-buffer fallback 64 KiB chunks; counters and EOF verified) | `zero_copy.direct`, `zero_copy.fallback`, `direct_vs_fallback_speedup` | implemented |
| TLS/network | `perf_tls_loopback_handshakes` (512 TLS loopback handshakes), `perf_network_tcp_loopback` (1 GiB loopback TCP) | `tls.handshakes_per_second`, `network.mib_per_second`, wall/RSS | implemented |
| Stage0 compiler resource manager R1: `--jobs`/`-j`, `--memory-limit`, default 85%, report effective values, real memory bound | `perf_stage0_build_flags_and_report` (default policy report arithmetic from detected values, explicit `--jobs 3 --memory-limit 64MiB`, summary line, artifacts/provenance byte-identical), `perf_stage0_default_watchdog_report` (default auto policy arms RSS watchdog at 85% effective limit), `perf_stage0_watchdog_low_cap` (lower/build/check under 64MiB exit 70 with `RES-E-COMPILER-MEMORY`, no signal), `perf_stage0_lower_check_tir_flags`, `perf_stage0_flags_validation`, `perf_stage0_flags_help`; runner unit tests `compiler_resource::tests::*`; design `docs/design/compiler-resource-manager.md` sections 5.7/8.2 | `compiler.watchdog_low_cap` time-to-fail per tool; normal compiler stages in `compiler.*` | implemented for four tools: policy/flags/report + 50 ms own-process RSS watchdog (explicit or default limit), ordinary exit 70; clang-child sampling, RLIMIT/admission and default sidecar remain R2 residual |
| Low-risk parallel win: bounded `--jobs` for workspace `--separate` module objects | `perf_parallel_separate_build` (3 module objects + executable byte-identical across `--jobs 1` vs `--jobs 3`) | `workspace_parallel.jobs_1_seconds`, `jobs_3_seconds`, `speedup`, samples, peak RSS | implemented; measured speedup recorded |
| Parallel `--separate` memory admission (task-66): conservative TIR/source estimates against effective budget minus driver reserve, per-child reservations, reduced concurrency, clean refusal | `perf_parallel_admission_tiny_budget` (3-module fixture at `--jobs 3 --memory-limit 64MiB`: deterministic `RES-W-MEMORY-PRESSURE`, outputs identical to 256MiB); `perf_parallel_admission_many_modules` (10-module chain, `--jobs 8`/256MiB: warning, concurrency capped under capacity, 10 objects/executable identical to jobs=1); `perf_parallel_admission_refusal` (2000-function module, 256MiB: exit 1 `RES-E-UNIT-TOO-LARGE` before clang, deterministic repeated diagnostic, no output/object paths, report primary code); `parallel_admission` unit tests in `compiler/crates/llvm/src/parallel_admission.rs`; `docs/design/compiler-resource-manager.md` section 4.4 | `parallel_admission.tiny_budget`, `many_modules`, `refusal`; plan sections 3.6-3.7; baseline admission table | implemented; 3-module 1.51x and 10-module 2.38x in the `f83bf78` capture, byte-identical outputs; clang/linker child sampling, link reservation, measured feedback, RLIMIT remain R2/R3 residuals |
| PGO/LTO/SIMD/backend pass tuning investigation | `docs/design/runtime-performance-plan.md` sections 4-5; toolchain capability probe and optional LTO/PGO measurements; `--opt O0/O1/O2` existing opt-in | measured where run (see plan/baseline notes) | investigated; no default build-profile/TCB change adopted |
| Async/non-blocking I/O investigation | `docs/design/runtime-performance-plan.md`; TLS/TCP/fs baseline provides before numbers | `tls`, `network`, `zero_copy` | investigated/plan; no async rewrite (host-runtime/std out of scope) |
| Process-isolated exec bridge overhead investigation | `perf_exec_bridge_spawn_floor` (30 isolated spawns of the tiny Themis executable exit 0); `docs/design/runtime-performance-plan.md` section 5.2 (spawn + 5 ms poll analysis); `--separate` cross-process clang comparison in `perf_parallel_separate_build` | `exec_bridge.spawns`, `median_per_spawn_ms`, samples | investigated and spawn floor measured; no dist change |
| Host-runtime static archive optimized for production | `perf_host_runtime_archive_optimized` (build.rs + bootstrap flags, repeat-build byte identity, 69 symbols, differs from opt0); `perf_selfhost_archive_equivalence` (same stage1 object with opt0 vs opt2+cgu1 yields byte-identical selfhost TIR); `docs/design/runtime-performance-plan.md` section 3.4 | `archive_runtime.archive` (bytes/build time/RSS/hash), `compiler.selfhost_stage1_compile_opt0_archive` vs `selfhost_stage1_compile` + speedup | implemented: `-C opt-level=2 -C codegen-units=1` in `llvm/build.rs` and `scripts/selfhost-bootstrap.sh`; deterministic fixed-basename archive; TCB C9c unchanged (build.rs outside `llvm/src`) |
| Archive-linked before/after across runtime categories | `perf_archive_bench` (C ABI benchmark linked to opt0 and opt2 archives: scheduler, allocator, fs direct/fallback, TLS, TCP counters); existing `perf_scheduler_explicit_tasks`, `perf_zero_copy_large_read`, `perf_tls_loopback_handshakes`, `perf_network_tcp_loopback` use release rlib | `archive_runtime.before_opt0`/`after_opt2_cgu1`/`speedups`; prior task-24 snapshot `BASELINE-before.json` | implemented; archive-linked wins measured (scheduler, fallback fs, TCP); direct fs/TLS near parity; `lto=fat` measured as candidate not default |
| Reproducibility/TCB/ABI safety of any optimization | artifact byte-identity across resource flags (`perf_stage0_build_flags_and_report`), object/executable identity across `--jobs` and under tiny-budget admission (`perf_parallel_separate_build`, `perf_parallel_admission_tiny_budget`, `_many_modules`), archive repeat-build byte identity and selfhost TIR identity across archive flags (`perf_host_runtime_archive_optimized`, `perf_selfhost_archive_equivalence`), closed provenance unchanged; plan records rejected non-reproducible options (`target-cpu=native`, default PGO/LTO profile changes) | archive, selfhost and admission metrics | implemented checks; TCB manifests refreshed for task-66 (`43d86024...`); plan documents limits and pins to refresh (native exe hashes after task-43/task-67, test harness archive build sites) |

## Not covered / non-claims

- Timing/RSS values are non-normative and environment-dependent; no check fails
  on a timing threshold. Burn-in/soak and cross-host comparison are future work.
- Stage0 `--memory-limit`/default effective budget is enforced on the driver
  process by a 50 ms RSS watchdog (`RES-E-COMPILER-MEMORY`, exit 70); clang and
  linker children are not sampled, sampling can miss sub-50 ms spikes, and
  `RLIMIT`/driver-reserve admission remains R2. `--jobs` applies to the
  `--separate` worker pool, where task-66 admission may reduce effective
  concurrency or refuse an over-capacity module; single-module tools report
  effective concurrency 1 and have no admission yet.
- The scheduler benchmark uses an empty child body (scheduling overhead, not
  application work); the fs benchmark reads page-cached data; TCP loopback is a
  single-host kernel copy, not a physical network.
- Async/non-blocking I/O, PGO/LTO profile adoption, SIMD target tuning and
  exec-bridge changes are investigated in the plan but not implemented; the
  measured low-risk wins are the stage0 resource flags, the task-56 single-pass
  stage0 build, bounded parallel `--separate` object builds with task-66
  admission, and the optimized host-runtime archive (`-C opt-level=2 -C
  codegen-units=1`). `lto=fat` archive was measured (smaller bytes, same
  runtime in this benchmark) but not adopted as default. Admission is a
  reservation model only; clang/linker child sampling, link reservation,
  measured feedback and RLIMIT remain R2/R3 residuals.
- Changing archive bytes changes linked native executable hashes: refresh
  `tests/native/RESULTS.json` `stable_hashes` e2e/opt/wp27 exe hashes (outside
  this suite's write scope) and any release evidence citing them; selfhost
  TIR/stage1/stage2 object digests are unchanged. Test-harness archive builds
  left at opt0 (tests/selfhost runners, stdlib harness, runtime-resources,
  run_macho_backend.py) are residual refresh sites. Task-56 preserves native
  outputs in the same worktree/archive environment but changes the
  `compiler/crates/llvm/src` C9c source digest; the four TCB manifests carrying
  the LLVM entries are refreshed, and release/assurance documents citing the
  previous digest or check count are owner refresh sites. Task-66 changes the
  C9c digest to `43d86024...` and refreshes the four LLVM-entry TCB manifests;
  task-67's host-runtime change alters archive/linked-exe bytes and
  `tests/native/RESULTS.json` executable pins need their owner refresh.
  `perf_stage0_build_output_identity` pins the expected stage1 digests for the
  current selfhost source and must be refreshed with `BASELINE.json`/`RESULTS.json`
  when the selfhost source or toolchain changes; the v0.5.0 before/after
  snapshots remain `BASELINE-before-task56.json` and
  `BASELINE-task56-after.json`.
- VM/post/dist performance is outside this suite.

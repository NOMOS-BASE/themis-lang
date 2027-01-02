# tests/runtime-perf -- deterministic checks

Replay:

```
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline
```

## Result

```
ALL 28 CHECKS PASS
```

This file and `RESULTS.json` contain only deterministic checks (schema, counters, artifact identity, policy arithmetic and validation). Timings and peak RSS are deliberately excluded; they live in the clearly labelled non-normative `BASELINE.json` / `BASELINE.md`. The baseline is environment-dependent run evidence and is not part of any artifact or provenance hash.

| check | status | detail |
| --- | --- | --- |
| `perf_release_tools_built` | pass | 5 release binaries present |
| `perf_runtime_bench_fixture_built` | pass | runtime-bench release fixture |
| `perf_selfhost_source_current` | pass | selfhost aggregate matches fragments |
| `perf_stage0_lower_selfhost` | pass | exit 0; tir_schema_version=0.0.9; output_bytes=25657894 |
| `perf_stage0_build_stage1_object` | pass | exit 0; object_bytes=15025832 |
| `perf_stage0_build_output_identity` | pass | stage1 object/IR/provenance/span_table/source_map match the recorded expected digests for the current selfhost source |
| `perf_selfhost_stage1_launcher_linked` | pass | stage1 executables built (opt0 and opt2 archives) |
| `perf_selfhost_stage1_compile` | pass | exit 0; bytes=26397790; sha256=aea6d736b4305079 |
| `perf_selfhost_archive_equivalence` | pass | same stage1 object linked with opt0 vs opt2+cgu1 archives produces byte-identical selfhost TIR |
| `perf_stage0_build_flags_and_report` | pass | default 85% report and explicit --jobs 3 --memory-limit 64MiB report verified; artifacts byte-identical |
| `perf_stage0_default_watchdog_report` | pass | default auto policy arms the self-process RSS watchdog at the effective 85% limit (interval 50 ms) |
| `perf_stage0_watchdog_low_cap` | pass | themis-lower/themis-build/themis-check under --memory-limit 64MiB exit 70 with RES-E-COMPILER-MEMORY (no signal) |
| `perf_exec_bridge_spawn_floor` | pass | 30 isolated spawns of the tiny Themis executable exited 0 |
| `perf_stage0_lower_check_tir_flags` | pass | themis-lower/themis-check/tir-check flags and reports verified |
| `perf_stage0_flags_validation` | pass | 12/12 usage errors exit 2 with their RES-E code |
| `perf_stage0_flags_help` | pass | themis-build/themis-lower/themis-check help lists --jobs/--memory-limit/--resource-report |
| `perf_parallel_separate_build` | pass | 3 module objects and executable byte-identical for --jobs 1 vs 3 |
| `perf_parallel_admission_tiny_budget` | pass | 3-module --separate build at --memory-limit 64MiB reduces admission to one module at a time, deterministic RES-W-MEMORY-PRESSURE warning, outputs byte-identical to 256MiB |
| `perf_parallel_admission_many_modules` | pass | 10-module --separate build at --jobs 8 / 256MiB admits under the budget, emits pressure warning, and matches jobs=1 objects/executable |
| `perf_parallel_admission_refusal` | pass | large-TIR module under 256MiB budget refused before clang with RES-E-UNIT-TOO-LARGE exit 1, deterministic diagnostic, no output/object paths, report primary code recorded |
| `perf_app_allocator_build` | pass | 2 native Themis allocator fixtures built against std.mem.allocator |
| `perf_app_allocator_runs` | pass | hold 64MiB, churn 512x4MiB and wrapper-wrapped churn exit 0 |
| `perf_scheduler_explicit_tasks` | pass | 262144 explicit tasks joined in 64-task batches; refused=0 bad_join=0 |
| `perf_zero_copy_large_read` | pass | 2 GiB direct (1 MiB chunks) and 2 GiB host-buffer fallback (64 KiB chunks) counters verified |
| `perf_tls_loopback_handshakes` | pass | 512 TLS loopback handshakes completed |
| `perf_network_tcp_loopback` | pass | 1 GiB loopback TCP transfer sent/received |
| `perf_host_runtime_archive_optimized` | pass | opt-level=2/codegen-units=1 wired in build.rs + bootstrap; archive repeat-build byte-identical (19663768 bytes, sha 94bb13fd98872dd5); 69 ABI 0.6.0 symbols; differs from opt0 |
| `perf_archive_bench` | pass | opt0 and opt2 archives: scheduler/alloc/fs direct+fallback/TLS/TCP counters verified |

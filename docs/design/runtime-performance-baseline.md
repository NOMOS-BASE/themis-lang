# Runtime and compiler performance baseline (non-normative measurement)

**Status:** Measured baseline snapshot recorded in `tests/runtime-perf/BASELINE.json` (non-normative; timings/RSS excluded from `RESULTS.json`, hashes and provenance).
**Date:** 1 January 2027

This note is the readable record of the task-24 measured baseline. Method, optimization investigation and limits are in [runtime-performance-plan.md](runtime-performance-plan.md). Deterministic checks (schema, counters, artifact identity, resource-policy arithmetic) are in `tests/runtime-perf/RESULTS.json`.

## Measurement context

- Revision measured: `8bf17c5e764d8fb8ac54fa4dfc4c9be40122fc5a`
- Working tree dirty at measurement: `False` (0 changed paths)
- Date (UTC): `2027-01-01T16:30:06Z`
- Host: darwin arm64, 10 CPUs, Apple M4, 27.3.0
- Toolchain: rustc 1.101.0 (4fe83d837 2026-12-22); Apple clang version 21.0.0 (clang-2100.5.3.3)
- Deterministic checks: 19/19 pass

**Non-normative.** Wall times and peak RSS depend on host, page cache, scheduler load and background work. They are tracked run evidence for before/after comparison on this reference host, not thresholds and not reproducible guarantees. Deterministic checks assert counters, exit statuses, artifact-identity hashes and policy arithmetic only.

## Compiler (stage0 and selfhost)

| workload | seconds | peak RSS | output / notes |
| --- | ---: | ---: | --- |
| stage0 `themis-lower --json selfhost/compiler.themis` | 2.524 | 1,652,883,456 bytes (1576.31 MiB) | TIR 22,259,585 bytes; sha256 `232e51b13691d26ab54a168d68189fda536e1712395c23674ce6d781483d465d` |
| stage0 `themis-build --lib --tir` stage1 object | 35.633 | 1,651,769,344 bytes (1575.25 MiB) | object 13,033,744 bytes; sha256 `5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169` |
| selfhost stage1 self-compile (`--memory-limit 3072 --jobs 2`) | 14.733 | 2,035,007,488 bytes (1940.73 MiB) | TIR 22,917,571 bytes; sha256 `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d` |

The stage1 object and selfhost output digests match the selfhost bootstrap record (`5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169` and `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d`). The stage0 backend build of the selfhost source is the dominant stage0 cost; the selfhost process itself is bounded near 2 GB; the default 85% runtime budget on the 16 GiB reference host is above that peak. Stage0 flags `--memory-limit` are not yet enforced by `RLIMIT`/admission (reported policy only); selfhost launcher flags map to the runtime contract and watchdog.

### Parallel workspace `--separate` (3-module fixture)

| configuration | median seconds | samples (s) | speedup vs jobs=1 | peak RSS |
| --- | ---: | --- | ---: | ---: |
| `--jobs 1` | 0.324 | 0.353, 0.324, 0.311 | 1.00x | 65,241,088 bytes |
| `--jobs 3` | 0.175 | 0.158, 0.183, 0.175 | 1.85x | 65,224,704 bytes |

Objects and linked executable are byte-identical across job counts (deterministic check). The fixture has three tiny modules, so clang process startup dominates; larger module graphs should benefit more. No per-child memory admission is implemented yet, so large modules should use a lower `--jobs`.

## App runtime memory/allocator

| workload | median seconds | peak RSS | notes |
| --- | ---: | ---: | --- |
| `allocator_hold_64mib` | 0.0075 | 5,177,344 bytes | native `std.mem.allocator` 64 MiB allocate + release |
| `allocator_churn_512x4mib` | 0.0075 | 5,324,800 bytes | 2 GiB allocated/released in 4 MiB blocks; 135742 alloc/release ops/s |
| `wrapper_themis_run_churn_512x4mib` | 0.0340 | - | `themis-run` wrapper; overhead 0.0264 s vs direct churn |

The 64 MiB hold run reports a low peak RSS because the allocation is charged/allocated and released immediately; it measures the call path rather than holding pages for a long interval. The wrapper overhead is dominated by spawning the wrapper process, not by runtime allocator calls.

## Scheduler, zero-copy, TLS, network and spawn floor

| workload | measured | peak RSS / notes |
| --- | --- | --- |
| scheduler: 262,144 explicit tasks, batch 64, workers 8 | 1.075 s; 243764 tasks/s | 130,285,568 bytes |
| zero-copy direct fs read: 2 GiB, 1 MiB chunks | 0.0630 s; 32500 MiB/s | 5,685,248 bytes |
| host-buffer fallback fs read: 2 GiB, 64 KiB chunks | 0.1611 s; 12712 MiB/s | 4,816,896 bytes |
| direct vs fallback | 2.56x | cached 8 MiB file; host path/copy overhead, not disk |
| TLS loopback: 512 handshakes | 1.043 s; 491 handshakes/s | 9,371,648 bytes |
| TCP loopback: 1 GiB, 64 KiB chunks | 0.120 s; 8553 MiB/s | 4,784,128 bytes |
| process spawn floor: 30 isolated spawns of min_app | 7.534 ms/spawn median; 0.598 s total | lower bound for `themis-dist` exec bridge before its 5 ms poll + HTTP dispatch |

## Interpretation and next steps

- The runtime baselines show the zero-copy direct fs path ~2.56x the host-buffer fallback on cached data, loopback TCP ~8.4 GiB/s, and TLS handshakes ~491/s; these are the before numbers for future async/TLS-reuse work.
- The scheduler baseline (~244k empty tasks/s) measures spawn/join overhead; it is not application throughput.
- The stage0 selfhost object build is the largest compiler cost (~35.6 s, ~1.65 GB RSS); profiling that path should precede any PGO/LTO compiler-build change.
- Implemented low-risk win: bounded parallel `--separate` module-object builds (measured speedup above, byte-identical outputs). Stage0 resource flags/report and the task-30 CPU-budget env compatibility are behavioral wins with deterministic checks.
- Not adopted: default LTO/PGO compiler build changes, `-mcpu=native`/SIMD target features, async I/O rewrite, dist exec-bridge changes. Reasons and opt-in plan are in [runtime-performance-plan.md](runtime-performance-plan.md).

## Replay

```sh
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline
```

`BASELINE.json` retains individual samples, host/toolchain hashes and workload parameters; `RESULTS.json` holds the deterministic checks and no timings.

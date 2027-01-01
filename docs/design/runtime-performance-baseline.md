# Runtime and compiler performance baseline (non-normative measurement)

**Status:** Measured baseline snapshot recorded in `tests/runtime-perf/BASELINE.json` (non-normative; timings/RSS excluded from `RESULTS.json`, hashes and provenance).
**Date:** 1 January 2027

This note is the readable record of the task-24 measured baseline. Method, optimization investigation and limits are in [runtime-performance-plan.md](runtime-performance-plan.md). Deterministic checks (schema, counters, artifact identity, resource-policy arithmetic) are in `tests/runtime-perf/RESULTS.json`.

## Measurement context

- Revision measured: `a6963c17f88be0657ae85eb12102ad2041f8aacb`
- Working tree dirty at measurement: `False` (0 changed paths)
- Date (UTC): `2027-01-01T21:20:28Z`
- Host: darwin arm64, 10 CPUs, Apple M4, 27.3.0
- Toolchain: rustc 1.101.0 (4fe83d837 2026-12-22); Apple clang version 21.0.0 (clang-2100.5.3.3)
- Deterministic checks: 24/24 pass

**Non-normative.** Wall times and peak RSS depend on host, page cache, scheduler load and background work. They are tracked run evidence for before/after comparison on this reference host, not thresholds and not reproducible guarantees. Deterministic checks assert counters, exit statuses, artifact-identity hashes and policy arithmetic only.

**Archive determinism scope (recorded environment only).** The archive sha256/size values below and the `deterministic` flag in `BASELINE.json` are recorded-environment evidence. Repeat builds inside the suite environment were byte-identical for the fixed `libthemis_host_runtime.a` basename, but archive bytes and hashes can vary across build environments: the same production flags rebuilt at `5da600a` produced 19,663,504 bytes / sha256 `bdfa1334...`, versus 19,663,496 bytes / `9f078a23...` recorded at `a6963c1`. No absolute cross-environment archive byte-identity is claimed; cross-environment behavioral evidence is the 69-symbol export, archive-linked counters and same-environment selfhost TIR equivalence. Measured results remain non-normative.

## Compiler (stage0 and selfhost)

| workload | seconds | peak RSS | output / notes |
| --- | ---: | ---: | --- |
| stage0 `themis-lower --json selfhost/compiler.themis` | 2.606 | 1,667,055,616 bytes (1589.83 MiB) | TIR 22,259,585 bytes; sha256 `232e51b13691d26ab54a168d68189fda536e1712395c23674ce6d781483d465d` |
| stage0 `themis-build --lib --tir` stage1 object | 32.861 | 1,865,695,232 bytes (1779.27 MiB) | object 13,033,744 bytes; sha256 `5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169` |
| selfhost stage1 self-compile (`--memory-limit 3072 --jobs 2`, opt2 archive) | 11.853 | 2,034,909,184 bytes (1940.64 MiB) | TIR 22,917,571 bytes; sha256 `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d` |
| selfhost stage1 self-compile, same object linked with opt0 archive (before) | 13.228 | 2,035,040,256 bytes (1940.77 MiB) | TIR 22,917,571 bytes; sha256 `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d` (identical to opt2) |

Same stage1 object/source linked once with the opt0 archive and once with the production opt2+cgu1 archive: selfhost compile archive speedup **1.12x**; TIR output is byte-identical, so the archive flags do not change compiler results.

Low-cap watchdog enforcement (64 MiB explicit budget on the selfhost source): themis-lower 0.068 s (exit 70, observed peak 151,126,016 bytes); themis-build 0.064 s (exit 70, observed peak 180,748,288 bytes); themis-check 0.474 s (exit 70, observed peak 92,422,144 bytes). All three exit with ordinary status 70 and `RES-E-COMPILER-MEMORY`; the reported observed RSS is the last sampled value before termination, not the threshold.

The stage1 object and selfhost output digests match the selfhost bootstrap record (`5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169` and `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d`). The stage0 backend build of the selfhost source is the dominant stage0 cost; the selfhost process itself is bounded near 2 GB; the default 85% runtime budget on the 16 GiB reference host is above that peak. Stage0 `--memory-limit` (or the default 85% effective budget) is enforced on the compiler driver process by the 50 ms in-process RSS watchdog; clang/linker children are not sampled and no `RLIMIT`/admission is implemented yet. Selfhost launcher flags map to the runtime contract and its own watchdog.

### Parallel workspace `--separate` (3-module fixture)

| configuration | median seconds | samples (s) | speedup vs jobs=1 | peak RSS |
| --- | ---: | --- | ---: | ---: |
| `--jobs 1` | 0.271 | 0.257, 0.275, 0.271 | 1.00x | 60,375,040 bytes |
| `--jobs 3` | 0.144 | 0.144, 0.144, 0.154 | 1.88x | 60,260,352 bytes |

Objects and linked executable are byte-identical across job counts (deterministic check). The fixture has three tiny modules, so clang process startup dominates; larger module graphs should benefit more. No per-child memory admission is implemented yet, so large modules should use a lower `--jobs`.

## App runtime memory/allocator

| workload | median seconds | peak RSS | notes |
| --- | ---: | ---: | --- |
| `allocator_hold_64mib` | 0.0146 | 4,947,968 bytes | native `std.mem.allocator` 64 MiB allocate + release |
| `allocator_churn_512x4mib` | 0.0076 | 5,062,656 bytes | 2 GiB allocated/released in 4 MiB blocks; 134936 alloc/release ops/s |
| `wrapper_themis_run_churn_512x4mib` | 0.0363 | - | `themis-run` wrapper; overhead 0.0287 s vs direct churn |

The 64 MiB hold run reports a low peak RSS because the allocation is charged/allocated and released immediately; it measures the call path rather than holding pages for a long interval. The wrapper overhead is dominated by spawning the wrapper process, not by runtime allocator calls.

## Scheduler, zero-copy, TLS, network and spawn floor

| workload | measured | peak RSS / notes |
| --- | --- | --- |
| scheduler: 262,144 explicit tasks, batch 64, workers 8 | 0.990 s; 264885 tasks/s | 130,252,800 bytes |
| zero-copy direct fs read: 2 GiB, 1 MiB chunks | 0.0594 s; 34468 MiB/s | 5,652,480 bytes |
| host-buffer fallback fs read: 2 GiB, 64 KiB chunks | 0.1419 s; 14437 MiB/s | 4,702,208 bytes |
| direct vs fallback | 2.39x | cached 8 MiB file; host path/copy overhead, not disk |
| TLS loopback: 512 handshakes | 0.923 s; 555 handshakes/s | 9,125,888 bytes |
| TCP loopback: 1 GiB, 64 KiB chunks | 0.119 s; 8591 MiB/s | 4,751,360 bytes |
| process spawn floor: 30 isolated spawns of min_app | 7.539 ms/spawn median; 0.581 s total | lower bound for `themis-dist` exec bridge before its 5 ms poll + HTTP dispatch |

## Host-runtime archive optimization (before/after, C ABI linked directly against `libthemis_host_runtime.a`)

| archive | bytes | build seconds | build peak RSS | repeat-build deterministic (recorded env) | symbols |
| --- | ---: | ---: | ---: | --- | ---: |
| opt-level=0 (before) | 21,457,168 | 0.37 | 222,035,968 | yes | 69 |
| opt-level=2, codegen-units=1 (production) | 19,663,496 | 2.15 | 250,839,040 | yes | 69 |

| archive-linked workload | opt0 median s | opt2+cgu1 median s | speedup | notes |
| --- | ---: | ---: | ---: | --- |
| `scheduler` | 1.3044 | 1.0381 | 1.26x | 262,144 explicit tasks, 64-task batches, 8 workers |
| `alloc` | 0.0150 | 0.0075 | 2.00x | 4,096 x 4 MiB allocate/release |
| `fs_direct` | 0.0364 | 0.0338 | 1.07x | 1 GiB direct-into fs read, 1 MiB chunks (cached) |
| `fs_fallback` | 0.1193 | 0.0764 | 1.56x | 1 GiB host-buffer fallback read, 64 KiB chunks (cached) |
| `tls` | 0.4877 | 0.4660 | 1.05x | 256 TLS loopback handshakes |
| `tcp` | 0.1135 | 0.0974 | 1.17x | 1 GiB loopback TCP, 64 KiB chunks |

In the recorded environment the production archive was repeat-build byte-identical for the fixed `libthemis_host_runtime.a` basename (two in-suite builds matched), exports all 69 ABI 0.6.0 runtime symbols and differs from the opt0 archive. Archive hashes are not cross-environment identity claims: a rebuild at `5da600a` produced different bytes/hash (see the scope note above). Archive build time rises from the opt0 baseline (see table); this is a one-time build-script cost, and the archive is embedded in `themis-build` and linked by bootstrap launchers. `lto=fat` was also measured (about 6.9 MB archive, same runtime as opt2 here, roughly 2x build time) and is kept as an investigated candidate rather than the production default.

## Interpretation and next steps

- The Rust runtime-bench baselines show the zero-copy direct fs path ~2.4x the host-buffer fallback on cached data, loopback TCP ~8.4 GiB/s and TLS ~555 handshakes/s in this capture; these are the before numbers for future async/TLS-reuse work. The archive-linked C ABI benchmark isolates the static archive effect (see above).
- The Rust runtime-bench scheduler baseline (~265k empty tasks/s in this capture) measures spawn/join overhead; it is not application throughput. The archive-linked C ABI scheduler improves 1.26x from the opt0 to opt2 archive.
- The stage0 selfhost object build is the largest compiler cost (~32.9 s, ~1.87 GB RSS); profiling that path should precede any PGO/LTO compiler-build change. The opt2 archive cuts the selfhost stage1 self-compile from 13.23 s to 11.85 s (1.12x) with identical TIR.
- Implemented low-risk wins: bounded parallel `--separate` module-object builds (measured speedup above, byte-identical outputs); production host-runtime archive built with `-C opt-level=2 -C codegen-units=1` (was opt-level=0; see archive table). Archive-linked scheduler, host-buffer fallback fs and TCP improve measurably with byte-identical selfhost TIR and repeat-build-byte-identical archive output in the recorded environment; direct-into fs and TLS handshakes are near parity because they are dominated by syscalls/secure transport. Stage0 resource flags/report and the task-30 CPU-budget env compatibility are behavioral wins with deterministic checks. Pins to refresh: native e2e/opt/wp27 executable hashes in `tests/native/RESULTS.json` (and any release evidence citing them); selfhost TIR/object hashes are unchanged.
- The Rust `runtime-bench` workloads (scheduler/zero-copy/TLS/TCP) link the host-runtime crate as a release rlib (already opt-level 3), so they are unaffected by the static-archive flags; the C ABI archive table above is the direct archive before/after.
- Not adopted: default LTO/PGO compiler build changes, `-mcpu=native`/SIMD target features, async I/O rewrite, dist exec-bridge changes. Reasons and opt-in plan are in [runtime-performance-plan.md](runtime-performance-plan.md).

## Replay

```sh
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline
```

`BASELINE.json` retains individual samples, host/toolchain hashes and workload parameters; `RESULTS.json` holds the deterministic checks and no timings.

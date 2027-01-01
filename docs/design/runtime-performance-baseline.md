# Runtime and compiler performance baseline (non-normative measurement)

**Status:** Measured baseline snapshot recorded in `tests/runtime-perf/BASELINE.json` (non-normative; timings/RSS excluded from `RESULTS.json`, hashes and provenance).
**Date:** 2 January 2027

This note is the readable record of the current measured baseline (task-56 clean capture at `801bc5a`). Method, optimization investigation and limits are in [runtime-performance-plan.md](runtime-performance-plan.md). Deterministic checks (schema, counters, artifact identity, resource-policy arithmetic) are in `tests/runtime-perf/RESULTS.json`. The earlier task-43 archive capture at `a6963c1` is retained in plan section 3.4, the task-24 snapshot is `BASELINE-before.json`, and the pre-task-56 clean v0.5.0 snapshot is `BASELINE-before-task56.json`.

## Measurement context

- Revision measured: `801bc5a2f9238955e56f7e310d9ae904c9705283`
- Working tree dirty at measurement: `False` (0 changed paths)
- Date (UTC): `2027-01-01T23:04:01Z`
- Host: darwin arm64, 10 CPUs, Apple M4, 27.3.0
- Toolchain: rustc 1.101.0 (4fe83d837 2026-12-22); Apple clang version 21.0.0 (clang-2100.5.3.3)
- Deterministic checks: 25/25 pass

**Non-normative.** Wall times and peak RSS depend on host, page cache, scheduler load and background work. They are tracked run evidence for before/after comparison on this reference host, not thresholds and not reproducible guarantees. Deterministic checks assert counters, exit statuses, artifact-identity hashes and policy arithmetic only.

**Archive determinism scope (recorded environment only).** The archive sha256/size values below and the `deterministic` flag in `BASELINE.json` are recorded-environment evidence. Repeat builds inside the suite environment were byte-identical for the fixed `libthemis_host_runtime.a` basename, but archive bytes and hashes can vary across build environments: the same production flags rebuilt at `5da600a` produced 19,663,504 bytes / sha256 `bdfa1334...`, versus 19,663,496 bytes / `9f078a23...` recorded at `a6963c1`; this clean capture recorded 19,663,488 bytes / `e5f5869c...`. No absolute cross-environment archive byte-identity is claimed; cross-environment behavioral evidence is the 69-symbol export, archive-linked counters and same-environment selfhost TIR equivalence. Measured results remain non-normative.

## Compiler (stage0 and selfhost)

| workload | seconds | peak RSS | output / notes |
| --- | ---: | ---: | --- |
| stage0 `themis-lower --json selfhost/compiler.themis` | 2.658 | 1,760,182,272 bytes (1678.64 MiB) | TIR 24,100,669 bytes; sha256 `9c2d0cf432cf77e0d14226fc96b5ed8e3265d318477a70d52ac128fdcb1ed0fd` |
| stage0 `themis-build --lib --tir` stage1 object | 19.759 | 1,836,122,112 bytes (1751.06 MiB) | object 14,105,368 bytes; sha256 `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |
| selfhost stage1 self-compile (`--memory-limit 3072 --jobs 2`, opt2 archive) | 14.883 | 2,262,794,240 bytes (2158.02 MiB) | TIR 24,810,615 bytes; sha256 `af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de` |
| selfhost stage1 self-compile, same object linked with opt0 archive (before) | 16.608 | 1,702,625,280 bytes (1623.75 MiB) | TIR 24,810,615 bytes; sha256 `af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de` (identical to opt2) |

Same stage1 object/source linked once with the opt0 archive and once with the production opt2+cgu1 archive: selfhost compile archive speedup **1.12x**; TIR output is byte-identical, so the archive flags do not change compiler results.

### Stage0 build optimization (task-56, before/after)

The stage0 `themis-build --lib --tir` stage1 object build was profiled on the clean v0.5.0 selfhost TIR before any change (instrumented release build; temporary phase probes removed before commit). Phase breakdown in seconds (a separate instrumented run totalled 35.84 s; the clean suite baseline was 36.485 s):

| phase | seconds |
| --- | ---: |
| read TIR file + strict JSON parse | 0.008 + 0.149 |
| clang version probe | 0.010 |
| span table: validation + build + parse | 1.255 + 0.028 (validation was inside the span-table entry point) |
| TIR hash record | 0.230 |
| first validated lowering (validation + span + emit) | 3.855 |
| second validated lowering (validation + span + emit) | 3.723 |
| write IR/provenance/span sidecars | 0.010 |
| clang IR -> assembly (`-S`) | 4.288 |
| source map build + debug-line prepare | 0.062 + 0.195 |
| clang probe assembly -> probe object | 11.266 |
| probe parse | 0.002 |
| clang final assembly -> object | 11.014 |

The profile identified three redundancies: the TIR document was fully validated three times (inside `span_table_for` and both `lower_document_with` calls); it was lowered twice only to embed the real provenance record even though `module_meta` embeds only `provenance_len`; and the probe and final clang assembly passes operated on byte-identical 131,771,711-byte assembly listings with zero `.loc` events, so the probe object was unused and `finalize_assembly` would return the prepared listing unchanged. The two assembly files, and the object from compiling the original `-S` output directly, were byte-identical.

Implemented in `compiler/crates/llvm/src/build.rs`, `emit.rs` and `build_tests.rs`:

- validate the TIR once in `build_mode`, then reuse span-table construction and the validated lowering;
- lower once with a same-length placeholder provenance record, patch the provenance global in the emitted IR (through a shared `provenance_global_line` helper) and update the transform record output hash; a unit test asserts the patched IR and module metadata equal a direct real-provenance lowering;
- when `prepare_assembly` reports no events and leaves the assembly text unchanged, compile the original assembly once with the final clang arguments instead of probe-then-final; the debug-line two-pass path is retained whenever debug-line events exist.

| capture (clean tree) | stage0 build seconds | peak RSS bytes | object bytes | object sha256 |
| --- | ---: | ---: | ---: | --- |
| v0.5.0 before (`2cda6c5eaa075d5f68403dab72af84a4412080f3`) | 36.485 | 1,965,178,880 | 14,105,368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |
| optimized (`801bc5a2f9238955e56f7e310d9ae904c9705283`) | 19.759 | 1,836,122,112 | 14,105,368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |

Measured speedup **1.85x** (16.73 s saved); peak RSS fell 129,056,768 bytes. Output identity is not just the object: the IR (`18cb45951147f9442e0dfcc2708cd7d0a337bbb9482f741801b44a9efab5abfd`), provenance (`3279ba3b651bc2de588f573f1cabbaeaa5a8390dcf5453a9a484c20dd065e0fd`), span table (`27ee19965e1a4a87a95c598a78a640bee9a79bd17551a25f390f9711cdc84ca5`) and source map (`d5aec33f8635d402053d0070245bccb5d2c92ae20740536b1b64c9a5f047b586`) are byte-identical to the pre-optimization capture. The deterministic check `perf_stage0_build_output_identity` asserts these v0.5.0 digests; refresh them together with `BASELINE-before-task56.json` only when the selfhost source or pinned toolchain changes.

**Residuals.** The optimized ~19.8 s build is still dominated by clang: the `-S` pass (4.3 s) plus the single `-c` assembly pass (11.0 s) are about 77% of the remaining time. One TIR validation plus one lowering accounts for about 3.8 s; JSON/span/source-map/debug-prepare/file I/O accounts for the rest. The build still must emit the assembly sidecar and assemble it, so both clang invocations remain necessary; eliminating them would require a different artifact pipeline. A larger `--separate` module graph and per-child memory admission remain unimplemented, and LTO/PGO for the stage0 compiler binary remains an opt-in candidate (plan section 4.2).

Low-cap watchdog enforcement (64 MiB explicit budget on the selfhost source): themis-lower 0.068 s (exit 70, observed peak 151,126,016 bytes); themis-build 0.064 s (exit 70, observed peak 180,748,288 bytes); themis-check 0.474 s (exit 70, observed peak 92,422,144 bytes). All three exit with ordinary status 70 and `RES-E-COMPILER-MEMORY`; the reported observed RSS is the last sampled value before termination, not the threshold.

The stage0 backend build of the selfhost source is the dominant stage0 cost; the selfhost process itself is bounded near 2 GB; the default 85% runtime budget on the 16 GiB reference host is above that peak. Stage0 `--memory-limit` (or the default 85% effective budget) is enforced on the compiler driver process by the 50 ms in-process RSS watchdog; clang/linker children are not sampled and no `RLIMIT`/admission is implemented yet. Selfhost launcher flags map to the runtime contract and its own watchdog.

### Parallel workspace `--separate` (3-module fixture)

| configuration | median seconds | samples (s) | speedup vs jobs=1 | peak RSS |
| --- | ---: | --- | ---: | ---: |
| `--jobs 1` | 0.196 | 0.188, 0.196, 0.198 | 1.00x | 60,407,808 bytes |
| `--jobs 3` | 0.130 | 0.128, 0.136, 0.130 | 1.50x | 60,653,568 bytes |

Objects and linked executable are byte-identical across job counts (deterministic check). The fixture has three tiny modules, so clang process startup dominates; larger module graphs should benefit more. No per-child memory admission is implemented yet, so large modules should use a lower `--jobs`.

## App runtime memory/allocator

| workload | median seconds | peak RSS | notes |
| --- | ---: | ---: | --- |
| `allocator_hold_64mib` | 0.0075 | 4,898,816 bytes | native `std.mem.allocator` 64 MiB allocate + release |
| `allocator_churn_512x4mib` | 0.0075 | 5,029,888 bytes | 2 GiB allocated/released in 4 MiB blocks; 136080 alloc/release ops/s |
| `wrapper_themis_run_churn_512x4mib` | 0.0362 | - | `themis-run` wrapper; overhead 0.0287 s vs direct churn |

The 64 MiB hold run reports a low peak RSS because the allocation is charged/allocated and released immediately; it measures the call path rather than holding pages for a long interval. The wrapper overhead is dominated by spawning the wrapper process, not by runtime allocator calls.

## Scheduler, zero-copy, TLS, network and spawn floor

| workload | measured | peak RSS / notes |
| --- | --- | --- |
| scheduler: 262,144 explicit tasks, batch 64, workers 8 | 1.166 s; 224732 tasks/s | 130,269,184 bytes |
| zero-copy direct fs read: 2 GiB, 1 MiB chunks | 0.0589 s; 34778 MiB/s | 5,668,864 bytes |
| host-buffer fallback fs read: 2 GiB, 64 KiB chunks | 0.1433 s; 14289 MiB/s | 4,718,592 bytes |
| direct vs fallback | 2.43x | cached 8 MiB file; host path/copy overhead, not disk |
| TLS loopback: 512 handshakes | 0.953 s; 537 handshakes/s | 9,125,888 bytes |
| TCP loopback: 1 GiB, 64 KiB chunks | 0.0978 s; 10468 MiB/s | 4,767,744 bytes |
| process spawn floor: 30 isolated spawns of min_app | 7.532 ms/spawn median; 0.487 s total | lower bound for `themis-dist` exec bridge before poll + HTTP dispatch |

## Host-runtime archive optimization (before/after, C ABI linked directly against `libthemis_host_runtime.a`)

| archive | bytes | build seconds | build peak RSS | repeat-build deterministic (recorded env) | symbols |
| --- | ---: | ---: | ---: | --- | ---: |
| opt-level=0 (before) | 21,457,144 | 0.348 | 219,938,816 | yes | 69 |
| opt-level=2, codegen-units=1 (production) | 19,663,488 | 2.838 | 250,429,440 | yes | 69 |

| archive-linked workload | opt0 median s | opt2+cgu1 median s | speedup | notes |
| --- | ---: | ---: | ---: | --- |
| `scheduler` | 1.3718 | 1.0147 | 1.35x | 262,144 explicit tasks, 64-task batches, 8 workers |
| `alloc` | 0.0150 | 0.0075 | 2.00x | 4,096 x 4 MiB allocate/release |
| `fs_direct` | 0.0342 | 0.0311 | 1.10x | 1 GiB direct-into fs read, 1 MiB chunks (cached) |
| `fs_fallback` | 0.1171 | 0.0729 | 1.61x | 1 GiB host-buffer fallback read, 64 KiB chunks (cached) |
| `tls` | 0.4983 | 0.4612 | 1.08x | 256 TLS loopback handshakes |
| `tcp` | 0.1142 | 0.1008 | 1.13x | 1 GiB loopback TCP, 64 KiB chunks |

In the recorded environment the production archive was repeat-build byte-identical for the fixed `libthemis_host_runtime.a` basename (two in-suite builds matched), exports all 69 ABI 0.6.0 runtime symbols and differs from the opt0 archive. Archive hashes are not cross-environment identity claims: a rebuild at `5da600a` produced different bytes/hash, and this capture also differs from `a6963c1` (see the scope note above). Archive build time rises from the opt0 baseline (see table); this is a one-time build-script cost, and the archive is embedded in `themis-build` and linked by bootstrap launchers. `lto=fat` was also measured in task-43 (about 6.9 MB archive, same runtime as opt2 in its benchmark, roughly 2x build time) and is kept as an investigated candidate rather than the production default. The task-43 before/after numbers recorded at `a6963c1` remain in plan section 3.4; absolute timings and archive hashes vary by run/environment and are non-normative.

## Interpretation and next steps

- Task-56 removed duplicate TIR validation, duplicate lowering and the redundant clang probe assembly pass: the clean stage0 build fell from 36.49 s to 19.76 s (1.85x) with byte-identical object, IR, provenance, span-table and source-map digests. The measured profile and residual split are above; clang `-S` plus one `-c` pass now dominate (~77%).
- The Rust runtime-bench baselines show the zero-copy direct fs path ~2.43x the host-buffer fallback on cached data, loopback TCP ~10.2 GiB/s and TLS ~537 handshakes/s in this capture; these are the before numbers for future async/TLS-reuse work. The archive-linked C ABI benchmark isolates the static archive effect (see above).
- The Rust runtime-bench scheduler baseline (~225k empty tasks/s in this capture) measures spawn/join overhead; it is not application throughput. The archive-linked C ABI scheduler improves 1.35x from the opt0 to opt2 archive in this capture.
- The opt2 archive cuts the selfhost stage1 self-compile from 16.61 s to 14.88 s (1.12x) with identical TIR; the absolute selfhost compile time is higher than the task-43 capture because the selfhost compiler source grew with R6.6 features.
- Implemented low-risk wins: single-pass stage0 build with redundant clang pass elimination (task-56); bounded parallel `--separate` module-object builds (measured speedup above, byte-identical outputs); production host-runtime archive built with `-C opt-level=2 -C codegen-units=1` (was opt-level=0; see archive table). Archive-linked scheduler, host-buffer fallback fs and TCP improve measurably with byte-identical selfhost TIR and repeat-build-byte-identical archive output in the recorded environment; direct-into fs and TLS handshakes are near parity because they are dominated by syscalls/secure transport. Stage0 resource flags/report and the task-30 CPU-budget env compatibility are behavioral wins with deterministic checks.
- Pins to refresh: `tests/native/RESULTS.json` `stable_hashes` executable entries (e2e/opt/wp27) were already stale from the task-43 archive optimization and remain owned by their maintainers; task-56 does not change selfhost TIR/object digests or TCB behavior, but the `compiler/crates/llvm/src` source digest rule C9c changes and the TCB manifests are refreshed with this change. Release evidence citing the previous C9c digest or the 0.5.0 runtime-perf check count (24) needs the owner refresh noted in the task report.
- The Rust `runtime-bench` workloads (scheduler/zero-copy/TLS/TCP) link the host-runtime crate as a release rlib (already opt-level 3), so they are unaffected by the static-archive flags; the C ABI archive table above is the direct archive before/after.
- Not adopted: default LTO/PGO compiler build changes, `-mcpu=native`/SIMD target features, async I/O rewrite, dist exec-bridge changes. A task-56 thin-LTO trial (non-normative, separate target dir) gave median 19.78 s versus 19.72 s for the default release profile on the same selfhost TIR, identical object/IR digests, and no RSS gain; it is not adopted. Reasons and opt-in plan are in [runtime-performance-plan.md](runtime-performance-plan.md).

## Replay

```sh
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline
```

`BASELINE.json` retains individual samples, host/toolchain hashes and workload parameters; `RESULTS.json` holds the deterministic checks and no timings.

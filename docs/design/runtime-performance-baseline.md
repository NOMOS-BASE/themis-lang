# Runtime and compiler performance baseline (non-normative measurement)

**Status:** Measured baseline snapshot recorded in `tests/runtime-perf/BASELINE.json` (non-normative; timings/RSS excluded from `RESULTS.json`, hashes and provenance).
**Date:** 2 January 2027

This note is the readable record of the current clean measured baseline at `f83bf78` (task-66 admission baseline, after task-67's host-runtime network changes). Method, optimization investigation and limits are in [runtime-performance-plan.md](runtime-performance-plan.md). Deterministic checks (schema, counters, artifact identity, resource-policy arithmetic) are in `tests/runtime-perf/RESULTS.json` (28/28 pass). The task-56 before/after comparison on the v0.5.0 selfhost source is preserved in `BASELINE-before-task56.json` (`2cda6c5`) and `BASELINE-task56-after.json` (`801bc5a`); the task-24 snapshot is `BASELINE-before.json`, and the task-43 archive capture at `a6963c1` is retained in plan section 3.4.

## Measurement context

- Revision measured: `f83bf78039d718bcec26fc58d5a634160294fc36`
- Working tree dirty at measurement: `False` (0 changed paths)
- Date (UTC): `2027-01-02T00:40:45Z`
- Host: darwin arm64, 10 CPUs, Apple M4, 27.3.0
- Toolchain: rustc 1.101.0 (4fe83d837 2026-12-22); Apple clang version 21.0.0 (clang-2100.5.3.3)
- Deterministic checks: 28/28 pass

**Non-normative.** Wall times and peak RSS depend on host, page cache, scheduler load and background work. They are tracked run evidence for before/after comparison on this reference host, not thresholds and not reproducible guarantees. Deterministic checks assert counters, exit statuses, artifact-identity hashes and policy arithmetic only.

**Archive determinism scope (recorded environment only).** The archive sha256/size values below and the `deterministic` flag in `BASELINE.json` are recorded-environment evidence. Repeat builds inside the suite environment were byte-identical for the fixed `libthemis_host_runtime.a` basename, but archive bytes and hashes can vary across build environments and with source changes: the same production flags rebuilt at `5da600a` produced 19,663,504 bytes / sha256 `bdfa1334...`, versus 19,663,496 bytes / `9f078a23...` recorded at `a6963c1`; other clean captures recorded 19,663,488 bytes / `e5f5869c...` (task-56), 19,663,480 bytes / `07754f7b...` (task-56 refresh), and 19,663,784 bytes / `b20b6662...` in this capture after task-67 changed `host-runtime/src/macos.rs`. No absolute cross-environment archive byte-identity is claimed; cross-environment behavioral evidence is the 69-symbol export, archive-linked counters and same-environment selfhost TIR equivalence. Measured results remain non-normative.

## Compiler (stage0 and selfhost)

| workload | seconds | peak RSS | output / notes |
| --- | ---: | ---: | --- |
| stage0 `themis-lower --json selfhost/compiler.themis` | 2.928 | 1,818,247,168 bytes (1734.02 MiB) | TIR 24,752,691 bytes; sha256 `d1b3398e79aa684a8ff21717044c9cb5fb702babb5df74f0871b801ba685130b` |
| stage0 `themis-build --lib --tir` stage1 object | 22.307 | 1,899,266,048 bytes (1811.28 MiB) | object 14,476,520 bytes; sha256 `b40a2cea7920c6f67eb7ceaae83a7299b2037cbe23445f36854ddec2f57af2c6` |
| selfhost stage1 self-compile (`--memory-limit 3072 --jobs 2`, opt2 archive) | 16.174 | 1,476,706,304 bytes (1408.30 MiB) | TIR 25,480,539 bytes; sha256 `4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f` |
| selfhost stage1 self-compile, same object linked with opt0 archive (before) | 18.001 | 1,642,643,456 bytes (1566.55 MiB) | TIR 25,480,539 bytes; sha256 `4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f` (identical to opt2) |

Same stage1 object/source linked once with the opt0 archive and once with the production opt2+cgu1 archive: selfhost compile archive speedup **1.11x** in this capture; TIR output is byte-identical, so the archive flags do not change compiler results. The current selfhost source includes the task-52 R6.6 multi-module/generic additions, so its absolute compile time and TIR size are higher than the v0.5.0 capture in the task-56 comparison below.

### Stage0 build optimization (task-56, before/after on the v0.5.0 source)

The stage0 `themis-build --lib --tir` stage1 object build was profiled on the clean v0.5.0 selfhost TIR before any change (instrumented release build; temporary phase probes removed before commit). Phase breakdown in seconds (a separate instrumented run totalled 35.84 s; the clean suite baseline was 36.485 s):

| phase | seconds |
| --- | ---: |
| read TIR file + strict JSON parse | 0.008 + 0.149 |
| clang version probe | 0.010 |
| span table build (including validation) + parse | 1.255 + 0.028 |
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

| capture (clean tree, v0.5.0 source) | stage0 build seconds | peak RSS bytes | object bytes | object sha256 |
| --- | ---: | ---: | ---: | --- |
| v0.5.0 before (`2cda6c5eaa075d5f68403dab72af84a4412080f3`) | 36.485 | 1,965,178,880 | 14,105,368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |
| optimized task-56 after (`801bc5a2f9238955e56f7e310d9ae904c9705283`) | 19.759 | 1,836,122,112 | 14,105,368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |

Measured speedup **1.85x** (16.73 s saved); peak RSS fell 129,056,768 bytes. Output identity is not just the object: the IR (`18cb45951147f9442e0dfcc2708cd7d0a337bbb9482f741801b44a9efab5abfd`), provenance (`3279ba3b651bc2de588f573f1cabbaeaa5a8390dcf5453a9a484c20dd065e0fd`), span table (`27ee19965e1a4a87a95c598a78a640bee9a79bd17551a25f390f9711cdc84ca5`) and source map (`d5aec33f8635d402053d0070245bccb5d2c92ae20740536b1b64c9a5f047b586`) are byte-identical between those two clean v0.5.0 captures.

After task-52 grew `selfhost/compiler.themis`, the current clean capture at `f83bf78` recorded 22.307 s / 1,899,266,048 bytes peak RSS / stage1 object 14,476,520 bytes (sha256 `b40a2cea7920c6f67eb7ceaae83a7299b2037cbe23445f36854ddec2f57af2c6`). That is not a like-for-like comparison with 19.759 s: the TIR grew from 24,100,669 to 24,752,691 bytes and the object from 14,105,368 to 14,476,520 bytes; the capture also ran under concurrent host load. The deterministic check `perf_stage0_build_output_identity` pins the expected stage1 object/IR/provenance/span-table/source-map digests for the current selfhost source (current values: object `b40a2cea...`, IR `c99b0a47...`, provenance `842ab274...`, span table `75a51ce4...`, source map `0727dbed...`); refresh those constants together with `BASELINE.json`/`RESULTS.json` whenever the selfhost source or pinned toolchain changes. The v0.5.0 before/after snapshots remain `BASELINE-before-task56.json` and `BASELINE-task56-after.json`.

### Remaining stage0 build profile (task-66, after task-56)

A task-66 profile on the current `f83bf78` tree decomposed the stage0 `--lib --tir` build without editing `build.rs`/`emit.rs` (those files were outside task-66 scope):

| component | measured | share of 21.36 s profile run |
| --- | ---: | ---: |
| clang IR -> assembly (`-S`, pinned flags) | 3.904 s | 18% |
| clang assembly -> object (`-c`) | 11.226 s | 53% |
| `themis-llc` parse + single validation + lowering + IR write (31.39 MB `.ll`) | 4.319 s | 20% |
| remaining build work (TIR read, hash, span/source-map/provenance/build records, sidecars, process startup) | ~1.91 s | 9% |
| **total (`themis-build --lib --tir`)** | **21.36 s** (clean suite capture at `f83bf78`: 22.31 s) | 100% |

The two clang passes remain required by the build recipe: the IR-to-assembly step also produces the `.s` assembly sidecar, and the final object is assembled from it; the debug-line two-pass path is skipped only when there are no events, as in task-56. `themis-llc` already exercises the single validation/lowering path; the ~1.9 s remainder is the build driver's JSON/span/metadata/provenance/source-map work and file I/O. No safe further reduction is available inside task-66's allowed files (`themis_build.rs` and the new admission module); emitter allocation work in `emit.rs`/`build.rs` was explicitly out of scope and may be revisited by its owner. The task-56 thin-LTO trial (25,411,216 B binary versus 26,396,848 B, median 19.78 s versus 19.72 s, no RSS gain, identical output) remains the LTO/PGO evidence: LTO can only affect the Rust host portion (about 4.3 s + 1.9 s) and showed no measurable win, while PGO remains deferred under the reproducibility/TCB policy in plan section 4.2.

**Residuals.** On the current profile clang is about 71% of the stage0 build; the JSON/span/provenance/source-map remainder is about 9%. A larger `--separate` module graph and per-child admission are now implemented for object builds (next section), but clang/linker child RSS is still unsampled, link reservation is not implemented, and measured feedback/cancellation remain R2/R3. LTO/PGO for the stage0 compiler binary is not adopted.

Low-cap watchdog enforcement (64 MiB explicit budget on the selfhost source, current capture): themis-lower 0.060 s (exit 70, observed peak 144,982,016 bytes); themis-build 0.057 s (exit 70, observed peak 144,637,952 bytes); themis-check 0.143 s (exit 70, observed peak 143,540,224 bytes). All three exit with ordinary status 70 and `RES-E-COMPILER-MEMORY`; the reported observed RSS is the last sampled value before termination, not the threshold. The baseline JSON records the individual low-cap samples.

The stage0 backend build of the selfhost source is the dominant stage0 cost; the selfhost process itself is bounded near 2.3 GB in earlier captures; the default 85% runtime budget on the 16 GiB reference host is above that peak. Stage0 `--memory-limit` (or the default 85% effective budget) is enforced on the compiler driver process by the 50 ms in-process RSS watchdog; clang/linker children are not sampled and no `RLIMIT`/admission is implemented for single-file units yet. Selfhost launcher flags map to the runtime contract and its own watchdog.

### Parallel workspace `--separate` (3-module fixture)

| configuration | median seconds | samples (s) | speedup vs jobs=1 | peak RSS |
| --- | ---: | --- | ---: | ---: |
| `--jobs 1` | 0.211 | 0.206, 0.211, 0.228 | 1.00x | 60,653,568 bytes |
| `--jobs 3` | 0.140 | 0.145, 0.134, 0.140 | 1.51x | 60,391,424 bytes |

Objects and linked executable are byte-identical across job counts (deterministic check). The fixture has three tiny modules, so clang process startup dominates; larger module graphs benefit more (next section).

### Parallel `--separate` memory admission (task-66)

Implemented in `compiler/crates/llvm/src/parallel_admission.rs` and wired into `themis-build`'s separate-build loop. Each module reservation is `32 MiB + 80 * TIR JSON bytes + 32 * source-span bytes` (`res-estimates-v1`; saturating arithmetic; TIR ratio calibrated from the measured stage0 ~76 B/TIR byte and rounded up). Admission capacity is `effective.memory_limit_bytes - effective.driver_reserve_bytes` from the compiler resource policy (`--memory-limit` or default 85 percent; no ambient environment override in the compiler policy). A module above capacity is refused before any object directory or clang child exists: `RES-E-UNIT-TOO-LARGE`, exit 1, deterministic diagnostic, and `--resource-report` `result.primary_code=RES-E-UNIT-TOO-LARGE`. Otherwise units are admitted in canonical module order under a mutex/condvar window (first pending unit that fits; at most requested workers in flight; reservation released on completion), and a deterministic `RES-W-MEMORY-PRESSURE` warning is emitted when the requested worker set cannot fit together.

| workload | measured | notes |
| --- | --- | --- |
| 3-module fixture, `--jobs 3`, `--memory-limit 64MiB` | 0.195 s; peak RSS 60,309,504 bytes | capacity 58,720,256 bytes; one module admitted at a time; deterministic `RES-W-MEMORY-PRESSURE` warning; executable and objects byte-identical to 256MiB |
| 10-module chain, `--jobs 1` vs `--jobs 8`, `--memory-limit 256MiB` | 0.480 s vs 0.201 s (**2.38x**); peak RSS 60,588,032 bytes | capacity 241,591,911 bytes; warning emitted; admission caps concurrency below jobs=8; 10 objects and executable byte-identical to jobs=1 |
| 2000-function module, `--jobs 3`, `--memory-limit 256MiB` | exit 1 in 0.793 s | `RES-E-UNIT-TOO-LARGE`; no output/object paths created; resource report primary code recorded; repeated run produces the same diagnostic |

These runs are non-normative; the tiny-budget run is intentionally serialized and is not a speedup claim. The large-module refusal happens before any clang child; the driver's own lowering of the large workspace still executes inside the 256 MiB driver budget (the driver watchdog did not fire first).

## App runtime memory/allocator

| workload | median seconds | peak RSS | notes |
| --- | ---: | ---: | --- |
| `allocator_hold_64mib` | 0.0152 | 4,915,200 bytes | native `std.mem.allocator` 64 MiB allocate + release |
| `allocator_churn_512x4mib` | 0.0151 | 5,029,888 bytes | 2 GiB allocated/released in 4 MiB blocks; 67801 alloc/release ops/s |
| `wrapper_themis_run_churn_512x4mib` | 0.0301 | - | `themis-run` wrapper; overhead 0.0150 s vs direct churn |

The 64 MiB hold run reports a low peak RSS because the allocation is charged/allocated and released immediately; it measures the call path rather than holding pages for a long interval. The wrapper overhead is dominated by spawning the wrapper process, not by runtime allocator calls.

## Scheduler, zero-copy, TLS, network and spawn floor

| workload | measured | peak RSS / notes |
| --- | --- | --- |
| scheduler: 262,144 explicit tasks, batch 64, workers 8 | 1.136 s; 230744 tasks/s | 130,269,184 bytes |
| zero-copy direct fs read: 2 GiB, 1 MiB chunks | 0.0620 s; 33019 MiB/s | 5,668,864 bytes |
| host-buffer fallback fs read: 2 GiB, 64 KiB chunks | 0.1611 s; 12715 MiB/s | 4,718,592 bytes |
| direct vs fallback | 2.60x | cached 8 MiB file; host path/copy overhead, not disk |
| TLS loopback: 512 handshakes | 0.980 s; 522 handshakes/s | 9,256,960 bytes |
| TCP loopback: 1 GiB, 64 KiB chunks | 0.0914 s; 11201 MiB/s | 4,767,744 bytes |
| process spawn floor: 30 isolated spawns of min_app | 7.420 ms/spawn median; 0.478 s total | lower bound for `themis-dist` exec bridge before poll + HTTP dispatch |

## Host-runtime archive optimization (before/after, C ABI linked directly against `libthemis_host_runtime.a`)

| archive | bytes | build seconds | build peak RSS | repeat-build deterministic (recorded env) | symbols |
| --- | ---: | ---: | ---: | --- | ---: |
| opt-level=0 (before) | 21,458,048 | 0.419 | 209,305,600 | yes | 69 |
| opt-level=2, codegen-units=1 (production) | 19,663,784 | 2.893 | 249,774,080 | yes | 69 |

| archive-linked workload | opt0 median s | opt2+cgu1 median s | speedup | notes |
| --- | ---: | ---: | ---: | --- |
| `scheduler` | 1.5910 | 1.3547 | 1.17x | 262,144 explicit tasks, 64-task batches, 8 workers |
| `alloc` | 0.0142 | 0.0071 | 1.99x | 4,096 x 4 MiB allocate/release |
| `fs_direct` | 0.0376 | 0.0403 | 0.93x | 1 GiB direct-into fs read, 1 MiB chunks (cached); load-noise near parity |
| `fs_fallback` | 0.1266 | 0.0835 | 1.52x | 1 GiB host-buffer fallback read, 64 KiB chunks (cached) |
| `tls` | 0.5016 | 0.5253 | 0.95x | 256 TLS loopback handshakes; load-noise near parity |
| `tcp` | 0.1201 | 0.1506 | 0.80x | 1 GiB loopback TCP, 64 KiB chunks; load-affected capture |

In the recorded environment the production archive was repeat-build byte-identical for the fixed `libthemis_host_runtime.a` basename (two in-suite builds matched), exports all 69 ABI 0.6.0 runtime symbols and differs from the opt0 archive. Archive hashes are not cross-environment identity claims: rebuilds at `5da600a` and `a6963c1`, the task-56 captures and this capture all produced different bytes/hashes (see the scope note above); task-67 also changed `host-runtime/src/macos.rs` before this capture. Archive build time rises from the opt0 baseline (see table); this is a one-time build-script cost, and the archive is embedded in `themis-build` and linked by bootstrap launchers. `lto=fat` was also measured in task-43 (about 6.9 MB archive, same runtime as opt2 in its benchmark, roughly 2x build time) and is kept as an investigated candidate rather than the production default. The task-43 before/after numbers recorded at `a6963c1` remain in plan section 3.4; absolute timings and archive hashes vary by run/environment and are non-normative. This capture ran under concurrent host load, so archive-linked ratios are noisy (earlier captures showed scheduler 1.23-1.35x, fallback 1.40-1.61x and TCP 1.02-1.17x); opt0/opt2 comparisons in one run are like-for-like but not stable thresholds.

## Interpretation and next steps

- Task-56 removed duplicate TIR validation, duplicate lowering and the redundant clang probe assembly pass: on the same v0.5.0 selfhost source the clean stage0 build fell from 36.49 s to 19.76 s (1.85x) with byte-identical object, IR, provenance, span-table and source-map digests. Task-66's remaining profile shows the current build is still clang-dominated: `-S` 3.9 s + one `-c` 11.2 s are ~71%, host validation/lowering `themis-llc` 4.3 s is ~20%, and the driver remainder is ~9%; no further safe reduction was available in task-66's allowed scope.
- Task-66 added admission for `--separate` object builds: a 10-module chain at `--jobs 8` and 256 MiB ran 2.38x faster than `--jobs 1` (`jobs=8` capped by the 241.6 MB capacity) with byte-identical objects/executable; the 3-module tiny fixture serialized at 64 MiB with a deterministic warning and identical outputs; a 2000-function module refused at 256 MiB before clang with `RES-E-UNIT-TOO-LARGE`, no output/object paths and a deterministic resource-report primary code. Clang/linker child sampling, link reservation, measured feedback and `RLIMIT` remain R2/R3 residuals.
- The Rust runtime-bench baselines show the zero-copy direct fs path ~2.60x the host-buffer fallback on cached data, loopback TCP ~11.2 GiB/s and TLS ~522 handshakes/s in this capture; task-67's separate network evidence is in `network-io-performance.md` and `tests/stdlib/network-perf/RESULTS.md`. The archive-linked C ABI benchmark isolates the static archive effect (see above and the load-noise note).
- The Rust runtime-bench scheduler baseline (~231k empty tasks/s in this capture) measures spawn/join overhead; it is not application throughput. The archive-linked C ABI scheduler improves 1.17x from the opt0 to opt2 archive in this capture (1.23-1.35x in earlier captures).
- The opt2 archive cuts the selfhost stage1 self-compile from 18.00 s to 16.17 s (1.11x) with identical TIR; absolute times vary with the selfhost source, host load and archive build environment.
- Implemented low-risk wins: single-pass stage0 build with redundant clang pass elimination (task-56); conservative `--separate` memory admission (task-66); bounded parallel `--separate` module-object builds (measured speedup above, byte-identical outputs); production host-runtime archive built with `-C opt-level=2 -C codegen-units=1` (was opt-level=0; see archive table). Archive-linked scheduler, host-buffer fallback fs and TCP improve measurably in the earlier clean captures with byte-identical selfhost TIR and repeat-build-byte-identical archive output in the recorded environment; direct-into fs and TLS handshakes are near parity because they are dominated by syscalls/secure transport. Stage0 resource flags/report and the task-30 CPU-budget env compatibility are behavioral wins with deterministic checks.
- Pins to refresh: `tests/native/RESULTS.json` `stable_hashes` executable entries (e2e/opt/wp27) were already stale from the task-43 archive optimization, and task-67's `host-runtime/src/macos.rs` change alters archive/linked-exe bytes again; refresh them by their owners. Task-56 did not change selfhost TIR/object digests relative to the pre-optimization build, and task-66 does not change emitted artifact bytes or ABI; `perf_stage0_build_output_identity` expected digests are refreshed for the current selfhost source with each baseline capture. Task-66 changes the `compiler/crates/llvm/src` C9c source digest (`3a0b7118...` -> `43d86024adc1f8bcbcfe169ea01e83de92507d746a806727ccf989b7ce6fcc38`, including the parent external-enum change in `948885d`) and the four TCB manifests carrying LLVM entries are refreshed; release/assurance docs citing older C9c digests or 24/25-check runtime-perf counts need owner refresh.
- The Rust `runtime-bench` workloads (scheduler/zero-copy/TLS/TCP) link the host-runtime crate as a release rlib (already opt-level 3), so they are unaffected by the static-archive flags; the C ABI archive table above is the direct archive before/after.
- Not adopted: default LTO/PGO compiler build changes, `-mcpu=native`/SIMD target features, async I/O rewrite, dist exec-bridge changes. A task-56 thin-LTO trial (non-normative, separate target dir) gave median 19.78 s versus 19.72 s for the default release profile on the same v0.5.0 selfhost TIR, identical object/IR digests, and no RSS gain; it is not adopted. Reasons and opt-in plan are in [runtime-performance-plan.md](runtime-performance-plan.md).

## Replay

```sh
python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline
```

`BASELINE.json` retains individual samples, host/toolchain hashes and workload parameters; `RESULTS.json` holds the deterministic checks and no timings.

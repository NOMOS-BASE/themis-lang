# tests/runtime-perf -- non-normative measured baseline

**Non-normative measurement.** Timings and peak RSS below are environment-dependent run evidence, not reproducibility guarantees, and are excluded from `RESULTS.json`, artifact hashes and build provenance. `RESULTS.json` holds the deterministic checks (counters, artifact identity, policy arithmetic).

**Archive determinism scope (recorded environment only).** The archive sha256/size values in `BASELINE.json` and any archive results are recorded-environment evidence. Repeat builds inside the recorded environment were byte-identical for the fixed `libthemis_host_runtime.a` basename, but archive bytes and hashes can vary across build environments (for example, 19,663,504 bytes / sha256 `bdfa1334...` at `5da600a` versus 19,663,496 bytes / `9f078a23...` recorded at `a6963c1`). No absolute cross-environment archive byte-identity is claimed; cross-environment behavioral evidence is the 69-symbol export, archive-linked counters and same-environment selfhost TIR equivalence. Measured results remain non-normative.

- revision: `f83bf78039d718bcec26fc58d5a634160294fc36`
- working tree dirty at measurement: `False` (0 changed paths)
- date (UTC): 2027-01-02T00:40:45Z
- host: darwin arm64, 10 CPU, Apple M4
- rustc: rustc 1.101.0 (4fe83d837 2026-12-22)
- clang: Apple clang version 21.0.0 (clang-2100.5.3.3)

## Compiler (stage0 and selfhost)

| workload | seconds | peak RSS bytes | notes |
| --- | ---: | ---: | --- |
| `stage0_lower_selfhost` | 2.9281 | 1818247168 | TIR 24752691 bytes |
| `stage0_build_stage1_object` | 22.3066 | 1899266048 | object 14476520 bytes; sha256 `b40a2cea7920c6f6`; matching recorded expected digests (perf_stage0_build_output_identity) |
| `selfhost_stage1_compile` | 16.1735 | 1476706304 | flags `--memory-limit 3072 --jobs 2`; output 25480539 bytes |

### Stage0 `themis-build --lib --tir` optimization (task-56, non-normative)

| capture | seconds | peak RSS bytes | object bytes | object sha256 |
| --- | ---: | ---: | ---: | --- |
| v0.5.0 before (`2cda6c5eaa07`, clean) | 36.4847 | 1965178880 | 14105368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |
| task-56 optimized (`801bc5a2f923`, clean, same v0.5.0 source) | 19.7589 | 1836122112 | 14105368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |

Measured speedup **1.85x** on the same v0.5.0 selfhost source; the stage1 object and sidecar digests were byte-identical between those two captures, asserted deterministically by `perf_stage0_build_output_identity` (whose expected digests are refreshed for the current selfhost source when it changes). The current capture at `f83bf78039d718bcec26fc58d5a634160294fc36` recorded `stage0_build_stage1_object` 22.3066 s / 1899266048 bytes / object sha256 `b40a2cea7920c6f67eb7ceaae83a7299b2037cbe23445f36854ddec2f57af2c6`; the selfhost source may have advanced since the task-56 before/after captures. Timings are non-normative; profile breakdown and residual costs are in `docs/design/runtime-performance-baseline.md` and `runtime-performance-plan.md`.

### Parallel workspace `--separate` (3-module fixture)

| configuration | median seconds | speedup vs jobs=1 | peak RSS bytes |
| --- | ---: | ---: | ---: |
| `--jobs 1` | 0.2109 | 1.00x | 60653568 |
| `--jobs 3` | 0.1400 | 1.51x | 60391424 |

Objects and executable are byte-identical across job counts. The fixture is tiny; clang process startup dominates, so this understates parallel savings on larger module graphs.

### Parallel `--separate` memory admission (task-66)

Estimates: `32 MiB + 80 * TIR bytes + 32 * source bytes` per module (`res-estimates-v1`); admission capacity is `memory_limit_bytes - driver_reserve_bytes`.

| workload | measured | notes |
| --- | --- | --- |
| 3-module fixture, `--jobs 3`, `--memory-limit 64MiB` | 0.1950 s; peak RSS 60309504 bytes | capacity 58720256 bytes; deterministic `RES-W-MEMORY-PRESSURE` warning; concurrency reduced to one module; outputs match normal budget |
| 10-module chain, `--jobs 1` vs `--jobs 8`, `--memory-limit 256MiB` | 0.4798 s vs 0.2012 s; 2.38x; peak RSS 60588032 bytes | capacity 241591911 bytes; admission warning and reduced concurrency; objects/executable identical across job counts |
| 2000-function module, `--jobs 3`, `--memory-limit 256MiB` | exit 1 in 0.7934 s | `RES-E-UNIT-TOO-LARGE`; no output/object paths created; resource report primary code recorded |

## App runtime memory/allocator

| workload | median seconds | peak RSS bytes | notes |
| --- | ---: | ---: | --- |
| `allocator_hold_64mib` | 0.0152 | 4915200 | native std.mem.allocator 64 MiB allocate + release |
| `allocator_churn_512x4mib` | 0.0151 | 5029888 | 67801 allocation ops/s |
| `wrapper_themis_run_churn_512x4mib` | 0.0301 | 5029888 | themis-run wrapper; overhead 0.0150 s vs direct |

## Scheduler, zero-copy, TLS and network

| workload | metric | peak RSS bytes |
| --- | --- | ---: |
| scheduler 262144 explicit tasks (8 workers, batch 64) | 1.1361 s; 230744 tasks/s | 130269184 |
| zero-copy direct fs read, 2 GiB in 1 MiB chunks | 0.0620 s; 33019 MiB/s | 5668864 |
| host-buffer fallback fs read, 2 GiB in 64 KiB chunks | 0.1611 s; 12715 MiB/s | 4718592 |
| direct vs fallback | 2.60x | - |
| TLS loopback handshakes (512) | 0.9801 s; 522 handshakes/s | 9256960 |
| TCP loopback 1 GiB (64 KiB chunks) | 0.0914 s; 11201 MiB/s | 4767744 |
| process spawn floor (30 isolated spawns of min_app) | median 7.420 ms/spawn; total 0.4781 s | - |

## Notes

- The zero-copy file benchmark reads a cached 8 MiB file repeatedly (2 GiB total per mode); it measures host-path overhead and copy avoidance, not disk bandwidth.
- The scheduler benchmark uses the public runtime task ABI with an empty child body; it measures scheduling/spawn/join overhead, not application work.
- Compiler stages run once; fast runtime workloads are the median of three samples on this host. The `BASELINE.json` file records the individual samples.
- `--jobs` on single-file stage0 tools is validated and reported but effective concurrency is one unit; workspace `--separate` uses up to `--jobs` workers, measured above.

# tests/runtime-perf -- non-normative measured baseline

**Non-normative measurement.** Timings and peak RSS below are environment-dependent run evidence, not reproducibility guarantees, and are excluded from `RESULTS.json`, artifact hashes and build provenance. `RESULTS.json` holds the deterministic checks (counters, artifact identity, policy arithmetic).

**Archive determinism scope.** Archive sizes/SHA-256 values and the `deterministic` flag in `BASELINE.json` are recorded-environment evidence: repeat builds inside the suite were byte-identical for the fixed `libthemis_host_runtime.a` basename, but archive bytes can vary across build environments (e.g. the same production flags rebuilt at `5da600a` produced 19,663,504 bytes / sha256 `bdfa1334...`, versus 19,663,496 bytes / `9f078a23...` at `a6963c1`). No absolute cross-environment archive byte-identity is claimed; behavioral evidence is the 69-symbol export, archive-linked counters and same-environment selfhost TIR equivalence. Measured results remain non-normative.

- revision: `a6963c17f88be0657ae85eb12102ad2041f8aacb`
- working tree dirty at measurement: `False` (0 changed paths)
- date (UTC): 2027-01-01T21:20:28Z
- host: darwin arm64, 10 CPU, Apple M4
- rustc: rustc 1.101.0 (4fe83d837 2026-12-22)
- clang: Apple clang version 21.0.0 (clang-2100.5.3.3)

## Compiler (stage0 and selfhost)

| workload | seconds | peak RSS bytes | notes |
| --- | ---: | ---: | --- |
| `stage0_lower_selfhost` | 2.6060 | 1667055616 | TIR 22259585 bytes |
| `stage0_build_stage1_object` | 32.8610 | 1865695232 | object 13033744 bytes |
| `selfhost_stage1_compile` | 11.8530 | 2034909184 | flags `--memory-limit 3072 --jobs 2`; output 22917571 bytes |

### Parallel workspace `--separate` (3-module fixture)

| configuration | median seconds | speedup vs jobs=1 | peak RSS bytes |
| --- | ---: | ---: | ---: |
| `--jobs 1` | 0.2712 | 1.00x | 60375040 |
| `--jobs 3` | 0.1443 | 1.88x | 60260352 |

Objects and executable are byte-identical across job counts. The fixture is tiny; clang process startup dominates, so this understates parallel savings on larger module graphs.

## App runtime memory/allocator

| workload | median seconds | peak RSS bytes | notes |
| --- | ---: | ---: | --- |
| `allocator_hold_64mib` | 0.0146 | 4947968 | native std.mem.allocator 64 MiB allocate + release |
| `allocator_churn_512x4mib` | 0.0076 | 5062656 | 134936 allocation ops/s |
| `wrapper_themis_run_churn_512x4mib` | 0.0363 | 5062656 | themis-run wrapper; overhead 0.0287 s vs direct |

## Scheduler, zero-copy, TLS and network

| workload | metric | peak RSS bytes |
| --- | --- | ---: |
| scheduler 262144 explicit tasks (8 workers, batch 64) | 0.9897 s; 264885 tasks/s | 130252800 |
| zero-copy direct fs read, 2 GiB in 1 MiB chunks | 0.0594 s; 34468 MiB/s | 5652480 |
| host-buffer fallback fs read, 2 GiB in 64 KiB chunks | 0.1419 s; 14437 MiB/s | 4702208 |
| direct vs fallback | 2.39x | - |
| TLS loopback handshakes (512) | 0.9228 s; 555 handshakes/s | 9125888 |
| TCP loopback 1 GiB (64 KiB chunks) | 0.1192 s; 8591 MiB/s | 4751360 |
| process spawn floor (30 isolated spawns of min_app) | median 7.539 ms/spawn; total 0.5815 s | - |

## Notes

- The zero-copy file benchmark reads a cached 8 MiB file repeatedly (2 GiB total per mode); it measures host-path overhead and copy avoidance, not disk bandwidth.
- The scheduler benchmark uses the public runtime task ABI with an empty child body; it measures scheduling/spawn/join overhead, not application work.
- Compiler stages run once; fast runtime workloads are the median of three samples on this host. The `BASELINE.json` file records the individual samples.
- `--jobs` on single-file stage0 tools is validated and reported but effective concurrency is one unit; workspace `--separate` uses up to `--jobs` workers, measured above.

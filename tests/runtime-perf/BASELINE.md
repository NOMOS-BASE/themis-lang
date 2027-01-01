# tests/runtime-perf -- non-normative measured baseline

**Non-normative measurement.** Timings and peak RSS below are environment-dependent run evidence, not reproducibility guarantees, and are excluded from `RESULTS.json`, artifact hashes and build provenance. `RESULTS.json` holds the deterministic checks (counters, artifact identity, policy arithmetic).

- revision: `1e569b0aa762c1e27dd9880d7c497496cab17967`
- working tree dirty at measurement: `False` (0 changed paths)
- date (UTC): 2027-01-01T20:02:35Z
- host: darwin arm64, 10 CPU, Apple M4
- rustc: rustc 1.101.0 (4fe83d837 2026-12-22)
- clang: Apple clang version 21.0.0 (clang-2100.5.3.3)

## Compiler (stage0 and selfhost)

| workload | seconds | peak RSS bytes | notes |
| --- | ---: | ---: | --- |
| `stage0_lower_selfhost` | 3.0281 | 1668481024 | TIR 22259585 bytes |
| `stage0_build_stage1_object` | 36.2417 | 1708556288 | object 13033744 bytes |
| `selfhost_stage1_compile` | 17.1701 | 1632649216 | flags `--memory-limit 3072 --jobs 2`; output 22917571 bytes |

### Parallel workspace `--separate` (3-module fixture)

| configuration | median seconds | speedup vs jobs=1 | peak RSS bytes |
| --- | ---: | ---: | ---: |
| `--jobs 1` | 0.5718 | 1.00x | 65126400 |
| `--jobs 3` | 0.2430 | 2.35x | 64995328 |

Objects and executable are byte-identical across job counts. The fixture is tiny; clang process startup dominates, so this understates parallel savings on larger module graphs.

## App runtime memory/allocator

| workload | median seconds | peak RSS bytes | notes |
| --- | ---: | ---: | --- |
| `allocator_hold_64mib` | 0.0071 | 5210112 | native std.mem.allocator 64 MiB allocate + release |
| `allocator_churn_512x4mib` | 0.0067 | 5341184 | 153371 allocation ops/s |
| `wrapper_themis_run_churn_512x4mib` | 0.0333 | 5341184 | themis-run wrapper; overhead 0.0267 s vs direct |

## Scheduler, zero-copy, TLS and network

| workload | metric | peak RSS bytes |
| --- | --- | ---: |
| scheduler 262144 explicit tasks (8 workers, batch 64) | 1.1684 s; 224360 tasks/s | 130727936 |
| zero-copy direct fs read, 2 GiB in 1 MiB chunks | 0.0784 s; 26116 MiB/s | 5685248 |
| host-buffer fallback fs read, 2 GiB in 64 KiB chunks | 0.1877 s; 10911 MiB/s | 4816896 |
| direct vs fallback | 2.39x | - |
| TLS loopback handshakes (512) | 1.1680 s; 438 handshakes/s | 9453568 |
| TCP loopback 1 GiB (64 KiB chunks) | 0.1044 s; 9811 MiB/s | 4784128 |
| process spawn floor (30 isolated spawns of min_app) | median 7.487 ms/spawn; total 0.4807 s | - |

## Notes

- The zero-copy file benchmark reads a cached 8 MiB file repeatedly (2 GiB total per mode); it measures host-path overhead and copy avoidance, not disk bandwidth.
- The scheduler benchmark uses the public runtime task ABI with an empty child body; it measures scheduling/spawn/join overhead, not application work.
- Compiler stages run once; fast runtime workloads are the median of three samples on this host. The `BASELINE.json` file records the individual samples.
- `--jobs` on single-file stage0 tools is validated and reported but effective concurrency is one unit; workspace `--separate` uses up to `--jobs` workers, measured above.

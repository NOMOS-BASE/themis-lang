# Runtime resource manager: memory quota, OOM fail-fast and CPU/task limits for executed programs

**Status:** Design plus the implemented R0 wrapper slice (`themis-run` and its
policy/detection/environment crate), the R1 native memory-quota slice
(`host-runtime` budget/ledger, explicit checked allocator, implicit fail-fast,
`THEMIS_RESOURCE_*` parsing, five stdlib allocator rebindings, ABI 0.6.0
bindings) and the R2 native CPU budget/rate and task/thread admission slice
(`host-runtime` checkpoints, cached host-call checks, 50 ms monitor thread,
exit 71 + `RES-E-CPU-BUDGET`, cooperative rate throttle, live-task and
thread caps). VM/post/dist enforcement, runtime-side memory pressure/swap
checks remain R3. On top of that, task-32 landed the R3 coherent slice: native
low-cap/soak stress (`tests/resource_stress.rs`), startup contract validation
and CPU-budget/rate checkpoints in the VM and post-V1 runtimes (fail-fast exit
71), post detached-task caps from `MAX_TASKS`/`MAX_THREADS`, and distributed
node startup contract validation plus CPU-budget overrun mapping to
`DIST-ERR-RESOURCE` without killing the node. Full value/heap accounting for
VM/post/dist and distributed per-invocation overrides remained open after
task-32. Task-42 then added budget-aware memory accounting for VM module/frame/
environment/value estimates, post environment/frame/value estimates and dist
request/result payloads (explicit `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` only,
fail-fast exit 70 for VM/post and `DIST-ERR-RESOURCE` for dist), host-runtime
memory-pressure/swap sampling at task checkpoints, and safe `try_reserve` for
host-runtime argument/environment copies and handle-table growth. The S33
follow-up adds the launch-time host-memory preflight guard
(`--memory-preflight`) to `themis-run`; it is off by default and documented in
section 3.6. Remaining residuals are listed in sections 10.2.1, 11 and 12.
**Date:** 2 January 2027
**Scope:** Resource management for **executed Themis programs**, as distinct from
the compiler resource manager in
[compiler-resource-manager.md](compiler-resource-manager.md). Covers flags,
environment and configuration for memory, worker/task/thread counts and CPU
budget; the default policy of using available free resources up to 85 percent of
total hardware; memory quota accounting for the default heap, arenas and host
buffers; explicit allocator error results versus implicit-allocation fail-fast;
safe no-crash and no-swap behaviour; macOS arm64 and portable detection;
interaction with native, VM, `themis-post-run` and distributed execution; and
the test plan.

Related records: [compiler resource manager](compiler-resource-manager.md),
[runtime task scheduler](runtime-task-scheduler.md), [zero-copy host
buffers](zero-copy-host-buffers.md), [post-V1 runtime
semantics](post-v1-runtime-semantics.md), [distributed runtime
design](distributed-runtime.md), [THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md),
[THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md),
[THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md),
[THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md),
[THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md) and the
[operator manual](../manual.md).

## 0. Purpose, requirement and status in one place

Owner requirement: the runtime of an executed Themis program should use free
hardware safely, with user flags for memory, jobs/tasks/threads and a CPU
budget; by default it should use available free resources up to 85 percent of
total hardware capacity; explicit allocator APIs should return errors
(`STD-E-MEM-01` and the other `STD-E-MEM-*` codes); implicit allocations should
fail fast with a clean diagnostic and exit instead of aborting or swapping.

This note defines:

1. the exact default policy and its detection (section 2);
2. the command line, environment and configuration surface (section 3);
3. memory quota accounting for default heap, arena/region and host buffers
   (section 4);
4. the explicit-error versus implicit-fail-fast split, error codes and exit
   statuses (section 5);
5. safe no-crash and no-swap behaviour (section 6);
6. the implemented `themis-run` wrapper and the `themis.runtime_resources.v1`
   run record (sections 7 and 8);
7. integration with native, VM, post and dist execution (section 9);
8. the launch-time host-memory preflight guard added after the S33 incident
   (section 3.6), the test plan and staged deliverables (sections 10 and 11).

**What exists on this tree at the date of this note:**

- The `themis-run` wrapper crate (`compiler/crates/runner`, package
  `themis-runner`, binaries `themis-run` and the test fixture
  `themis-run-probe`) implements sections 2 and 3, the environment contract,
  spawning, pass-through arguments, process-group signal forwarding, the run
  record and a best-effort wrapper watchdog. Its policy, detection and
  configuration parser are unit-tested; the wrapper is tested black-box
  against the probe.
- The native host runtime (`compiler/crates/host-runtime`) implements the R1
  memory slice and the R2 CPU/task/thread slice: `src/resources.rs` parses the
  `THEMIS_RESOURCE_*` contract or computes the default policy from a local
  probe, keeps the process-wide budget/ledger and CPU state, and provides the
  fail-fast helpers. R2 adds in-process `getrusage(RUSAGE_SELF)` CPU accounting
  with a `CLOCK_PROCESS_CPUTIME_ID` fallback, `cpu_checkpoint` (task
  checkpoint and spawn/join/cancel/deadline entry points), `cpu_check_cached`
  (allocating and blocking host calls, 10 ms refresh), a 50 ms
  `themis-resource-monitor` thread when `THEMIS_RESOURCE_CPU_BUDGET_US > 0`,
  cooperative `cpu_rate_percent` throttling and `cpu_snapshot`; exit 71 with
  `themis-runtime: RES-E-CPU-BUDGET` reports observed and configured
  microseconds. The scheduler (`src/scheduler.rs`) enforces
  `THEMIS_RESOURCE_MAX_TASKS` as a live-task cap (queue `max(1, max_tasks -
  workers)`) and `THEMIS_RESOURCE_MAX_THREADS` as a cap on every worker count
  (`workers + FIXED_THREADS <= max_threads`), refusing admission with status 0
  and exposing the limits in `SchedulerStats`. `rt_alloc` is the implicit
  fail-fast path; `rt_alloc_checked` (exported as `_themis_rt_alloc_checked`)
  is the explicit path with closed negative statuses `-1` invalid arguments,
  `-2` quota/OS exhaustion and `-3` unknown/dead allocator. `rt_free`,
  `arena_destroy`, host-buffer release, output-sink close and `finish_runtime`
  credit the ledger. Allocation-backed host-buffer producers call the checked
  path and return `-11` (`HOST-E-RESOURCE`) on resource failure. ABI 0.6.0 is
  published with 69 symbols; the five stdlib `rt_alloc_raw` bindings are
  rebound to `_themis_rt_alloc_checked` and negative statuses are never
  used/freed. The four direct-into zero-copy read symbols and the stdlib
  direct-into read path landed in `ccd4054` (after R1 `410394b`, preserving
  the five allocator rebindings); `std/host-bindings.json` now carries 149
  bindings (140 + 9 read bindings), the stdlib read mappings map `-11` to
  `STD-E-MEM-01`, and the archive exports all 69 symbols.
- `themis-vm`, `themis-post-run` and the distributed evaluator have their own
  in-process Rust memory and no resource quota; `themis-post` has its own
  task/step limits, not this policy.
- Existing stdlib and runtime tests are written against the current
  "unlimited unless the OS fails" behaviour and stay green under the default
  policy; section 10 states the regression rule.

Sections 4, 5 and the R1 parts of 6 and 9 are implemented. R1 changes are in
`compiler/crates/host-runtime/src/{lib.rs,macos.rs,resources.rs}`,
`compiler/crates/host-runtime/tests/{host_runtime.rs,resources.rs,resource_limits.rs}`,
`compiler/crates/llvm/build.rs` (archive rebuild tracking),
`std/host-bindings.json`, `std/mem/{allocator,region}.themis`,
`std/core/collections.themis`, `std/fs/file.themis`,
`std/crypto/random.themis`, and the tests in `tests/runtime-resources`.
`spec/abi` and `tests/stdlib/harness` were already updated by the selfhost and
zero-copy workstreams (69 symbols, artifact 0.6.0, count 69) and are not edited
by this note. CPU/task/thread limits are implemented for the native host
runtime in R2; VM/post/dist enforcement, runtime-side memory pressure/swap
checks and low-cap/soak stress remain R3.

## 1. Terms and tiers

| Term | Meaning |
|---|---|
| Runtime resource manager | The policy, accounting and enforcement layer of the process that executes a Themis program (native host runtime, VM, post runtime or distributed evaluator), plus its optional `themis-run` wrapper. |
| Process family | The application process (main thread and runtime-created threads) and any direct child processes it starts through the runtime. Accounting covers the application process; the wrapper watchdog samples the direct child. |
| Default heap | Allocator handle 0 (`_themis_rt_alloc(0, size, align)`), used by explicit `std.mem.allocator` calls and by generated allocations that resolve to handle 0. |
| Arena / region | A positive allocator handle from `arena_create`; its allocations are released wholesale by `arena_destroy` or at process finish. |
| Host buffer | A host-owned byte buffer addressed by a positive handle created by a producer such as `fs_read_bytes`, `fs_dir_name_bytes`, `net_recv_bytes` or `net_udp_recv_bytes` (THEMIS-ABI-001 0.5.0 host-buffer convention). |
| Explicit allocation | An allocation requested through a language-visible API that returns a `Result` (`std.mem.allocator.allocate`, `std.mem.region.arena_allocate`) or a host call with an error channel (host-buffer producers). |
| Implicit allocation | An allocation made on behalf of a language operation that has no error channel: generated `text_slice`, `text_concat`, `bytes_from_text`, `text_from_bytes`, generated `alloc`/region allocation, and runtime-internal growth. |
| Effective budget (`B`) | The memory limit in bytes selected for this run by the policy or an explicit flag. |
| Hard ceiling (`H`) | `min(available RAM at detection, total RAM)`. An explicit memory limit above it is clamped with a warning. |
| Accounted bytes | Bytes currently charged against the quota: live default-heap and arena allocations, live host buffers, output-sink buffers and explicitly charged runtime bulk buffers. |
| Allocation capacity | `B - overhead_reserve`; the maximum accounted bytes. |
| Implicit fail-fast | A controlled runtime termination (not an abort, not a signal) with a diagnostic on stderr and a dedicated exit status (70 memory, 71 CPU). |
| Wrapper watchdog | The `themis-run` parent process sampling the application's memory (resident and footprint; the selected metric defaults to footprint) and CPU, and terminating it as a backstop when the runtime does not fail fast itself. |

Tiers:

| Tier | Process | Policy from | Accounting owner | Status in this note |
|---|---|---|---|---|
| Native | Statically linked host runtime + compiled module | `THEMIS_RESOURCE_*` environment, or runtime-side detection when absent | Host runtime `host-runtime` | Wrapper, R1 memory accounting and R2 CPU/task/thread enforcement implemented |
| VM | `themis-vm` interpreter / runtime harness | Same environment contract | VM interpreter and its host-call layer | Proposed (section 9.2) |
| Post-V1 runtime | `themis-post-run` | Same environment contract plus its step/resume limits | `themis-post` value store and task list | Proposed (section 9.3) |
| Distributed evaluator | `themis-dist` node invocation | Per-invocation override or node configuration mapped to the same contract | `themis-dist` evaluator | Proposed (section 9.4) |
| Wrapper | `themis-run` parent | Wrapper flags, ambient environment, config file, detection | Policy and watchdog in `themis-run` | Implemented (section 7) |

`themis-registry` and other build or package tools are not application
runtimes and are out of scope; their own limits stay with their owners.

## 2. Default policy (exact)

The formulas mirror the compiler resource manager with runtime minimums, an
extra CPU-time dimension and task/thread counts.

### 2.1 Detection

| Input | macOS Apple Silicon | Linux and portable path | Fallback |
|---|---|---|---|
| `C_total`, online logical CPUs | `sysctl hw.logicalcpu` (fallback `hw.ncpu`); `hw.perflevel*` and `hw.physicalcpu` recorded for information only; Apple Silicon has no SMT | count of CPUs in `/sys/devices/system/cpu/online`, or `std::thread::available_parallelism()` | `1` |
| `C_usable`, usable CPUs | equal to `C_total`; ordinary macOS processes have no affinity mask, so there is nothing to reduce it | `min(C_total, available_parallelism, cpuset count, floor(cgroup cpu quota))`; cgroup v2 `cpu.max`, cpuset `cpuset.cpus.effective`; cgroup v1 `cpu.cfs_quota_us` / `cpu.cfs_period_us`, `cpuset.cpus`; `cpu.weight` is not a limit and is ignored | `C_total` |
| `T_total`, total RAM | `sysctl hw.memsize` (unified memory) | `/proc/meminfo` `MemTotal`; bounded by a finite cgroup memory limit (`memory.max`, or cgroup v1 `memory.limit_in_bytes`; the huge v1 sentinel is ignored) | falls back to `FALLBACK_MEMORY = 128 MiB` |
| `A_avail`, available RAM without swap | `host_statistics64(HOST_VM_INFO64)`: `(free_count + inactive_count + speculative_count + purgeable_count) * page_size`; page size from `hw.pagesize`; excludes wired, active, compressor and swapped pages | `/proc/meminfo` `MemAvailable` (fallback `MemFree + Buffers + Cached + SReclaimable - Shmem`); bounded by cgroup `limit - current` when a finite limit exists | 128 MiB fallback |
| `page_size` | `sysctl hw.pagesize` (16384 on Apple Silicon) | `<PAGE_SIZE>` assumed 4096; cgroup values are already bytes | 4096 |
| `load_avg` | `getloadavg` | `getloadavg` or `/proc/loadavg` | absent |
| `S_used` | `sysctl vm.swapusage` `xsu_used` | `/proc/meminfo` `SwapTotal - SwapFree` | absent |

Rules:

- Swap is **never** available memory and never part of a budget. `S_used` is a
  health signal only, recorded in the run record.
- Detection is a startup snapshot. The wrapper computes the policy before
  spawning; the runtime receives the concrete effective values in its
  environment, so the child and the wrapper cannot disagree. A runtime launched
  directly without the environment variables computes the same policy itself
  with the same formulas and probe (sharing the code is a later dependency, see
  section 9.5).
- On macOS the probes are `extern "C"` declarations inside one audited module
  of the wrapper crate (no third-party `libc` crate); the `vm_statistics64`
  buffer is read through fixed offsets (`free_count` 0, `inactive_count` 8,
  `purgeable_count` 88, `speculative_count` 92) in a 416-byte aligned buffer,
  matching the field offsets of the current SDK. Linux probes read `/proc` and
  `/sys/fs/cgroup` with `std::fs`; the pure parsing functions are unit-tested
  with fixture text.
- Detection failure is conservative and visible: cores fall back to 1, memory
  to the 128 MiB fallback, and `RES-W-DETECTION-FALLBACK` is warned and recorded.
- Load average is recorded but not part of the default formula; it is host-wide
  (noisy in containers) and would make the default depend on unrelated load.
  The worker cap is the primary CPU control. An optional load-aware lower-only
  guard is a future extension, not part of this design's flags.

### 2.2 Formulas and constants

Integer arithmetic is used so no floating-point rounding changes a boundary.
`PERCENT = 85` is a fixed numerator, not a tunable percentage.

```
C_policy      = floor(85 * C_total / 100)
jobs          = clamp(min(C_usable, C_policy), 1, 256)              (auto)
max_threads   = jobs + FIXED_THREADS                                 (auto, FIXED_THREADS = 2)
max_tasks     = min(jobs + max(64, 4 * jobs), 4096)                  (auto)
H             = min(A_avail, T_total)                                (hard ceiling at detection)
memory_policy = min(A_avail, floor(85 * T_total / 100))
B             = memory_policy                                        (auto)
overhead_reserve  = clamp(B / 10, 2 MiB, 32 MiB)
allocation_capacity = B - overhead_reserve
cpu_rate_percent  = 85                                               (auto; 1..=100)
cpu_budget_us     = 0 (no absolute cap)                              (auto)
```

| Knob | Constant / minimum | Maximum | Fallback when detection fails |
|---|---|---|---|
| `jobs` (worker slots) | 1 (overrides `floor(0.85 * 1) = 0`) | 256 | 1 |
| `max_tasks` (live task handles, running + queued) | 1; default is `jobs + max(64, 4*jobs)` | 4096 | 65 (jobs 1 + queue 64) |
| `max_threads` (runtime-created OS threads) | `jobs + 2` by default; explicit minimum 3 | 4096 | `jobs` fallback 1 -> 3 |
| `B` (memory) | 16 MiB effective minimum | `H`; explicit above `H` clamped with warning | 128 MiB |
| `cpu_rate_percent` | 1 | 100 | 85 |
| `cpu_budget_us` | no cap (`0`); explicit must be positive | 64-bit microseconds | no cap |

Notes:

- `FIXED_THREADS = 2` accounts for the process main thread plus one runtime
  monitor/helper thread. Worker threads are in addition. The scheduler design's
  worker pool maps its worker count to `jobs`; its task queue capacity maps to
  `max_tasks - jobs` (the default queue is therefore `max(64, 4 * jobs)`).
- Jobs table with no usable-core reduction: 1 -> 1, 2 -> 1, 3 -> 2, 4 -> 3,
  5 -> 4, 6 -> 5, 7 -> 5, 8 -> 6, 10 -> 8, 12 -> 10, 16 -> 13, 20 -> 17,
  24 -> 20, 32 -> 27, 48 -> 40, 64 -> 54. Usable or cgroup quota binds below the
  percentage (16 total with quota 2 -> 2; 8 with affinity 3 -> 3); a total
  above the hard cap clamps to 256.
- `memory_policy` leaves at least 15 percent of total memory unused (when
  available allows) and never claims more than available. `H` is the hard
  ceiling; an explicit memory value above `H` is clamped to `H` with
  `RES-W-MEMORY-CLAMPED`, because asserting more memory than the machine
  reports free and total is not safe.
- A default `memory_policy` below 16 MiB is refused before the application
  starts (`RES-E-MEMORY-TOO-LOW`, exit 70); a derived value is never raised to
  the minimum. An explicit value below 16 MiB is a usage error
  (`RES-E-MEMORY-RANGE`, exit 2). An explicit value at or above 16 MiB that
  clamps to `H < 16 MiB` is refused with `RES-E-MEMORY-TOO-LOW`.
- `cpu_rate_percent` is the cooperative CPU-time rate ceiling as a percentage
  of total online cores (not of usable cores): 85 means at most 0.85 *
  `C_total` CPU-seconds per wall second on average. It is a secondary control;
  the worker/task cap is the primary one. It is best-effort: the runtime
  throttles at checkpoints and cannot preempt a loop that never reaches one
  (section 5.4).
- `cpu_budget_us` is an absolute total CPU-time budget across all threads
  (user + system). `0` means no absolute cap. An explicit value is a duration
  such as `30s`, `500ms`, `2m` or `1h`; a bare integer is milliseconds.

### 2.3 Default use of hardware and what the default does not promise

- The default uses at most 85 percent of total online cores as worker slots and
  at most 85 percent of total RAM (and at most currently available RAM) as the
  memory budget. The 15 percent headroom plus the overhead reserve and the
  wrapper's watchdog grace keep the process family away from the machine's
  limits.
- 85 percent is an upper bound, not a reservation and not a guarantee of 85
  percent utilisation. The OS schedules, other processes compete, and a
  program may be single-threaded or idle.
- Swap is excluded. The policy does not add swap to `A_avail`, does not count
  swapped pages as free, and does not promise the kernel will never swap; it
  keeps a budget and headroom so the application does not drive the machine
  into thrash, and fails fast when the budget is exhausted.
- With detection failure the fallback (1 worker, 128 MiB) is used; it is never
  treated as unlimited.

## 3. Flags, environment and configuration

### 3.1 `themis-run` command line

```
themis-run [OPTIONS] [--] <program> [args...]
```

Options are parsed only before `<program>`. The first non-option argument is
the program; everything after it is passed to the program unchanged, even if it
looks like a runner option (`--jobs 9` after the program reaches the
application, not the wrapper). `--` ends runner options explicitly.

| Flag | Value | Meaning |
|---|---|---|
| `-j N`, `--jobs N`, `--jobs=N` | 1..=256 or `auto` | Worker slots: concurrently running task bodies / scheduler workers |
| `--tasks N`, `--tasks=N` | 1..=4096 or `auto` | Maximum live task handles (running + waiting). Default `jobs + max(64, 4 * jobs)`; the task scheduler's queue capacity is `max_tasks - jobs` |
| `--threads N`, `--threads=N` | 3..=4096 or `auto` | Maximum runtime-created OS threads including workers and `FIXED_THREADS`; must be at least `jobs + 2` when both are explicit. Default `jobs + 2` |
| `--memory-limit SIZE`, `--memory-limit=SIZE` | size or `auto` | Memory budget `B`: bare integer = MiB; suffixes `MB` (10^6), `MiB` (2^20), `GB` (10^9), `GiB` (2^30), case-insensitive; digits only, no sign, fraction, underscore, exponent or internal space; checked overflow |
| `--memory-metric METRIC`, `--memory-metric=METRIC` | `rss` or `footprint` | Watchdog memory sample: `footprint` (default, application safety) or `rss` (resident size); sets the comparison metric, not the budget |
| `--memory-preflight MODE`, `--memory-preflight=MODE` | `off`, `warn` or `refuse` | Host-memory preflight before spawning: `off` (default; no host sample, existing behavior unchanged), `warn` (print `RES-W-HOST-MEMORY` and continue) or `refuse` (decline to launch, exit 73 `RES-E-HOST-MEMORY`); section 3.6 |
| `--host-min-free-percent N`, `--host-min-free-percent=N` | 0..=100 | Preflight available-host-memory floor as percent of total; default 15; 0 disables. CLI-only |
| `--host-min-swap-free-mb N`, `--host-min-swap-free-mb=N` | 0..=1048576 | Preflight free-swap floor in MiB, applied only while available host memory is below 25% of total; default 256; 0 disables the floor (the 90%-used rule still applies). CLI-only |
| `--cpu-budget TIME`, `--cpu-budget=TIME` | duration or `auto` | Absolute total CPU-time budget: integer with `ms`, `s`, `m` or `h`; bare integer = milliseconds; `auto` or omitted = no absolute cap |
| `--cpu-rate PERCENT`, `--cpu-rate=PERCENT` | 1..=100 or `auto` | Cooperative CPU-time rate ceiling as percent of total online cores; default 85 |
| `--resource-config FILE` | path | Flat JSON config with lower precedence than flags and environment |
| `--resource-report FILE` | path, or `-` for stderr | Write the `themis.runtime_resources.v1` run record on success and failure |
| `--verbose` | flag | Print the effective resource summary to stderr before starting the program |
| `-h`, `--help` | flag | Print usage, defaults and exit statuses; exit 0 |
| `--version` | flag | Print `themis-run 0.0.1`; exit 0 |

Rules:

- `--jobs`, `--tasks`, `--threads`, `--memory-limit`, `--memory-metric`,
  `--memory-preflight`, `--host-min-free-percent`, `--host-min-swap-free-mb`,
  `--cpu-budget` and `--cpu-rate` may each appear once; duplicates are
  `RES-E-USAGE-DUPLICATE` (exit 2), including `=auto` followed by a number. `-j`
  and `--jobs` count as the same knob. An invalid or missing `--memory-metric`
  value is `RES-E-USAGE` (exit 2); an invalid or out-of-range
  `--memory-preflight` value (including `auto` on the command line) or
  `--host-min-free-percent` / `--host-min-swap-free-mb` value is also
  `RES-E-USAGE` (exit 2).
- `auto` on the command line overrides lower-precedence sources with the
  automatic policy. An explicit `auto` therefore suppresses an ambient
  environment value or config value for that knob.
- Values are decimal digits only for counts; `+` signs, hexadecimal, decimal
  fractions and empty strings are rejected. Leading zeros are accepted. An
  explicit count outside its range, an explicit memory limit below 16 MiB, a
  malformed size or duration, an unknown option, a missing value and a missing
  program all exit 2 before any application code runs.
- The wrapper exports effective values; it never passes the resource options to
  the application as arguments and never parses arguments after the program.
- `themis-run` does not build programs. It runs a native executable, the VM
  binary, `themis-post-run`, the distributed client or any other program that
  reads the environment contract or is supervised by the wrapper.

### 3.2 Environment contract (`THEMIS_RESOURCE_*`)

The wrapper removes every inherited `THEMIS_RESOURCE_*` variable (including
names outside the current contract, so a stale value cannot be misread) and
writes all nine variables below with concrete effective values. A runtime
launched directly without the wrapper reads the same variables; `auto` or an
empty value means unset for that knob, and an invalid value is a startup
configuration error (exit 2, `RES-E-CONFIG` family) before the program's entry
runs.

| Variable | Value | Meaning |
|---|---|---|
| `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` | decimal bytes | Effective memory budget `B` |
| `THEMIS_RESOURCE_JOBS` | decimal | Effective worker slots |
| `THEMIS_RESOURCE_MAX_TASKS` | decimal | Effective maximum live task handles |
| `THEMIS_RESOURCE_MAX_THREADS` | decimal | Effective maximum runtime-created threads |
| `THEMIS_RESOURCE_CPU_BUDGET_US` | positive decimal microseconds, or `auto`/empty; `auto`/empty/absent = no absolute cap; explicit `0`, negative or malformed = `RES-E-CPU-BUDGET-FORMAT` (exit 2) | Effective CPU-time budget |
| `THEMIS_RESOURCE_CPU_RATE_PERCENT` | decimal 1..=100 | Effective CPU-time rate ceiling |
| `THEMIS_RESOURCE_TOTAL_CORES` | decimal | `C_total` used for the rate calculation |
| `THEMIS_RESOURCE_USABLE_CORES` | decimal | `C_usable`, recorded |
| `THEMIS_RESOURCE_POLICY` | `auto` or `explicit` | Whether any limit came from a flag, environment value or config |

Memory in the environment is an exact byte count (decimal digits), not a
unit-suffixed command-line size; this avoids the bare-integer-means-MiB
ambiguity for a value the wrapper already computed.

**Wrapper-only memory metric input.** `THEMIS_RESOURCE_MEMORY_METRIC=rss|footprint`
(inherited ambient environment, case-insensitive; empty/`auto` means unset) is
also read by the wrapper as the lower-precedence equivalent of
`--memory-metric` (flags override env; config key `memory_metric` is lower
again). It is a wrapper watchdog selector, not one of the nine runtime contract
variables: the wrapper does not write it to the child (it still strips inherited
`THEMIS_RESOURCE_*` values), and the effective metric is reported in the run
record. An invalid value is `RES-E-USAGE` (exit 2).

**Wrapper-only host preflight input.**
`THEMIS_RESOURCE_HOST_PREFLIGHT=off|warn|refuse` (inherited ambient
environment, case-insensitive; empty/`auto` means unset) is read by the wrapper
as the lower-precedence equivalent of `--memory-preflight`; the config key
`host_memory_preflight` is lower again and the default is `off`. Like the
memory metric it is wrapper-only: it is not one of the nine runtime contract
variables, is never written to the child, and is removed from the child's
environment by the `THEMIS_RESOURCE_*` prefix stripping. An invalid value is
`RES-E-USAGE` (exit 2). The two preflight threshold flags are CLI-only and have
no environment or config equivalents.

Example (10 logical CPUs, 12 GiB available of 16 GiB, no flags):

```
THEMIS_RESOURCE_CPU_BUDGET_US=auto
THEMIS_RESOURCE_CPU_RATE_PERCENT=85
THEMIS_RESOURCE_JOBS=8
THEMIS_RESOURCE_MAX_TASKS=72
THEMIS_RESOURCE_MAX_THREADS=10
THEMIS_RESOURCE_MEMORY_LIMIT_BYTES=12884901888
THEMIS_RESOURCE_POLICY=auto
THEMIS_RESOURCE_TOTAL_CORES=10
THEMIS_RESOURCE_USABLE_CORES=10
```

The wrapper keeps all nine contract variables present. When the effective
absolute CPU budget is `0` (no cap), it writes
`THEMIS_RESOURCE_CPU_BUDGET_US=auto`; the host runtime accepts
`auto`/empty/absent as no-cap and rejects an explicit `0` (or negative or
non-decimal value) with `RES-E-CPU-BUDGET-FORMAT` and exit 2. The run record
and internal `Effective` value still report the numeric `cpu_budget_us: 0` for
no cap, so report consumers are unchanged. Ambient explicit `0` is also
rejected by the wrapper's environment snapshot parser with the same code.

**Decision (lead): `THEMIS_RESOURCE_*` is the canonical contract.** The task
scheduler consumes these names (worker/jobs, memory, tasks/queue, threads and
CPU rate); the scheduler design's parallel `THEMIS_RUNTIME_*` names are not a
second source of truth. For the transition the wrapper still writes three
`THEMIS_RUNTIME_*` aliases after removing stale values:
`THEMIS_RUNTIME_WORKERS = jobs`, `THEMIS_RUNTIME_TASK_QUEUE =
max(1, max_tasks - jobs)`, and `THEMIS_RUNTIME_TASK_MEMORY = '<floor(B / MiB)>MiB'`.
They are optional compatibility values, not required by this design, and may be
removed once the scheduler reads the canonical names. The memory alias is a
scheduler-owned sub-budget (worker stacks, queue slots, task estimates); it is
the whole runtime budget rounded down and is not a second independent pool. The
canonical `THEMIS_RESOURCE_*` values stay authoritative for the runtime-wide
limit and for CPU and thread counts.

### 3.3 Configuration file (`--resource-config`)

A flat JSON object; unknown keys, floats, booleans, arrays, nested objects and
trailing content are `RES-E-CONFIG` (exit 2). Keys are optional:

| Key | Value | Equivalent to |
|---|---|---|
| `jobs` | integer 1..=256 or `"auto"` | `--jobs` |
| `max_tasks` | integer 1..=4096 or `"auto"` | `--tasks` |
| `max_threads` | integer 3..=4096 or `"auto"` | `--threads` |
| `memory_limit` | string size (`"2GiB"`, `"512MB"`) or integer MiB, or `"auto"` | `--memory-limit` |
| `memory_metric` | `"rss"`, `"footprint"`, or `"auto"` | `--memory-metric` |
| `host_memory_preflight` | `"off"`, `"warn"`, `"refuse"`, or `"auto"` | `--memory-preflight` (default `off`; `"auto"`/`null` means unset) |
| `cpu_budget` | duration string (`"30s"`, `"500ms"`, `"2m"`) or `"auto"` | `--cpu-budget` |
| `cpu_rate_percent` | integer 1..=100 or `"auto"` | `--cpu-rate` |

A JSON integer for `memory_limit` is MiB, matching the command-line bare
integer; an explicit byte count belongs in a string size or in the environment
variable. A `null` value means unset (falls through). The config file is read
only when `--resource-config` is given; there is no implicit discovery of a
config file in the current directory or next to the executable. Runtime
programs read only the environment, never a config file. A non-string
`host_memory_preflight` value (number, boolean) and an unknown mode string are
`RES-E-CONFIG` (exit 2). The preflight thresholds are CLI-only and are not
accepted in the config file.

### 3.4 Precedence and validation

Precedence, highest first:

1. the wrapper's command-line flag; an explicit `auto` also counts as present;
2. the ambient `THEMIS_RESOURCE_*` variables read by the wrapper;
3. the config file passed with `--resource-config`;
4. the automatic policy of section 2.

The wrapper computes the effective values and writes the complete contract to
the child, so the runtime never has to re-merge lower layers. The watchdog
memory metric follows the same precedence (flag, ambient env, config, default
`footprint`) but is not exported as a child contract variable and does not by
itself make the report `policy` marker `explicit` (the policy marker continues
to mean that a resource limit came from a flag, env value or config). Validation
is the same at every layer: range and format errors are usage errors (exit 2); a
derived budget below 16 MiB, or an explicit budget that clamps to `H` below
16 MiB, is `RES-E-MEMORY-TOO-LOW` (exit 70); explicit memory above `H` clamps
with `RES-W-MEMORY-CLAMPED`; auto jobs clamped to fit an explicit thread count
is `RES-W-JOBS-CLAMPED`; explicit jobs above the usable core count are allowed
up to 256 and recorded, not warned.

The host-memory preflight mode follows the same precedence: the
`--memory-preflight` flag, then ambient `THEMIS_RESOURCE_HOST_PREFLIGHT`, then
config `host_memory_preflight`, then the default `off`. An explicit flag
`--memory-preflight off` counts as present and suppresses lower layers. The
preflight is a wrapper launch guard, not a resource limit: it does not change
`B`, `H`, jobs, threads, CPU rate/budget or the report `policy` marker
(`auto`/`explicit`), and an invalid value is a usage error (exit 2) at the flag
or environment layer and `RES-E-CONFIG` (exit 2) at the config layer. The two
threshold flags default to 15 percent and 256 MiB and are not exported to the
child.

### 3.5 Usage errors and exit statuses

| Status | Meaning |
|---|---|
| 0 | Application exited 0 (or the wrapper printed help/version) |
| 1 | Wrapper I/O failure (for example the requested `--resource-report` path cannot be written while the application exited 0) |
| 2 | Usage or configuration error: unknown option, missing value, duplicate limit flag, malformed or out-of-range value, invalid config file, invalid ambient environment; nothing is spawned |
| 70 | Memory resource failure: runtime implicit memory quota fail-fast passed through, or the wrapper watchdog terminated the application for memory, or `RES-E-MEMORY-TOO-LOW` |
| 71 | CPU budget failure: runtime CPU budget fail-fast passed through, or `SIGXCPU` from the wrapper's `RLIMIT_CPU` backstop with a configured budget, or the wrapper CPU watchdog |
| 72 | Reserved for a hard task/thread admission failure; the runtime currently refuses `task_spawn` with status 0 instead of exiting, so 72 is only preserved if an application returns it |
| 73 | Host-memory preflight refusal: `--memory-preflight refuse` declined to launch the child (`RES-E-HOST-MEMORY`); no child was spawned. Distinct from 70 so a preflight refusal is never confused with a child that failed or was killed for memory |
| 126, 127 | The program could not be executed (`RES-E-SPAWN`); 127 not found, 126 permission or other spawn error |
| 128 + signal | The application terminated by a signal that the wrapper did not map to a resource status (for example SIGABRT -> 134, SIGKILL -> 137); `RES-E-APP-SIGNAL` is printed with a hint |
| 130, 143, 129 | The wrapper received SIGINT, SIGTERM or SIGHUP and completed forwarding/cleanup before exiting with 128 + signal |

An application's own exit status in 0..=254 is passed through unchanged,
including an application that returns 70 or 71 for its own reasons; the
runtime's diagnostic distinguishes resource fail-fast from an application
choice.

### 3.6 Host-memory preflight guard (added after the S33 incident)

**Incident motivation.** During the S33 serial large-target probes on a 16 GiB
host the host ran out of application memory: load was above 75, swap reached
3.29 GB of a 3 GB swap area, macOS reported "system has run out of
application memory", and the OS SIGKILLed the C1 compiler at roughly 1.7-2 GB
while the `themis-run` watchdog did not trigger because the child stayed below
its 3072 MiB memory cap. The per-child budget and watchdog bound one process
against its own limit; they cannot see host-wide pressure from other
processes, compressed memory and swap. The preflight adds one fresh host
sample before the child is spawned and, in `refuse` mode, declines to launch
instead of pushing the host further into swap or an OS OOM kill.

**Option syntax, defaults and precedence.**

| Option | Values | Default | Effect |
|---|---|---|---|
| `--memory-preflight MODE`, `--memory-preflight=MODE` | `off`, `warn`, `refuse` | `off` | Whether the wrapper samples host memory before spawning and what it does when the sample is unsafe (section 3.1) |
| `--host-min-free-percent N`, `--host-min-free-percent=N` | integer 0..=100 | 15 | Available-host-memory floor as percent of total; 0 disables the floor. CLI-only |
| `--host-min-swap-free-mb N`, `--host-min-swap-free-mb=N` | integer 0..=1048576 | 256 | Free-swap floor in MiB, applied only while available host memory is below 25% of total; 0 disables the floor (the 90%-used rule still applies). CLI-only |

Ambient wrapper-only `THEMIS_RESOURCE_HOST_PREFLIGHT=off|warn|refuse` (empty or
`auto` means unset) and config key `host_memory_preflight` (`"off"`, `"warn"`,
`"refuse"`, `"auto"` or `null`) are the lower-precedence equivalents.
Precedence: flag > ambient environment > config > default `off`. `auto` is
accepted only in the environment and config and means unset; it resolves to
the default `off`, not to an automatic refusal. The flag accepts only `off`,
`warn` or `refuse`; an invalid flag or environment value is `RES-E-USAGE`
(exit 2), an invalid config value is `RES-E-CONFIG` (exit 2), and duplicate
flags are `RES-E-USAGE-DUPLICATE` (exit 2). The mode is never exported to the
child and is not a runtime contract variable. The preflight is not a resource
limit: it does not change `B`, `H`, jobs, threads, CPU rate/budget, the report
`policy` marker or any ABI. The default `off` takes no host sample, prints
nothing new and preserves the pre-existing output and exit statuses.

**Host sample.** The wrapper takes one fresh sample immediately before
spawning (not the cached `detect()` snapshot, which was taken earlier to
compute the limits):

- **macOS:** `sysctl hw.memsize` for total bytes, `sysctl hw.pagesize`, and
  `host_statistics64(HOST_VM_INFO64)` for `free_count` (offset 0),
  `inactive_count` (8), `purgeable_count` (88) and `compressor_page_count`
  (128) in the 416-byte `vm_statistics64` buffer. `available_bytes =
  (free + inactive + purgeable) * page_size` clamped to total; `free_bytes =
  free_count * page_size`; `inactive_bytes` and `compressor_bytes` are
  recorded separately and the compressor is never added to available.
  `sysctl vm.swapusage` supplies total (offset 0) and used (16). (`free_count`
  already includes speculative pages per `vm_statistics.h`; speculative is not
  added again.)
- **Linux:** `/proc/meminfo` `MemTotal`, `MemAvailable` (with the reclaimable
  `MemFree + Buffers + Cached + SReclaimable - Shmem` fallback of
  `detect::parse_meminfo`), `MemFree`, `SwapTotal` and `SwapFree`.
  `available_bytes = MemAvailable`, `free_bytes = MemFree`, `inactive_bytes`
  and `compressor_bytes` are unavailable (null), and swap used is
  `SwapTotal - SwapFree`.
- **Unavailable:** on any other target or when the probe fails, the sample is
  `None`. The record keeps the sample fields null and the decision is
  `unavailable`; `warn` and `refuse` both print `RES-W-HOST-MEMORY` and launch
  the child (the preflight fails open when it cannot measure the host).

`free_percent = floor(100 * available_bytes / total_bytes)`.
`swap_free_bytes = total - used` (saturating);
`swap_used_percent = min(100, floor(100 * used / total))`, null when swap total
is zero or unavailable. The available-based free percentage is deliberately
more conservative than macOS `memory_pressure`'s "System-wide memory free
percentage": on the reference host at the S33b record it was about 36-37%
while `memory_pressure` reported 63%, because `memory_pressure` counts
additional reclaimable classes. Thresholds are stated against the wrapper's
`free_percent` definition.

**Refuse/warn policy.** In `warn` and `refuse` modes the sample is evaluated
against three conditions; any triggered condition produces a reason with the
sampled numbers:

1. **Explicit-limit headroom.** Only when the merged request contains an
   explicit memory limit (`--memory-limit`, environment or config), let `L` be
   the effective limit after clamping (`L = min(requested, H)`) and `reserve =
   max(512 MiB, L / 4)`. The condition triggers when `available_bytes < L +
   reserve`. An explicit request above the ceiling clamps to `H`; the sample
   cannot satisfy `H + reserve`, so such a request is always refused in
   `refuse` mode. An automatic (`auto`) budget skips this condition because
   the automatic policy already uses `min(available, 85% total)`.
2. **Host free floor.** Triggers when `free_percent < --host-min-free-percent`
   (default 15; 0 disables).
3. **Swap pressure.** Only when `swap_total > 0` and `free_percent < 25%`:
   triggers when `swap_used_percent >= 90` OR `swap_free_bytes <
   --host-min-swap-free-mb MiB` (default 256; 0 disables the second test).
   Nearly full swap with plenty of available RAM is not refused.

Decision per mode:

- `off`: `skipped`, no sample, no change.
- enabled and sample unavailable: `unavailable`; print `RES-W-HOST-MEMORY` and
  continue.
- no condition triggered: `pass`; launch normally.
- condition triggered and mode `warn`: decision `warn`; print
  `RES-W-HOST-MEMORY` with the reasons, record the event and launch the child
  normally (the application's exit status is unchanged).
- condition triggered and mode `refuse`: decision `refuse`; print
  `RES-E-HOST-MEMORY` with the reasons, do **not** spawn the child, and exit
  **73**. Warnings from `compute` (for example `RES-W-MEMORY-CLAMPED`) are
  still printed before the refusal. If `--resource-report` was requested, the
  record is still written with `result.exit_status = 73`, `result.code =
  "RES-E-HOST-MEMORY"`, empty/null child facts and the refusal in `events`; a
  report write failure prints `RES-E-IO` but the refusal status stays 73.

Examples (16 GiB host): a 64 MiB explicit limit with 6.4 GB available and 37%
free passes (required 576 MiB); a 1024 GiB request clamped to about 6.6 GB is
refused because 6.6 GB plus its 1.65 GB reserve exceeds available memory; an
available percentage below 15% is refused by the floor; the S33 shape (swap
above total, about 9% available) triggers the headroom, floor and swap
conditions together; 95% swap used with 50% available passes because the swap
condition needs low host memory too.

**Diagnostics and verbose output.** `--verbose` prints a second line after the
resource summary, before any warning/refusal:

```
themis-run: host_preflight mode=refuse decision=pass explicit_limit=true reserve_bytes=536870912 required_bytes=603979776 available_bytes=6425542656 free_bytes=1822736384 total_bytes=17179869184 free_percent=37% inactive_bytes=4325490688 compressor_bytes=3572252672 swap_total_bytes=3221225472 swap_used_bytes=1625358336 swap_free_bytes=1595867136 swap_used_percent=50% min_free_percent=15 min_swap_free_mb=256 reasons=none
```

`null` marks fields that were not sampled; `reasons=none` or the triggered
reasons separated by ` | `. Non-verbose runs stay silent except for the
`RES-W-HOST-MEMORY` warning or `RES-E-HOST-MEMORY` refusal. The warning and
refusal message is `host memory preflight warning|refused|unavailable
(mode=...): <reasons joined by '; '>`.

**Recommended Option A commands (incident prevention).** Wrap the serial
C0' -> C1 and C1 -> C2 compiles with the preflight in `refuse` mode together
with the RSS metric and the explicit cap (section 7 has the build seed step):

```sh
./compiler/target/release/themis-run \
  --memory-preflight refuse --memory-metric rss --memory-limit 2560MiB \
  --resource-report /tmp/themis-option-a/c0-to-c1.resources.json \
  /tmp/themis-option-a-compiler/option-a-compiler compile \
  selfhost/selfcontained/option_a/compiler.themis -o /tmp/themis-option-a/C1.macho

./compiler/target/release/themis-run \
  --memory-preflight refuse --memory-metric rss --memory-limit 3072MiB \
  --resource-report /tmp/themis-option-a/c1-to-c2.resources.json \
  /tmp/themis-option-a/C1.macho compile \
  selfhost/selfcontained/option_a/compiler.themis -o /tmp/themis-option-a/C2.macho
```

Substitute `3072MiB` for `2560MiB` in the first command for the higher C0'
cap. Run one heavy compile at a time: each wrapper takes its own snapshot, so
several wrappers launched together can all see the same free memory and
jointly oversubscribe the host. The preflight is a launch-time guard, not a
reservation.

**Limits of this guard.** It samples once at launch and does not monitor the
host while the child runs; another process can consume memory after the
sample, and the OS can still SIGKILL a child for memory or the host can still
swap. It applies only to programs launched through `themis-run` (a runtime
started directly, or VM/post/dist run without the wrapper, does not get it);
`host-runtime` keeps its own best-effort task-checkpoint pressure check
(section 6.2). The thresholds are heuristics, not a kernel or cgroup limit;
`refuse` does not reserve memory, does not change the child budget or the
watchdog and does not control kernel swap policy. An unavailable sample fails
open as stated above. The `auto`-budget path checks only the floor and swap
conditions, so on a host with many free pages an auto budget can still be
large. See section 12.1 for the full non-claims list.

## 4. Memory quota accounting

### 4.1 What is charged

All charges are against `allocation_capacity = B - overhead_reserve`.

| Class | Charged bytes | Released by | Error channel |
|---|---|---|---|
| Default heap allocation (`_themis_rt_alloc` with allocator 0) | Requested size, charged before the raw allocation | `_themis_rt_free(0, ptr, size, align)`; process finish | Implicit path fail-fast; explicit path `Result` |
| Arena/region allocation (allocator handle > 0) | Requested size | `_themis_rt_arena_destroy` credits every recorded allocation; process finish | Explicit via `std.mem.region.arena_allocate` |
| Host buffer | `cap` bytes allocated from `heap` (the request size; `len <= cap` is live bytes) | `_themis_rt_buf_release`; arena destroy when `heap` is an arena (the handle is invalidated); process finish | Producer return code mapped by stdlib |
| Output sink buffer (selfhost emitter) | 64 KiB `BufWriter` capacity per open sink | `_themis_rt_output_close`; process finish | `-1`/1 from the sink API |
| Runtime bulk buffers with an explicit size (for example a large host-side receive copy, a path/name conversion buffer, a resolver result copy) | The allocated capacity, charged before the copy | Freed at the end of the call or when the handle is released | Host call return code where one exists; otherwise fail-fast |
| Live task/thread overhead | Not charged as heap; covered by `overhead_reserve` (resident stack pages and bookkeeping), with worker stack reserve accounted by the scheduler sub-budget | Task/thread exit | Task admission (status 0) or thread cap |
| Small runtime bookkeeping (handle table, scopes, module metadata, process-args snapshot, capability tables) | Covered by `overhead_reserve`; large growth uses checked allocation | Process finish | None needed under the reserve; checked growth fails as implicit if it exceeds |

`overhead_reserve = clamp(B / 10, 2 MiB, 32 MiB)` covers the binary's static
data and code (not heap allocations at all), the runtime's small tables,
allocator metadata, thread-stack resident pages and allocator slack. It is
held back from the accounted capacity so that reaching `allocation_capacity`
does not itself drive the process to the OS limit.

`finish_runtime` releases all remaining arena allocations, host buffers and
output sinks and credits their bytes; it is idempotent, so a second call or a
process that ends through fail-fast has no accounting obligation left.
Arena-owned host-buffer handles are invalidated (removed from the handle
table) before their arena blocks are freed, in `arena_destroy` and in
`finish_runtime`; `_themis_rt_buf_len`/`_themis_rt_buf_copy`/`_themis_rt_buf_release`
then return `-1` and never read freed memory. Default-heap host buffers are
freed and credited per handle as before.

### 4.2 The tracker

The tracker is process-wide runtime state, alongside the existing runtime
tables. It holds:

- `limit_bytes` (effective `B`), `overhead_reserve_bytes`,
  `allocation_capacity_bytes`;
- `accounted_bytes` (live accounted bytes) and `peak_accounted_bytes` (the
  maximum seen, for the run record and tests);
- `reservations`: the live default-heap and arena allocations keyed by pointer,
  recording size and allocator handle, so a free credits exactly the recorded
  size, double free is a no-op and arena destruction credits each block once;
- `refusals`: counts of refused explicit allocations, implicit fail-fast
  attempts and host-buffer allocation failures;
- a `ledger` for live default-heap allocations, bounded by a declared maximum
  live allocation count (for example 1,000,000). Reaching the bound is treated
  as quota failure for explicit allocation and implicit fail-fast for implicit
  allocation, never as an unbounded table.

Charging happens **before** the raw allocation:

```
try_charge(size, explicit) ->
    if size > 0 and accounted_bytes + size <= allocation_capacity:
        accounted_bytes += size; return ok
    if explicit: refusals += 1; return refused
    else: implicit fail-fast (RES-E-MEMORY-QUOTA)
```

The charge is released if the raw allocation fails (for example the OS denies
the memory despite the budget) and the call takes the failure path for its
class. `rt_free` looks up the pointer in the reservation ledger; a valid entry
credits the recorded size and removes it; an unknown pointer remains a safe
no-op, preserving the current ABI contract. `arena_destroy` removes the arena
and credits every recorded allocation. `buf_release` credits `cap` and frees
the block. `finish_runtime` credits everything still listed.

Accounting is approximate in one direction only: the reserve is sized to cover
the unaccounted categories, and over-estimation leaves memory unused rather
than oversubscribing. The wrapper watchdog gives a second, footprint-based
bound on the whole process family.

### 4.3 Explicit allocator APIs return errors

The explicit language surface already returns `Result<_, Text>`:

- `std.mem.allocator.allocate(heap, size, align)`:
  `STD-E-MEM-02` for an invalid alignment (unchanged, checked before the host);
  `STD-E-MEM-01` for a non-positive size, an unknown allocator handle, quota
  refusal or OS allocation failure;
  `ok(ptr)` on success. `release` remains `ok(unit)` for a valid alignment and
  `err("STD-E-MEM-02")` otherwise; freeing an unknown pointer is a no-op.
- `std.mem.region.arena_allocate(handle, size, align, capacity)`:
  `STD-E-MEM-03` for handle 0 or a dead handle (the host status distinguishes
  this from exhaustion);
  `STD-E-MEM-02` for an unsupported alignment;
  `STD-E-MEM-01` for a non-positive size, quota refusal or OS failure on a live
  arena;
  `STD-E-MEM-04` when the declared capacity is exceeded (the existing stdlib
  check, before the host call);
  `arena_create` returns `STD-E-MEM-01` for an invalid scope or a host refusal;
  `arena_destroy` returns `STD-E-MEM-03` for handle 0.

A quota refusal on an explicit call does not terminate the process. It is
`err("STD-E-MEM-01")` and the program decides what to do; the charge is not
kept. A program may allocate, handle `STD-E-MEM-01`, release other blocks or
arenas, and continue. This is the difference between the explicit and implicit
paths and the reason two ABI entry points are needed (section 5.2).

### 4.4 Host buffers and arenas

Host-buffer producers take an allocator handle `heap` and allocate the
receive/read `cap`. Their allocation is charged like any other allocation from
that handle and is released by `_themis_rt_buf_release` or process finish. On
quota refusal or allocator failure the producer does not create a handle; it
returns **`-11` (`HOST-E-RESOURCE`)**, the host resource status published in
ABI 0.6.0 and confirmed not to collide with any direct-into ordinal (direct-into
rows use `-1`, `-3`, `-4`, `-5`, `-6`, `-10`). The standard-library read error
mappings (`fs_error_code`, `net_error_code`, `tls_error_code`, `dns_error_code`,
`proto_error_code` and the server mapping) map `-11` to `STD-E-MEM-01`; the
zero-copy workstream implements those mappings and keeps the existing
host-buffer producers and accessors as the allocation-backed fallback. The
direct-into reads (`net_recv_into`, `net_udp_recv_into`, `fs_read_into`,
`fs_dir_name_into`, `net_resolve_addr_into`) borrow the caller buffer, allocate
nothing and call no allocator on the direct path; they return `-11` only on a
provider or host resource failure. Existing producers keep their existing
codes for non-positive or oversized requests; the allocation charge and
release behaviour do not depend on which producer path is used.

Arena-owned host buffers share the arena lifetime: `arena_destroy` invalidates
every host-buffer handle whose `heap` is that arena before freeing the arena
blocks, and `finish_runtime` does not separately free an arena-owned buffer
(the arena cleanup frees and credits it). A handle that is still live when its
arena is destroyed is therefore unknown afterwards (`buf_len`, `buf_copy` and
`buf_release` return `-1`); the runtime never reads or copies the freed block.
The regression checks in `tests/resources.rs`
(`memory_budget_ledger_and_checked_allocator_statuses`) read the stale handle
after `arena_destroy` and cover `finish_runtime` invalidation too.

The direct-into file read `_themis_rt_fs_read` enforces the same closed
`1..=1_048_576` capacity bound stated in the ABI direct-into convention:
zero, negative and larger lengths (and a non-positive buffer pointer) return
`-4` before any read, so no partial read or file-offset advance occurs. The
`std.fs.file/file_read_into` mapping already bounds its `text_len` to
`1..=1048576` before the host call; direct ABI callers now get the same bound
from the host. The other direct-into reads keep their documented bounds
(`1..=1_048_576` for network/UDP, any positive capacity for DNS/directory
names).

Arena handles do not enforce a capacity at runtime today: `arena_create`
ignores `size_hint` and `std.mem.region.arena_allocate` performs the declared
`capacity` check in Themis. The design keeps that split: runtime accounting
charges actual allocations and releases them at arena destroy; per-arena
capacity remains a stdlib-level check (`STD-E-MEM-04`). Enforcing `size_hint`
as an arena cap at the runtime, and using it as an admission reservation, is a
later increment; it would need a per-arena limit field and a new status for
"arena capacity exceeded". `size_hint` is currently recorded nowhere; the API
contract says it is ignored.

### 4.5 What is not accounted

- Static code and data, the Mach-O image, the runtime's own `.bss`/`.data` and
  the kernel's mapped pages: covered by the overhead reserve and the 15
  percent headroom.
- Unavoidable allocator metadata and fragmentation inside the OS allocator:
  covered by the reserve and the watchdog grace.
- Rust `std` allocations made outside the runtime's own allocation wrappers
  (interpreter values, `Vec`/`String` growth inside runtime internals, TLS and
  DNS library internals, the process-argument snapshot): covered by the
  overhead reserve up to its size; beyond it they are the declared residual in
  section 6.4. Until a budget-aware global allocator or process isolation
  covers them, they can still hit the OS allocator and abort the process; the
  wrapper watchdog and the 85 percent cap contain the system impact, and the
  process may die with SIGABRT instead of a clean 70.
- Child processes started by the application through `process_control`: they
  are separate processes with their own optional runtime policy; the wrapper
  watchdog samples the direct child only. Their memory is not charged to the
  parent's quota. A program that starts non-Themis child processes is outside
  the quota guarantee.
- Stack memory beyond resident pages; stack overflow is a separate failure
  (section 6.4).

## 5. Explicit errors versus implicit fail-fast

### 5.1 Decision

- **Explicit allocation APIs return errors.** They have a language error
  channel (`Result<_, Text>` with `STD-E-MEM-*`) and must not terminate the
  process on quota refusal or allocation failure.
- **Implicit allocations fail fast cleanly.** A generated text/bytes operation,
  a generated `alloc`, or runtime-internal growth has no error channel at its
  call site. Returning 0 to generated code would let it write through a null
  pointer (the current emitter does not check the return), and letting the OS
  allocator abort or the machine swap is the failure the owner asked to
  remove. The runtime instead writes a diagnostic and exits with status 70
  (memory) or 71 (CPU budget) before touching a null pointer.

### 5.2 ABI split: two entry points

The existing `_themis_rt_alloc(allocator, size, align) -> i64` is used by both
paths today: generated code calls it for implicit allocations, and
`std.mem.allocator` / `std.mem.region` bind it for explicit allocations.
Without a distinction the runtime cannot return an error for one caller and
fail fast for the other. The design adds one explicit entry point and gives the
existing symbol the implicit contract:

| Symbol | Callers | Contract on quota/exhaustion |
|---|---|---|
| `_themis_rt_alloc(allocator, size, align) -> i64` | Generated code (text/bytes/alloc/region helpers); implicit path only after rebinding | Never returns 0: returns a valid pointer or performs the implicit fail-fast (diagnostic + exit 70). Invalid size/alignment and unknown allocator are programming errors for generated code and also fail fast with `RES-E-ALLOCATION-FAILED` rather than returning 0, because generated code cannot handle 0 |
| `_themis_rt_alloc_checked(allocator, size, align) -> i64` (new) | `std.mem.allocator.allocate`, `std.mem.region.arena_allocate`, host-buffer producers, explicit runtime callers | Positive return is the allocated pointer. A negative return is a closed status: `-1` invalid arguments (size <= 0, unsupported alignment, layout error), `-2` quota refused or OS allocation failed, `-3` unknown or dead allocator handle. `0` is never returned and is treated as failure by callers. Never terminates the process |

The checked symbol keeps the three-`i64`-parameter, `i64`-result shape of the
existing allocator row, so the `rt_alloc_raw` intrinsic in
`std.mem.allocator` and `std.mem.region` keeps its signature and only its host
binding changes from `themis_rt_alloc` to `themis_rt_alloc_checked` (the Themis
binding table requires the declared signature to match; an out-pointer status
parameter would have required a pointer surface the language does not have).
Negative statuses follow the convention of the other host rows.
`std.mem.allocator` maps any non-positive return to `STD-E-MEM-01` (the
stdlib's own prechecks already report `STD-E-MEM-02` for an invalid alignment
and `STD-E-MEM-01` for a non-positive size before the call, so the host
negative statuses are the defensive fallback); `std.mem.region` maps a positive
return to `ok(ptr)`, `-3` to `STD-E-MEM-03` and every other non-positive return
to `STD-E-MEM-01`. `rt_free` and `arena_destroy` keep their existing
signatures; no checked free is needed because release cannot fail on a live
block and unknown pointers are no-ops.

**ABI 0.6.0 status and the final symbol count.** ABI artifact 0.6.0 is
published with the closed host runtime symbol set of THEMIS-ABI-001 section
3.4 extended from **61 to 69 published symbols**. The eight additive symbols
are the four direct-into zero-copy read symbols (`_themis_rt_net_recv_into`,
`_themis_rt_net_udp_recv_into`, `_themis_rt_net_resolve_addr_into`,
`_themis_rt_fs_dir_name_into`), the explicit checked-allocation symbol
`_themis_rt_alloc_checked(allocator, size, align) -> i64` of this design, and
the three output-sink symbols (`_themis_rt_output_open_path`,
`_themis_rt_output_append`, `_themis_rt_output_close`) that the selfhost
workstream previously carried as bootstrap-private symbols and that are now
published in the same 0.6.0 batch (lead decision after the first 0.6.0
publication had counted 66). There is no separate private/bootstrap count in
the closed set: **69 published symbols (61 -> 69)**, and the binding list
`HOST_SYMBOLS` has 69 entries. The `_themis_rt_alloc_checked` row was published
by the zero-copy workstream (commits `ddff3fc` and `bb5210e`) with exactly the
contract above; the output-sink rows and the 69 count are added to
`spec/abi/themis-abi-arm64.md` by the selfhost/lead workstream, which owns that
file and which this note does not edit. The binding layer is bumped to 0.6.0
in the first host-runtime slot: `BINDINGS_ABI_ARTIFACT_VERSION = "0.6.0"`,
`std/host-bindings.json` `abi_artifact_version = "0.6.0"`, `HOST_SYMBOLS` with
69 entries (the list grows from 64 to 69 by adding the five new runtime
symbols - four direct-into plus `_themis_rt_alloc_checked`; the three
output-sink names were already in the list and are now published in the closed
69), and the synthetic harness manifest literal at
`tests/stdlib/harness/tests/harness_integration.rs:1770` moves from `"0.5.0"`
to `"0.6.0"` with its symbol-count assertion moved from 66 to **69**. The full
list of files is in section 9.1; `spec/abi` is not edited by this note.

**Allocator bindings in the standard library (lead decision: option A).**
`themis_rt_alloc` is bound in five modules: `std.mem.allocator`,
`std.mem.region`, `std.core.collections`, `std.fs.file` and
`std.crypto.random`. The first host-runtime slot rebinds all five
`rt_alloc_raw` intrinsics to `_themis_rt_alloc_checked` and makes the minimal
check changes in the three non-`std.mem` modules so a negative status is never
used or freed:

- `std.mem.allocator`: any non-positive result -> `STD-E-MEM-01` (section 4.3).
- `std.mem.region`: `-3` -> `STD-E-MEM-03`, every other non-positive result ->
  `STD-E-MEM-01`.
- `std.core.collections` (`seq_push`, `map_put` and the other allocation
  sites): `ptr eq 0` failure checks become `ptr le 0` (a negative status is not
  a live pointer), and the `(ptr ne 0)` free guards become `(ptr gt 0)`; a
  failed allocation keeps returning the module's existing `STD-E-COR-02`.
- `std.fs.file` (`file_read`): `buf ne 0` becomes `buf gt 0`; allocation
  failure keeps returning `STD-E-FS-04`.
- `std.crypto.random` (`rand_bytes`): `buf ne 0` becomes `buf gt 0`;
  allocation failure keeps returning `STD-E-CRY-03`.

Generated code keeps calling `_themis_rt_alloc` and therefore keeps the
implicit fail-fast path; only the explicit stdlib allocation callers move to
the checked error-returning path. The zero-copy workstream leaves these five
`rt_alloc_raw` bindings/checks to this slot and only adds its read bindings on
top.

Alternatives considered:

- **Return 0 from `_themis_rt_alloc` and add null checks in the LLVM emitter.**
  This avoids a new symbol but requires emitter changes at every generated
  allocation site, has no place to carry an error code to explicit callers
  (an arena dead-handle vs quota refusal would still be conflated), and turns
  an implicit allocation failure into a trap path that still needs a clean
  diagnostic. It also pushes the distinction into the backend rather than the
  runtime that owns the budget. Rejected as the primary mechanism; the
  emitter's current unchecked use of `themis_rt_alloc` is a reason the implicit
  contract must fail fast, not a reason to leave it returning 0.
- **One symbol with a thread-local "checked mode" flag set around explicit
  calls.** Saves a symbol but makes the same C-ABI function behave differently
  by hidden state, which is fragile across FFI and host calls that allocate
  internally. Rejected.
- **A status out-pointer as a fourth parameter.** Avoids negative statuses but
  would change the intrinsic signature and require a pointer surface the
  Themis binding model does not have for `rt_alloc_raw`. Rejected in favour of
  negative statuses on the same three-parameter shape.
- **Let the OS allocator fail (abort) and catch it with a signal handler or
  `catch_unwind`.** Rust allocator failure aborts and is not unwind-safe; a C
  signal handler cannot produce a clean Rust-level error. Rejected; the
  residual is stated in 6.4 instead.

### 5.3 Implicit fail-fast path

When an implicit allocation cannot be charged or the OS allocation fails:

1. The tracker lock is released before the fail-fast call (the decision is made
   in `try_charge`, which returns; no budget guard is held). In the arena path
   the runtime handle-table lock is still held, but the fail-fast diagnostic
   does not take that lock or any other runtime lock.
2. Set the `FAILING` atomic marker. The R1 implementation exits immediately
   after writing the diagnostic, so a second fail-fast path is not reached in
   practice; `_exit` hardening for concurrent double failure remains a residual.
3. Write one diagnostic line to stderr with `std::io::stderr` and `write_fmt`
   (formatted arguments, no `format!` heap allocation), for example
   `themis-runtime: RES-E-MEMORY-QUOTA: implicit allocation of 8388609 bytes refused: accounted 8388611 of capacity 14680064 (limit 16777216 bytes)\n`.
   Invalid implicit arguments (size/alignment/layout/unknown allocator) use
   `RES-E-ALLOCATION-FAILED` with the same status 70.
4. Flush stderr and `std::io::stdout()` before exiting; the native implicit
   fixture proves a line written to stdout before the failing `text_concat` is
   preserved. Open file output sinks are not flushed on this path; their bytes
   remain buffered in the process and are not claimed preserved.
5. Terminate with `std::process::exit(70)` (memory) or `exit(71)` (CPU budget).
   This is an ordinary exit status, not a signal: wrapper and shell observe
   70/71, `wait4` shows a normal exit, and no core dump is produced.

A runtime that cannot write to stderr still exits 70/71; the status is the
contract, the line is the diagnostic.

CPU budget fail-fast uses the same one-shot path with code
`RES-E-CPU-BUDGET` and status 71; it is triggered at checkpoints (section 5.4)
when observed CPU time exceeds `cpu_budget_us`, and the diagnostic reports the
observed and configured microseconds.

The wrapper watchdog prints the same code family from the parent side:
`themis-run: RES-E-MEMORY-QUOTA: application exceeded the memory budget of
... bytes (metric=footprint observed=... bytes; resident=... bytes,
footprint=... bytes); terminated by the wrapper watchdog`. The selected metric
is named (`footprint` by default or `rss` with `--memory-metric rss`), and both
resident and footprint samples are included so a footprint/RSS divergence is
visible. The runtime is expected to fire first; the wrapper line means the
runtime did not (or could not) and is evidence of a quota or accounting gap.

### 5.4 CPU budget and rate

`cpu_budget_us` is absolute total CPU time (user + system) across all threads of
the application process, measured by the runtime from `getrusage(RUSAGE_SELF)`
(macOS and Linux) or `CLOCK_PROCESS_CPUTIME_ID`; no per-thread attribution is
needed. It is checked:

- at `_themis_rt_task_checkpoint` and task spawn/join/cancel/deadline calls;
- at the start of host calls that can block or allocate (a cheap check of a
  cached CPU reading, refreshed at most every 10 ms);
- by the runtime's monitor/helper thread, which wakes at a fixed interval (for
  example 50 ms), reads CPU time and, when the budget is exceeded, performs the
  fail-fast itself.

`themis-run` additionally sets `RLIMIT_CPU` on the child when a budget is
configured: soft limit `ceil(cpu_budget / 1 s)`, hard limit soft + 1 s. It is a
backstop for loops that never reach a checkpoint. SIGXCPU is mapped by the
wrapper to exit 71 with `RES-E-CPU-BUDGET`; the runtime primary path normally
fires first. Because `RLIMIT_CPU` has one-second granularity, a budget below
one second is backed by a one-second soft limit; the runtime checkpoints
enforce the sub-second budget in practice.

`cpu_rate_percent` is a cooperative rate ceiling: at checkpoints the runtime
compares process CPU time with `rate / 100 * C_total * elapsed_wall_time` and,
when ahead, sleeps in short bounded increments (for example 1 to 5 ms) before
continuing. It never raises the worker/task cap. It cannot preempt a loop that
does not reach a checkpoint; such a loop is bounded by the worker cap (and by
the absolute CPU budget when configured, through the monitor and SIGXCPU).
Rate throttling is best effort and is not claimed as a hard real-time cap.

R2 implementation notes (native host runtime):

- `resources.rs` reads process CPU time from `getrusage(RUSAGE_SELF)` (fallback
  `CLOCK_PROCESS_CPUTIME_ID`); the upstream `proc_pid_rusage` CPU note applies
  to the wrapper's cross-process sampling, not to this in-process reader. The
  absolute budget compares process-lifetime CPU with `cpu_budget_us`, matching
  the wrapper's `RLIMIT_CPU` backstop.
- `themis_rt_task_checkpoint` and task spawn/join/cancel/deadline call
  `cpu_checkpoint` (budget check, then rate throttle). `rt_alloc`,
  `rt_alloc_checked`, `output_append`, file and network I/O and TLS handshake
  call `cpu_check_cached` (budget check only, reading refreshed at most every
  10 ms). A `themis-resource-monitor` thread with a 128 KiB stack wakes every
  50 ms when a budget is configured; it is the second fixed runtime thread in
  `FIXED_THREADS = 2`.
- Fail-fast writes `themis-runtime: RES-E-CPU-BUDGET: process CPU time <obs>
  microseconds exceeded the configured budget of <budget> microseconds
  (detected at <checkpoint|host call|monitor>)` to stderr, flushes stderr and
  stdout and exits 71 (a normal exit, no signal).
- The canonical `THEMIS_RESOURCE_CPU_BUDGET_US` value must be a positive
  decimal microsecond count; `auto`, empty or absent mean no absolute cap. An
  explicit `0` (or negative/malformed value) is rejected at configuration time
  with `RES-E-CPU-BUDGET-FORMAT` and exit 2. The wrapper writes `auto` when the
  effective budget is zero (section 3.2); internal `Effective`/run records
  keep numeric `0` for no cap. Scheduler config mirrors the resource manager's
  effective `jobs`, `max_tasks`, `max_threads` and `total_cores`/`usable_cores`
  whenever any shared `THEMIS_RESOURCE_*` variable (including only
  `TOTAL_CORES`/`USABLE_CORES`) is present, so the two views cannot diverge.
- Rate allowance uses CPU time since CPU-accounting initialization against
  `rate / 100 * THEMIS_RESOURCE_TOTAL_CORES * elapsed wall`; sleep steps are
  clamped to 1..=5 ms and one checkpoint call caps catch-up at 100 ms
  (`throttle_capped` counter). `resources::cpu_snapshot()` reports budget,
  rate, total cores, observed CPU, baseline delta, elapsed wall, allowance,
  check/throttle counters, monitor state and reader source. The scheduler
  mirrors `cpu_budget_us`, `cpu_rate_percent` and `cpu_total_cores` in
  `SchedulerStats`; `scheduler::tests` and `tests/runtime-tasks/README.md`
  record the CPU and admission evidence.

### 5.5 Error codes

Runtime-side resource diagnostics use the `RES-E-*`/`RES-W-*` family from the
compiler resource manager, extended for the application runtime:

| Code | Where | Meaning |
|---|---|---|
| `RES-E-MEMORY-QUOTA` | runtime stderr; wrapper watchdog; exit 70 | Implicit allocation quota exceeded (runtime) or wrapper memory watchdog terminated the application |
| `RES-E-MEMORY-TOO-LOW` | wrapper before spawn, or runtime startup; exit 70 | Default or effective budget below 16 MiB |
| `RES-E-MEMORY-RANGE` | wrapper/config/env validation; exit 2 | Explicit memory value below the minimum |
| `RES-E-ALLOCATION-FAILED` | runtime internal / implicit path; exit 70 | OS allocation failed (including an implicit request that passed the quota but could not be satisfied) or a generated-code invalid allocation; explicit callers receive `STD-E-MEM-01` instead |
| `RES-E-CPU-BUDGET` | runtime checkpoint/monitor, wrapper SIGXCPU/watchdog; exit 71 | CPU-time budget exceeded |
| `RES-E-HOST-MEMORY` | wrapper preflight (`--memory-preflight refuse`); exit 73, no child | Requested limit plus reserve, the host free-memory floor or swap pressure makes launch unsafe; see section 3.6 |
| `RES-W-HOST-MEMORY` | wrapper preflight warning (`warn` mode, or `refuse` mode with an unavailable sample); record event | Host headroom is unsafe (or could not be sampled); the child is launched unchanged |
| `RES-W-MEMORY-CLAMPED` | wrapper warning; record | Explicit memory above `H` clamped |
| `RES-W-JOBS-CLAMPED` | wrapper warning; record | Auto jobs clamped to fit an explicit `--threads` or `--tasks` |
| `RES-W-DETECTION-FALLBACK` | wrapper warning; record | Core or memory detection fell back |
| `RES-W-SIGNAL-FORWARDED` | wrapper record event | Wrapper forwarded SIGINT/SIGTERM/SIGHUP to the application group |
| `RES-E-APP-SIGNAL` | wrapper; exit 128 + signal | Application died from a signal not mapped to a resource status |
| `RES-E-SPAWN` | wrapper; 126/127 | Program could not be executed |
| `RES-E-USAGE`, `-DUPLICATE`, `-JOBS-RANGE`, `-TASKS-RANGE`, `-THREADS-RANGE`, `-MEMORY-FORMAT`, `-CPU-BUDGET-FORMAT`, `-CPU-RATE-RANGE`, `-CONFIG` | wrapper/config/env; exit 2 | Validation errors (see section 3) |
| `RES-E-IO` | wrapper; exit 1 | A requested run record cannot be written |

Explicit allocation errors remain the stdlib `STD-E-MEM-*` codes of
THEMIS-STDLIB-001 section 3.3: `STD-E-MEM-01` allocation failed,
`STD-E-MEM-02` invalid alignment, `STD-E-MEM-03` handle no longer live,
`STD-E-MEM-04` region capacity exceeded. The runtime resource codes are driver
and environment diagnostics, not source diagnostics with source spans; they are
emitted by the wrapper/runtime and do not change the diagnostics registry. If
the registry later decides to publish a `resource` category, these codes are
the candidates; that is an open decision (section 12) and not required for the
runtime to use them.

`RES-E-TASK-LIMIT`/status 72 is reserved for a future hard thread/task
admission exit; in this design task and thread limits refuse admission by
returning status 0 from `task_spawn` (the existing contract, mapped by the
stdlib to its task failure code) and do not exit the process. The wrapper
preserves 72 if an application returns it.

## 6. Safe no-crash and no-swap semantics

### 6.1 Layers, in order

1. **Policy headroom.** Budget at most 85 percent of total RAM and at most
   available RAM; overhead reserve held back; worker count capped at 85 percent
   of total online cores and usable cores. The application is given less than
   the machine has, and the runtime fails at the budget before the machine
   reaches its limit. The optional `--memory-preflight refuse` launch guard
   (section 3.6) adds a fresh host-memory/swap check before spawn and declines
   to launch (exit 73) rather than adding a child to an already loaded host.
2. **Charge before allocate and explicit error results.** Every accounted
   allocation is checked before the OS allocator is called. Explicit callers
   get `STD-E-MEM-01`/`-03`/`-04`; no process termination.
3. **Implicit fail-fast.** Generated and runtime-internal allocations that have
   no error channel exit 70/71 with a diagnostic before dereferencing a null
   pointer, writing to a half-initialised buffer or letting the Rust allocator
   abort.
4. **Runtime monitor.** A small helper thread (or checkpoint sampling) watches
   CPU time and, where implemented, available system memory and swap activity:
   if available memory drops below an emergency floor while the process is at
   its budget, or CPU exceeds the absolute budget, it triggers the same
   fail-fast. This is best effort; the wrapper watchdog is independent of it.
5. **Wrapper watchdog and OS backstop.** `themis-run` samples the direct
   child's resident size and physical footprint every 20 ms (macOS
   `proc_pid_rusage(RUSAGE_INFO_V4)`: `ri_resident_size` and
   `ri_phys_footprint`; Linux `/proc/<pid>/status` `VmRSS` for both) and
   terminates the application process group (SIGTERM, then SIGKILL after
   150 ms) when the **selected metric** exceeds `B + max(32 MiB, B / 10)`, or
   when sampled CPU exceeds `cpu_budget_us + 250 ms`; memory termination maps
   to exit 70, CPU to 71. The default metric is `footprint` (application
   safety); `--memory-metric rss` selects `ri_resident_size` for cases where
   macOS `phys_footprint` is much larger than RSS (the Option A C0' false-kill
   case in section 7). Both samples are still recorded in the run record
   (`child.resident_bytes`/`footprint_bytes` and `watchdog.*`), and the selected
   metric is named in the report and diagnosis. `RLIMIT_CPU` (one-second
   granularity) is set on the child when an absolute CPU budget is configured.
   `RLIMIT_AS` is not set by default: on macOS it is a poor proxy for
   unified/compressed memory and can turn a quota failure into an abort; it
   remains an optional future Linux backstop. The wrapper samples the direct
   child only; selecting RSS does not widen that scope.
6. **OS limits inherited from the environment.** A cgroup memory limit or an
   external `ulimit` still applies; the runtime detects cgroup limits for its
   policy and does not try to raise or bypass them.

### 6.2 Swap-thrash avoidance

The manager cannot control the kernel's swap policy and does not claim to. It
keeps the process family within `min(available, 85 percent of total)` and
reserves headroom so the kernel is not driven to swap the application's working
set. Swap is never counted as available; the wrapper records `swap_used_bytes`
when the OS exposes it. Task-42 implements a best-effort runtime pressure
check in `host-runtime/src/resources.rs`: from the task CPU checkpoint path,
at most every 250 ms while an explicit memory budget is configured and
accounted bytes are at least 75 percent of capacity, it samples available
memory (`detect_memory`) and swap used (macOS `sysctl vm.swapusage`, Linux
`/proc/meminfo` `SwapTotal - SwapFree`); available below
`max(32 MiB, 5 percent of total)` or swap growth above
`max(1 MiB, 1 percent of total)` since the first sample fails fast with
`RES-E-MEMORY-QUOTA` and exit 70 before continuing to thrash. The decision is
unit-tested (`memory_pressure_decision_is_bounded`); it is not exercised by a
real low-system-memory test (which would destabilize the test host) and is
best effort: allocation-only loops without task checkpoints and other runtimes
(VM/post/dist) do not sample system pressure. A sufficient budget set by the user above available
memory is clamped to `H`, so the user cannot ask the manager to rely on swap.
External processes can still consume swap independently; that is outside the
process family's control.

The S33 follow-up `--memory-preflight` guard (section 3.6) is the wrapper-level
launch check for that host-wide exposure: in `refuse` mode it samples available
host memory and swap before spawning and exits 73 without a child when the
explicit limit plus reserve does not fit, available memory is below the
configured floor, or swap is nearly exhausted while host memory is low. It is
off by default, takes one snapshot at launch and does not monitor the host
afterwards; it is not a substitute for the per-child budget/watchdog, and the
kernel can still SIGKILL a child for memory.

### 6.3 Cleanup

- Implicit fail-fast flushes standard output and open output sinks only where
  doing so cannot deadlock or allocate; the exit is immediate after the
  diagnostic. Destructors are not run (a process exit path); resources are
  reclaimed by the OS, and arena/host-buffer state disappears with the process.
  The application does not get a partial-cleanup guarantee beyond what it wrote
  before the failing operation; output before the failing allocation remains in
  the stream.
- Explicit allocation failure has no hidden side effects: the failed charge is
  rolled back, the ledger entry is not added, and the caller sees the error.
  The caller can release and continue.
- Task/thread admission refusal (`task_spawn` returns 0) leaves the caller's
  scope state unchanged in the same way as today's other refusal causes; the
  scheduler design owns how the scope reports it.
- The wrapper reaps the child, sends remaining signals to the process group,
  and writes the run record even when the application fails or the watchdog
  fires (if a report path was requested). It leaves no grandchildren of its
  own; an application's own child processes are its responsibility.
- The run record's `--resource-report` write failure while the application
  exited 0 is `RES-E-IO`, exit 1; other exit statuses are preserved.

### 6.4 Declared residual failures (not claimed as fixed)

- **Unaccounted Rust allocations can still abort.** Rust `Vec`/`String` growth
  and library internals outside the runtime's allocation wrappers use the
  default allocator; an OS failure there aborts the process (SIGABRT) instead
  of a clean 70. The overhead reserve, 85 percent budget, `std.mem` checked
  paths and the wrapper watchdog bound the machine impact, not the clean exit.
  Closing this needs a budget-aware global allocator or process-per-unit
  isolation, which is an R2/R3 item (sections 9 and 11); the design does not
  claim it in R1.
- **OS OOM killer and external memory pressure.** The kernel may kill the
  application (SIGKILL, status 137) or another process before the runtime's
  quota fires, for example when other processes take the memory after the
  snapshot. The wrapper reports the signal with a hint; it cannot convert an
  arbitrary SIGKILL into a clean 70.
- **Stack overflow** in the runtime or application is a native stack fault, not
  a heap quota event; it is not converted to 70/71. Worker stack sizes are
  fixed and the parser/runtime recursion limits govern their use.
- **CPU budget is check-pointed and backstopped, not preemptive.** A loop that
  never reaches a checkpoint and never triggers the monitor/RLIMIT_CPU can run
  past a sub-second budget until a checkpoint, the monitor interval or the
  one-second `RLIMIT_CPU` soft limit. `cpu_rate_percent` can only slow
  checkpoint-reaching work.
- **Per-allocation overhead/allocator slack** can make the process footprint
  exceed accounted bytes by the reserve and fragmentation; the wrapper grace
  and the budget choice absorb the normal case.
- **Child processes** started by the application are outside the parent quota;
  only the direct child is sampled by the wrapper.
- **No guarantee against swap** from other processes or kernel policy; see 6.2.
- **Non-macOS/non-Linux targets** have no detection in this increment and fall
  back to 1 worker and 128 MiB.

## 7. The `themis-run` wrapper (implemented)

`compiler/crates/runner` is a std-only crate: library `themis_runner`, binary
`themis-run`, and a small test fixture binary `themis-run-probe`. The probe
reads the environment contract, echoes arguments, sleeps, allocates, burns CPU,
exits with a chosen status or aborts; it is a fixture, not an application.

What is implemented now:

- `error.rs`: `RunnerError` with codes and exit statuses; memory quota 70, CPU
  budget 71, task limit 72 reserved, host-memory preflight 73, usage 2, I/O 1.
- `detect.rs`: macOS Apple Silicon probes (`sysctlbyname` for cores, memory,
  page size; `host_statistics64` `HOST_VM_INFO64` with the 416-byte
  `vm_statistics64` buffer and fixed field offsets; `getloadavg`;
  `vm.swapusage`), Linux `/proc` and cgroup v1/v2 parsing, pure parsers for
  CPU lists, `cpu.max`, cgroup v1 CPU quota, `/proc/meminfo`, memory limits and
  cgroup paths, conservative fallback. Unit tests cover the parsers and live
  bounds.
- `host_memory.rs`: fresh host-memory sampling for the preflight (macOS
  `sysctl`/`host_statistics64`/`vm.swapusage` with `free`/`inactive`/
  `purgeable`/`compressor` page counts; Linux `/proc/meminfo` `MemTotal`,
  `MemAvailable`, `MemFree`, `SwapTotal`, `SwapFree`), percentage helpers and
  `None` when unavailable; `preflight.rs`: the launch-time policy of section
  3.6 (explicit headroom plus 512 MiB/25% reserve, free-percent floor, swap
  pressure, `warn`/`refuse` decisions, diagnostics and verbose line).
- `policy.rs`: the exact formulas of section 2.2, range validation, clamps and
  warnings, size and duration parsers, golden jobs table, memory formula,
  fallbacks, thread/task cross-checks and overhead reserve.
- `env.rs`: the nine `THEMIS_RESOURCE_*` runtime contract names plus the
  wrapper-only ambient `THEMIS_RESOURCE_MEMORY_METRIC` and
  `THEMIS_RESOURCE_HOST_PREFLIGHT` selectors, ambient
  snapshot reading and validation, effective pair rendering, removal of stale
  contract values and scheduler alias emission (`THEMIS_RUNTIME_WORKERS`,
  `_TASK_QUEUE`, `_TASK_MEMORY`).
- `flags.rs`: the section 3.1 grammar, pass-through rule, `--`, duplicates,
  `auto` presence semantics, `--memory-metric rss|footprint`,
  `--memory-preflight off|warn|refuse`, `--host-min-free-percent`,
  `--host-min-swap-free-mb`, help/version and exit-2 validation errors.
- `config.rs`: flat JSON parser, the eight keys (including `memory_metric` and
  `host_memory_preflight`), unknown-key and shape rejection.
- `record.rs`: `themis.runtime_resources.v1` rendering and writing (`-` to
  stderr), including the additive `requested.host_memory_preflight` and
  `preflight` fields.
- `run.rs`: precedence merge (flags, environment, config, policy), spawning in
  a new process group, environment application, stdio inheritance, exit-status
  mapping, signal forwarding, watchdog, report writing, and the preflight
  sample/evaluate/warn/refuse step before any spawn.
- `sys.rs`: Unix signal handling/forwarding, `RLIMIT_CPU` child setup, child
  sampling (`proc_pid_rusage` `RUSAGE_INFO_V4` on macOS: user time at offset
  16, system time at 24, resident size at 64, footprint at 72; Linux `/proc`
  `VmRSS` for both fields), and the selected-metric helper (footprint with
  resident fallback when footprint is zero/unavailable; RSS uses resident only).

Measured on the reference machine (10 logical CPUs, 16 GiB): the default is 8
workers, 10 threads, 72 live-task capacity, `min(available, 13.6 GiB)` memory,
CPU rate 85, no absolute CPU budget. `cargo test -p themis-runner` passes the
crate unit tests and the black-box wrapper tests (section 10.1) at the time of
writing.

Wrapper limits and choices worth stating:

- **Memory watchdog on macOS** `proc_pid_rusage` footprint works in the
  reference environment (a 96 MiB allocation under a 32 MiB budget is killed
  with status 70 and `RES-E-MEMORY-QUOTA`). The default footprint metric is
  preserved for application safety. Because `phys_footprint` can be ~2-3x RSS
  on the Option A C0' compiler (about 4.06 GB footprint vs 1.26 GB RSS; the
  hard ceiling also clamps a 4096 MB request to the machine ceiling), a run
  that must be capped by resident memory uses `--memory-metric rss` (or
  `THEMIS_RESOURCE_MEMORY_METRIC=rss`). The watchdog then compares
  `ri_resident_size` against the same `B + max(32 MiB, B / 10)` threshold and
  reports both resident and footprint in the run record. Selecting RSS does not
  change the budget, clamp, exit statuses or sampling scope; it only switches
  which of the two samples is compared and used for `observed_bytes`/
  `peak_rss_bytes`. The CPU fields of
  `proc_pid_rusage` on the reference macOS environment report far less CPU time
  than `wait4`/`getrusage` (a busy 800 ms probe reads about 16 ms of
  `ri_user_time`), so the wrapper does not rely on live rusage CPU for its CPU
  backstop; it relies on `RLIMIT_CPU` and the runtime checkpoints instead. Live
  `/proc` CPU on Linux is used as a secondary trigger.
- `RLIMIT_CPU` has one-second granularity: a `--cpu-budget 100ms` run is
  backstopped at a one-second soft limit; the runtime is expected to enforce
  the sub-second value at checkpoints once it honours the contract.
- The wrapper samples only the direct child, not its descendants.
- `--memory-limit` below the minimum is a usage error; a default derived below
  the minimum is `RES-E-MEMORY-TOO-LOW` (exit 70), and an explicit value above
  the hard ceiling is clamped with a warning.
- The wrapper does not enforce the memory quota inside the application; before
  the host-runtime change (R1) an application that ignores the environment
  contract is bounded only by the watchdog threshold (`B + grace`), and the
  runtime's explicit allocator APIs still behave as they do today. The wrapper
  tests prove the wrapper contract, not host-runtime enforcement.

**Option A C0' -> C1 and C1 -> C2 at RSS caps (task-119).** On the recorded
host the current hard ceiling is about 3.51 GB (the value is host/load
dependent; check `--verbose` or the resource report), so `--memory-limit
4096MiB` clamps while 2560 and 3072 MiB fit below the ceiling. Build the seed
with stage0/clang (not itself a guarded C1 run), then wrap the compiles with
`--memory-metric rss`; emitted targets are mode 0644, so `chmod 0755` before
executing C1. After the S33 incident the recommended form also passes
`--memory-preflight refuse` so a loaded host is refused before another C0' ->
C1 or C1 -> C2 compile starts (section 3.6 has the exact commands and
rationale):

```sh
python3 scripts/build_option_a_compiler.py --out-dir /tmp/themis-option-a-compiler
mkdir -p /tmp/task119-option-a

# C0' -> C1 at RSS cap 2560 MiB (or 3072 MiB)
themis-run --memory-preflight refuse --memory-metric rss --memory-limit 2560MiB \
  --resource-report /tmp/task119-option-a/c0-to-c1.resources.json \
  /tmp/themis-option-a-compiler/option-a-compiler compile \
  selfhost/selfcontained/option_a/compiler.themis -o /tmp/task119-option-a/C1.macho

# C1 -> C2 at RSS cap 3072 MiB
chmod 0755 /tmp/task119-option-a/C1.macho
themis-run --memory-preflight refuse --memory-metric rss --memory-limit 3072MiB \
  --resource-report /tmp/task119-option-a/c1-to-c2.resources.json \
  /tmp/task119-option-a/C1.macho compile \
  selfhost/selfcontained/option_a/compiler.themis -o /tmp/task119-option-a/C2.macho
```

Use `./compiler/target/release/themis-run` if the binary is not on `PATH`, and
substitute `3072MiB` for `2560MiB` in the first command for the higher C0' cap.
The footprint default remains unchanged for application launches; these Option A
runs opt into RSS explicitly.

## 8. Records and observability

### 8.1 `themis.runtime_resources.v1`

Written by `themis-run --resource-report FILE` on success and failure; `-`
writes it to standard error. It is run evidence, not application output and not
build provenance. It is not embedded in an artifact and is not reproducible
between runs.

Top-level fields (draft schema 1.0; the memory-metric fields below are
additive within that draft, so `schema_version` stays `"1.0"`; the preflight
fields are additive in the same way):
`schema_version`, `record_kind` (`runtime_resources`), `tool`, `version`,
`policy` (`auto` or `explicit`), `requested` (each knob `auto` or its normalized
value, including `memory_metric`: `auto`, `rss` or `footprint`, and
`host_memory_preflight`: `auto`, `off`, `warn` or `refuse`), `effective`
(including the selected `memory_metric`), `detected` (detection source, cores
total/usable/affinity, cgroup quota, total/available RAM, page size, load
average, swap used), `limits` (fixed policy constants: percent, hard maxima,
minimum memory, fallback memory, overhead reserve and allocation capacity for
the effective budget), `program` and `argc` (not the argument strings), `events`
(warnings and wrapper events), `child` (exit code, signal, `peak_rss_bytes`,
`resident_bytes`, `footprint_bytes`, CPU microseconds, wall microseconds),
`watchdog` (triggered, kind, `memory_metric`, `observed_bytes`,
`resident_bytes`, `footprint_bytes`, CPU microseconds) and `result` (exit
status, code), followed by the additive `preflight` object.

`child.peak_rss_bytes` is kept for compatibility: it is the peak of the
**selected** metric (footprint by default on macOS; resident when
`--memory-metric rss`). `child.resident_bytes` and `child.footprint_bytes` are
the independent peaks of both samples. `watchdog.observed_bytes` is the selected
metric sample at trigger; `watchdog.resident_bytes`/`footprint_bytes` are both
samples at trigger (null when not triggered or unavailable). `memory_metric` is
the selected metric in `requested`, `effective` and `watchdog`.

**Host-memory preflight fields (additive, schema stays 1.0).** The top-level
`preflight` object is written after `result`:

| Field | Meaning |
|---|---|
| `mode` | Effective preflight mode: `off`, `warn` or `refuse` |
| `decision` | `skipped` (`off`), `pass`, `warn`, `refuse` or `unavailable` |
| `explicit_limit` | True when an explicit memory limit (flag, environment or config) was requested |
| `reserve_bytes` | `max(512 MiB, effective_limit / 4)` |
| `required_bytes` | `effective_limit + reserve_bytes` when `explicit_limit`, else null |
| `available_bytes`, `free_bytes`, `total_bytes`, `free_percent` | Fresh host sample; null when not sampled. `free_percent` is available/total (integer, floored) |
| `inactive_bytes`, `compressor_bytes` | macOS sample components (the compressor is never counted as available); null on Linux or when not sampled |
| `swap_total_bytes`, `swap_used_bytes`, `swap_free_bytes`, `swap_used_percent` | Swap sample; null when unavailable or not sampled. `swap_free_bytes = total - used` saturating; `swap_used_percent = min(100, used/total)` and null when swap total is zero |
| `min_free_percent`, `min_swap_free_mb` | Thresholds in force (15 and 256 unless overridden by the flags) |
| `reasons` | Empty array on `pass`/`skipped`; otherwise the triggered conditions with the sampled numbers (also in the `RES-W-HOST-MEMORY`/`RES-E-HOST-MEMORY` diagnostic) |

The object is present in every record, including `off` (all sample fields
null, `decision: "skipped"`), spawn failures and preflight refusals. Existing
fields, their order, `schema_version` `"1.0"`, exit statuses and the default
footprint behavior are unchanged; consumers that ignore unknown fields are
unaffected.

The record deliberately omits argument strings, environment values other than
the effective contract, and source bytes. It is safe to attach to a CI artifact
when a team wants to see which limits a run used.

### 8.2 Logs

- The wrapper is silent by default except for warnings (`RES-W-*`) and
  diagnostics it emits for its own refusals, watchdog terminations, forwarded
  signals (record event only) and unmapped application signals. With
  `--verbose` it prints one line before starting:
  `themis-run: resources policy=auto jobs=8 tasks=72 threads=10 memory_bytes=... memory_metric=footprint cpu_rate=85 cpu_budget_us=0`.
  With the preflight enabled it then prints the section 3.6
  `themis-run: host_preflight mode=... decision=...` line with the sampled
  bytes/percentages, thresholds and reasons; with `off` it prints
  `host_preflight mode=off decision=skipped`. In `warn` mode (and when an
  enabled preflight cannot sample the host) one `themis-run:
  RES-W-HOST-MEMORY: ...` warning goes to stderr and the `events` array. In
  `refuse` mode a triggered condition prints `themis-run: RES-E-HOST-MEMORY:
  ...`, and the `events` array and `result.code` carry the same code; no child
  is started.
- The runtime's fail-fast diagnostic is one line on stderr in the
  `themis-runtime: RES-E-...: ...` form of section 5.3. An application's own
  stderr is untouched.
- The scheduler design's optional scheduler log (`--themis-runtime-scheduler-log`
  / `THEMIS_RUNTIME_SCHEDULER_LOG`) remains the scheduler's own observability;
  the wrapper does not replace it.

### 8.3 Provenance and package records

Application runs are not builds. Nothing here changes
`themis.build_provenance.v1`, the build record, package provenance, TIR or the
ABI provenance fields. Resource limits are per-run inputs; the run record is the
evidence. If a build or benchmark wants to pin resource limits, the wrapper
flags and the record hash can be attached by the owning evidence record; no
such binding is proposed here.

## 9. Integration

### 9.1 Native path (host runtime, stdlib, ABI) - R1 and R2 implemented

The native path is the primary target. R1 implements items 1, 2, 5 and 7 below
(the memory quota, checked allocation, bindings and native tests); R2
implements items 3 (task/thread admission) and 4 (CPU budget/rate). Item 6
(process isolation / a global budget allocator) remains a study for R3:

1. **Budget module in `host-runtime`** (`src/resources.rs`): a process-wide
   tracker (`OnceLock`/mutex), initialization from `std::env` with the same
   names and validation as `env.rs`, runtime-side detection when the
   environment is absent, charge/release ledger, `accounted`, `peak`,
   `refusals`, overhead reserve and fail-fast helpers. `init_runtime`
   initializes it before any allocation. A configuration error writes a
   `themis-runtime: <RES-E-...>: ...` line (for example
   `RES-E-MEMORY-FORMAT`, `RES-E-MEMORY-RANGE`, `RES-E-JOBS-RANGE`) and exits
   2; a derived/clamped budget below 16 MiB writes `RES-E-MEMORY-TOO-LOW` and
   exits 70. A complete wrapper contract (`THEMIS_RESOURCE_POLICY` present) is
   honoured without re-clamping against a second, potentially drifted
   detection sample; direct env values without POLICY are clamped to the local
   hard ceiling with `RES-W-MEMORY-CLAMPED`.
2. **Allocation paths:** `rt_alloc` becomes the implicit fail-fast path;
   `rt_alloc_checked` implements the explicit path and returns the status
   through a pointer; the `themis_rt_alloc` wrapper keeps its ABI name and
   calls the implicit path; a new `themis_rt_alloc_checked` wrapper exports the
   explicit symbol. `rt_free`, `arena_destroy`, host-buffer release,
   output-sink close and `finish_runtime` credit the ledger. Allocation-backed
   host-buffer producers (`net_recv`, `net_recv_bytes`, `net_udp_recv`,
   `net_udp_recv_bytes`, `fs_read_bytes`, `fs_dir_name_bytes`,
   `net_resolve_addr`) call the checked path internally and return
   `HOST-E-RESOURCE = -11` on refusal. An output sink charges its 64 KiB
   capacity before creating/truncating the file and credits it on close or
   `finish_runtime`.
3. **Task/thread limits (R2 implemented):** `task_spawn` enforces
   `THEMIS_RESOURCE_MAX_TASKS` as a live-task cap (running + queued; queue
   capacity `max(1, max_tasks - workers_effective)`) and
   `THEMIS_RESOURCE_MAX_THREADS` as a cap on every worker count
   (`max(1, max_threads - FIXED_THREADS)`), returning 0 on refusal as today.
   `resources::config()` supplies `jobs`, `max_tasks`, `max_threads`,
   `limit_bytes`, `cpu_budget_us`, `cpu_rate_percent` and `total_cores`;
   scheduler slot `d30d838` wired the shared knobs and R2 added the live-task
   cap, the worker cap for explicit counts, and `SchedulerStats` fields
   (`max_tasks`, `max_threads`, `live_tasks`, `peak_live_tasks`,
   `refused_tasks`). Evidence: `tests/resource_limits`,
   `tests/runtime-tasks` and `docs/design/runtime-task-scheduler.md`.
4. **CPU budget/rate (R2 implemented):** `resources.rs` checks
   `getrusage(RUSAGE_SELF)` (fallback `CLOCK_PROCESS_CPUTIME_ID`) at task
   checkpoints/spawn/join/cancel/deadline, at allocating/blocking host calls
   with at most a 10 ms cached refresh, and in a 50 ms monitor thread when
   `THEMIS_RESOURCE_CPU_BUDGET_US > 0`. CPU fail-fast exits 71 with
   `RES-E-CPU-BUDGET`; `THEMIS_RESOURCE_CPU_RATE_PERCENT` throttles checkpoints
   in 1..=5 ms steps with a 100 ms catch-up cap per call. Evidence:
   `tests/resource_limits` (exit 71 at checkpoint and from the monitor, rate
   throttling and default no-throttle) and the host-runtime crate tests.
5. **ABI and stdlib:** ABI 0.6.0 publishes **69 symbols (61 -> 69)**: the
   four direct-into symbols, `_themis_rt_alloc_checked`, and the three
   output-sink symbols now published in the same batch (section 5.2). The
   `spec/abi` rows/count and output-sink rows were published by the
   selfhost/zero-copy/lead workstreams and are not edited here.
   `BINDINGS_ABI_ARTIFACT_VERSION`, `std/host-bindings.json` and
   `compiler/crates/llvm/src/host_bindings.rs` are at artifact 0.6.0 with
   69-entry `HOST_SYMBOLS`, and the synthetic harness manifest literal at
   `tests/stdlib/harness/tests/harness_integration.rs` is `"0.6.0"` with its
   count assertion at 69 (landed by the selfhost and zero-copy workstreams;
   verified here). Rebind all five `rt_alloc_raw`
   bindings (`std.mem.allocator`, `std.mem.region`, `std.core.collections`,
   `std.fs.file`, `std.crypto.random`) to `themis_rt_alloc_checked` (same
   three-`i64` signature, negative statuses) and apply the minimal `gt 0`
   check and free-guard edits in the three non-`std.mem` modules described in
   section 5.2, keeping their existing Result error codes. Host status `-11`
   (`HOST-E-RESOURCE`) and the read error mappings to `STD-E-MEM-01` are owned
   by the zero-copy workstream and applied to the existing host-buffer
   producers and fallback path; R1 makes the allocation-backed producers
   return `-11` on resource failure. Zero-copy slot `ccd4054` added the stdlib
   read mappings (`-11` to `STD-E-MEM-01`) and the direct-into read
   bindings/functions; `cargo test -p themis-llvm --test host_bindings` is now
   13/13 with the archive exporting all 69 symbols.
6. **Emitter:** no change is required for the implicit path if
   `themis_rt_alloc` never returns 0 for generated code. Generated code keeps
   calling it. A defensive null check could be added later, but the contract
   makes it unnecessary.
7. **Wrapper:** implemented in R0; the R1 native tests run through
   `themis-run` (and directly with the env contract) and prove the wrapper
   contract and runtime enforcement agree.

### 9.2 VM (`themis-vm`)

**R3 implemented slice (task-32):** `themis-vm` depends on the safe
`themis-runner` contract module (`runtime_contract`), validates the ambient
`THEMIS_RESOURCE_*` environment at execution start (invalid configuration exits
2 with `themis-runtime: <RES-E-...>: ...`), and checks the absolute process CPU
budget / explicit cooperative rate ceiling from both interpreter loops
(`lib::eval_function` and `interp::exec_body`) through a throttled
`cpu_tick` (first call and every 64th tick, `getrusage(RUSAGE_SELF)` via the
audited `runner::sys::process_cpu_us`). An overrun writes
`themis-runtime: RES-E-CPU-BUDGET: ... (detected at vm instruction)` and exits
71. Rate throttling is applied only when `THEMIS_RESOURCE_CPU_RATE_PERCENT` is
explicitly present. Evidence: `tests/resource_contract.rs` in `themis-vm`
(9 tests: budget exit 71, zero-budget and malformed contract exit 2, generous
budget/rate normal evaluation, plus task-42 low-cap memory tests).

**R3 memory accounting (task-42):** when
`THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` is explicitly present,
`vm/src/resource.rs` enforces the usable capacity `B - clamp(B/10, 2 MiB,
32 MiB)` with a conservative estimate: the decoded module image (instruction
metadata, identifiers and `Text`/`Bytes` constant payloads) is charged for the
duration of `eval`/`execute_container`; every function activation charges a
4 KiB frame base plus argument payloads; and after each instruction/block item
the current environment size (4 KiB base + per-binding `HashMap`/key estimate
+ value payloads for `Text`/`Bytes`/`Fn`) is tracked, charging growth and
crediting shrinks. Frame and module guards release on every return path, so
the ledger returns to zero (asserted in `child_small_module_under_memory_limit`).
An overrun writes the native-form `themis-runtime: RES-E-MEMORY-QUOTA:
implicit allocation of <n> bytes refused: accounted <used> of capacity <cap>
(limit <limit> bytes)` diagnostic, flushes stdout/stderr and exits 70; a
15 MiB module under a 16 MiB contract fails cleanly with preserved stdout
(`low_cap_memory_fail_fast_exits_70_and_preserves_stdout`). **Gaps:** the
accounting is an estimate, not exact allocator accounting: `BTreeMap` node
overhead, Rust allocator slack and transient temporaries inside a single
instruction are covered by the frame base/reserve, and value-growth inside the
instruction that creates it is observed at the following track point. The VM
has no task/thread implementation, so `jobs`/`max_tasks`/`max_threads` have no
VM target; no monitor thread (loops that never reach an instruction are
outside checkpoints); memory accounting is inactive without an explicit
memory-limit contract (direct launches keep existing behavior plus the wrapper
watchdog).

The VM is an in-process Rust interpreter. It should read the same environment
contract and apply the same budget to values it owns (`Text`/`Bytes` vectors,
collections, module images) and the same explicit/implicit split for host
calls it implements. Because Rust collections inside the VM use the default
allocator, the VM has the same unaccounted-allocation residual as the native
runtime unless it uses checked growth or a budget-aware allocator; the wrapper
watchdog covers the process. CPU budget checks go in the interpreter loop
(per instruction block or every N instructions) and in blocking host calls; the
VM reports `RES-E-MEMORY-QUOTA`/`RES-E-CPU-BUDGET` with exit 70/71. Worker
count and task limits map to the VM's task implementation if any. Target stage:
R2 after the native path; the wrapper can already wrap the VM binary. Existing
stdlib harness and VM tests must stay green.

### 9.3 Post-V1 runtime (`themis-post-run`)

**R3 implemented slice (task-32):** the post runtime reads/validates the
ambient contract at `run_module` start (invalid configuration exits 2 before
execution), calls a throttled CPU-budget/rate checkpoint from `Interp::tick`
(fail-fast exit 71, `RES-E-CPU-BUDGET`, origin `post tick`), and additionally
caps detached tasks via `THEMIS_RESOURCE_MAX_TASKS` and
`THEMIS_RESOURCE_MAX_THREADS` when explicitly configured:
`effective_task_limit = min(Limits::max_tasks, MAX_TASKS if explicit,
MAX_THREADS - 1 if explicit)` (one OS thread per detached task plus the main
thread; post starts no monitor thread), still reported as
`POST-RUN-TASK-LIMIT` with a message naming the resource contract limit when
the contract binds. Existing `--max-tasks`/`--max-steps`/trace/resume limits
are unchanged and remain authoritative for their own counts; with no ambient
`THEMIS_RESOURCE_*` variables, effective behavior of the detached/effect-handler
suites is unchanged (28/28 and 42/42-style defaults). Evidence:
`compiler/crates/post/tests/resource_contract.rs` (10 tests: CPU budget exit
71, zero/malformed contract exit 2, MAX_TASKS=2 and MAX_THREADS=3 task caps,
generous explicit budget/rate success, plus task-42 low-cap memory tests).

**R3 memory accounting (task-42):** when
`THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` is explicitly present,
`post/src/resource.rs` enforces `B - reserve`. Every `Env` binding frame
(`Env::with_binding`, covering `let`, parameters, match/pattern bindings,
handler bindings and task-body environments) charges a 4 KiB frame base plus
key length and the bound value estimate (`Text` length, recursive tuple
payloads, `Fn` name, fixed scalar/tag overhead); `Env::drop` credits the
charge. Root frames are charged too. A 15 MiB text binding under a 16 MiB
contract therefore fails fast with `themis-runtime: RES-E-MEMORY-QUOTA: ...`
and exit 70 while preserving prior stdout
(`low_cap_memory_fail_fast_exits_70_and_preserves_stdout`); a small program
repeated 100 times under the same contract returns the ledger to zero
(`small_program_fits_16mib_contract_and_releases_charges`). **Gaps:** replay
traces, task records, AST/parser/source and report JSON allocations and value
growth from re-assignment after a binding was created remain unaccounted
(charged at binding creation); `jobs` is not enforced as a concurrent-detached-
task cap; no monitor thread; accounting is inactive without an explicit
memory-limit contract.

`themis-post-run` already has its own limits (steps, tasks, traces, resumes)
and a real-thread detached-task model. Integration:

- read the environment contract at startup (same validation, exit 2 on invalid
  config);
- account value/store memory for the interpreter and replay traces against the
  memory budget; implicit exhaustion fails fast with exit 70 and the same
  diagnostic form;
- count detached tasks and task threads against `max_tasks` and `max_threads`
  in addition to its own `max_tasks` limit (take the smaller), and `jobs`
  against concurrently running detached tasks where the runtime can bound them;
- check CPU budget at expression/statement steps (the step loop already ticks),
  exiting 71;
- keep its own step/resume/trace limits unchanged; the resource policy is
  additive.

The wrapper can wrap `themis-post-run` directly; the runtime reads the same
environment. Target stage: R2/R3. Existing effect-handler and detached-task
suites must stay green; their explicit `--max-*` limits remain authoritative
for their own counts.

### 9.4 Distributed evaluator (`themis-dist`)

**R3 implemented slice (task-32):** the node validates the ambient
`THEMIS_RESOURCE_*` contract at startup (`build_state` calls
`resource::init_from_env`); an invalid ambient contract is mapped to
`DIST-ERR-USAGE` (exit 2, message names the `RES-E-*` code) so the existing
node config-file `DIST-ERR-CONFIG` exit 1 is unchanged. In-process expression
evaluation carries the contract's CPU budget in `EvalContext`; at the first
step of each invocation and every 64 steps it calls `cpu_check_values`, and an
overrun maps to `EvalError::CpuBudget` -> `DispatchFailure::CpuBudget` ->
closed `DIST-ERR-RESOURCE` (HTTP 422) with deterministic message
`dispatch '<id>' exceeded the CPU budget of <N> us at an evaluation
checkpoint`. The node does not exit: the active-request entry is removed on
that path exactly as on other failures and health/other invocations continue.
Exec bridge children inherit the node's environment through the existing
`Command` spawn (no code change; the child's own runtime/wrapper enforces the
inherited contract). Evidence: `tests/resource_contract.rs` in `themis-dist`
(invalid ambient startup exit 2; CPU-budget overrun -> `DIST-ERR-RESOURCE`;
health and a second dispatch succeed afterwards and shutdown works) plus unit
tests in `src/resource.rs`/`src/eval.rs`. **R3 memory accounting (task-42):** when
`THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` is explicitly configured, dist enforces
`B - reserve` (`resource::InvocationMemory`): each dispatch charges the
request payload estimate (all argument values recursively plus fixed fields)
before admission and the result value estimate after evaluation; charges are
released on every return path (including errors) so the shared node does not
leak budget. Overruns map to closed `DIST-ERR-RESOURCE` with deterministic
message `dispatch '<id>' exceeded the memory budget of <N> bytes while
evaluating the invocation`; the node stays alive and the failed invocation's
charge is released (test `tests/resource_memory.rs`: a 15 MiB text argument
under a 16 MiB contract is refused, health and a following small dispatch
succeed, shutdown reports a zero ledger). **Gaps and spec drift:** only
request/result payloads are accounted; temporary expression values and parsed
JSON/HTTP buffers are bounded by `max_body_bytes`/transport limits rather than
this budget, and implicit process exit 70 is not used (all overruns map to
`DIST-ERR-RESOURCE`); cooperative rate throttling is limited to
`cpu_check_values`' explicit-rate checkpoint sleep; per-invocation override in
the dispatch envelope is not implemented;
`themis-dist` now depends on `themis-runner` (for the safe contract/CPU
reader), and `THEMIS-DIST-001` section 4 rule 2 / its error table and
`docs/design/distributed-runtime.md` still describe `DIST-ERR-RESOURCE` as the
100000-step budget only and dist as depending only on `themis-tir`. Those
documents are outside task-32's write scope and need a doc-only follow-up
(lead/dist-dev) to record CPU-budget mapping and the new dependency.

A distributed node evaluates invocations in-process or bridges to a process.
Integration:

- the node's runtime evaluator reads the environment contract at startup for a
  node-wide default, and accepts a per-invocation override in its dispatch
  envelope (or maps a configured per-invocation limit to the same effective
  values); the override is validated with the same grammar and recorded in the
  invocation result;
- invocations that bridge to a Themis executable inherit the environment
  through the existing spawn path; the child's `themis-run`-style policy or
  inherited contract applies; the node does not promise to charge the child's
  memory to the node's own quota;
- in-process evaluation applies the same memory accounting and CPU budget
  checks to its value store and loop; implicit memory fail-fast exits 70/71
  for that invocation process unless the node isolates invocations, in which
  case the node maps the child status to its closed invocation error model;
- connection limits and server backpressure remain the distributed design's
  own limits (`docs/design/distributed-runtime.md`), not this policy.

The registry is not an application runtime and has no part in this design.

### 9.5 Alignment with the concurrent scheduler and zero-copy work

- **Task scheduler** ([runtime-task-scheduler.md](runtime-task-scheduler.md))
  owns worker count, work stealing, queue capacity, memory for scheduler-owned
  stacks/slots and `task_spawn` admission. This design owns the runtime-wide
  memory budget, CPU budget/rate, explicit allocator status and the wrapper.
  They share the worker formula (same table and constants) and the queue
  default (`max(64, 4 * workers)`). **Decision (lead):** `THEMIS_RESOURCE_*`
  is canonical and the scheduler consumes these names; the `THEMIS_RUNTIME_*`
  values the wrapper still writes are optional transitional aliases (section
  3.2) and are not required. The scheduler budget is a sub-budget of the
  runtime budget; its fixed stack/queue reserve sits inside the runtime's
  overhead reserve and the 85 percent headroom, so the two views are
  conservative rather than additive. If both enforce a worker count and a
  memory admission limit, the lower admitted concurrency wins; the scheduler's
  own configuration flags (`--themis-runtime-*` argv) remain for direct
  launches, while the wrapper's flags are the recommended `themis-run`
  interface. Removing the transitional aliases after the scheduler reads the
  canonical names is a cleanup decision, not a blocking open question.
- **Zero-copy host buffers** ([zero-copy-host-buffers.md](zero-copy-host-buffers.md))
  changes how host buffers are produced and consumed. The interface is agreed:
  ABI 0.6.0 publishes 69 symbols (61 -> 69; four direct-into, checked
  allocation, three output-sink), `-11` (`HOST-E-RESOURCE`) is the resource
  failure status of the allocation-backed host-buffer producers,
  and the stdlib read mappings map it to `STD-E-MEM-01`. Direct-into reads
  borrow the caller buffer and allocate nothing on the direct path; they do not
  consume the resource budget. The accounting rules (charge `cap` before
  allocation for host-buffer producers, credit on release or finish) are
  unchanged, and this runtime change leaves the zero-copy producer/accessor
  logic to its owner (only the allocation-backed producer failure return
  becomes `-11`). The zero-copy rebase landed as `ccd4054` on top of R1
  `410394b`, preserving the five allocator rebindings and producer `-11`
  logic; its 9 read bindings bring `std/host-bindings.json` to 149.
- **Compiler resource manager** shares the formulas, parsers and code family;
  the compiler's flags are not runtime flags and vice versa. R1 keeps the host
  runtime **std-only and self-contained**: `themis-build`'s build script and the
  host-binding archive test compile `host-runtime/src/lib.rs` directly with
  `rustc` and no Cargo dependencies, so `resources.rs` has its own minimal local
  detection and policy parser instead of depending on `themis-runner`. Sharing
  one helper crate with the wrapper is deferred to R2/R3; the two copies follow
  the same formulas and are covered by their respective tests.

## 10. Test plan

### 10.1 Wrapper tests implemented now

`compiler/crates/runner/src/*` unit tests (77 at the time of writing; 53 before
the S33b preflight slice):
detection parsers (`parse_cpu_list`, `parse_cpu_max`, cgroup v1 CPU quota,
`parse_meminfo` with and without `MemAvailable`, memory limits and cgroup path),
live detection bounds, policy golden jobs table (1..64 totals, usable/quota
reductions, hard cap), memory formula, explicit override and hard-ceiling clamp,
minimum refusals, threads/jobs/tasks cross-checks, fallback, size/duration
parsers, overhead reserve, environment snapshot parsing and malformed values
(including the wrapper-only `THEMIS_RESOURCE_MEMORY_METRIC` and
`THEMIS_RESOURCE_HOST_PREFLIGHT` selectors), effective pairs covering all nine
contract variables, flag parsing (pass-through after program, `--`, duplicates,
`auto` presence, `--memory-metric`, `--memory-preflight`,
`--host-min-free-percent`, `--host-min-swap-free-mb`, validation codes,
help/version), config parsing (all keys including `memory_metric` and
`host_memory_preflight`, integer MiB, unknown keys and nested shapes), record
rendering (resident/footprint/metric and preflight fields, refusal reasons,
off-mode nulls), memory-metric selection and fallback, host-memory sampling
(macOS page accounting free+inactive+purgeable only, compressor excluded,
clamping, Linux meminfo mapping, zero swap, percentage rounding/clamping, live
bounds), the preflight policy (off/pass/warn/refuse/unavailable decisions,
explicit limit plus `max(512 MiB, limit/4)` reserve, auto-budget headroom
skip, free-percent floor with 0 disable and 100 forced refusal, swap 90%-used
and free-swap floors gated on low host memory, no-swap, thresholds,
diagnostics/verbose line), and run merge precedence for both metrics and
preflight.

`compiler/crates/runner/tests/runner.rs` black-box tests (27 at the time of
writing; 20 before the S33b preflight slice) against `themis-run-probe`:

- explicit flags reach the child; arguments after the program are not parsed;
- default policy is `auto` and bounded; default jobs match the formula on the
  host; memory is within total RAM; thread/task defaults consistent;
- normal exit codes pass through; `--` handling; stdin/stdout/stderr
  inheritance;
- runtime fail-fast statuses 70/71/72 pass through with their diagnostics;
- a child killed by SIGABRT exits 134 with `RES-E-APP-SIGNAL`;
- flag validation exits 2 with the right `RES-E-*` codes;
- ambient environment is read, CLI overrides it, explicit `auto` suppresses it,
  invalid ambient values are configuration errors;
- config file is lowest precedence and a bad config is `RES-E-CONFIG`;
- the run record has the expected schema, effective limits, program/argc and
  exit status;
- report write failure is `RES-E-IO`, exit 1;
- missing program is `RES-E-SPAWN`, exit 127;
- memory watchdog kills a 96 MiB allocation under a 32 MiB budget with exit 70
  and `RES-E-MEMORY-QUOTA` in well under the allocation hold time (default
  footprint metric preserved);
- the report records both `resident_bytes`/`footprint_bytes`, the selected
  `memory_metric` in requested/effective/watchdog, and the legacy
  `peak_rss_bytes` tracks the selected metric; env and CLI precedence reach the
  report; `--memory-metric rss` watchdog terminates a 96 MiB allocation under a
  32 MiB budget and records both samples at trigger; invalid flag/env values
  exit 2;
- CPU watchdog/`RLIMIT_CPU` backstop kills a busy loop under a 100 ms budget
  with exit 71 and `RES-E-CPU-BUDGET`;
- SIGINT is forwarded and the wrapper exits 130;
- stale `THEMIS_RESOURCE_*` variables are removed, unrelated environment is
  preserved;
- host-memory preflight with the tiny probe: `--memory-preflight refuse` with a
  small limit passes, does not leak the wrapper-only mode variable to the
  child, prints the `host_preflight mode=refuse decision=pass` verbose line and
  records the fresh sample (available/free/total/percent/swap) and pass
  decision in the report; a clamped huge request and a nonexistent program are
  both refused with exit 73 `RES-E-HOST-MEMORY`, empty stdout (no child side
  effect) and a refusal record whose child facts are null (so the refusal
  precedes any spawn attempt, not a 127 spawn error); the forced
  `--host-min-free-percent 100` floor refuses for both explicit and auto
  budgets; `warn` prints `RES-W-HOST-MEMORY`, records the warning event and
  decision, runs the child and preserves its exit status; ambient
  `THEMIS_RESOURCE_HOST_PREFLIGHT=warn` overrides config `refuse`, explicit
  `--memory-preflight off` overrides both and the wrapper-only env is not
  exported; invalid flag/env values exit 2 `RES-E-USAGE`, invalid config
  values exit 2 `RES-E-CONFIG`, duplicates `RES-E-USAGE-DUPLICATE`; the default
  is `off` and preserves the clamped-huge-limit launch, exit 0 and the pre-
  existing report fields with a skipped decision and null samples.

### 10.2 `tests/runtime-resources` Python suite

A std-library-only runner builds `themis-run` and the probe and repeats the
black-box contract as machine-readable cases (schemas, exit statuses, stderr
codes) so the wrapper has a recorded conformance suite alongside the other
`tests/*` suites: policy defaults, flag validation, precedence, pass-through,
report shape, watchdog statuses, signal forwarding, environment sanitization.
The S33b host-memory preflight is covered by the runner Rust tests above and
the design section 3.6; the Python suite was not rerun for that slice (to
avoid the heavier `themis-build`/native rebuild on the recovering host), so
its recorded 26 checks are unchanged and it does not yet exercise the
preflight flags.
After GO it gains native cases built with `themis-build`:

- `explicit allocate` under a low budget returns `err("STD-E-MEM-01")` and the
  program handles it and exits 0 with a result proving the error path;
- a sequence of allocate/release stays under the quota; releasing an arena
  (`arena_destroy`) credits its blocks so a following allocation succeeds;
  exceeding a region capacity returns `STD-E-MEM-04`; using a dead arena handle
  returns `STD-E-MEM-03`;
- host-buffer producers under a low budget return the resource error and the
  stdlib maps it to `STD-E-MEM-01`; releasing a host buffer credits it;
- implicit allocations (`text_concat`/`text_slice`/`bytes_from_text` in a loop)
  under a low budget exit 70 with a `RES-E-MEMORY-QUOTA` diagnostic and no
  SIGABRT/SIGSEGV status; stdout written before the failure is preserved;
- output sink capacity and module metadata are covered by the reserve and do
  not falsely exhaust a normal budget;
- the default policy observed inside the application matches the wrapper's
  effective environment; `--jobs`/`--tasks`/`--threads` are read by the
  runtime; `task_spawn` beyond `max_tasks` returns 0 and does not crash;
- CPU budget: a checkpoint-reaching loop exits 71 with `RES-E-CPU-BUDGET`
  before the wrapper `RLIMIT_CPU` fires; a loop without checkpoints is
  backstopped by the wrapper at one-second granularity;
- swap is never counted as available; a low available-memory environment
  produces a budget at or below 85 percent of total and at most available;
- existing stdlib and runtime task suites stay green with defaults (the
  default budget is large enough not to bind normal fixtures; tests that set
  explicit low limits assert the new error paths).

The suite records `RESULTS.md` and `RESULTS.json` in the style of the other
runtime suites. The runner is named `run_runtime_resources_suite.py`, so the
`tests/*/run_*.py` pattern in `scripts/run-conformance.py` discovers it. At the
R1 record it builds the release `themis-run`, `themis-run-probe` and
`themis-build` binaries and runs **26 checks: 16 wrapper checks plus 10 native
R1 checks**. The native checks generate drivers on top of the real std modules
(`std.mem.allocator`, `std.mem.region`, `std.core.collections`, `std.fs.file`,
`std.crypto.random`), compile them with `themis-build --host-bindings
std/host-bindings.json` at artifact 0.6.0, and run under `themis-run
--memory-limit 16MiB` and/or the direct env contract:
`res_native_default_allocation`, `res_native_explicit_allocate_error`,
`res_native_region_codes`, `res_native_arena_credit`,
`res_native_collections_alloc_error`, `res_native_fs_read_alloc_error`,
`res_native_random_alloc_error`, `res_native_host_buffer_quota_error`,
`res_native_host_buffer_credit` and `res_native_implicit_text_fail_fast`. The
implicit fixture (`tests/runtime-resources/fixtures/implicit_text.themis`) is
compiled with `themis-build --lib` and linked with a small generated launcher
because an `Allocator` value can only be a function parameter while
`themis_main` is nullary. Host-runtime crate tests (`cargo test -p
themis-host-runtime --test resources --test host_runtime --test network --test
network_closure --lib`) add direct evidence for checked statuses, ledger
credit/refusal, host-buffer `-11`, arena/output-sink accounting and env parsing.
After task-42 the host-runtime crate records **152 passing tests**: 28 lib unit
tests (12 resources + 16 scheduler), 53 `host_runtime`, 16 `network`, 14
`network_closure`, 17 `resource_limits`, 8 `resource_stress`, 1 `resources`, 1
`scheduler_env`, 1 `scheduler_flags`, 3 `scheduler_global` and 10
`zero_copy`. The `resource_stress` target runs
low-cap matrices at 16/17/64 MiB, below-minimum rejection (15 MiB -> exit 2
`RES-E-MEMORY-RANGE`), implicit allocation fail-fast at 16 MiB (exit 70 with
`RES-E-MEMORY-QUOTA` and preserved stdout, no signal/abort), and a 400-iteration
soak over default heap, arena, arena-owned and default-heap host buffers and
output-sink charge/credit with a zero ledger drift assertion. The VM, post and
dist crates add 5 + 6 + 2 resource-contract tests respectively
(`cargo test -p themis-vm -p themis-post -p themis-dist` records all green:
VM 31, post 19, dist 47 including the new targets). The 17
`resource_limits` tests cover CPU budget exit 71 at a checkpoint and from the
monitor, explicit CPU-budget zero rejection (exit 2) and `auto` no-cap,
cooperative rate throttling and default no-throttle, MAX_TASKS/MAX_THREADS
admission/worker caps, and the `TOTAL_CORES`/`USABLE_CORES` resource/scheduler
config mirror; `resources.rs` covers arena-owned host-buffer invalidation on
`arena_destroy` and `finish_runtime`; `zero_copy.rs` covers the `fs_read`
`1..=1_048_576` capacity bound (zero/>1 MiB rejected without partial read). VM/post/dist cases, low-cap
stress and swap-exclusion stress remain R3.

### 10.2.1 Unaccounted Rust-side allocation inventory (task-32 audit)

The memory quota in `host-runtime` accounts only explicit allocations through
`rt_alloc`/`rt_alloc_checked` and the runtime's charged buffers. Task-42 adds
conservative accounting in the VM, post and dist runtimes (explicit memory
contract only) and two `try_reserve` conversions in `host-runtime`
(`process_init` argument/environment copies and `Runtime::alloc_handle` handle-
table growth). The following Rust allocations remain outside exact quota
accounting and are bounded by the estimates below, the wrapper watchdog
(`B + max(32 MiB, B/10)`) and the OS. This is the precise residual for future
work.

| Component | Unaccounted allocations | Why not charged today | Feasible mitigation |
|---|---|---|---|
| host-runtime | scope map growth, module metadata records, capability grant table, task scheduler `Vec`/deque bookkeeping and completion cells, `finish_runtime` handle-release list, diagnostics formatting | small runtime tables covered by `overhead_reserve`; dynamic growth is not charged | `process_init` arg/env copies and `Runtime::alloc_handle` handle-table growth now use `try_reserve` and clean exit 70 on failure; add `try_reserve` to scope/capability/grant tables and `finish_runtime` list |
| host-runtime output sink | `BufWriter` 64 KiB is charged; `File`/OS buffers and `format!`/diagnostic strings are not | charged capacity covers the declared buffer only | diagnostic writes already use `format_args!` on fail-fast; spill large diagnostics |
| themis-vm | `Value::Text`/`Bytes` `Vec<u8>`, BTreeMap env/frames, decoded module image, container buffers | task-42 charges estimated module image + frame base + environment/value payloads (explicit memory contract; fail-fast 70); `BTreeMap` node overhead, allocator slack and intra-instruction temporaries are estimated by the frame base/reserve, not exact | full per-allocation tracking via tracked allocator/`try_reserve` on each `Vec`/map growth |
| themis-post | AST/env/value `Vec`/`Rc`/`String`, replay traces, task records, detached thread stacks | task-42 charges a 4 KiB frame base + key + value estimate per `Env` binding (explicit memory contract; fail-fast 70) and credits on `Env::drop`; replay traces, task records, parser/source/report and reassignment growth are unaccounted | charge trace/task/report allocations; per-task stack reservation; tracked value growth |
| themis-dist | parsed JSON/config, HTTP request/response buffers (bounded by `max_body_bytes`), expression temporaries, exec bridge child memory (separate process) | task-42 charges request payload and result value estimates per invocation (explicit memory contract; mapped `DIST-ERR-RESOURCE`, node alive); parsed JSON/HTTP buffers are bounded by `max_body_bytes`/transport limits and temporary expression values are unaccounted; child is a separate process family | charge parsed JSON/body bytes and temporary values; bounded `try_reserve`; child separation already documented |
| runners/wrapper | wrapper's own process memory and policy structures | wrapper is outside the child quota by design | parent-side bounded by design; no change |

The native fail-fast path covers accounted implicit allocations (`rt_alloc`), so
a generated `text_concat`/region allocation that exceeds the quota exits 70
cleanly before touching a null pointer; a task/VM/post/dist Rust `Vec` growth
that exceeds the OS limit can still abort (SIGABRT) or be stopped by the
wrapper watchdog. This is a declared residual, not a global OOM no-abort claim.

### 10.3 Test rules and environment gating

- Detection unit tests inject synthetic values; live macOS parity tests are
  gated to macOS arm64 and compare `hw.logicalcpu`/`hw.memsize` with an
  independent read. Linux parser tests use fixture text; no root or real
  container is required.
- A low-cap run must assert the **status and diagnostic**, not just a nonzero
  exit: exit 70/71 (or 2 for usage), the `RES-E-*`/`STD-E-MEM-*` code or
  `STD-E-MEM-01` result, and the absence of SIGABRT (134)/SIGSEGV (139) for
  the paths the design claims are clean. The declared residuals in 6.4 are
  not asserted as clean exits.
- Stress cases sleep and allocate real memory; they are bounded in the default
  suite (short holds, small budgets) with a longer opt-in soak. OOM injection
  uses a controlled allocation hook or a tiny budget rather than relying on
  the OS OOM killer.
- No existing test may depend on an unaccounted default changing its result;
  defaults are 85 percent of the host and should never bind a fixture that
  allocates a few MiB. If one does, the fixture sets an explicit high limit or
  the limit is recorded as a regression, not silently raised.

## 11. Staged deliverables

**R0 (design and wrapper slice; implemented and committed before R1).** This
note plus `compiler/crates/runner` and its tests. Wrapper flags, policy,
detection, environment, config, spawn/pass-through, signals, watchdog and
record are implemented and tested. No host-runtime, LLVM, host-binding or std
change was made in R0.

**R1 (native memory quota and error split; implemented in the first
host-runtime slot after GO).**
- Budget module and ledger in `host-runtime` (`src/resources.rs`); `rt_alloc`
  implicit fail-fast; `themis_rt_alloc_checked` explicit status path;
  free/arena/host-buffer/output-sink/finish crediting; env parsing and
  runtime-side policy/detection; startup config errors;
- ABI 0.6.0 (69 published symbols) binding layer verified;
  `_themis_rt_alloc_checked` and the four direct-into names present in
  `HOST_SYMBOLS`; all five `rt_alloc_raw` bindings rebound to
  `_themis_rt_alloc_checked` (std.mem.allocator, std.mem.region,
  std.core.collections, std.fs.file, std.crypto.random) with the minimal
  `gt 0`/`le 0` pointer and free-guard edits, keeping STD-E-COR-02/FS-04/CRY-03;
  allocation-backed host-buffer producers return `-11` (`HOST-E-RESOURCE`);
  the stdlib read mappings of `-11` to `STD-E-MEM-01` and the four direct-into
  reads landed in the zero-copy slot `ccd4054` (archive exports 69/69,
  host_bindings tests 13/13);
- native tests in `tests/runtime-resources`: explicit
  STD-E-MEM-01/02/03/04 paths, arena and host-buffer credits, producer `-11`
  refusal, implicit `text_concat` fail-fast exit 70 with diagnostic and
  preserved stdout, and the default policy; 26 checks pass. Host-runtime crate
  tests for budget/ledger/env/checked statuses pass;
- after R1: scheduler slot `d30d838` wired the worker pool/queue to
  `resources::config()` (evidence in `tests/runtime-tasks`); remaining for R2:
  CPU budget/rate enforcement, low-cap stress and swap-exclusion stress. No
  archive-name gap remains: zero-copy `ccd4054` exports all 69 symbols.

**R2 (CPU budget/rate and task/thread admission, native slice delivered).**
- Delivered: in-process CPU budget at checkpoints, cached host calls and the
  50 ms monitor; exit 71 + `RES-E-CPU-BUDGET`; cooperative rate throttle;
  MAX_TASKS live-task cap and MAX_THREADS worker/thread cap wired through
  `resources::config()`; scheduler stats and `cpu_snapshot`; tests
  `tests/runtime-tasks` (6 commands) and `tests/resource_limits` (17 tests);
  host-runtime full suite 143/143. Task-30 review fixes: arena-owned
  host-buffer invalidation, core-var resource/scheduler config mirroring,
  explicit CPU-budget zero rejection with wrapper `auto`, and the `fs_read`
  1 MiB capacity bound.
- Remaining for R2/R3: VM and post runtime read the contract and enforce
  memory/CPU; runtime-side memory pressure/swap checks; checked growth for
  large internal buffers; optional budget-aware allocator study or process
  isolation for unaccounted allocations; stress/soak and low-cap matrix.

**R3 (distributed and self-contained runtime; native/VM/post/dist slice delivered).**
- Delivered in task-32: native low-cap/soak stress (`tests/resource_stress.rs`,
  8 tests; 16/17/64 MiB matrix, min-limit rejection, clean exit 70, output-sink
  charge/refusal, 400-iteration zero-drift soak); VM and post runtime contract
  validation + CPU budget/rate checkpoints (fail-fast exit 71) and post
  detached-task caps from `MAX_TASKS`/`MAX_THREADS`; dist node ambient contract
  validation (usage exit 2) + CPU-budget overrun mapped to `DIST-ERR-RESOURCE`
  while the node stays alive; shared safe contract/CPU reader in
  `themis-runner::runtime_contract` (with audited `sys::process_cpu_us`
  getrusage). Tests: `tests/resource_stress.rs` 8, VM `resource_contract` 5,
  post `resource_contract` 6, dist `resource_contract` 2; host-runtime
  151/151; detached suite 28/28; `tests/runtime-resources` runner left at 26
  checks by agreement with lang-runtime-dev (who will cite this evidence in
  its docs/runner follow-up).
- Task-42 delivered: VM module/frame/environment/value memory accounting
  (exit 70 `RES-E-MEMORY-QUOTA`); post environment/frame/value memory
  accounting (exit 70); dist request/result payload memory accounting mapped to
  `DIST-ERR-RESOURCE` with node alive; host-runtime memory-pressure/swap
  sampling at task checkpoints (macOS `vm.swapusage`, Linux `/proc/meminfo`,
  250 ms cache, emergency floor/swap-growth decision unit-tested); safe
  `try_reserve` for host-runtime argument/environment copies and handle-table
  growth; low-cap memory tests for VM/post/dist with stdout preservation and
  zero-drift ledger assertions (VM 9, post 10, dist 3 resource tests;
  host-runtime 152/152).
- Remaining for R3: exact per-allocation tracking / `try_reserve` for VM/post
  values and maps, replay traces/task records/report JSON in post, parsed
  JSON/HTTP buffers and temporary expression values in dist; distributed
  per-invocation overrides and invocation record fields; distributed spec/design
  wording for `DIST-ERR-RESOURCE` CPU/memory mapping and the `themis-runner`
  dependency (dist docs updated separately); real system-memory-pressure tests
  (the pressure decision is unit-tested; no host-destabilizing test); low-cap
  soak across VM/post/dist; optional budget-aware allocator study or process
  isolation; self-contained runtime path and open decisions of section 12
  closed.

**S33 follow-up (launch-time host-memory preflight; implemented).** After the
S33 serial large-target probes drove the 16 GiB host into swap and an OS
SIGKILL (section 3.6), `themis-run` gained a fresh host-memory sample
(`host_memory.rs`) and a pure preflight policy (`preflight.rs`):
`--memory-preflight off|warn|refuse`, ambient wrapper-only
`THEMIS_RESOURCE_HOST_PREFLIGHT`, config `host_memory_preflight`, precedence
flag > env > config > default `off`, thresholds `--host-min-free-percent`
(default 15) and `--host-min-swap-free-mb` (default 256, swap condition only
while host memory is below 25% available). `refuse` launches nothing and exits
73 `RES-E-HOST-MEMORY` when the explicit limit plus `max(512 MiB, limit/4)`
reserve does not fit available host memory, available memory is below the
floor, or swap is nearly exhausted (>= 90% used or below the free-swap floor)
with low host memory; `warn` prints `RES-W-HOST-MEMORY` and continues; an
unavailable sample records `unavailable` and continues with a warning. The
additive `preflight` report object and `requested.host_memory_preflight` keep
schema 1.0 and existing fields/exit codes/ABI/TCB unchanged. Wrapper tests:
77 library + 27 integration (was 53 + 20); the Python suite record stays at 26
checks (not rerun for this slice). Limits: one launch-time snapshot, wrapper
only, no monitoring or reservation after launch, fail-open on unavailable
sample; the per-child budget/watchdog still apply and the OS can still kill a
child for memory. See section 3.6 and the non-claims in 12.1.

## 12. Honest non-claims and open decisions

### 12.1 Non-claims

- Host-runtime memory accounting, explicit-allocator status mapping, implicit
  memory fail-fast and the five stdlib allocator rebindings are implemented in
  R1. Direct-into zero-copy reads and the stdlib `-11` mappings landed in
  `ccd4054`; task/thread scheduling and admission were wired to
  `resources::config()` by scheduler slot `d30d838` (evidence in
  `tests/runtime-tasks`). Native CPU budget/rate enforcement and
  MAX_TASKS/MAX_THREADS admission landed in R2 (`resources.rs` CPU state and
  monitor, task checkpoint and host-call checks, scheduler live-task and worker
  caps; evidence in `tests/resource_limits` and `tests/runtime-tasks`).
  VM/post/dist startup validation and CPU-budget checks (post also
  MAX_TASKS/MAX_THREADS caps), native low-cap/soak stress and the dist
  CPU-budget -> `DIST-ERR-RESOURCE` mapping landed in task-32; task-42 added
  conservative explicit-contract memory accounting in VM, post and dist,
  host-runtime memory-pressure/swap sampling at task checkpoints and
  `try_reserve` for host-runtime argument/env copies and handle-table growth.
  Exact per-allocation accounting, post replay traces/task records/report,
  dist parsed JSON/HTTP buffers and temporary expressions, distributed
  per-invocation overrides, real low-system-memory tests and cross-runtime
  soak remain **not** implemented.
- The default budget and worker cap are policy upper bounds and starting
  points, not a guarantee of 85 percent utilisation, and not a guarantee
  against every swap or OOM event. Swap is excluded from detection, not
  disabled.
- "No crash" is bounded: the clean exit paths are explicit errors, quota
  refusals before allocation, implicit fail-fast for accounted allocations and
  process-level containment by the wrapper watchdog. Unaccounted Rust
  allocations can still abort (SIGABRT), stack overflow is not a quota event,
  and the OS can SIGKILL the process; the wrapper reports those honestly as
  signal statuses with a hint, not as 70.
- CPU budget is checkpointed with a monitor and, in the wrapper, a one-second
  `RLIMIT_CPU` backstop; it is not a preemptive hard cap. CPU rate is
  cooperative.
- The memory watchdog samples the direct child only; descendants and child
  processes started by the application are outside the parent quota. The
  default metric remains footprint; `--memory-metric rss` is an explicit opt-in
  for comparisons where footprint is much larger than resident memory. RSS is
  not a complete memory figure (it excludes compressed/other footprint
  components and can under-report the process's physical-memory cost), so the
  footprint default stays the safer application guard.
- The host-memory preflight is a launch-time advisory guard for programs
  started through `themis-run`, not a quota, cgroup or reservation. It takes
  one sample before spawn and does not monitor host memory or swap while the
  child runs; another process (or several wrappers launched together) can
  consume memory after the sample, so the OS can still SIGKILL a child for
  memory and the host can still swap. The explicit-limit headroom condition
  applies only to an explicit `--memory-limit` (flag, environment or config);
  auto budgets are checked only by the free-percent floor and swap conditions.
  An unavailable sample fails open (`unavailable`, warning, child launched). It
  is off by default, does not change `B`/`H`/jobs/threads/CPU/report `policy`,
  and does not replace the per-child memory limit, watchdog or runtime-side
  pressure check; a runtime launched without the wrapper does not get it.
- The wrapper does not make allocations outside the runtime tracker obey the
  memory budget below the watchdog threshold: Rust `Vec`/`String` growth inside
  the runtime, VM, post and distributed interpreters and unaccounted internals
  are still bounded only by the wrapper (`B + grace`) and the OS.
- `std.mem.allocator` and `std.mem.region` now consume the closed checked
  statuses (`ptr gt 0` success; `-3` maps to `STD-E-MEM-03` in the region
  module, other non-positive statuses to `STD-E-MEM-01`; alignment/size
  prechecks keep `STD-E-MEM-02`/`-01`). The three non-`std.mem` modules keep
  their existing quota/OS failure codes on `ptr le 0`/`buf gt 0`. The four
  direct-into zero-copy reads and the stdlib read mappings of `-11` are not yet
  in this slice.
- No Windows, no non-macOS/non-Linux detection, no cgroup creation, no
  per-cgroup isolation, no OS-level memory locking or `mlock`, no NUMA or
  affinity policy (the scheduler design owns best-effort affinity/priority).
- The run record is not build provenance and is not reproducible; it does not
  change `themis.build_provenance.v1`, package provenance, TIR or the ABI.
- `themis-resources`/`themis-runner` shared use by host runtime, VM, post and
  dist are proposals; no dependency exists yet. The environment-name decision
  is fixed (`THEMIS_RESOURCE_*` canonical; `THEMIS_RUNTIME_*` aliases
  transitional only).

### 12.2 Open decisions

| Decision | Proposed default | Owner to confirm |
|---|---|---|
| ABI row/count in the published 0.6.0 batch | **resolved (final)**: 69 published symbols (61 -> 69): four direct-into + `_themis_rt_alloc_checked` + three output-sink symbols; published in `spec/abi` by selfhost/lead, `HOST_SYMBOLS` 69, artifact 0.6.0, harness manifest 0.6.0/count 69; contract of section 5.2 matches | selfhost/zero-copy/lead (done); R1 verified the 69-entry binding layer |
| Allocator bindings in the stdlib | **resolved (option A, implemented in R1)**: all five `rt_alloc_raw` bindings (std.mem.allocator, std.mem.region, std.core.collections, std.fs.file, std.crypto.random) rebound to `_themis_rt_alloc_checked`; minimal `gt 0`/`le 0` pointer and free-guard edits in the three non-`std.mem` modules, keeping STD-E-COR-02/FS-04/CRY-03; zero-copy-dev leaves those bindings/checks to the host-runtime slot | lead (authorized); R1 done |
| Negative host status for host-buffer resource failure (`-11`) and stdlib mapping to `STD-E-MEM-01` | **resolved and implemented**: `HOST-E-RESOURCE = -11`; ABI 0.6.0 and zero-copy design map it to `STD-E-MEM-01`; R1 returns `-11` from the allocation-backed host-buffer producers, and zero-copy slot `ccd4054` added the stdlib read mappings and direct-into reads while preserving the five allocator rebindings | zero-copy/stdlib + R1 (done) |
| Source of shared detection/policy: `host-runtime` depends on the `themis-runner` library, or a separate `themis-resources` crate | **resolved for R1**: kept `host-runtime` std-only/self-contained with a local probe/policy in `resources.rs`, because `themis-build` and the host-binding archive test compile `lib.rs` directly with `rustc` and no dependencies; sharing a helper crate remains a later refactor | host-runtime owner (R1 decision); lead informed |
| Environment names | decided: `THEMIS_RESOURCE_*` canonical and consumed by the scheduler; `THEMIS_RUNTIME_*` aliases optional/transitional | lead (decided); scheduler-dev aligning |
| Whether `themis_rt_alloc`'s invalid size/alignment/unknown allocator also fail fast (implicit) or return 0 | **implemented in R1**: fail fast with `RES-E-ALLOCATION-FAILED` and exit 70 for generated-code misuse; checked callers get negative statuses (-1 invalid arguments, -2 quota/OS exhaustion, -3 unknown/dead allocator), never exit | host-runtime and ABI owners (done) |
| CPU budget granularity/backstop (`RLIMIT_CPU` seconds, monitor interval, checkpoint cadence) | **implemented in R2**: in-process `getrusage` primary with `CLOCK_PROCESS_CPUTIME_ID` fallback, 10 ms cached host-call refresh, 50 ms monitor, one-second `RLIMIT_CPU` wrapper backstop, 1..=5 ms rate sleep steps with a 100 ms per-checkpoint catch-up cap | runtime and wrapper owners (implemented) |
| Wrapper watchdog memory metric | **resolved (task-119)**: default `footprint` preserved for application safety; explicit `--memory-metric rss` (or `THEMIS_RESOURCE_MEMORY_METRIC=rss`) selects resident size; both samples and the selected metric are reported; exit codes/clamps/ABI unchanged | runtime and owner (implemented) |
| Host-memory preflight (S33 incident follow-up) | **implemented**: `--memory-preflight` accepts `off`, `warn` or `refuse` (default `off`), ambient `THEMIS_RESOURCE_HOST_PREFLIGHT` and config `host_memory_preflight` (flag > env > config > off), `RES-E-HOST-MEMORY` exit 73 with no child, `RES-W-HOST-MEMORY` warning, additive `preflight` report fields, thresholds `--host-min-free-percent` 15 and `--host-min-swap-free-mb` 256; explicit headroom and free/swap floors are heuristics, not a reservation or monitor | runtime owner (implemented); calibrate defaults if evidence warrants |
| Minimum memory (16 MiB), overhead reserve formula, default `max_tasks` (`jobs + max(64, 4*jobs)`), `FIXED_THREADS = 2` | implemented in R1/R2: memory minimum/reserve and env formulas, default `max_tasks`, `FIXED_THREADS = 2` including the CPU monitor; calibrate with stress evidence later | lead and evidence owners |
| Wrapper CPU watchdog reliance: live `proc_pid_rusage` CPU is inaccurate on the reference macOS environment; keep `RLIMIT_CPU` as the backstop or investigate a better probe | keep `RLIMIT_CPU`; document | runtime owner |
| Whether to add the `RES-E-*` resource family to the diagnostics registry (new `resource` category) | not required for R1; driver diagnostics first | diagnostics and release owners |
| Process isolation or a global budget allocator for unaccounted allocations | study in R2; do not claim in R1 | lead and runtime owner |
| Per-arena `size_hint` enforcement at runtime | later; keep stdlib capacity check now | stdlib and runtime owners |
| Whether `themis-run` enters `scripts/run-conformance.py` discovery | after the suite has a runner and native cases are green | lead and release owners |

## 13. Related documents

- [Compiler resource manager](compiler-resource-manager.md): the same 85
  percent policy for the compiler, macros for detection and records, and the
  shared `RES-E-*`/`RES-W-*` code family.
- [Runtime task scheduler](runtime-task-scheduler.md): worker pool, work
  stealing, queue capacity, scheduler-owned memory and configuration flags;
  sections 4.2 to 4.6 are the knobs this design maps to `jobs`, `max_tasks` and
  the `THEMIS_RUNTIME_*` aliases.
- [Zero-copy host buffers](zero-copy-host-buffers.md): host-buffer lifetime,
  direct paths and producer error codes; coordination point for the resource
  status and stdlib mapping.
- [Post-V1 runtime semantics](post-v1-runtime-semantics.md): `themis-post-run`
  limits and detached tasks, the post tier of section 9.3.
- [Distributed runtime design](distributed-runtime.md): node/invocation model
  and the distributed tier of section 9.4.
- [THEMIS-STDLIB-001](../../spec/stdlib/themis-stdlib.md) section 3: explicit
  allocator and region API, `STD-E-MEM-01` to `STD-E-MEM-04`, and their fixture
  expectations.
- [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) section 3.4: closed host
  runtime symbol set, allocation and host-buffer conventions, and the ABI
  artifact version for the checked allocation row.
- [THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md):
  execution tiers, host boundary and resource model.
- [Operator manual](../manual.md): current binaries, flags and exit statuses
  that `themis-run` extends.

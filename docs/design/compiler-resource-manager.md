# Compiler resource manager: safe use of free hardware with core and memory limits

**Status:** Design plus implemented R1 stage0 policy/flags/report and the
task-66 R2 admission slice for `themis-build --workspace --separate`
(non-normative design; implementation is tracked in `tests/runtime-perf` and the
stage0 tools). `themis-build`, `themis-lower`, `themis-check` and `tir-check`
accept `--jobs`/`-j`, `--memory-limit` and `--resource-report`; the shared
policy, parser, summary and report live in
`compiler/crates/runner/src/compiler_resource.rs`. The 85 percent default policy
and clamps are implemented and reported. A 50 ms in-process RSS watchdog
enforces the effective budget (explicit **or** default 85 percent) on the
compiler driver process for all four tools: exceeding it emits
`RES-E-COMPILER-MEMORY` and terminates with ordinary exit 70 (no
abort/signal). Task-66 adds conservative per-module admission for
`--separate` object builds in `compiler/crates/llvm/src/parallel_admission.rs`:
estimates from TIR/source bytes reserve against the effective budget minus the
driver reserve, reduce concurrency under pressure (`RES-W-MEMORY-PRESSURE`) and
refuse an over-capacity unit before any clang child starts
(`RES-E-UNIT-TOO-LARGE`, exit 1, reported as the resource report primary code).
Per-child `RLIMIT`, clang/linker child sampling, measured feedback, link
reservation, the full module-graph scheduler and the default
`<output>.resources.json` sidecar are not implemented (R2/R3). Workspace
`--separate` builds run up to `--jobs` admission-bounded independent
module-object workers with byte-identical outputs: 1.51x on the 3-module tiny
fixture and 2.38x on a 10-module chain at `--jobs 8` under a 256 MiB budget in
the task-66 runtime-perf capture (`f83bf78`; non-normative and load-dependent). No grammar, TIR, ABI, diagnostics-registry,
package or release artifact change accompanies it.
**Date:** 2 January 2027
**Scope:** The owner requirement that the compiler use free hardware safely,
without crashing, with user flags for cores and RAM, and with a default policy
that uses available free resources up to 85 percent of total hardware capacity.
The note covers the default policy and its detection, the CLI flags
`--jobs`/`-j` and `--memory-limit`, a bounded parallel scheduler for independent
compilation units, fail-fast and no-crash semantics, the resource record and
logs, tests, and the staged integration with the selfhost compiler, the module
and import design, and a later self-contained compiler runtime.

Related records: [module imports, source layout and package resolution
design](module-import-resolution.md), [selfhost bootstrap
design](selfhost-bootstrap.md), [selfhost full-language coverage and staged
plan](selfhost-full-language-coverage.md), [selfhost typecheck plan](selfhost-typecheck-plan.md),
[THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) section 6.1,
[THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md),
[THEMIS-DIAG-001](../../spec/diagnostics/themis-diagnostics-registry.md),
[THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md), and the
[operator manual](../manual.md).

## 0. Purpose, requirement and non-claims in one place

The owner requirement is: the compiler should use free hardware safely without
crashing, expose user flags for cores and RAM, and by default use available free
resources up to 85 percent of total hardware capacity.

This note answers that requirement with a design for a **process-level resource
manager**: it detects hardware capacity and current free capacity, computes a
worker count and a memory budget, parses explicit user limits, admits
independent compilation units under those limits, accounts for their memory,
stops or cancels work before the machine is driven into swap or an abort, and
records what it did. It is a policy and scheduling layer around the compiler; it
is not a new compiler tier and it changes no language rule.

Non-claims of this note, restated in full in section 9:

- Nothing here is implemented. The current `themis-check`, `themis-lower` and
  `themis-build` drivers are single-file or single-module and single-threaded;
  the selfhost compiler is one Themis module with a small C launcher and one
  compile call per process. The flags and scheduler below are proposals.
- `--jobs` cannot create parallelism that the compiler does not have. Until the
  module and import build plan exists (section 8), every tool has one unit and
  the effective concurrency is 1, whatever the requested job count.
- 85 percent is a policy cap, not a reservation, not a guarantee of 85 percent
  utilisation, and not a guarantee that the operating system will not swap.
- Detection is an estimate, especially available memory on macOS. The design
  keeps headroom, re-samples, and treats the estimate as a budget, not as a
  measurement of what the kernel will actually permit.
- A Rust allocator failure in a process that has not been isolated can still
  abort that process. The no-crash story has a bounded, declared residual until
  every memory-heavy unit runs in its own process (section 5).

## 1. Current state and terms

### 1.1 Measured current state

These facts are from the current tree and frame the staging in section 8.

- `themis-parse` parses one source input (or a Stage 0 task JSON); `themis-check
  [--json] [--check] [--profile FILE] [resource flags] FILE...` accepts several
  source files and checks them in one invocation, sequentially, in argument
  order. It has no worker threads; the R1 resource flags are parsed/reported
  with effective concurrency 1.
- `themis-lower [--json] [--hash] [--profile FILE] [--source-revision S]
  [resource flags] [FILE|-]` lowers exactly one module to one TIR document.
  There is no module graph and no cross-module TIR reference; it has the same
  R1 flags with effective concurrency 1.
- `themis-build [--lib] <source.themis> -o <out> [--tir ...] [--span-table ...]
  [--source-root ...] [--opt O0|O1|O2] [--host-bindings ...] [resource flags]`
  builds one module/TIR document, or a workspace (merged pipeline, or stage 2c
  `--separate` per-module objects linked deterministically). It writes sidecars
  `.provenance.json`, `.sourcemap.json`, `.span_table.json` and `.build.json`.
  `--jobs`/`--memory-limit` are validated and reported; `--separate` uses up to
  `--jobs` workers for independent module objects (bounded pool, deterministic
  link order, byte-identical objects across job counts).
- The selfhost compiler in `selfhost/compiler.themis` is one Themis module
  exporting `compile_program`/`check_program`; `selfhost/launcher.c` is the C
  I/O shim with `--jobs`/`--memory-limit` (mapped to the runtime
  `THEMIS_RESOURCE_*` contract) and a resource watchdog. Compilation is still
  single-threaded; the pthread is a stack-size measure, not parallel
  compilation.
- Hardware detection is now implemented in `themis-runner::detect` (one audited
  FFI module for macOS `sysctlbyname`/`host_statistics64`/`getloadavg`, Linux
  `/proc` and cgroup reads); stage0 tools link the std-only `themis-runner`
  crate for `compiler_resource::{parse_args, detect_and_resolve, render_report}`.
  Stage0 tools arm an in-process 50 ms daemon-thread RSS watchdog for the
  effective budget (explicit or default 85 percent) and exit 70 with
  `RES-E-COMPILER-MEMORY` when the sampled driver RSS exceeds it. The probe is
  `themis_runner::sys::sample_self_rss`: macOS
  `proc_pid_rusage(RUSAGE_INFO_V4)` physical footprint (resident fallback),
  Linux `/proc/self/status` `VmRSS`. Stage0 tools do not set `RLIMIT` and do
  not sample `clang`/linker child processes. Task-66 implements driver-reserve
  admission for `themis-build --workspace --separate` per-module object builds
  in `compiler/crates/llvm/src/parallel_admission.rs` (section 4.4); single-file
  units still rely on the driver watchdog, and link reservation, measured
  feedback, family sampling and `RLIMIT` remain R2/R3. `#![forbid(unsafe_code)]`
  remains on the tool binaries (the FFI lives in the runner's audited `sys`
  module).
- The build provenance record `themis.build_provenance.v1` is a closed JSON
  object with fixed fields (THEMIS-ABI-001 section 6.1); adding a field to it is
  an ABI/schema change, not a local edit. The build record `.build.json` and
  package provenance are separate records; the diagnostics registry is a closed
  set in schema 1.2 with categories such as `syntax`, `type`, `tir` and
  `budget`; a `resource` category is not in it.

### 1.2 Concurrent work this design consumes without blocking on

Two workstreams are active while this note is written. This design references
their results and does not depend on their internal schedule.

1. **Module and import resolution.** [The module and import design](module-import-resolution.md)
   proposes explicit imports, interfaces, a deterministic build plan
   (`themis.build_plan.v1`) and a driver pipeline: resolve packages and modules,
   order the reachable module graph, extract interfaces in dependency order,
   then check and compile modules against their imports' interfaces. Section 4
   of that note defines the build plan and pipeline; section 4.8 lists the
   stage0 Rust and selfhost changes; section 6 stages the migration. The resource
   manager treats that build plan as its input graph. Until it lands, the graph
   has one node (the single module of the current tools) and scheduling has no
   parallelism to exploit.

2. **Selfhost memory-builder work.** The selfhost compiler is being extended in
   the current workstream, and a memory-builder fix for the compiler's in-memory
   text/TIR construction is in progress (there is no separate tracked design
   path for that fix at the time of this note). The resource manager does not
   depend on the builder's representation: it estimates unit memory from source
   and TIR sizes, measures the compiler process footprint, and enforces a budget
   regardless of how the builder allocates. When the builder fix lands, the
   measured peak per unit is an input to the estimate table in section 4.5 and
   to the stress tests in section 7; the policy in section 2 does not change.
   The 85 percent cap and the admission reserve are the protection while the
   builder work is in progress.

This note neither waits for nor blocks those workstreams. Its first stage (R1 in
section 8) is useful with a one-node graph: it detects resources, validates the
flags, reports the effective values, and enforces the memory budget around the
single compilation. Its second stage (R2) switches on parallel units when the
build plan exists.

### 1.3 Terms

| Term | Meaning in this note |
|---|---|
| Resource policy | The pure function from detected hardware and free capacity, explicit flags and fixed constants to requested and effective jobs and memory bytes. |
| Unit | One schedulable piece of compilation. With the build plan: a module's phase task (interface extraction, check, lower, codegen) or the final link barrier. Without it: the one module of the current tools. |
| Worker | One scheduler thread (in-process) or one isolated child process that executes a unit. |
| Reservation | A conservative memory estimate charged against the budget before a unit is admitted; it is not a physical allocation. |
| Budget (`B`) | The effective memory limit in bytes that the policy or `--memory-limit` chooses for this run. |
| Hard ceiling (`H`) | `min(available RAM at detection, total RAM)`; an explicit memory limit is clamped to it because the manager never asserts memory above what the machine reports free and total. |
| Effective jobs | Worker count actually used. It equals explicit or policy jobs unless fewer units are ready; admission can lower concurrency below jobs, never above it. |
| Resource record | A proposed `themis.build_resources.v1` sidecar JSON describing one run (section 6). It is run evidence, not build provenance and not reproducible artifact content. |

## 2. Default resource policy (exact)

### 2.1 Inputs and detection

The policy is a pure function of these inputs; detection provides them.

| Input | macOS Apple Silicon | Linux and future portable path | Fallback when detection fails |
|---|---|---|---|
| `C_total`, total online logical CPUs visible to the process | `sysctl hw.logicalcpu` (fall back to `hw.ncpu`); record `hw.perflevel*` counts and `hw.physicalcpu` for information, not for the formula | `sysconf(_SC_NPROCESSORS_ONLN)` or the count of CPUs in `/sys/devices/system/cpu/online` | `C_total = 1` |
| `C_affinity`, CPUs allowed by affinity (Linux) and process-level parallelism estimate | not applicable for ordinary macOS processes; take `C_total` | count set bits in the `sched_getaffinity` mask, or `std::thread::available_parallelism()` as a portable upper bound; take the smaller | `C_total` |
| `C_cpuset`, CPUs in the effective cpuset | not applicable | cgroup v2 `cpuset.cpus.effective`, or cgroup v1 `cpuset.effective_cpus` / `cpuset.cpus`; count distinct CPUs | not applied |
| `C_quota`, finite CPU quota (can be fractional) | not applicable | cgroup v2 `cpu.max` (`"max P"` is unlimited; `"Q P"` gives `Q/P` cores); cgroup v1 `cpu.cfs_quota_us / cpu.cfs_period_us` (`-1` is unlimited); `cpu.weight` is a share, not a hard limit, and is ignored | not applied |
| `T_total`, total physical/unified RAM visible to the process | `sysctl hw.memsize` bytes | `/proc/meminfo` `MemTotal` (KiB to bytes); cgroup memory limit bound: `memory.max` (v2) or `memory.limit_in_bytes` (v1); `T_total = min(host total, finite cgroup limit)`; ignore the huge "unlimited" sentinel of v1 (values at or above 2^60) | memory detection fails; see 2.4 |
| `A_avail`, available RAM that can be used without relying on swap | `host_statistics64(mach_host_self(), HOST_VM_INFO64, ...)`: `(free_count + inactive_count + speculative_count + purgeable_count) * page_size`; page size from `host_page_size` (or `hw.pagesize`); excludes wired, active, compressed and swapped pages | `/proc/meminfo` `MemAvailable`; fallback `MemFree + Buffers + Cached + SReclaimable - Shmem`, clamped at zero; cgroup remaining `max(0, limit - current)` from `memory.max`/`memory.current` (v2) or `memory.limit_in_bytes`/`memory.usage_in_bytes` (v1); `A_avail = min(host available, cgroup remaining)` | memory detection fails; see 2.4 |
| `L_1, L_5, L_15`, load average | `getloadavg` | `getloadavg` or `/proc/loadavg` | recorded as unavailable |
| `S_used`, swap usage and activity | `sysctl vm.swapusage` (`xsu_total`, `xsu_avail`, `xsu_used`) | `/proc/meminfo` `SwapTotal`/`SwapFree`; `/proc/vmstat` `pswpin`/`pswpout` deltas; `/proc/pressure/memory` where present | recorded as unavailable |
| Process footprint | `task_info(TASK_VM_INFO)` `phys_footprint` (fall back to `mach_task_basic_info` `resident_size`) | `/proc/self/status` `VmRSS` or `/proc/self/statm` | sampled footprint unavailable; reservations remain authoritative |

Detection rules:

- **Sample at start and refresh.** Detection runs once at start to compute the
  policy and is re-sampled periodically during a build (default interval 250 ms)
  for admission and emergency decisions. Free memory moves; the budget `B` is
  fixed at start, but admission also requires current free capacity (section
  4.5).
- **Swap is never available memory.** `S_used` and swap-in/out activity are
  health signals only. `A_avail` excludes swap on every platform.
- **No external commands.** Detection uses syscalls or proc/sys files, not
  `sysctl(8)`, `vm_stat(8)` or `ps(1)`, so it works in minimal containers and
  keeps the self-contained compiler free of external runtime tools.
- **One narrow FFI module.** The stage0 Rust detection lives in a new
  resource crate (section 8). Its policy, flag parser, scheduler and record
  modules use `#![forbid(unsafe_code)]`; the crate allows unsafe in exactly one
  audited `sys` module where the macOS probes (`sysctlbyname`,
  `host_statistics64`, `mach_host_self`, `host_page_size`, `getloadavg`,
  `task_info`) are declared as `extern "C"`, without adding the `libc` crate. Linux
  probes read `/proc` and `/sys/fs/cgroup` with `std::fs` and use
  `std::thread::available_parallelism()`. A new FFI module is recorded in the
  TCB manifest when the implementation lands. The alternative of invoking
  external commands is rejected: it adds runtime dependencies and a parsing
  surface.
- **Cgroup path resolution.** Resolve the process's own cgroup from
  `/proc/self/cgroup`; support cgroup v2 unified and the common cgroup v1
  controllers. If the files are absent, not readable, or not finite, the limit
  is treated as absent, not as zero. A container that does not expose cgroup
  files gets the host values, which over-estimates available hardware; the
  `C_affinity` and `std::thread::available_parallelism()` bounds and the 85
  percent headroom are the remaining protection.
- **macOS is not a container environment.** There is no cgroup on macOS; a
  macOS process gets `hw.logicalcpu`, `hw.memsize` and `host_statistics64`
  values for the machine (or for the VM it runs in). Apple Silicon has no SMT,
  so `hw.ncpu` and `hw.logicalcpu` normally agree; unified memory is
  `hw.memsize`; there is no separate GPU memory pool to subtract. Performance
  and efficiency core counts (`hw.perflevel0.physicalcpu`,
  `hw.perflevel1.physicalcpu`) are recorded but not weighted in the formula:
  the scheduler lets the OS place threads.
- **Load average is detected, recorded and not part of the default formula.**
  It is host-wide; inside a container it includes other containers; and making
  the default worker count depend on it would make default builds
  non-reproducible in concurrency for reasons unrelated to this process. The
  policy formula in 2.2 is exact. An optional future guard (working name
  `--load-guard`, not part of the initial flag set) may lower effective jobs
  when the 1-minute load exceeds the usable core count; it must never raise the
  result above the formula. Without that flag, load average is diagnostic only.
- **Detection failure is conservative and visible.** If `C_total` cannot be
  determined, `C_total = C_usable = 1`. If memory cannot be determined, the
  policy uses `FALLBACK_MEMORY = 128 MiB` and `FALLBACK_JOBS = 1`, records
  `detection: "fallback"` and emits `RES-W-DETECTION-FALLBACK`; the run may
  continue under that small budget and can be raised with explicit flags. A
  fallback is never treated as unlimited.

### 2.2 Core policy

Let integer arithmetic be used throughout, so no floating-point rounding
changes a boundary.

```
C_policy = floor(85 * C_total / 100)
jobs_policy = clamp(min(C_usable, C_policy), 1, 256)
C_usable = min(C_total, C_affinity, C_cpuset, floor(C_quota)) when present
```

- `floor(0.85 * total)` is `floor(85 * C_total / 100)`. The 85 is a fixed
  numerator, not a tunable percentage flag; changing it needs a policy revision.
- `min(C_usable, C_policy)` is the owner formula: the manager never asks for
  more workers than the usable core set allows and never exceeds 85 percent of
  the total online logical CPUs. Where affinity or a container quota reduces
  `C_usable` below `C_policy`, the usable count binds. Where a quota is
  fractional, `floor(C_quota)` is used when it is at least 1; a positive quota
  below one core gives `C_usable = 1`, because one worker must still make
  progress.
- The minimum is **1** worker, so a one-core machine or a sub-core quota runs
  with one worker even though `floor(0.85 * 1) = 0`. This is the only case in
  which the result exceeds 85 percent of total cores, and it is deliberate: a
  build needs at least one worker.
- The hard maximum is **256** workers. Above that a clamp applies even if the
  formula or an explicit flag asks for more. 256 is a safety cap for thread
  bookkeeping and scheduling overhead, not a performance target.
- Values of `jobs_policy` for representative totals (no affinity or quota
  reduction): 1 -> 1, 2 -> 1, 3 -> 2, 4 -> 3, 5 -> 4, 6 -> 5, 7 -> 5, 8 -> 6,
  10 -> 8, 12 -> 10, 16 -> 13, 20 -> 17, 24 -> 20, 32 -> 27, 48 -> 40, 64 -> 54.
  Examples where the usable count binds: 16 total with a cgroup quota of 2 ->
  2; 8 total with affinity limited to 3 -> 3; 32 total with quota 4 on a
  32-CPU host -> 4.
- `jobs_policy` is the number of workers in the pool. The number of units
  actually running at once is additionally bounded by the graph's ready units
  and by memory admission (section 4.5); it is never above `jobs_policy` unless
  an explicit `--jobs N` replaces the policy.

### 2.3 Memory policy

```
H = min(A_avail, T_total)                       (hard ceiling at detection)
memory_policy = min(A_avail, floor(85 * T_total / 100))
B = memory_policy                               (default, no explicit flag)
```

- `floor(0.85 * total_RAM)` is integer `floor(85 * T_total / 100)`.
- `min(available, 85 percent of total)` means the manager never claims more
  than the machine reports free at start and never uses more than 85 percent
  of total RAM as its budget. If 90 percent of RAM is free, the budget is 85
  percent of total; if only 50 percent is free, the budget is that free amount.
  The remaining 15 percent of total and anything not free are left for the OS,
  other processes, page cache and the toolchain children that this process
  starts but does not own (section 4.5).
- The budget is the ceiling for the whole compiler process family (driver,
  worker threads, compiler children such as clang or the linker, buffered
  outputs and queues), not a per-worker amount. `B` is split into a driver
  reserve and unit reservations by the admission rule in 4.5.
- A default policy budget below `MIN_COMPILER_MEMORY = 64 MiB` is refused before
  any compilation starts with `RES-E-MEMORY-TOO-LOW`, exit status 1. The
  manager does not start a build it estimates cannot fit. This is a refusal,
  not an upward clamp: the 85 percent cap is never exceeded to reach the
  minimum.
- `MIN_COMPILER_MEMORY = 64 MiB` is a starting constant to be calibrated with
  measured minimum working sets in R1; the number and its name are recorded in
  the resource record so tests and docs agree on one value.

### 2.4 Clamps, minimums and precedence

| Rule | Value | Effect |
|---|---|---|
| Core policy cap | `floor(85 * C_total / 100)` | upper bound in the default formula |
| Usable core bound | `C_usable` | upper bound in the default formula |
| Minimum workers | 1 | overrides a zero `floor(85 * C_total / 100)` |
| Maximum workers | 256 | clamps formula and explicit `--jobs` (explicit values above 256 are usage errors) |
| Default memory formula | `min(A_avail, floor(85 * T_total / 100))` | budget when `--memory-limit` is absent or `auto` |
| Hard memory ceiling | `H = min(A_avail, T_total)` at detection | explicit memory above `H` is clamped to `H` with warning `RES-W-MEMORY-CLAMPED`; the manager never asserts more than reported free and total |
| Minimum compiler memory | 64 MiB | default policy below it -> `RES-E-MEMORY-TOO-LOW` (exit 1); explicit value below it -> usage error `RES-E-MEMORY-RANGE` (exit 2) |
| Effective jobs | explicit or policy jobs, then at most 256 | admission and ready-unit count reduce actual concurrency further, never raise it |
| Driver reserve | `max(8 MiB, min(64 MiB, B / 10))` | held back from unit reservations for driver allocations, allocator slack and bookkeeping |
| Unit admission | `committed + reservation(t) <= B - driver_reserve` and current free memory check | section 4.5; may lower concurrency below jobs |
| Fallback memory | 128 MiB when detection fails | with jobs fallback 1 and a warning; explicit flags still apply |

Precedence, highest first:

1. `--jobs` or `--memory-limit` on the command line (each may appear once; a
   repeated limit flag is a usage error, see section 3).
2. Fixed policy constants and the default formulas in 2.2 and 2.3.
3. Fallback values only when detection fails.

There is no environment variable, no configuration file and no profile value
that changes the resource policy. The design deliberately keeps the policy to
explicit flags plus hardware detection so a build's concurrency cannot be
changed by an ambient variable that is invisible in the build log. (If a future
config surface is added, it must be recorded in the resource record and be
lower precedence than flags; that is an open decision in section 9.)

`--jobs` affects only the compiler's own worker pool. It does not set
`cargo -j` when building the compiler, does not limit threads inside the pinned
LLVM/clang toolchain, and does not control any other process on the machine.

## 3. CLI flags

### 3.1 Surface

The same limit flags are proposed for every compiler tool that compiles
modules or packages: the current `themis-check`, `themis-lower` and
`themis-build`, a future module-graph driver (working name `themis-compile` or
an extended `themis-build`), the selfhost launcher, and any later integrated
driver. Existing flags keep their meanings.

| Flag | Argument | Meaning |
|---|---|---|
| `-j N` | separate argument | Worker count `N`, 1 to 256 |
| `--jobs N`, `--jobs=N`, `--jobs=auto` | integer or `auto` | Worker count; `auto` or omitted uses the section 2.2 policy |
| `--memory-limit SIZE`, `--memory-limit=SIZE`, `--memory-limit=auto` | size with optional unit or `auto` | Memory budget for the compiler process family; `auto` or omitted uses the section 2.3 policy |
| `--resource-report FILE` | path, or `-` for standard error | Write the `themis.build_resources.v1` record to `FILE` (on success and on failure). A build driver also writes its default sidecar when this flag is absent. |
| `-h`, `--help` | none | Print usage including the two limits and their defaults; exit 0 |
| `--` | none | End of options; remaining arguments are inputs (existing tools do not currently spell this; if added, it follows the same rule) |

Parsing rules:

- `--jobs`/`-j` values are decimal digits only: `^[0-9]+$`, or the exact word
  `auto` for the long form (and `-j auto` also accepted for symmetry). No sign,
  no decimal point, no underscore, no exponent. Leading zeros are accepted and
  have their numeric value. `--jobs=0` is a usage error; zero does not mean
  auto.
- `--memory-limit` accepts `auto` or `<integer><suffix>` with no space between
  integer and suffix. Accepted suffixes, case-insensitive: `MB` (1,000,000
  bytes), `MiB` (1,048,576 bytes), `GB` (1,000,000,000 bytes), `GiB`
  (1,073,741,824 bytes). A bare integer is MiB. Fractions, signs, exponents,
  underscores, internal spaces and any other suffix are malformed. The value is
  computed in 128-bit arithmetic and must fit in an unsigned 64-bit byte count.
- Long flags accept both `--flag value` and `--flag=value`. The short `-j`
  accepts `-j N` only; `-jN` and `-j=N` are rejected as malformed to keep the
  short form unambiguous.
- Each limit flag may appear at most once. A second `--jobs` or
  `--memory-limit` (including through `-j`) is a usage error; conflict is not
  resolved silently by last-wins. `--jobs=auto` followed by `--jobs=4` is also a
  duplicate and an error.
- A missing value, an unknown flag, a malformed value or a value out of range is
  a **usage error**: the tool prints a message containing the `RES-E-*` code, a
  usage line and exits 2 without starting a build. Usage errors are not written
  to the diagnostics registry (the existing tools likewise report usage on
  stderr without a registry code); they are part of the resource CLI text.

### 3.2 Validation, precedence and resource errors

| Condition | Code | Exit | Behaviour |
|---|---|---|---|
| `--jobs` not `auto` and not an integer in `1..=256` | `RES-E-JOBS-RANGE` | 2 | Usage error naming the range and the received value |
| `--memory-limit` not `auto` and malformed unit or overflow | `RES-E-MEMORY-FORMAT` | 2 | Usage error naming accepted units and the received value |
| `--memory-limit` explicit and below 64 MiB | `RES-E-MEMORY-RANGE` | 2 | Usage error naming the minimum; not clamped upward |
| Repeated `--jobs` or `--memory-limit` | `RES-E-USAGE-DUPLICATE` | 2 | Usage error |
| Unknown flag or missing flag value | `RES-E-USAGE` | 2 | Usage error |
| Default policy budget below 64 MiB | `RES-E-MEMORY-TOO-LOW` | 1 | Refuse to start; no unit runs |
| Explicit memory above `H = min(A_avail, T_total)` | `RES-W-MEMORY-CLAMPED` | continues | Effective budget is `H`; requested and effective values are recorded; warning on stderr and in the record |
| Explicit `--jobs` above `C_usable` but at most 256 | none (informational event) | continues | Honoured as a user override; recorded; memory admission still applies. No warning is required. |
| Explicit memory at least 64 MiB but `H` below 64 MiB after clamping | `RES-E-MEMORY-TOO-LOW` | 1 | Machine cannot support the minimum; refuse before compiling |
| `--resource-report` path cannot be written | `RES-E-IO` | 1 | Report write failure is a resource error; build output is not committed |
| Sampled driver RSS exceeds the effective budget | `RES-E-COMPILER-MEMORY` | 70 | In-process 50 ms watchdog terminates cleanly with its diagnostic; no abort/signal; partial outputs possible (section 5.7) |

The record always carries `requested` and `effective` values plus `policy`
(`auto` or `explicit`) and any clamp events, so a log reader can tell what the
user asked for and what ran.

### 3.3 Examples

```
themis-build --jobs 4 --memory-limit 2GiB src/main.themis -o out/main
themis-build -j auto --memory-limit 512MB src/main.themis -o out/main
themis-check --jobs 6 --memory-limit=1GiB src/a.themis src/b.themis
themis-build --jobs 0 ...                 # RES-E-JOBS-RANGE, exit 2
themis-build --jobs 257 ...               # RES-E-JOBS-RANGE, exit 2
themis-build --memory-limit 1.5GiB ...    # RES-E-MEMORY-FORMAT, exit 2
themis-build --memory-limit 32MiB ...     # RES-E-MEMORY-RANGE, exit 2
themis-build --memory-limit 64GiB ...     # on a 16 GiB host: clamped to H, RES-W-MEMORY-CLAMPED
```

With 10 total online cores, no affinity or quota bound, and 12 GiB available of
16 GiB total: omitted flags give `jobs = min(10, floor(8.5)) = 8` and
`B = min(12 GiB, floor(13.6 GiB)) = 12 GiB`. The same machine with
`--memory-limit 4GiB --jobs 4` gives `jobs = 4`, `B = 4 GiB`. A container with
16 online host CPUs, cgroup CPU quota 2 cores and memory limit 2 GiB, 1.5 GiB
free in the cgroup: `jobs = min(2, 13) = 2`, `T_total = 2 GiB`,
`B = min(1.5 GiB, floor(1.7 GiB)) = 1.5 GiB`.

### 3.4 What the flags mean with R1 units

Single-file `themis-check`, `themis-lower` and `themis-build` have one unit:
requested jobs are validated, recorded and reported, but effective concurrency
is 1 (`jobs_effective: 1`, `units: 1`). `themis-build --workspace --separate`
has one object unit per reachable module and uses a bounded worker pool of up to
`--jobs` (default 85 percent policy, capped at 256) for the independent
`themis_llvm::build::build_module_object_with_opt` calls, now gated by task-66
memory admission. Before any object directory is created or clang child
started, each module is estimated from its TIR/source bytes and checked against
`B - driver_reserve`: a unit above capacity refuses with `RES-E-UNIT-TOO-LARGE`
and exit 1; otherwise units reserve their estimate in canonical module order
(skipping a unit that does not currently fit), respect `--jobs`, and release
the reservation on completion. When the requested worker set cannot fit
together, one deterministic `RES-W-MEMORY-PRESSURE` warning reports the
capacity, requested workers and largest worker set. Link order, diagnostic
order and artifact bytes remain deterministic by module order.

`--memory-limit` bounds the compiler driver process at runtime through the 50 ms
RSS watchdog described in section 5.7; this applies to the default 85 percent
effective budget as well as explicit values. Stage0 tools do not set
`RLIMIT_AS`/`RLIMIT_RSS` and do not sample or cap `clang`/linker children; link
reservation, measured feedback and family cancellation remain R2/R3. The report
records driver reserve, the effective budget and the watchdog plan
(`limit_bytes`, `interval_ms`, `scope=self-process`, `clang_children=not-sampled`);
on a `--separate` admission refusal `result.primary_code` is
`RES-E-UNIT-TOO-LARGE`. The default sidecar `<output>.resources.json` is
deferred; `--resource-report FILE` writes the `themis.build_resources.v1`
(schema 1.1) record explicitly. Admission now reduces concurrency or refuses
too-large modules automatically; `--jobs` still bounds concurrency, and link or
child-memory overruns remain unsampled.

## 4. Scheduler architecture

### 4.1 Unit graph and phases

When the module and import build plan exists, its deterministic table of
packages, modules, source paths, imports and interface hashes
([module and import design](module-import-resolution.md), sections 4.1, 4.2 and
4.3) is the scheduler input. The scheduler builds a directed acyclic graph:

- one node per module phase task: interface extraction, check (against direct
  imports' interfaces), lower, codegen and object emission; the exact phase split
  is the build plan's choice and the scheduler treats phases as opaque unit
  kinds with declared inputs, outputs and memory class;
- edges from a provider's interface task to each consumer's interface or check
  task, from interface to check, check to lower, lower to codegen, and from all
  needed object tasks to one link barrier for an executable or library target;
- module imports are acyclic in the first increment of the module design; a
  cycle is rejected by the build plan before scheduling, so the graph is a DAG.
  A cycle error is not a resource error and is reported by the driver's own
  code.

Without the build plan there is a single node with one phase chain (the current
behaviour) and the scheduler has nothing to overlap. The graph, not the flag,
determines what can run in parallel. Units are independent only when the build
plan says so: files that V1 `themis-check FILE...` currently treats as one
global namespace are not independent units; the legacy multi-file mode is one
unit or is sequential until the module design's strict mode replaces implicit
lookup.

### 4.2 Worker pool and deterministic ordering

```
            +--------------------- driver thread ---------------------+
            | graph state, reservations, admission, event loop      |
            |  ready set (bounded)     reservations by unit          |
            +----+------------------+------------------+-------------+
                 |                  |                  |
              worker 1           worker 2           worker N      (N = effective jobs)
                 |                  |                  |
            unit task -> cancellation checkpoints -> artifact / error
                 |                  |                  |
            +----v------------------v------------------v-------------+
            | bounded result channel; coordinator releases reservation|
            +---------------------------------------------------------+
```

- A fixed pool of `N` worker threads is created after policy resolution (or the
  driver spawns at most `N` child processes in isolation mode). The coordinator
  is the calling thread; it never runs a unit, so reservations and cancellation
  are centralised.
- Ready units are ordered by `(topological rank, module_id, phase order)`, with
  ranks computed deterministically from the build plan (for example a Kahn
  ordering with module IDs sorted lexicographically as the tie-break). Dispatch
  takes the first ready unit that fits the current memory reservation; it does
  not depend on which worker happens to be free, so the admission sequence is
  deterministic for a fixed graph and a fixed set of estimates. Completion
  order may still vary with timing, but it does not choose the order in which
  units are admitted while the ready set is unchanged.
- **Implemented task-66 subset for `--separate`:** the flat per-module graph is
  all ready at start; worker threads share a mutex/condvar `AdmissionWindow`.
  `try_admit` scans pending module indices in canonical order and reserves the
  first unit that fits (`in_flight < requested_workers` and
  `committed + reservation <= B - driver_reserve`); a blocked unit may be
  skipped for a later unit that fits, always scanning from index zero.
  Workers wait when nothing fits and are woken on release; results are written
  by module index, so objects, link order and error reporting remain canonical
  and deterministic. Completion timing can affect which units are pending
  together, but not the estimate table, warning text, refusal order or output
  bytes. The coordinator-thread/phase graph, ready-set bound, cancellation and
  measured feedback in the rest of this section remain future R2/R3 work.
- Output assembly is canonical: per-unit artifacts are keyed by module ID and
  content hash, and any concatenation, link order or diagnostic list is ordered
  by the build plan's canonical order, never by completion time.
- Results come back on a bounded channel sized to the worker count. A worker
  never blocks forever sending a result: the coordinator drains the channel
  while it waits on admission conditions.
- A unit may consist of several phases; the pipeline may run phases of different
  units at once when their edges allow it. The same reservation rule applies to
  every phase task.

### 4.3 State machine, backpressure and queues

Unit states: `pending` -> `ready` (dependencies complete) -> `reserved` (memory
charged) -> `running` -> `done` | `failed` | `cancelled`. A failed dependency
makes its consumers `cancelled` (not run) and records the cause; a link barrier
runs only when every required object is `done`.

- **Bounded ready set.** Admitted units waiting for a worker are bounded by a
  capacity of `max(2 * N, 8)`; when full, the coordinator stops moving `ready`
  units into the admitted set and leaves them `ready` (or in a dependency-ordered
  pending list). New dependency completions still update the graph; the
  coordinator does not allocate unbounded per-unit futures or channels.
- **Reservation before dispatch.** A unit is charged its reservation before it
  enters the admitted set and holds it until its result is consumed and any
  output buffer released or written to a file. This is the backpressure point:
  if `committed + reservation > B - driver_reserve`, the unit waits even when a
  worker is idle; workers may starve by design rather than overcommit.
- **Result backpressure.** Workers write large artifacts (TIR text, objects) to
  per-unit temporary files, not into unbounded in-memory buffers; the result
  message carries paths, sizes and a bounded diagnostic summary. The
  reservation includes the expected output size; writing beyond the estimate is
  reported as a reservation overrun (section 4.5).
- **Inputs are read once.** Source text is read before its unit starts and its
  size is part of the unit's reservation while it is live; it is released when
  the unit finishes. For many small modules the source bytes are small relative
  to TIR and object output; the accounting covers all of them rather than only
  the largest.
- **Progress and no deadlock.** A worker waiting on nothing holds no
  reservation. The coordinator always drains results before waiting on a
  condition, and a unit whose dependencies are unsatisfiable because of a
  failed or cancelled ancestor is cancelled explicitly. Tests in section 7.3
  include a simulated graph with zero reserved memory to prove the scheduler
  still makes progress and with tight memory to prove it does not deadlock.

### 4.4 Memory accounting

Per-unit memory is accounted by a **reservation model with measured feedback**,
not by per-thread resident-set claims (thread RSS cannot be attributed reliably
in one process, and process-isolated children are the accurate boundary).

```
reservation(unit) = base(phase) + ratio(phase) * input_bytes(unit)
link_reservation  = LINK_BASE                         (clang/linker child)
driver_reserve    = max(8 MiB, min(64 MiB, B / 10))
admit(u) iff committed + reservation(u) <= B - driver_reserve
             and current_free() >= emergency_reserve + reservation(u)
```

- **Task-66 implemented estimates (`res-estimates-v1`) for `--separate`:**
  `reservation(unit) = 32 MiB + 80 * per_module_TIR_JSON_bytes + 32 *
  module_source_span_bytes` (saturating arithmetic). The TIR ratio was
  calibrated from the measured stage0 selfhost build (about 1.91 GB peak RSS
  for 24.75 MB of per-module TIR, roughly 76 bytes per TIR byte) and rounded up;
  `CODEGEN_BASE = 32 MiB` and `CODEGEN_SOURCE_RATIO = 32` remain conservative
  placeholders. `driver_reserve = max(8 MiB, min(64 MiB, B / 10))` is the
  policy-layer value. `capacity = B - driver_reserve`; a unit above capacity is
  refused before any clang child starts, and admitted units release their
  reservation on completion. The estimate table version is recorded in
  admission diagnostics and the resource report; the same version name covers
  the task-66 codegen constants. This is a reservation model, not a physical
  cap on clang children: children are not sampled, the link step has no
  reservation yet, and the driver watchdog still covers only the driver
  process.
- **Future measured feedback (R2/R3).** A coordinator may sample the process
  family footprint (own process plus live children) every poll interval. A
  unit that finishes reports its sampled peak if it ran isolated, or the
  coordinator records the process peak delta as an upper bound. The estimate
  table for later runs (or for the same run's remaining units of the same shape)
  uses `peak * safety_factor` with a safety factor of at least 1.25, capped so a
  single outlier does not starve all other units. Calibration belongs to the
  resource record and is not part of build provenance. `LINK_BASE = 96 MiB` and
  the in-process module estimates (`base = 16 MiB`, `ratio = 32` bytes per
  source byte) remain design placeholders for those future phases.
- **Measured feedback.** The coordinator samples the process family footprint
  (own process plus live children) every poll interval. A unit that finishes
  reports its sampled peak if it ran isolated, or the coordinator records the
  process peak delta as an upper bound. The estimate table for later runs (or
  for the same run's remaining units of the same shape) uses
  `peak * safety_factor` with a safety factor of at least 1.25, capped so a
  single outlier does not starve all other units. Calibration belongs to the
  resource record and is not part of build provenance.
- **Overrun rule.** If live committed reservations exceed
  `B - driver_reserve - emergency_reserve`, admission stops (soft). If the
  sampled footprint exceeds `B`, or a unit's own footprint exceeds
  `2 * reservation(unit)` and the remaining budget would be exceeded, the
  coordinator cancels running units (hard, section 5.3), reports
  `RES-E-MEMORY-EXHAUSTED` and exits 1. It does not wait for the OS to swap or
  abort.
- **Driver and buffers.** The driver reserve covers the coordinator's graph,
  queues, small result messages, the record builder and allocator slack. Large
  buffers are not charged to the driver: source text, TIR text, object bytes,
  LLVM IR and diagnostics belong to a unit or a phase task and are charged or
  streamed to disk. Unknown or unbounded outputs are a defect in the phase
  contract; the default cap for any in-memory diagnostic buffer is part of the
  unit's estimate and large diagnostics are spilled to a file.
- **Output buffers.** A unit's artifact is written to
  `<out>.tmp.<run-id>.<unit-id>` and atomically renamed only after the whole
  build succeeds; the reservation includes the artifact size until rename.
  Renaming is done in canonical order after the link barrier, so a killed or
  failed build never leaves a final artifact that looks complete.
- **Process isolation.** Heavy phases (codegen, link, and optionally all units
  under a future isolation mode) run as child processes. The parent watchdog
  samples the child's footprint and kills it on breach; the child's own
  watchdog enforces its per-unit allowance from inside. This is the accurate
  enforcement boundary; in-process threads are governed by reservations and by
  the family-wide sampled footprint.

### 4.5 Job cancellation on a limit

Cancellation is triggered by: a hard memory breach (section 4.4), free memory
below the emergency floor, swap activity above its threshold while under
pressure, a child killed by a signal or an allocation failure, a user SIGINT or
SIGTERM, or (for compile errors) fail-fast stopping new admissions. Actions:

1. Set the run cancellation flag and per-unit cancellation flags.
2. Stop admitting units immediately; queued or admitted-but-not-running units
   become `cancelled`.
3. Running units observe cancellation at declared checkpoints: token/byte
   loops in the parser, checker and lowerer poll at most every 4096 items or
   every 10 ms; workers between phases check before starting the next phase; a
   child process gets SIGTERM to its process group, a grace period of 2 s, then
   SIGKILL. Jumping out of arbitrary generated code is not required: a prompt
   response within one checkpoint interval is the contract.
4. The coordinator reaps every child, releases every reservation and drops
   every temp file it created (section 5.5), then writes the resource record
   with the cancellation reason and exits with the status in 5.6.
5. A hard resource cancellation is reported as `RES-E-MEMORY-EXHAUSTED` (or
   `RES-E-WORKER-SIGNAL` for a killed child); cancelled units are recorded with
   state `cancelled` and are not counted as compile errors. A compile error
   that triggered fail-fast is reported with its normal diagnostic code; in
   that case queued units are cancelled but the in-flight units are allowed to
   finish unless a resource emergency also occurs.

Why fail-fast does not immediately kill in-flight source-checking units: the
set of errors discovered in a short race would then depend on timing, and the
primary diagnostic would be nondeterministic. Stopping new admissions plus
draining in-flight units is fail-fast for the build pipeline (no link, no new
work, exit 1 at the first error report) while keeping the reported diagnostic
set deterministic in canonical unit order. Under a resource emergency the
priority is the machine, so running units are cancelled too and the primary
code becomes the resource code.

## 5. Fail-fast and no-crash semantics

### 5.1 Failure taxonomy and codes

Proposed `RES-*` codes (names are drafts; the registry decision is in section
9). Error codes are printed by the driver/launcher as
`themis-build: RES-E-...: message` (exit 1) or in CLI usage text (exit 2).
Warnings are log lines and record events, not registry codes.

| Code | Class | Meaning |
|---|---|---|
| `RES-E-USAGE` | CLI (2) | Unknown flag or missing flag value |
| `RES-E-USAGE-DUPLICATE` | CLI (2) | A limit flag was given more than once |
| `RES-E-JOBS-RANGE` | CLI (2) | `--jobs` is not `auto` or an integer in `1..=256` |
| `RES-E-MEMORY-FORMAT` | CLI (2) | `--memory-limit` has a malformed size, arithmetic overflow or unknown unit |
| `RES-E-MEMORY-RANGE` | CLI (2) | Explicit `--memory-limit` is below `MIN_COMPILER_MEMORY` |
| `RES-E-MEMORY-TOO-LOW` | run (1) | The effective budget is below the minimum compiler working set, or the hard ceiling is below it; refused before compiling |
| `RES-E-MEMORY-EXHAUSTED` | run (1) | Future coordinator hard breach: sampled unit/family footprint beyond the budget, emergency free-memory floor crossed, or an overrun that cannot be admitted within budget |
| `RES-E-COMPILER-MEMORY` | stage0 watchdog (70) | Implemented R1: the in-process 50 ms RSS watchdog sampled the driver process above the effective budget (explicit or default 85 percent); ordinary exit 70, deterministic diagnostic |
| `RES-E-ALLOCATION-FAILED` | run (1) | A fallible allocation (`try_reserve` and the like) returned failure and the phase propagated it |
| `RES-E-UNIT-TOO-LARGE` | run (1) | One unit's reservation (or a single mandatory link reservation) exceeds `B - driver_reserve`; the unit is not started |
| `RES-E-WORKER-SIGNAL` | run (1) | A worker child died from a signal (including SIGKILL by the OS, for example an OOM killer) or disappeared; the parent reports and cleans up |
| `RES-E-WORKER-PANIC` | run (1) | A worker child exited through an abort/panic path; parent maps it to a resource/crash diagnostic |
| `RES-E-IO` | run (1) | A required record, temp or artifact path cannot be written or removed |
| `RES-W-MEMORY-CLAMPED` | warning | Explicit memory above the hard ceiling was clamped |
| `RES-W-DETECTION-FALLBACK` | warning | A hardware input could not be detected; fallback used |
| `RES-W-MEMORY-PRESSURE` | warning | Admission paused or concurrency reduced because free memory or swap activity crossed a soft threshold |
| `RES-W-UNIT-REESTIMATED` | warning | A unit ran above its estimate and the estimate was revised |

The source diagnostics, `BUILD-E-*`, `TYP-*`, `SYN-*` and `TIR-*` codes keep
their meanings and exit conventions. A resource failure is not a language
diagnostic with a source span; it carries the tool name, the unit or phase, the
budget and the observed value. If a diagnostic registry change is approved, the
run-class error codes above become a new `resource` category in
`spec/diagnostics/registry.json` (additive registry change, `registry_version`
increment, schema 1.2 unchanged) and the usage codes remain CLI text. Until
that decision the codes are emitted by the driver only.

### 5.2 Layers of protection, in order

1. **Policy and admission (driver policy always on; `--separate` admission
   implemented in task-66).** Detection, the 85 percent formulas, the hard
   ceiling, the 64 MiB minimum and the driver reserve are implemented in the
   policy layer. Task-66 implements per-unit reservations for the
   `themis-build --workspace --separate` object loop: a module that would not
   fit is refused (`RES-E-UNIT-TOO-LARGE`) before clang starts, or concurrency
   is reduced under a deterministic `RES-W-MEMORY-PRESSURE` warning.
   Driver-reserve admission for other units/phases, free-memory/swap pressure,
   measured feedback and hard overrun cancellation remain R2/R3; the
   `RES-E-MEMORY-TOO-LOW` path is the policy layer's existing refusal.
2. **Fallible allocation in the compiler (R1 and R2).** Large, source-driven
   allocations used by parsers, type checkers, text/TIR builders, JSON writers
   and output buffers use `try_reserve` and return `RES-E-ALLOCATION-FAILED`
   instead of growing until the allocator aborts. The active selfhost
   memory-builder work reduces growth at the source; this layer makes the
   remaining growth returnable. A tracked allocation counter in the resource
   crate can give the coordinator phase-level peaks; a custom `GlobalAlloc` is
   an option for a later increment and is not assumed by the policy.
3. **Process isolation (R2 for heavy phases, later for all units).** A child
   process is a crash and accounting boundary. The parent observes exit status,
   signal and sampled footprint; a killed or aborted child becomes
   `RES-E-WORKER-SIGNAL`/`RES-E-WORKER-PANIC` and the build exits 1 with a
   diagnostic instead of the driver dying. The parent's own allocation is small
   and covered by the driver reserve.
4. **OS limits on children (best effort, never the only guard).**
   - Linux: set `RLIMIT_AS` (and optionally `RLIMIT_DATA`) on a codegen or
     worker child to its reservation plus virtual slack; a cgroup
     `memory.max` already in the environment is detected and respected, and the
     parent can create a child cgroup where permitted (not required, not
     assumed in containers without delegation).
   - macOS Apple Silicon: `setrlimit(RLIMIT_AS)` and `RLIMIT_DATA` are
     best-effort and notoriously loose for unified and compressed memory;
     `RLIMIT_RSS` is not a reliable cap. The design does not rely on them for
     correctness: the watchdog sampling `phys_footprint` and the parent kill are
     the enforcement, with `RLIMIT_AS` only as an early backstop on a child
     whose virtual reservations are known. Virtual address space is not resident
     memory; LLVM and Rust runtimes may reserve large virtual ranges, so any
     `RLIMIT_AS` value must include a declared virtual slack and must not be
     set on the driver process.
   - Setting limits on threads is not possible; `setrlimit` is process-wide. An
     in-process worker pool cannot be individually capped by the kernel. That is
     why the in-process layer uses reservations and a family-wide footprint,
     and why process isolation is the target for memory-heavy phases.
5. **Watchdog and emergency stop (R1 stage0 own-process watchdog; R2 family
   coordinator).** In R1 each stage0 tool runs an in-process daemon thread that
   samples its own live RSS every 50 ms against the effective budget and exits
   70 with `RES-E-COMPILER-MEMORY` on a breach (section 5.7). In R2 the
   coordinator (and each isolated child for its own allowance) will sample the
   family's footprint and free memory at the poll interval; crossing the hard
   conditions triggers cancellation and a resource error (`RES-E-MEMORY-EXHAUSTED`
   / `RES-E-WORKER-SIGNAL`). A second signal (SIGINT/SIGTERM) during cleanup
   terminates immediately.
6. **Parent containment.** On any worker failure the coordinator reaps children,
   removes temp artifacts, writes the record and exits. Orphans are avoided by
   placing each child in its own process group, terminating the group on
   cancellation and waiting for every child it spawned before exit.

### 5.3 OOM paths and what "no crash" means

- **Detected before allocation:** admission refuses a unit that does not fit
  (`RES-E-UNIT-TOO-LARGE`) or stops admitting (`RES-W-MEMORY-PRESSURE`);
  fallible allocation returns `RES-E-ALLOCATION-FAILED`; sampled footprint
  breach triggers `RES-E-MEMORY-EXHAUSTED`. These are ordinary error paths with
  cleanup and exit 1. Task-66 implements the per-unit reservation/refusal and
  budget-pressure warning for `--separate` before any clang child starts;
  fallible allocation, family sampling and hard overrun cancellation remain
  future work.
- **OS OOM kill of a child:** the parent sees the signal exit, reports
  `RES-E-WORKER-SIGNAL`, cleans up and exits 1. The driver is not the victim as
  long as heavy phases are isolated; this is the declared reason for R2
  isolation.
- **Allocator abort inside the driver's own process:** Rust's default allocator
  abort on OOM is not catchable. Before process isolation covers every unit,
  this remains a declared residual: the policy headroom, driver reserve,
  fallible large allocations and the 85 percent cap make it unlikely, and an
  abort is a process crash, not a clean `RES-E-*` exit. The design does not
  claim otherwise. Full no-crash for arbitrary inputs is achieved only when
  every unit that can allocate source-proportional memory runs in a child that
  the parent can lose and report.
- **Stack exhaustion:** a separate risk from heap OOM. Deep parsing on a small
  stack already motivates the larger launcher stack in the stage0 selfhost
  path; the resource manager treats stack size as part of a worker's fixed
  overhead (the driver reserve or the child reservation) and the parsers keep
  their existing recursion depth limits. Stack overflow in a child is contained
  like an abort; in the driver it is a residual until units are isolated.
- **Panic or abort in a worker thread** (in-process pool): a worker panic is
  caught at the task boundary with `catch_unwind` where the code is
  unwind-safe, the unit is failed with `RES-E-WORKER-PANIC`, and the run
  cancels and exits 1; an abort that cannot unwind is covered by the same
  residual as allocator abort until isolation. The coordinator never panics on
  worker input.
- **Inputs that are simply too large** (a single source larger than the budget
  can ever hold) are refused early by the unit-too-large rule with a message
  naming the estimate and the limit, rather than attempted.

### 5.4 Swap thrash avoidance

The manager cannot control the kernel's swap policy, and it does not claim to.
It can avoid driving the machine into thrash:

- The budget is at most 85 percent of total RAM and at most currently
  available RAM; swap capacity is never added to either.
- The driver reserve, per-unit reservations and the emergency reserve keep the
  process family below the budget by construction; the OS therefore keeps
  headroom for page cache and other processes.
- The coordinator re-samples available memory and swap activity. Admission
  pauses when free memory falls below `max(32 MiB, 5 percent of total)` or when
  swap-in/out is growing while the build is under pressure
  (`RES-W-MEMORY-PRESSURE`). If available memory falls below the emergency
  floor, or the footprint breaches the budget, hard cancellation runs
  (section 4.5) and the build fails with `RES-E-MEMORY-EXHAUSTED` rather than
  continuing to swap. Task-66 emits `RES-W-MEMORY-PRESSURE` for a budget
  admission reduction when the requested `--separate` worker set cannot fit the
  reservation capacity; it does not yet re-sample free memory or swap, so the
  free-memory/swap thresholds and hard cancellation here remain R2/R3.
- Load average is not used to make this decision because it is host-wide and
  does not measure memory pressure. The memory signals are available memory,
  swap growth and pressure-stall information where the OS exposes it.

### 5.5 Graceful cleanup

Cleanup is structured so every failure path runs it:

- A run-scoped temp directory (or per-unit temp paths with a recorded run id)
  holds partial artifacts, spilled diagnostics and child outputs; it is removed
  on success after rename and on failure in a `Drop` guard and in the explicit
  error path.
- Child processes are terminated as process groups (SIGTERM, 2 s grace,
  SIGKILL), reaped, and never outlive the driver. Any child not reaped within
  the grace period causes a `RES-E-WORKER-SIGNAL` diagnostic and an immediate
  kill loop before exit.
- Final output paths (executable, object, sidecars) are written under temp
  names and renamed only after the entire build succeeds, in canonical order. A
  failed or cancelled build leaves a previous output in place and no new
  half-written final file. Partial temp files are deleted.
- The resource record is written even on failure when a record path is
  available; it is the evidence of what happened. Failure to write an explicitly
  requested record is `RES-E-IO` and overrides a would-be success.
- No lock files, pid files or global state are left behind. The scheduler holds
  no filesystem lock across builds.

### 5.6 Exit statuses and signals

| Status | Meaning |
|---|---|
| 0 | Build succeeded under the effective limits |
| 1 | Compile/build failure: source diagnostics, `BUILD-E-*`, or `RES-E-*` run error (`MEMORY-TOO-LOW`, `MEMORY-EXHAUSTED`, `ALLOCATION-FAILED`, `UNIT-TOO-LARGE`, `WORKER-SIGNAL`, `WORKER-PANIC`, `IO`) |
| 2 | Usage/CLI validation error: unknown flag, missing value, duplicate limit flag, malformed or out-of-range `--jobs`/`--memory-limit`; no build starts |
| 130 | SIGINT received and handled: cancellation and cleanup completed, then exit with 130 |
| 143 | SIGTERM received and handled: cancellation and cleanup completed, then exit with 143 |

| 70 | Stage0 in-process RSS watchdog: `RES-E-COMPILER-MEMORY` (ordinary exit, not a signal/abort; same memory-resource status family as the runtime) |

A worker killed by a signal is not the driver's signal: the driver reports
`RES-E-WORKER-SIGNAL` and exits 1 in the R2 coordinator path. The R1 in-process
stage0 watchdog uses ordinary exit 70 with `RES-E-COMPILER-MEMORY`. Existing
tool-specific statuses are unchanged when no resource failure occurs
(`themis-check` still exits 1 only with `--check` on a diagnostic,
`themis-parse` still exits 0 without `--check`, and so on); the flags add
resource failures to exit 1 (validation, compile and R2 coordinator errors) and
exit 2 (validation), plus the watchdog's exit 70.

### 5.7 Stage0 in-process RSS watchdog (R1, implemented)

All four stage0 tools (`themis-build`, `themis-lower`, `themis-check`,
`tir-check`) start a daemon thread after resolving the compiler policy, before
any compilation work. The thread:

- samples the tool process's live resident/footprint bytes every 50 ms via
  `themis_runner::sys::sample_self_rss()` (macOS `proc_pid_rusage` V4 footprint,
  resident fallback; Linux `/proc/self/status` `VmRSS`);
- compares against the effective budget `B` (`--memory-limit` when explicit, or
  the default `min(available, floor(0.85 * total RAM))` when auto) -- the same
  value reported in `effective.memory_limit_bytes`, so the default policy is
  enforced, not only explicit flags;
- on `sampled_rss > B`, writes one deterministic diagnostic
  `<tool>: RES-E-COMPILER-MEMORY: process resident memory <rss> bytes exceeded effective memory budget <budget> bytes (policy=<auto|explicit>, interval_ms=50); terminating with exit 70`
  to stderr and exits with ordinary status 70 (not an abort or signal). The run
  report records the armed plan under `watchdog` (`enabled`, `interval_ms`,
  `limit_bytes`, `scope: self-process`, `clang_children: not-sampled`).

Deterministic/behavioral checks in `tests/runtime-perf`: the default auto policy
report arms the watchdog at the 85 percent effective limit; a 64 MiB explicit
limit on the selfhost source makes `themis-lower`, `themis-build --lib` and
`themis-check` exit 70 with `RES-E-COMPILER-MEMORY`; normal default builds keep
their previous exit 0, edit stderr behavior and byte-identical artifacts.

Limits and residuals (deliberate, stated precisely):

- **Driver process only.** `clang`, the linker and any other child process are
  not in the sampled RSS; their memory is outside this watchdog. Stage0 memory
  enforcement therefore bounds the Rust driver (including in-process LLVM
  emission, TIR documents, buffers and allocator slack) but not the toolchain
  child. Selfhost launcher has its own watchdog; process-group/family
  accounting and child `RLIMIT` are R2.
- **Sampling window.** A transient spike shorter than the 50 ms interval, or a
  process that finishes before the first sample, can pass without triggering;
  the watchdog is a fail-fast guard, not a hard allocator cap. Sampling wakes
  once per interval and reads the OS probe; overhead is negligible in the
  measured baselines.
- **Asynchronous exit.** Exit happens from the watchdog thread; partial output
  or temp files may remain, and no resource report is written on a watchdog
  exit (the process terminates immediately). That is acceptable for a
  fail-fast memory guard and is not claimed as cleanup.
- **Platform.** The probe is implemented for macOS and Linux; other targets
  have no sample and the watchdog is inactive (not claimed as enforced).
- **Post-exit cleanup.** Threads/children are reclaimed by process exit; the
  watchdog does not kill clang children (they see the parent exit and may be
  reparented/exit; no process-group kill in R1).

## 6. Surfacing limits: records, logs and provenance

### 6.1 `themis.build_resources.v1` sidecar

A run writes a proposed `themis.build_resources.v1` canonical JSON record. The
name, fields and owning specification are drafts; the design requires the
semantics below.

Where: `themis-build` and the future driver write `<output>.resources.json`
next to the other sidecars by default and to `--resource-report FILE` when
given; `themis-check` and `themis-lower` write it only when
`--resource-report FILE` is given, with the record written to `-` meaning
standard error as an alternative to a path. The stage0 selfhost launcher takes
`--resource-report FILE` and writes the same record; a Themis compiler can
serialize it as `Text` without a new runtime dependency.

Fields (draft; values below are illustrative):

```json
{
  "schema_version": "1.1",
  "record_kind": "build_resources",
  "tool": "themis-build",
  "policy": "auto",
  "requested": { "jobs": "auto", "memory_limit": "auto" },
  "effective": { "jobs": 6, "memory_limit_bytes": 12884901888 },
  "detected": {
    "detection": "os",
    "cores_total": 8,
    "cores_usable": 8,
    "cores_affinity": 8,
    "cgroup_cpu_quota_milli": null,
    "total_ram_bytes": 17179869184,
    "available_ram_bytes": 12884901888,
    "page_size": 16384,
    "load_avg": [2.31, 2.05, 1.87],
    "swap_used_bytes": 0
  },
  "limits": {
    "percent": 85,
    "max_workers": 256,
    "min_compiler_memory_bytes": 67108864,
    "hard_memory_ceiling_bytes": 12884901888,
    "driver_reserve_bytes": 67108864,
    "estimate_table_version": "res-estimates-v1"
  },
  "watchdog": {
    "enabled": true,
    "interval_ms": 50,
    "limit_bytes": 12884901888,
    "scope": "self-process",
    "clang_children": "not-sampled"
  },
  "events": [
    { "seq": 0, "kind": "policy", "detail": "auto: jobs=min(usable=8,floor(85*8/100)=6)" },
    { "seq": 1, "kind": "admission", "unit": "demo.core", "estimated_bytes": 50331648 }
  ],
  "units": [
    { "unit": "demo.core", "kind": "module", "estimated_bytes": 50331648,
      "peak_bytes": 46137344, "state": "done" },
    { "unit": "demo.app", "kind": "module", "estimated_bytes": 35651584,
      "peak_bytes": null, "state": "cancelled" }
  ],
  "result": { "exit_status": 1, "primary_code": "RES-E-MEMORY-EXHAUSTED" }
}
```

Rules:

- The record is **run evidence**, not build provenance. It contains
  environment-dependent values (available memory, load average, observed
  peaks, unit states) and is not reproducible between runs. It is not hashed
  into artifacts, not embedded in object files and not part of
  `themis.build_provenance.v1` or package content hashes.
- Fixed policy values and the estimate-table version are recorded so a reader
  can re-derive the effective jobs and memory from the detected inputs. The
  record is canonical JSON with stable field ordering and a fixed top-level
  field set for schema 1.1; schema 1.1 adds the `watchdog` object described in
  section 5.7 to the schema 1.0 draft (an additive draft extension; the record
  is not hashed into artifacts). New fields bump the record schema version.
- On failure the record is still written (if a record path is available), with
  the primary code, cancelled unit states and the events that led to the stop.
- Tests compare deterministic subsets (policy arithmetic, validation, unit
  ordering) and normalise or inject the sampled fields; no test asserts a
  timestamp or an exact free-memory value.
- The record never contains source text, argv secrets, user names or absolute
  home paths beyond the output/report paths the user supplied; units are named
  by module ID, not by host absolute path, unless the path is the user's
  output.

### 6.2 Logs and diagnostics

- One startup summary line on stderr, stable key=value form:
  `themis-build: resources policy=auto jobs=6 memory_bytes=8589934592
  cores_total=8 cores_usable=8 total_ram=17179869184
  available_ram=12884901888` (the record has the full breakdown). With an
  explicit flag the line shows `policy=explicit` and the requested value. The
  existing `themis-build: ok ...` success line stays; a resource line is
  additive and does not change existing parsers of the `ok` line.
- Policy-changing events while the build runs: task-66 emits one
  `RES-W-MEMORY-PRESSURE` line at `--separate` admission planning when the
  requested worker set cannot fit, and one `RES-E-UNIT-TOO-LARGE` line on
  refusal; future pause/resume transitions, `RES-W-UNIT-REESTIMATED` and the
  clamp/fallback warnings follow the same stderr convention. Admission
  diagnostics include the module ID, estimate, capacity, effective budget,
  driver reserve and `estimate_table=res-estimates-v1`; the refusal is recorded
  in `--resource-report` as `result.primary_code=RES-E-UNIT-TOO-LARGE` with
  exit status 1.
- `--json` modes of existing tools keep their current documents; resource
  information is added only through a schema version bump where an owning spec
  requires it. The first increment uses the sidecar and stderr, not new fields
  in `themis-check` or `themis-lower` JSON. The future driver's machine report
  may include a `"resources"` object keyed to the record schema, added under
  its own schema version.
- The selfhost launcher prints the resource summary and maps a resource
  failure to exit 1 with a `RES-E-*` line; the Themis compiler returns a text
  beginning `ERROR: RES-E-...` in its existing return convention until the R6
  registered-diagnostics work covers it.

### 6.3 Provenance and build records

- `themis.build_provenance.v1` is a **closed** ABI record (THEMIS-ABI-001
  section 6.1). This design does not add resource fields to it, does not change
  its bytes, and does not make `reproducible` depend on jobs or memory. A build
  with `--jobs 1` and a build with `--jobs 8` that both succeed must produce
  identical artifact bytes and identical provenance bytes; only the resource
  sidecar differs. Tests in section 7 assert that.
- `themis-build`'s `.build.json` is a separate build record; the resource
  sidecar sits beside it and references the same output and tool version. The
  record is not embedded in the executable.
- Package provenance (`themis.provenance.json`) describes package content, not
  a compiler invocation; it is unchanged. If the release process wants to bind
  a build's resource record to an evidence package, that is a new optional
  evidence reference with its own schema and owning artifact; the design does
  not claim it exists.
- Because the resource record is excluded from artifact and provenance hashes,
  a reproducible build's claim is unchanged; the record must say so explicitly
  (`"included_in_provenance": false` is not needed if the record kind is
  distinct, but the schema text states the exclusion).
- If resource limits are later required to be provable from provenance, the
  owning route is: new record schema, new field in a later build provenance
  version under the ABI/architecture change process, decision record, and
  updates to the pins. That is out of scope here.

## 7. Testing and evidence

Some tests exist now: `compiler/crates/runner/src/compiler_resource.rs` covers
policy/flags/watchdog arithmetic, `compiler/crates/llvm/src/parallel_admission.rs`
covers the task-66 estimate/plan/window state machine, and
`tests/runtime-perf` has black-box checks `perf_stage0_build_flags_and_report`,
`perf_stage0_default_watchdog_report`, `perf_stage0_watchdog_low_cap`,
`perf_parallel_separate_build`, `perf_parallel_admission_tiny_budget`,
`perf_parallel_admission_many_modules` and `perf_parallel_admission_refusal`.
The remaining named cases below are drafts for future `tests/resources` and R2/R3
crate integration tests.

### 7.1 Resource detection and policy unit tests

- The policy module is a pure function over an injected `DetectedResources`
  record. Unit tests use table-driven golden vectors: the core table in 2.2
  (1, 2, 3, 4, 6, 8, 10, 12, 16, 32, 64 total; affinity 1..8 on a 16-core
  machine; quota 0.5, 1, 2, 3 on 16; cpuset subsets), memory vectors (free
  above 85 percent, free below 85 percent, free below 64 MiB, total small,
  explicit above hard ceiling, explicit below minimum), and fallback vectors.
  Boundary tests: `C_total = 1`, `C_total` so large that 85 percent exceeds 256,
  `A_avail = T_total`, `A_avail = 0`, integer overflow values.
- Detection has a platform-probe trait (`sys` module) with a fake probe for
  tests. macOS real-probe tests compare `hw.logicalcpu`, `hw.memsize` and
  `host_statistics64` results with an independent in-test read of the same
  syscalls on Apple Silicon; they are environment-gated to macOS arm64 and are
  not part of the portable conformance count. Linux tests inject fixture
  `/proc` and cgroup directory trees (cgroup v2 `cpu.max`, `memory.max`,
  `memory.current`, `cpuset.cpus.effective`; v1 `cpu.cfs_quota_us`,
  `memory.limit_in_bytes`, `memory.usage_in_bytes`) and do not need root or a
  real container. A test that fails to parse a cgroup file must fall back to
  absent, not crash or assume unlimited.
- A golden record test compares the resource record's deterministic subset
  (policy, requested, effective, limits, events without timing) against a fixed
  expected JSON; sampled detection fields are injected.

### 7.2 CLI low-cap negative tests

Black-box cases against the driver binary (and the launcher once it takes the
flags):

- `--jobs 0`, `--jobs -1`, `--jobs 257`, `--jobs 1.5`, `--jobs abc`,
  `--jobs 0x4`, duplicate `--jobs`, missing value: exit 2, `RES-E-JOBS-RANGE`
  or `RES-E-USAGE-*`, no build output, no artifacts created.
- `--memory-limit 0`, `--memory-limit 12XB`, `--memory-limit 1.5GiB`,
  `--memory-limit 64GiB` (accepted and clamped with warning),
  `--memory-limit 32MiB` (usage error), `--memory-limit 9223372036854775808GiB`
  (overflow), missing value, duplicate flag: exit 2 or clamp behaviour as
  specified, no build.
- Low-cap run: compile a small fixture under a budget below the unit's
  reservation or the minimum working set and assert exit 1 with
  `RES-E-MEMORY-TOO-LOW` or `RES-E-UNIT-TOO-LARGE`, no SIGABRT/SIGSEGV signal
  status, no final output, temp directory removed, and the resource record
  written when requested.
- `--jobs 8` on a one-module build: exit 0, record `jobs_requested: 8`,
  `jobs_policy` from the machine, `jobs_effective: 1`, units length 1; help
  text states that one module cannot be parallelised until the module graph
  exists.
- Clamp: `--memory-limit 64GiB` on a 16 GiB host exits 0 for a small fixture
  with `RES-W-MEMORY-CLAMPED`, `requested` 64 GiB, `effective` at most `H`.
- Signal handling: a running build interrupted by SIGINT exits 130, leaves no
  child processes, removes temp files and does not overwrite a previous output;
  SIGTERM exits 143; a child killed by SIGKILL yields exit 1 with
  `RES-E-WORKER-SIGNAL` and cleanup.

### 7.3 Scheduler simulation and concurrency tests

- Scheduler unit tests run the real scheduler over a synthetic graph with
  injected units (no compiler needed) and assert: topological dependencies are
  never violated; running units at any instant <= effective jobs; committed
  reservations never exceed `B - driver_reserve`; a zero-memory path makes
  progress; a tight budget serialises or refuses as specified; fail-fast stops
  admissions and reports the primary error in canonical order; a failed
  dependency cancels its consumers; cancellation is observed by a unit waiting
  at a checkpoint and by a child process; no deadlock when the ready set is
  bounded and results are drained.
- Randomized schedule tests vary worker timing with an injected clock and
  deterministic seed, run the same graph many times, and assert identical
  artifact bytes, identical canonical unit order and identical primary error;
  they do not assert identical completion order.
- Determinism test on the real driver (after R2): a fixture with 16 to 64
  independent modules compiled under `--jobs 1`, `--jobs 2`, `--jobs 4`,
  `--jobs 8` and default, and under two different memory limits, produces
  byte-identical outputs and identical diagnostics, and only the resource
  record differs. A failing graph produces the same primary diagnostic code
  and source diagnostic under every job count.
- Backpressure test: a graph with more ready units than the ready-set capacity
  and a small budget completes without unbounded queue growth (the test's
  allocator/counter asserts the admission queue length bound) and without
  starting more units than reservations allow.

### 7.4 Memory-cap and stress tests

- A stress fixture compiles a generated module set under a deliberately tight
  budget (for example a budget equal to the measured single-unit peak plus 25
  percent) and asserts success with concurrency reduced, or a clean
  `RES-E-MEMORY-EXHAUSTED`/`RES-E-UNIT-TOO-LARGE` failure, never a crash. The
  tight budget is derived from a measurement in the same run, not hard-coded
  across machines. In R1, with one in-process unit, this assertion is limited
  to refusal paths (`MEMORY-TOO-LOW`, `UNIT-TOO-LARGE`) and the declared
  abort residual; the never-crash assertion for arbitrary tight budgets is an
  R2 requirement with process-isolated units.
- An OOM injection test makes a unit allocate past its reservation up to the
  budget (or uses a test-only allocation hook) and asserts the overrun rule,
  cancellation, cleanup and record. A child that allocates until killed is
  covered by the watchdog test; the parent must report `RES-E-WORKER-SIGNAL`
  (or `RES-E-MEMORY-EXHAUSTED` if the watchdog fired first) and exit 1.
- A signal test kills a codegen child externally and asserts the parent's
  behaviour; a process-group test asserts no orphan survives a failed build.
- macOS Apple Silicon probe parity and container-fixture tests from 7.1 are
  run in their environments; stress tests that sleep or rely on wall time are
  in the opt-in stress mode, not the default conformance gate, so the default
  suite stays fast and deterministic. The resource suite records which cases
  ran and which were environment-skipped, like other suites' RESULTS.
- A soak run (minutes, opt-in) compiles a medium module set repeatedly at the
  default policy while sampling footprint, available memory and swap; it
  records peak footprint vs budget and asserts the budget and emergency reserve
  were never crossed on a quiet machine. Soak results are evidence, not a
  portable pass/fail threshold.

### 7.5 Record, log and provenance tests

- The resource record validates against its schema, has a fixed field order,
  and contains requested/effective/policy/detected/limits/events/units/result.
- A successful build under `--jobs 1` and under default/`--jobs N` produces
  identical provenance bytes, artifact bytes and `.build.json` (excluding the
  resource sidecar); a test asserts the provenance and artifact hashes are
  equal and the resource records differ.
- `--resource-report` on failure writes a record with the primary code and
  cancelled units; a read-only path triggers `RES-E-IO` and exit 1.
- Log tests capture stderr and assert the summary keys, warning transitions and
  that no per-unit source text is logged.
- Round-trip tests regenerate the policy from the record's detected inputs and
  compare with effective values; a record with `policy: explicit` shows the
  requested limits.

### 7.6 What the tests do not establish

Tests are observations on the recorded machine and fixtures. They are not a
proof that every allocation is budgeted, that the OS will never swap or kill a
process, or that the 85 percent policy yields any particular throughput. The
declared residuals in section 9 remain after the tests.

## 8. Integration plan

### 8.1 Stage0 Rust and Themis split

| Concern | Stage0 Rust (now and R1/R2) | Selfhost launcher and Themis (R3/R4) |
|---|---|---|
| OS detection | New std-only crate (working name `themis-resources`): policy, flag parser, scheduler and record modules under `#![forbid(unsafe_code)]`; one audited FFI module for macOS probes; Linux via std and proc/sys files | Launcher C (already the I/O shim) performs the same probes with libc/Mach calls and passes a `ResourceProfile` record of Ints/Text to Themis; or a narrow host capability does, when the language has one. Themis code never calls the OS directly |
| Policy arithmetic | Rust `policy` module; unit-tested | The launcher computes the same policy (from the shared golden vectors) so it can enforce limits around the Themis call, and passes the detected inputs, requested flags and effective values to Themis; the Themis `policy` function recomputes the formula and cross-checks the values. Golden vectors generated from one table run against both implementations so the two cannot drift silently |
| Flag parsing and validation | Rust CLI for `themis-check`, `themis-lower`, `themis-build`, future driver | Launcher parses argv (it already owns argv), applies the same grammar and errors, and passes requested jobs/memory and resolved policy to Themis; help text stays in the launcher |
| Scheduler | Rust worker pool (threads) plus process isolation for codegen/link and later all units | Themis has no threads/process-spawn in the current selfhost subset. The launcher owns a process pool and invokes the Themis compiler once per worker unit, or a future host capability `spawn/wait/kill` is added; the Themis driver owns graph state and admission, the launcher enforces and reports |
| Memory enforcement | Admission, `try_reserve`, child RLIMIT best effort, watchdog, process groups | Launcher sets `setrlimit` on children and watches them; the Themis compiler's allocator and builders must return failure on budget exhaustion instead of aborting (language/runtime change, section 8.3); until then the launcher's process isolation is the crash boundary |
| Records and logs | Sidecar writer, stderr summary, warnings/errors | Themis returns a resource record Text and error Text; launcher writes the sidecar and stderr line, maps errors to exit statuses |
| Provenance | Unchanged closed ABI record; sidecar excluded from hashes | Unchanged; selfhost provenance stays the stage0/backend provenance; the resource record is run evidence |

The resource manager is a driver concern, not a language feature. No grammar,
TIR, ABI or diagnostics schema change is required for R1/R2 beyond the optional
new record/document artifacts. The new record and possible `resource` code
category are specification changes in their own right and need the owning
artifact and a decision (section 9).

### 8.2 Staged deliverables and exit criteria

**R0 (this note).** `docs/design/compiler-resource-manager.md` only. Exit: doc
reviewed and linked; no code, flags, pins or release docs changed.

**R1: detect, parse, report, single-unit enforce (stage0 policy/flags/report
implemented; memory enforcement deferred to R2).**
- Add the resource crate: detection with fake/real probes, policy function,
  CLI parser, record types and writer, process-footprint sampling; unit tests
  and golden vectors from section 7.1/7.2.
- Add `--jobs`/`-j`, `--memory-limit`, `--resource-report` to `themis-build`,
  `themis-check`, `themis-lower` (and the selfhost launcher flags after the
  stage0 shape is agreed); help text states effective jobs is 1 for one unit.
- Enforce the memory budget around the single unit: estimate, reservation,
  admission (one unit), driver reserve, child limit for codegen/link, overrun
  and emergency checks; `try_reserve` in the large builders touched by the
  slot; low-cap and validation negative tests; records and logs with the
  closed provenance untouched.
- Exit: resource suite green with one-node graph; existing suites unchanged;
  default 85 percent values covered by table tests; no new use of `unsafe`
  outside the audited probe module; docs updated for the flags.
- Known limit: no parallel speedup for one module; `jobs_effective` is 1 for
  one module; in-process allocator abort residual declared.
- **R1 implementation status (2027-01-02):** `compiler/crates/runner/src/compiler_resource.rs`
  implements detection/policy/flag parsing/summary/`themis.build_resources.v1`
  schema 1.1 report and the 50 ms in-process RSS watchdog (8 unit tests;
  `sys::sample_self_rss` is the audited macOS/Linux probe); `themis-build`,
  `themis-lower`, `themis-check` and `tir-check` accept `--jobs`/`-j`,
  `--memory-limit`, `--resource-report`, arm the watchdog at the effective
  budget (explicit or default 85 percent), print the stable resource summary
  when a resource flag/report is requested (the default silent path keeps
  existing stderr-determinism gates green), and write the report on success
  (`themis-build` also on build failure). A watchdog breach emits
  `RES-E-COMPILER-MEMORY` and exits 70 (ordinary status, section 5.7).
  `--jobs` bounds the parallel `--separate` module-object pool; single-module
  tools keep effective concurrency 1. Not yet implemented: `RLIMIT`/child
  limits, clang-child/family sampling, driver-reserve admission, default
  sidecar, failure-path reports for lower/check and watchdog exits, and the
  module-graph scheduler. `tests/runtime-perf` has 21 deterministic checks
  covering flags/report arithmetic, default-policy watchdog arming, low-cap
  watchdog clean exit 70 for lower/build/check, artifact identity across
  limits, normal builds and the parallel separate build; stage0/selfhost
  compile timings are in its non-normative `BASELINE.md`.

**R2: module-graph parallel driver.**
- After the module and import build plan lands: consume
  `themis.build_plan.v1`, build the module-phase DAG, run the bounded worker
  pool with reservations, backpressure, fail-fast and cancellation; parallel
  interface extraction and per-module check/lower/codegen where dependencies
  allow; link barrier.
- Process isolation for codegen/link (and an option to isolate every unit);
  parent watchdog, process groups, cleanup; LLVM/clang child budget.
- Determinism tests across job counts and memory limits on a 16-to-64-module
  fixture; scheduler simulation and stress tests; record units and events.
- Exit: byte-identical outputs and diagnostics across jobs/memory; budgets
  enforced under stress; no-crash for isolated units; resource suite includes
  multi-unit cases; default policy table still exact.
- Known limit: in-process check/lower units still share the driver process in
  the default mode unless isolation is enabled; the residual narrows to those
  units and is closed when isolation is the default.

**R3: selfhost launcher policy and Themis-side scheduling.**
- Extend the C launcher (currently the I/O shim) to parse the same flags,
  sample the same OS inputs, apply the same policy, pass a `ResourceProfile`
  to Themis, set child limits and write the resource record. Themis implements
  the policy formula on the record and, when the selfhost module graph exists,
  graph scheduling; the launcher owns process spawn/wait/kill as a host
  primitive.
- The stage1/stage2 fixed point and current bootstrap gate remain unchanged:
  resource limits must not change TIR or object bytes. Cross-check policy
  vectors between Rust and Themis.
- Exit: launcher flags and record verified; selfhost compile under low caps
  reports resources and does not crash the driver; fixed point still passes.
- Known limit: stage0 Rust and LLVM/clang remain the seed and backend; the
  selfhost compiler still does not have a full module graph at the start of
  R3 and may run with one unit until the module graph work lands.

**R4: true self-contained compiler runtime path.**
- Themis-side allocator/builders return resource failure instead of aborting;
  the driver scheduler and policy live in Themis; the host shim is limited to
  OS queries, process spawn/wait/kill, file I/O and the resource record writer;
  no external runtime library beyond the OS and the pinned codegen toolchain.
- Parallel workers are processes driven by the Themis coordinator through the
  host capability; every memory-heavy unit is isolated; the launcher crash
  boundary is replaced by a supervisor/worker boundary that is itself part of
  the compiler.
- Exit: self-contained resource policy and flags execute under the selfhost
  compiler; low-cap and stress tests pass on the selfhost path; fixed point
  still holds; limitations state exactly what remains external (LLVM/clang
  toolchain, OS, stage0 seed for the first generation).
- This stage is a change to the language/runtime hosting boundary and needs its
  own design and decision; this note only states the requirements.

### 8.3 What must change for a true self-contained compiler

- **OS information and control.** Themis has no syscall or OS interface in the
  current subset. Detection, `setrlimit`, process spawn/wait/kill, signal
  handling and footprint sampling must be provided by a host shim (the
  launcher, later a minimal runtime capability). The shim is part of the trusted
  boundary and must be documented in the TCB manifest; it should expose narrow
  operations, not an arbitrary FFI surface. No external runtime process or
  daemon is required: the OS and the pinned codegen toolchain are the only
  external dependencies.
- **Concurrency.** The selfhost compiler's current source subset does not use
  parallel task execution, and the launcher runs one compile call per process;
  a process pool in the launcher is the first mechanism. A later language
  runtime with spawn/wait/kill or threads makes the Themis coordinator
  self-sufficient. Thread-based in-process workers need a memory model and
  allocator story that this note does not add.
- **Allocation with failure.** Themis allocation through `Allocator` has no
  recoverable allocation-failure result for compiler code to propagate in the
  current subset; an allocation that cannot be satisfied is not a `Result`
  error. Graceful `RES-E-ALLOCATION-FAILED` requires a budget-aware allocator
  and a failure value in the error model for the compiler's code paths. Until
  then, process isolation contains an allocation failure or abort and the
  driver reports it; the self-contained compiler's no-crash guarantee is
  bounded by this gap.
- **Module graph.** The selfhost compiler is one module and compiles one input.
  Parallel units require the module and import design's plan, interfaces and
  multi-unit driver in selfhost language form; the scheduler in this note is
  ready before that, but does nothing until it exists.
- **Builder memory.** The active memory-builder fix reduces peak growth in the
  text/TIR builder; a self-contained compiler additionally needs checked growth
  and reservation feedback in the builder itself so a large input returns a
  resource error instead of exhausting the allocator.
- **Flags and help.** The launcher (or a future Themis argument representation)
  owns argv; the same grammar, defaults and exit statuses are required, with
  the same golden vectors.
- **No external runtime.** The end state uses the OS, the pinned LLVM/clang
  toolchain and the compiler's own code; it does not depend on Rust binaries,
  a Python runner or a daemon at compiler run time. Stage0 Rust remains the
  bootstrap seed until a selfhost generation can build the next one.

### 8.4 Dependencies on concurrent work

- **Module and import design.** R2 depends on the build plan and interface
  records defined there; this note consumes them as opaque units and does not
  redesign imports. R1 is independent. The build plan's canonical ordering is
  the scheduler's deterministic order; if the plan changes its ordering, the
  resource record's unit order changes with it, and determinism tests use the
  plan's order rather than a second ordering rule.
- **Memory-builder fix.** R1/R2 memory estimates use measured peaks from the
  compiler as it is; when the builder fix changes those peaks, the estimate
  table version and stress measurements are updated. The policy, flags,
  reservation arithmetic, record format and failure semantics do not depend on
  the builder's internal representation or on the fix's landing date.
- Neither dependency blocks this note, its review or R1.

## 9. Honest non-claims and open decisions

### 9.1 Non-claims

- R1 implements the stage0 policy/flags/report, the own-process RSS watchdog
  and bounded parallel `--separate` module-object builds; task-66 adds
  per-module reservation admission, `RES-E-UNIT-TOO-LARGE` refusal and
  `RES-W-MEMORY-PRESSURE` for `--separate`; other R2/R3 items remain proposals.
  No registry code change exists: `RES-E-COMPILER-MEMORY`,
  `RES-E-UNIT-TOO-LARGE` and `RES-W-MEMORY-PRESSURE` are emitted by the driver
  until the registry decision below.
- Single-file tools remain single-unit and single-threaded; `--jobs` on a
  one-module build means effective concurrency 1. Only workspace `--separate`
  uses the bounded parallel object pool today.
- The stage0 RSS watchdog bounds only the driver process and only after
  sampling; clang/linker children, sub-50 ms transient spikes, platforms other
  than macOS/Linux, and partial files/no-report on asynchronous watchdog exit
  are stated residuals in section 5.7.
- 85 percent is an upper bound from a snapshot of free memory and total online
  cores, not a reservation, a guarantee of utilisation, a guarantee against
  swap, or a guarantee against an external process taking memory after the
  snapshot.
- Available memory is an estimate, most visibly on macOS where
  `host_statistics64` free/inactive/speculative/purgeable pages are not the
  same as "memory the kernel will hand out". The headroom, emergency reserve
  and re-sampling are mitigations, not proofs.
- In-process Rust allocator failure can still abort the driver until every
  memory-heavy unit runs in an isolated process. The no-crash claim is bounded
  by that staging and is stated per stage in section 8.2.
- `RLIMIT_AS` and `RLIMIT_DATA` are best-effort on macOS Apple Silicon and are
  not the primary enforcement anywhere; no claim is made that they bound
  unified/compressed memory. Virtual address space is not resident memory.
- Load average is not in the default policy; no adaptive load-aware scheduling
  is claimed. A future load guard may only lower concurrency and is not part of
  the initial flags.
- Windows and other platforms are not covered by the probes in this note;
  their fallback is conservative, and a real port needs its own detection and
  tests.
- The resource record is not build provenance, is not embedded in artifacts and
  is not reproducible. No claim is made that `themis.build_provenance.v1`, the
  ABI, TIR, the diagnostics registry or package provenance change in R1/R2.
- The self-contained compiler and runtime are R4 goals, not current behaviour.
  The stage0 Rust seed, LLVM/clang toolchain and OS remain external.
- Stress and soak results are machine-specific evidence, not portable
  thresholds; no throughput number, speedup or latency claim is made here.

### 9.2 Open decisions

| Decision | Proposed default | Owner to confirm |
|---|---|---|
| Owning specification and schema for `themis.build_resources.v1` | new companion record or a schema addition in the build/evidence area; record kind distinct from provenance | architecture/build and release docs |
| New crate name `themis-resources` and its workspace membership; TCB manifest entry for the macOS FFI module | yes, one crate with one audited `sys` module | architecture/TCB and lead |
| Flag set for R1: `--jobs`/`-j`, `--memory-limit`, `--resource-report` only | yes; no environment variable and no config file | lead and CLI owners |
| Which phases are process-isolated in the first parallel increment | codegen and link first; option for all units; all units by default in R4 | selfhost/module work and lead |
| `MIN_COMPILER_MEMORY` (64 MiB), driver reserve formula, and initial estimate constants | R1 minimum and driver reserve as drafted; task-66 calibrated `--separate` codegen estimates in the row below; future measurements may revise with recorded evidence | runtime and release evidence |
| Whether `--jobs` above usable cores should warn or stay silent | stay silent, record an informational event | CLI owners |
| Whether explicit `--memory-limit` above the hard ceiling is clamped with a warning or rejected | clamp with `RES-W-MEMORY-CLAMPED` and record requested vs effective; the hard ceiling is not user-overridable | safety and CLI owners |
| Load guard as a future opt-in flag | deferred, lower-only, never default | lead |
| Resource record written by default for `themis-build` as a new sidecar | deferred to R2: R1 writes it only with explicit `--resource-report` (schema 1.1); `themis-check`/`themis-lower`/`tir-check` only with the flag | release evidence owners |
| Stage0 memory enforcement mechanism | **R1 implemented**: in-process 50 ms RSS watchdog on the driver, `RES-E-COMPILER-MEMORY`, ordinary exit 70. **Task-66 implemented**: per-module TIR/source reservation admission for `themis-build --workspace --separate`, `RES-E-UNIT-TOO-LARGE` (exit 1) and deterministic `RES-W-MEMORY-PRESSURE`; clang-child/family sampling, `RLIMIT`, measured feedback and link reservation remain R2/R3 | compiler/runtime owners (R1 + task-66 subset implemented) |
| Initial estimate constants for `res-estimates-v1` | **calibrated for task-66 `--separate` codegen**: base 32 MiB, 80 bytes per TIR byte (measured stage0 ~76 bytes/TIR byte rounded up), 32 bytes per source byte; link/in-process constants remain placeholders | runtime/release evidence owners (revisit with measured feedback) |
| Register run-class `RES-E-*`/`RES-W-*` codes as a new `resource` diagnostics category | task-66 emits `RES-E-UNIT-TOO-LARGE` and `RES-W-MEMORY-PRESSURE` on stderr (and the primary error code in `--resource-report`); registry/spec update remains an owner follow-up | diagnostics registry and release docs |
| Binding a resource record hash into package or release evidence | not in this design; separate record and decision if wanted | release and package owners |

## 10. Related documents

- [Module imports, source layout and package resolution: design proposal](module-import-resolution.md):
  the build plan, interface records and driver pipeline that become the
  scheduler's unit graph.
- [Self-hosted compiler bootstrap](selfhost-bootstrap.md) and [full-language
  coverage and staged plan](selfhost-full-language-coverage.md): current
  selfhost shape, SB-0.1 and R1-R6 work, the one-module compiler and the C I/O
  launcher.
- [Selfhost R6 typecheck plan](selfhost-typecheck-plan.md): registered
  diagnostics and stage0/selfhost split for the checker.
- [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) section 6.1: the closed
  `themis.build_provenance.v1` record that this design leaves unchanged.
- [THEMIS-DIAG-001](../../spec/diagnostics/themis-diagnostics-registry.md):
  closed diagnostics registry and the additive path for a `resource` category.
- [THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md):
  execution tiers, toolchain boundary and the two-tier compiler model.
- [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md): package
  provenance and builds whose inputs the resource manager schedules.
- [Operator manual](../manual.md): current `themis-check`, `themis-lower` and
  `themis-build` usage, outputs and exit statuses that the new flags extend.

# Runtime and compiler performance: baseline, low-risk wins and optimization plan

**Status:** Investigation and baseline plus implemented low-risk wins (task-24, task-43 archive, task-56 stage0 build, task-66 admission), adaptive exec-bridge polling and task-67 network I/O.
**Date:** 2 January 2027
**Scope:** Deterministic performance baseline and safe optimizations for the
stage0 compiler, the native host runtime and the process-isolated executable
bridge. The measured record is
[`runtime-performance-baseline.md`](runtime-performance-baseline.md) and
`tests/runtime-perf/BASELINE.json`; deterministic checks are
`tests/runtime-perf/RESULTS.json`.

Related records: [runtime resource manager](runtime-resource-manager.md),
[compiler resource manager](compiler-resource-manager.md), [runtime task
scheduler](runtime-task-scheduler.md), [zero-copy host
buffers](zero-copy-host-buffers.md), [distributed runtime](distributed-runtime.md),
and the [compiler resource manager design](compiler-resource-manager.md).

## 1. Baseline method and records

`tests/runtime-perf/run_runtime_perf_suite.py` builds the release stage0 tools
and a standalone Rust benchmark fixture (`fixtures/runtime_bench`, linked
against the public `themis-host-runtime` crate), then measures five areas:

1. **Compiler stage0 and selfhost**: `themis-lower --json` and
   `themis-build --lib --tir` on `selfhost/compiler.themis` (patched bootstrap
   recursion budget 4,000,000, stage-0 host bindings), then the linked stage1
   selfhost launcher compiling `selfhost/compiler.themis` with
   `--memory-limit 3072 --jobs 2`.
2. **App runtime memory/allocator**: native Themis executables generated from
   `std.mem.allocator` (64 MiB allocate/release and 512 x 4 MiB churn), plus a
   `themis-run` wrapper run to expose wrapper overhead.
3. **Task scheduler throughput**: the public runtime task ABI
   (`themis_rt_task_spawn`/`join`) with 262,144 explicit tasks in 64-task
   batches, `THEMIS_RESOURCE_JOBS=8`, `THEMIS_RESOURCE_MAX_TASKS=256`, empty
   child bodies (scheduling overhead, not application work).
4. **Zero-copy large reads**: 2 GiB of cached 8 MiB file reads via
   `themis_rt_fs_read` (direct-into, 1 MiB chunks) versus the host-buffer
   `themis_rt_fs_read_bytes` fallback (64 KiB chunks); counters verify no host
   buffer/copy on the direct path.
5. **TLS and network**: 512 `themis_rt_tls_loopback` handshakes and a 1 GiB TCP
   loopback transfer in 64 KiB chunks using `net_send` + `net_recv_into`.
6. **Exec-bridge floor** (context for section 5): 30 isolated spawns of a tiny
   Themis-built executable, the OS spawn lower bound before the distributed
   bridge's then-fixed 5 ms child poll and HTTP dispatch (the poll is now
   adaptive; section 5.2).

Timings and peak RSS are measured with `os.wait4` per child (wall clock,
`ru_maxrss`) so values are per-process, not a running maximum; fast runtime
workloads are the median of three samples and compiler stages run once. They
are written only to the explicitly non-normative `BASELINE.json`/`BASELINE.md`
with revision, dirty state, host and date. `RESULTS.json`/`RESULTS.md` contain
only deterministic checks (counters, exit statuses, artifact identity hashes,
policy arithmetic and validation codes). No check fails on a timing value.

## 2. Measured baseline summary

The settled-revision measurements are recorded in
[`runtime-performance-baseline.md`](runtime-performance-baseline.md) and
`tests/runtime-perf/BASELINE.json` (revision, dirty flag, host, samples).
Highlights at the task-43 clean capture `a6963c1` (reference Apple M4, 10
CPUs, 16 GiB; production opt2+cgu1 archive); the task-56 before/after capture is
`801bc5a`, the task-66 admission baseline is `f83bf78` (including task-67's
host-runtime network change), and the current clean capture is `f83bf78` (see
the task-56/task-66 bullets and `BASELINE.json`):

- stage0 `themis-lower --json selfhost/compiler.themis`: 2.61 s,
  1.67 GB peak RSS, 22.26 MB TIR.
- stage0 `themis-build --lib --tir` building the stage1 object: 32.86 s,
  1.87 GB peak RSS, 13.0 MB object. This is the dominant stage0 cost in the
  selfhost bootstrap path; the stage1 object hash
  `5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169` matches the
  recorded bootstrap digest.
- selfhost stage1 self-compile (`--memory-limit 3072 --jobs 2`, opt2 archive):
  11.85 s / 2.03 GB RSS / 22.92 MB TIR (`adfd1b669eafcbb6...`); the same stage1
  object linked with the opt0 archive takes 13.23 s on the same source
  (**1.12x** archive speedup) with byte-identical TIR.
- low-cap watchdog: 64 MiB explicit budget on the selfhost source terminates
  `themis-lower` in 0.068 s, `themis-build --lib` in 0.064 s and `themis-check`
  in 0.474 s, each with ordinary exit 70 and `RES-E-COMPILER-MEMORY`.
- app allocator hold/churn: 14.6 ms / 7.6 ms; churn ~135k allocation ops/s;
  `themis-run` wrapper adds 28.7 ms of process/wrapper overhead to the 7.6 ms
  churn run (dominated by spawning the wrapper, not runtime calls).
- Rust `runtime-bench` scheduler (release rlib): ~265k explicit tasks/s
  (262,144 spawn+join tasks in 0.99 s, ~130 MB peak RSS); each task child was
  empty. Archive-linked C ABI scheduler: 1.30 s -> 1.04 s (**1.26x**).
- zero-copy direct fs reads (rlib): 33.7 GiB/s versus 14.1 GiB/s for the 64 KiB
  host-buffer fallback (2.39x) on cached data. Archive-linked C ABI: direct
  0.036 s vs 0.034 s (~parity, syscall/memcpy bound); fallback 0.119 s -> 0.076 s
  (**1.56x**).
- TLS: 555 loopback handshakes/s (rlib); archive-linked 1.05x (near parity;
  SecureTransport/handshake bound). TCP loopback: 8.6 GiB/s (rlib); archive-linked
  0.114 s -> 0.097 s (**1.17x**).
- archive-linked allocator churn (4,096 x 4 MiB): 0.015 s -> 0.0075 s (2.0x on a
  very small absolute time; direct-into or rlib allocator benchmarks are at
  parity/noise).
- parallel `--separate` workspace (3 tiny modules): median 0.271 s at
  `--jobs 1` versus 0.144 s at `--jobs 3` (1.88x), with identical objects and
  executable. The fixture is tiny, so clang process startup dominates; larger
  module graphs should benefit more.
- process-isolated executable spawn floor: 7.54 ms per spawn for the tiny
  `min_app` executable (30 isolated spawns, 0.58 s total), before the
  distributed bridge's then-fixed 5 ms poll and HTTP dispatch (now adaptive;
  section 5.2).
- task-56 stage0 build update at the clean `801bc5a` capture (same v0.5.0
  selfhost source): `themis-build --lib --tir` stage1 object build fell from
  36.49 s / 1.97 GB RSS to 19.76 s / 1.84 GB RSS (**1.85x**) with
  byte-identical object, IR, provenance, span-table and source-map digests;
  profile and residuals are in section 3.5. The selfhost stage1 self-compile at
  that capture is 14.88 s (opt2 archive) versus 16.61 s (opt0 archive, 1.12x)
  with identical TIR.
- after task-52 added R6.6 multi-module, impl-body and generic nominal features
  to `selfhost/compiler.themis` and task-52/task-67 source changes landed:
  `themis-build --lib --tir` stage1 object build is 22.31 s / 1.90 GB RSS in the
  current `f83bf78` capture (20.39 s at `79a8e95`), object 14,476,520 bytes
  (TIR 24,752,691 bytes, up from 24,100,669 at `801bc5a`); selfhost stage1
  self-compile is 16.17 s (opt2 archive) versus 18.00 s (opt0 archive,
  **1.11x**) with identical TIR. This is not a like-for-like timing against the
  19.76 s v0.5.0 capture; the optimization code is unchanged and
  `perf_stage0_build_output_identity` pins the current source's expected stage1
  digests (section 3.5).
- task-66 admission baseline at clean `f83bf78` (`tests/runtime-perf` now 28
  checks): 3-module `--separate` at `--jobs 3`/`--memory-limit 256MiB` is
  0.211 s vs 0.140 s (1.51x, byte-identical); a 10-module chain at `--jobs 8`/
  256MiB is 0.480 s vs 0.201 s (2.38x) with admission capping concurrency below
  eight and identical objects/executable; the same 3-module fixture at
  `--jobs 3`/64MiB serializes with a deterministic `RES-W-MEMORY-PRESSURE`
  warning and identical outputs; a 2000-function module under 256MiB is refused
  before clang with `RES-E-UNIT-TOO-LARGE` (exit 1, clean paths, report primary
  code). Profile and limits are in sections 3.6-3.7.

Run-to-run timings vary with host load. The prior task-24 snapshot (opt0
archive before the task-43 optimization and before the watchdog) is preserved as
`tests/runtime-perf/BASELINE-before.json`; the clean v0.5.0 pre-task-56 snapshot
is `tests/runtime-perf/BASELINE-before-task56.json`; the task-56 same-source
after snapshot is `tests/runtime-perf/BASELINE-task56-after.json`;
`BASELINE.json` and this plan reflect the current `f83bf78` capture, which is
authoritative. Artifact/TIR digests are unchanged by the archive and task-56
optimizations on a fixed selfhost source; task-52/task-67 later changed the
selfhost and host-runtime sources, and task-66 does not change emitted artifact
bytes or ABI.

These values are non-normative snapshots; rerun `--write-baseline` on the
target host before comparing. The baseline suite also checks artifact identity
across `--jobs`/`--memory-limit`, so a future optimization that changes
artifacts or provenance is caught independently of timing.

## 3. Implemented low-risk wins

### 3.1 Stage0 compiler resource flags and reporting

`compiler/crates/runner/src/compiler_resource.rs` implements the compiler
policy/flag layer (R1) shared by `themis-build`, `themis-lower`, `themis-check`
and `tir-check`:

- `--jobs`/`-j N|auto` (1..=256), `--memory-limit SIZE|auto` (64 MiB minimum,
  MiB/MB/GiB/GB, bare integer MiB) and `--resource-report FILE`; `--` ends
  option scanning. Duplicate/missing/malformed values are usage errors with
  `RES-E-*` and exit 2.
- default policy: `jobs = clamp(min(usable, floor(0.85 * total)), 1, 256)`,
  `memory = min(available, floor(0.85 * total RAM))`, 64 MiB minimum,
  `RES-W-MEMORY-CLAMPED` above the hard ceiling, conservative 128 MiB/1 worker
  fallback, compiler driver reserve `max(8 MiB, min(64 MiB, B/10))`.
- effective values are printed as a stable summary line only when a resource
  flag or report is requested (the default silent path preserves existing
  deterministic-stderr suites), and `--resource-report` writes a
  `themis.build_resources.v1` record on success (`themis-build` also on build
  failure). `HOST_SYMBOLS`/ABI/build provenance are unchanged; executables and
  provenance bytes are identical with and without resource flags.
- `--memory-limit` (or the default 85% effective budget) is enforced on the
  compiler driver process by a 50 ms daemon-thread RSS watchdog: it samples
  own-process live RSS (`proc_pid_rusage` footprint on macOS, `/proc` VmRSS on
  Linux) and on exceed writes the deterministic `RES-E-COMPILER-MEMORY`
  diagnostic and exits with ordinary status 70 (no abort/signal). The
  `themis.build_resources.v1` report is schema 1.1 and records the armed
  watchdog plan (`enabled`, `interval_ms`, `limit_bytes`, `scope=self-process`,
  `clang_children=not-sampled`). Environment-independent tests cover the
  default-auto arming, low-cap clean exit 70 for lower/build/check, and
  unchanged artifacts/provenance.
- Residual limits: the watchdog covers only the driver process, not `clang` or
  the linker child; it samples every 50 ms (a shorter transient spike can pass)
  and exits asynchronously, so partial files may remain and no report is written
  on a watchdog exit. No `RLIMIT`, driver-reserve admission or clang-child
  isolation is implemented; platforms other than macOS/Linux have no sample and
  the watchdog is inactive. `--jobs` on single-module tools is validated and
  reported with `jobs_effective: 1`, `units: 1`; only `--separate` uses the
  bounded parallel object pool.

### 3.2 Bounded parallel `--separate` module-object builds

Stage 2c (`--workspace --separate`) produces independent per-module TIR
documents and links the objects in deterministic module order. R1 adds a
bounded worker pool of up to `--jobs` (default 85 percent policy, capped at 256)
around the existing `themis_llvm::build::build_module_object_with_opt` calls:

- each worker writes its own `<module>.o` and sidecars through the existing
  unique temporary directory; `TempDir` uses an atomic counter plus timestamp;
- results are collected by module index; no error is reported until all
  workers finish, and the first failure in module order is the deterministic
  diagnostic; link order remains `set.order`;
- the deterministic check compares the three module objects and the linked
  executable byte-for-byte between `--jobs 1` and `--jobs 3`;
- measured speedup on the tiny fixture is 2.35x in the current clean capture (1.85x in the previous run; load-dependent). Memory admission across
  concurrent clang children is not implemented yet, so large modules should use
  a lower `--jobs`; this is a declared limit, not a promise of linear scaling.

### 3.3 Runtime/compiler CPU-budget env compatibility (task-30 coordination)

The wrapper now writes `THEMIS_RESOURCE_CPU_BUDGET_US=auto` when the effective
no-cap value is 0 (all nine contract variables remain present) and rejects
ambient explicit `0`/negative values with `RES-E-CPU-BUDGET-FORMAT`, matching
the host runtime's positive-budget rule. This removes a spurious configuration
failure between the wrapper and the runtime without changing the run record's
`cpu_budget_us: 0` reporting or the default-policy arithmetic.

### 3.4 Optimized host-runtime archive for production (task-43)

The host-runtime static archive was compiled with `-C opt-level=0` in both
`compiler/crates/llvm/build.rs` (embedded in `themis-build`) and
`scripts/selfhost-bootstrap.sh` (bootstrap launcher link). Production now uses
`-C opt-level=2 -C codegen-units=1` in both sites.

Measured properties (`tests/runtime-perf` `perf_host_runtime_archive_optimized`):

- The archive was **byte-identical for repeat builds in the recorded
  environment** for the fixed output basename `libthemis_host_runtime.a`; two
  builds in different directories with that basename produced the same SHA-256
  in the recorded run. This is **not** an absolute cross-environment
  byte-identity claim: archive bytes and hashes can vary across build
  environments (for example, the same production flags rebuilt at `5da600a`
  produced 19,663,504 bytes / sha256 `bdfa1334...`, versus 19,663,496 bytes /
  `9f078a23...` recorded at `a6963c1`). Repeat-build determinism inside one
  environment is what the suite asserts; cross-environment behavioral evidence
  is the 69-symbol export, archive-linked counters and same-environment selfhost
  TIR equivalence. (Rust embeds the output basename in archive member names, so
  an arbitrary output name changes bytes; build.rs uses the fixed OUT_DIR name
  and the bootstrap script uses the fixed basename.)
- It exports the same **69** ABI 0.6.0 `_themis_rt_*` text symbols, and differs
  from the opt0 archive.
- In the recorded environment, archive size fell from 21,457,168 bytes (opt0) to
  19,663,496 bytes (opt2); build-script cost rose from 0.37 s to 2.15 s (peak
  RSS 222 MB -> 251 MB).
  `lto=fat` was also measured: about 6.9 MB archive, same runtime as opt2 in the
  C ABI benchmark, about 4 s build; it is documented as an investigated
  candidate, not the production default (extra toolchain/LTO verification and
  TCB review).
- `opt-level=3` with `codegen-units=1` measured essentially the same runtime as
  opt2 on the scheduler benchmark; opt2 is chosen for slightly lower build cost
  and archive size.

Archive-linked before/after (`fixtures/archive_bench.c`, C ABI linked directly
against `libthemis_host_runtime.a`, opt0 before vs opt2+cgu1 after; non-normative
medians in `BASELINE.json` `archive_runtime`):

- scheduler 262,144 explicit tasks: 1.304 s -> 1.038 s (**1.26x**);
- host-buffer fallback fs read (1 GiB cached, 64 KiB chunks): 0.119 s -> 0.076 s
  (**1.56x**);
- TCP loopback 1 GiB: 0.114 s -> 0.097 s (**1.17x**);
- TLS loopback handshakes (256): 0.488 s -> 0.466 s (**1.05x**, near parity;
  dominated by SecureTransport/handshake);
- direct-into fs read (1 GiB): 0.036 s -> 0.034 s (**1.07x**, effectively
  parity; syscall/memcpy bound);
- allocator churn 4,096 x 4 MiB: 0.015 s -> 0.0075 s (2.0x on small absolute
  time).

Reproducibility scope: the archive sha256/size values in `BASELINE.json` and the
tables below are evidence from the recorded environment, not portable pins or
cross-environment identity claims. Repeat builds inside one environment were
byte-identical; rebuilds in other environments may differ (as observed between
`a6963c1` and `5da600a`). The measured timings remain non-normative.

Selfhost compile effect is isolated by linking the same stage1 object with an
opt0 archive and the production archive and running both self-compiles on the
same `selfhost/compiler.themis`: both exit 0 and produce byte-identical TIR
(`perf_selfhost_archive_equivalence`); the measured archive speedup is 1.12x
(13.23 s -> 11.85 s), recorded in `BASELINE.json`
`compiler.selfhost_archive_speedup`. The Rust `runtime-bench` workloads
(scheduler, zero-copy, TLS, TCP) link the host-runtime crate as a release rlib
(already opt-level 3) and are unaffected by the static-archive flags; the C ABI
archive benchmark is the direct archive comparison.

Reproducibility/TCB impact: `llvm/build.rs` is outside `compiler/crates/llvm/src`,
so the TCB manifest C9c source-files digest and manifest hashes are unchanged
by these build flags; the archive contents change, so every linked native
executable's bytes change. TIR and stage1/stage2 object digests are unchanged.
Pins to refresh: `tests/native/RESULTS.json` `stable_hashes` executable entries
(`e2e/*/exe_sha256`, `opt/*/exe_sha256`, `wp27/*/exe_sha256`) and any release
evidence citing them; other harnesses that build their own archive at opt0
(`tests/selfhost/run_selfhost_suite.py`, `run_workspace_suite.py`,
`corpus/run_full_corpus.py`, `tests/stdlib/harness/src/launcher.rs`,
`tests/runtime-resources/run_runtime_resources_suite.py`,
`scripts/run_macho_backend.py`, `tests/runtime-perf` before this change) are
separate debug/verification builds; `tests/runtime-perf` now uses the production
flags for archive-linked checks, while those harnesses remain refresh sites for
a follow-up or can stay at opt0 if labelled as debug archives.

### 3.5 Single-pass stage0 build and redundant clang pass elimination (task-56)

The stage0 `themis-build --lib --tir` selfhost object build was profiled with
temporary phase instrumentation on the clean v0.5.0 TIR (instrumentation removed
before commit; a separate instrumented run totalled 35.84 s versus the clean
suite baseline 36.485 s):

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

Three redundancies were identified and removed in
`compiler/crates/llvm/src/build.rs`, `emit.rs` and `build_tests.rs`:

1. **Three full validations.** `span_table_for` and both `lower_document_with`
   calls each ran `themis_tir::validate_document`. `build_mode` now validates
   once and reuses that result for span-table construction and the validated
   lowering.
2. **Two validated lowerings for provenance.** The first pass only existed to
   derive the fixed provenance length; `module_meta` embeds only
   `provenance_len`, not the provenance bytes. The build now lowers once with a
   same-length placeholder record, patches the provenance global in the emitted
   IR (shared `provenance_global_line` helper) and updates the transform-record
   output hash. A unit test asserts the patched IR and module metadata are
   byte-identical to a direct real-provenance lowering.
3. **Redundant probe assembly pass.** For the selfhost TIR, `prepare_assembly`
   produced zero `.loc` events and returned the clang `-S` listing unchanged;
   the probe and final assembly files were byte-identical 131,771,711-byte
   files, and compiling the original `-S` output directly produced the same
   object. When `prepared.events.is_empty() && prepared.text == assembly_text`,
   the build now compiles the original listing once with the final clang
   arguments; the debug-line two-pass path is retained whenever events exist.

Measured on clean worktrees (same v0.5.0 selfhost source, Apple M4 reference
host):

| capture | stage0 build seconds | peak RSS bytes | object bytes | object sha256 |
| --- | ---: | ---: | ---: | --- |
| v0.5.0 before (`2cda6c5`, clean) | 36.485 | 1,965,178,880 | 14,105,368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |
| optimized task-56 after (`801bc5a`, clean) | 19.759 | 1,836,122,112 | 14,105,368 | `81fdabd550c98d03c9c837e194cab5acc9b74f9b008f7cf04f7abeac3fe0e391` |

Speedup **1.85x** (16.73 s saved, 129,056,768 bytes lower peak RSS) with
byte-identical object, IR (`18cb4595...`), provenance (`3279ba3b...`),
span-table (`27ee1996...`) and source-map (`d5aec33f...`) digests. Those two
clean v0.5.0 snapshots are preserved as `BASELINE-before-task56.json` and
`BASELINE-task56-after.json`.

Task-52 then changed `selfhost/compiler.themis`; the current clean capture at
`79a8e95` is 20.387 s / 1,909,374,976 bytes peak RSS with stage1 object
14,476,520 bytes (sha256 `b40a2cea...`). This is not a like-for-like timing
against 19.759 s (TIR grew from 24,100,669 to 24,752,691 bytes; object from
14,105,368 to 14,476,520 bytes). The deterministic check
`perf_stage0_build_output_identity` pins expected stage1 digests for the current
selfhost source (object `b40a2cea...`, IR `c99b0a47...`, provenance
`842ab274...`, span table `75a51ce4...`, source map `0727dbed...`) and must be
refreshed together with `BASELINE.json`/`RESULTS.json` whenever the selfhost
source or toolchain changes. The suite is now 25 checks.

Residuals: clang `-S` (4.3 s) plus the single `-c` assembly pass (11.0 s) are
about 77% of the optimized build; one validation plus one lowering accounts for
about 3.8 s, and JSON/span/source-map/debug-prepare/I/O for the rest. The build
must emit the assembly sidecar and assemble it, so both clang invocations
remain; removing them would need a different artifact pipeline. Output identity
is asserted on the selfhost input; the native suite was also run with the
pre-optimization and optimized `themis-build` in the same clean worktree/archive
environment and produced identical 147/147 results with identical 152-entry
stable hashes, so the optimization does not change native artifacts.

TCB/ABI impact: the emitted artifact bytes and ABI are unchanged, but
`compiler/crates/llvm/src` is rule C9c TCB source, so the themis-llvm source
digest changes (`0eac7bc4...` -> `3a0b7118...`) and the four TCB manifests that
carry `TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` are refreshed in the task-56 commit
(the three design manifests plus `spec/preservation/tcb-manifest.development.json`);
the two seed manifests under `spec/preservation` that predate those entries
(staging, production) are unchanged. Release/assurance documents citing the old
digest or the 0.5.0 runtime-perf 24/24 count need their owners' refresh.

### 3.6 Parallel `--separate` memory admission (task-66)

`themis-build --workspace --separate` used to spawn up to `--jobs` independent
clang children without memory admission: the driver reserve and memory cap were
reported policy, not enforced across children. Task-66 adds the R2 admission
slice in `compiler/crates/llvm/src/parallel_admission.rs` and wires it into the
per-module object loop in `bin/themis_build.rs`:

- **Estimate:** `32 MiB + 80 * TIR JSON bytes + 32 * source-span bytes` per
  module (saturating), recorded as `res-estimates-v1`. The TIR ratio is
  calibrated from the measured stage0 selfhost build (approximately 1.91 GB
  peak for 24.75 MB TIR, about 76 bytes per TIR byte, rounded up); base and
  source ratio remain conservative placeholders. The source bytes are the
  module parser span; the TIR bytes are the canonical per-module TIR JSON held
  by the split step.
- **Budget:** admission capacity is `effective.memory_limit_bytes -
  effective.driver_reserve_bytes` from `compiler_resource` (`--memory-limit` or
  the default 85 percent policy; per design section 2 there is no ambient
  environment override for compiler flags, so the runtime
  `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` contract does not silently change
  stage0 compiler concurrency).
- **Refusal:** all modules are preflighted in canonical order before the object
  directory is created or any clang child starts. A unit whose reservation
  exceeds capacity returns exit 1 with deterministic
  `themis-build: RES-E-UNIT-TOO-LARGE: module ...` naming the estimate, base,
  TIR/source terms, capacity, budget, driver reserve and estimate table; no
  output or object path is created, and `--resource-report` records
  `result.exit_status=1`, `result.primary_code=RES-E-UNIT-TOO-LARGE`.
- **Admission window:** worker threads share a mutex/condvar `AdmissionWindow`.
  `try_admit` scans pending module indices in canonical order and reserves the
  first unit that fits (`in_flight < requested_workers` and
  `committed + reservation <= capacity`); a reservation is released when the
  unit completes; workers wait when nothing fits and are woken on release.
  Results are written by module index, so objects, link order and error order
  remain canonical. Completion timing can affect which units are pending
  together, but not estimate/warning text, refusal order or output bytes.
- **Pressure warning:** if the largest requested worker set cannot fit the
  capacity, one deterministic `RES-W-MEMORY-PRESSURE` warning reports
  `jobs`, `capacity`, `requested_workers`, `largest_worker_set`,
  `total_reservations`, `memory_limit`, `driver_reserve`, module count and
  estimate table. Normal budgets (default policy or 256 MiB for the 3-module
  fixture) emit no warning and preserve `--jobs` behavior.

Measurements (clean `f83bf78` capture; non-normative, from `BASELINE.json`
`parallel_admission`):

- 3-module fixture, `--jobs 3`/64 MiB: capacity 58,720,256 bytes; one module
  admitted at a time; 0.195 s, peak RSS 60,309,504 bytes; deterministic warning
  and byte-identical executable/objects versus the 256 MiB run (0.141 s).
- 10-module chain, `--jobs 1` vs `--jobs 8` at 256 MiB: capacity 241,591,911
  bytes; 0.480 s vs 0.201 s (**2.38x**), peak RSS 60,588,032 bytes; all 10
  objects and the executable are byte-identical, and admission warns that the
  requested eight workers cannot fit together (seven 33.6 MB reservations fit).
- 2000-function module (3.7 MB TIR) under 256 MiB: refused in 0.79 s before any
  clang child, with no output/object paths and identical repeated diagnostic;
  this is the `RES-E-UNIT-TOO-LARGE` path, not a timeout or watchdog exit.
- Existing `perf_parallel_separate_build` (3-module, jobs 1 vs 3, 256 MiB)
  remains byte-identical; imports 50/50 and packages 73/73 passed in a clean
  worktree with admission active.

Limits and residuals: admission is a reservation model, not a physical cap on
clang children; clang/linker child RSS is not sampled, the link step has no
reservation, no measured feedback or overrun cancellation is implemented, and
`RLIMIT` is not set. The driver's own 50 ms RSS watchdog is unchanged and still
covers only the driver. TCB impact: `compiler/crates/llvm/src` changed, so rule
C9c digest moved to
`43d86024adc1f8bcbcfe169ea01e83de92507d746a806727ccf989b7ce6fcc38` (including
parent `948885d`'s external-enum change) and the four manifests carrying
`TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` were refreshed. Release/assurance documents
citing earlier C9c digests or runtime-perf check counts remain owner refresh
sites.

### 3.7 Remaining stage0 build profile after task-56 (task-66)

The task-66 profile on the current `f83bf78` tree kept `build.rs`/`emit.rs`
untouched (imports-dev task-65 scope) and measured the remaining stage0
`--lib --tir` cost:

| component | measured | share of 21.36 s profile run |
| --- | ---: | ---: |
| clang IR -> assembly (`-S`, pinned flags) | 3.904 s | 18% |
| clang assembly -> object (`-c`) | 11.226 s | 53% |
| `themis-llc` parse + single validation + lowering + IR write (31.39 MB `.ll`) | 4.319 s | 20% |
| remaining (TIR read, hash, span/source-map/provenance/build records, sidecars, startup) | ~1.91 s | 9% |
| **total (`themis-build --lib --tir`)** | **21.36 s** (clean suite capture at `f83bf78`: 22.31 s) | 100% |

After task-56 the two clang passes are required by the recipe: `-S` also
produces the `.s` assembly sidecar and `-c` assembles the final object; the
debug two-pass path is already skipped when there are no events. The single
validation/lowering path is exercised by `themis-llc`, and the remaining ~1.9 s
is driver JSON/span/metadata/provenance/source-map work and file I/O. No safe
further reduction was available within task-66's allowed files; reducing the
~4.3 s host lowering or ~1.9 s driver remainder would require edits to
`build.rs`/`emit.rs` (owner task-65 or later) and has limited upside because
clang is ~71%. LTO/PGO residual: the task-56 thin-LTO trial
(`CARGO_PROFILE_RELEASE_LTO=thin`, codegen-units=1) gave median 19.78 s versus
19.72 s, identical output and no RSS gain; LTO can only affect the Rust host
portion, so it remains not adopted. PGO remains deferred under the
reproducibility/TCB policy in section 4.2.

## 4. PGO, LTO, SIMD and backend pass tuning investigation

### 4.1 Toolchain capabilities

The reference toolchain is Apple clang 21.0.0 (`clang-2100.5.3.3`) and rustc
1.101.0. Rust supports profile-guided optimization (`-C profile-generate`,
`-C profile-use`) and LTO (`-C lto=thin|fat`, or Cargo
`CARGO_PROFILE_RELEASE_LTO`), and Cargo allows `codegen-units=1`. The pinned
clang supports `-O0/-O1/-O2` and `-flto` on Mach-O, and `themis-build` already
exposes `--opt O0|O1|O2` with a declared pass list and recipe/provenance
recording (`themis.native_build.v1+O1/+O2`).

### 4.2 LTO/PGO for the stage0 compiler binary

Not adopted by default in this task, for concrete reasons:

- The stage0 compiler is a Rust release binary; enabling LTO or PGO changes the
  compiler binary build path, not the generated Themis artifacts. The build
  provenance is a closed ABI record for the *emitted* artifact; adopting a
  host-dependent compiler build profile would need a TCB/toolchain decision and
  reproducibility statement, not just a Cargo profile tweak.
- PGO requires a two-stage build (instrumented binary, representative profile
  run, profile-use rebuild). Profile data is host/workload-specific and the
  resulting compiler binary is not bit-reproducible across profile runs; the
  repository's release evidence and TCB pinning assume a deterministic build
  from the pinned toolchain. The representative profile would have to be
  generated on the selfhost source and carried as a build input, which is a
  release-policy change.
- LTO (`thin`/`fat`) and `codegen-units=1` are reproducible for the same rustc
  and inputs, but increase stage0 build time and memory. After task-56/task-66
  the current stage0 build is 21.4-22.3 s, and about 71% of it is the two
  required clang assembly passes; the Rust portion that LTO/PGO could influence
  is the single validation+lowering (`themis-llc` ~4.3 s) plus driver
  JSON/span/metadata handling (~1.9 s). The attainable gain is therefore
  bounded and does not change the selfhost compile bottleneck (the stage1
  compiler process, not the stage0 binary); the task-56 thin-LTO trial showed no
  measurable win (section 3.7).
- `lto=fat` for the **host-runtime archive** was measured separately: it links
  with the pinned clang, exports the 69 symbols and shrinks the archive to about
  6.9 MB, but its archive-linked scheduler/benchmark runtime was the same as
  opt2+cgu1 in our tests while build time roughly doubled. It is not adopted as
  the production default; if embedded-binary size becomes important, opt-in
  `lto=fat` can be evaluated with TCB/reproducibility approval.
- `RUSTFLAGS=-C target-cpu=native` would make the compiler binary host-specific
  and is rejected; the artifact target stays the generic arm64 triple recorded
  in provenance.

Plan (opt-in experiment, not a default change): build `themis-build` and
`themis-lower` in a separate target directory with
`CARGO_PROFILE_RELEASE_LTO=thin`, `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`, and
compare stage0 lower/build wall/RSS against the baseline with identical output
hashes; only if the gain is material and TCB/reproducibility owners approve a
pinned release profile should it become part of the release build. PGO is
deferred until a reproducible profile-data policy and TCB entry exist. Task-56
kept the release profile unchanged (no LTO/PGO in Cargo defaults) and ran a
non-normative thin-LTO trial in a separate target directory:
`CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` built a
25,411,216-byte `themis-build` versus 26,396,848 bytes for the default release
profile (fresh isolated target-dir build about 20 s, not a controlled build-cost
comparison). Three alternating stage0 builds of the same selfhost TIR gave
median 19.72 s for the default profile and 19.78 s for thin LTO, with peak RSS
1.79 GB versus 1.81 GB and identical object/IR digests. This is no measurable
stage0 win, consistent with the clang-dominated profile, so LTO is not
adopted. PGO was not run: its two-stage profile data is host/workload-specific
and not bit-reproducible, and adopting it would be a release/TCB policy change.
Note that any release-profile change also changes the stage0 compiler
executable hash and therefore release evidence/TCB attestations even though
Themis artifact bytes stay unchanged.

### 4.3 SIMD and backend pass tuning

- Generated code already has `--opt O1`/`O2` opt-in levels with a documented
  pass list; the default `O0` recipe and its provenance are pinned by existing
  reproducibility gates. Changing the default level would change artifacts,
  provenance recipe versions and numerous golden records, and is not a low-risk
  change.
- `-mcpu=native`/`-march`-style target tuning (SIMD extension selection) would
  make emitted executables non-portable and contradict the recorded target
  `cpu: generic`, `features: []` in `themis.build_provenance.v1`. NEON is
  already part of the arm64 baseline; no explicit SIMD intrinsic or target
  feature is added.
- The runtime baselines (zero-copy 2.39x fallback in this capture, TLS/network throughput) are
  dominated by syscall/memory-copy and handshake costs, not by scalar loop
  vectorization. No evidence in this baseline justifies changing codegen passes
  at the cost of artifact compatibility.
- Plan: if a numeric kernel becomes a measured bottleneck, first evaluate
  `--opt O2` with existing pass metadata and a pinned feature set, then add a
  declared target-feature policy and provenance update through the ABI/TCB
  process; do not silently tune codegen.

## 5. Async/non-blocking I/O and exec-bridge overhead

### 5.1 Async/non-blocking I/O

Current host-runtime network and TLS calls are blocking syscalls with explicit
timeouts and a bounded task scheduler; zero-copy direct-into reads eliminate
host-buffer allocation and copies on the receive/read path. Task-67 measured
where blocking actually hurts and implemented the safe part of this section;
the full evidence, trade-offs, TCB/ABI analysis and event-loop design are in
[network-io-performance.md](network-io-performance.md) and
`tests/stdlib/network-perf/RESULTS.md`.

Measured findings (loopback, 4 workers, baseline `d119ac1` versus task-67):

- The largest avoidable blocking cost was **accept readiness**. `accept_one`
  waited with a 2 ms sleep loop, adding up to 2 ms to every
  connection-per-request exchange (`http-close-1` p50 2.94 ms, 100 requests in
  0.300 s). It now uses `poll(2)` readiness in 2 ms slices (preserving timeout
  `-3` and cancellation `-4` checks), and connected/accepted TCP streams set
  `TCP_NODELAY` for request/response small-write latency. Result in the
  recorded capture: `http-close-1` 0.299 s -> 0.0142 s (21.0x), `http-close-4`
  0.079 s -> 0.0087 s (9.0x), `tls-accept-1` 0.632 s -> 0.270 s (2.34x),
  `http-tls-close-1` 0.235 s -> 0.120 s (1.95x), with no ABI, capability or
  wire-format change. An earlier quieter capture measured 33.6x, 9.1x, 2.51x
  and 2.37x respectively; exact medians drift with host load and belong to
  the recorded capture only.
- Steady-state keep-alive was already fast: `http-keepalive-1` 400 requests in
  0.0138 s (p50 14 us) and `http-tls-keepalive-1` 200 requests in 0.0168 s
  (p50 18 us) in the recorded capture (about 0.0090 s / 0.0121 s in the
  quieter capture); HTTP parsing/serialization is not the dominant cost in
  these fixtures.
- Blocking calls scale with the bounded worker pool and then saturate:
  `tls-loopback-1` ~480 handshakes/s, four tasks ~1,075/s, eight tasks on four
  workers no better than four. With all four workers blocked in
  `net_recv_into`, a submitted CPU task stayed queued for the 150 ms observation
  window while the same task took ~156 us with idle workers.
- **TLS session reuse was prototyped and rejected.** SecureTransport
  `SSLSetPeerID` resumption cut 64 loopback handshakes from ~110 ms to ~17.5 ms,
  but an in-process server session cache resumed an earlier session across a
  server certificate change on the same endpoint: the rotation probe accepted an
  untrusted certificate (`second=7` instead of `-7`). This would bypass
  verification, so it is not enabled; `tls-rotate` stays in the bench as a
  guard. Connection pooling/keep-alive and HTTP-proto copy reduction were
  evaluated but not changed: `http_client_send` already accepts a reusable
  connection handle, the stdlib server is one-request-per-connection, and the
  HTTP parser already uses zero-copy `byte_view` records. TLS
  connection-per-request remains ~2.0 ms/request versus ~60 us on a reused TLS
  connection, so a server keep-alive/pooling loop is the safer next step if that
  workload becomes representative.

Recommendation: keep blocking calls, the bounded pool, zero-copy reads and the
poll-based accept path; do not add a separate non-blocking capability/ABI now.
An evented readiness path (poll/kqueue, non-blocking send/recv with would-block
state, TLS callback state machine, timeout/cancellation parity) should be an
additive host capability/ABI increment only if an application profile shows
workers saturated by idle sockets, and must not silently change the blocking
calls. See section 5 of [network-io-performance.md](network-io-performance.md)
for the design sketch and recommendation.

### 5.2 Process-isolated executable bridge

`themis-dist` executable exports spawn a child with `Command::new`, null stdio,
an adaptive `try_wait` poll loop, cancellation/deadline kill and reap, and map
the exit status to an integer result. The overhead has two components:

1. OS process spawn and startup: the baseline measures 30 isolated spawns of
   the tiny `min_app` executable (see baseline `exec_bridge`), which is the
   lower bound before HTTP dispatch and the poll loop. The distributed
   measurement helper (`tests/distributed/measure_exec_bridge.py`, added with
   the adaptive poll) measures a comparable direct spawn floor of **3.84 ms
   median** for a tiny Themis-built executable on the Apple M4 arm64 host
   (60 repeats after 8 warmups, three alternating runs; the Python harness is
   included in both the floor and the dispatch measurement).
2. Poll bounds: a child that exits immediately used to wait up to the fixed
   5 ms poll interval, so a short-lived export was dominated by spawn + poll
   latency; compute or I/O in the child amortizes it. The bridge now polls with
   an adaptive interval: **1 ms for the first four checks** after spawn
   (`EXEC_POLL_FAST_MS = 1`, `EXEC_POLL_FAST_CHECKS = 4`), then the **steady
   5 ms bound** (`EXEC_POLL_MS = 5`), with every sleep clamped to the remaining
   deadline. The observation order is unchanged (cancellation flag, child exit,
   deadline), a terminated child still reports its status first, and
   cancellation/deadline detection still occurs at most about 5 ms after the
   event because the steady interval and its bound are unchanged. Kill and reap
   before `DIST-ERR-TIMEOUT` / `DIST-ERR-CANCELLED` are unchanged.

**Measured result.** On 2 January 2027, Apple M4 arm64, against baseline commit
`2cda6c5` and the adaptive candidate, using
`tests/distributed/measure_exec_bridge.py --tiny-exe <tiny-app> --repeats 60
--warmup 8`, three alternating runs per binary:

| Metric (median of runs) | Baseline fixed 5 ms | Adaptive | Change |
|---|---|---|---|
| Direct spawn floor | 3.84 ms | 3.83 ms | same harness lower bound |
| Immediate-exit `POST /v1/dispatch` | 9.01 ms | 6.02 ms | **-3.0 ms (1.50x)** |
| Dispatch p95 | 10.8 ms | 7.5 ms | -3.3 ms |
| Dispatch minus spawn floor | 5.12 ms | 2.18 ms | -2.9 ms |

The delta is the poll-detection saving on the same HTTP/client/harness path;
the spawn floor is unchanged, as expected. These are single-host snapshots
with host load uncontrolled (first 40-repeat runs measured 8.70 ms baseline
versus 5.96 ms adaptive dispatch median), so absolute values will vary and the
relative saving is the relevant result. The Python runtime-perf baseline
(`exec_bridge`, 7.54 ms/spawn) was captured on a different host and method and
is retained as context; `tests/distributed/RESULTS.md` records the distributed
measurement.

**Executable metadata/path validation.** Validation (absolute ASCII path,
existing regular file, Unix execute bit) happens once at node-configuration
load and the validated `PathBuf` is retained in `NodeConfig`; there is no
per-dispatch metadata validation in the bridge. No resolved symlink target or
metadata is therefore cached for dispatch: the path is not canonicalized, and
each spawn resolves it afresh through the OS. Replacing a symlink target,
chmodding the file or removing it after load is observed at spawn as the new
result or a deterministic 422 `DIST-ERR-EXEC`; a restored executable succeeds
again while the node stays alive. This is the safe "revalidate on use" choice:
a dispatch-time metadata cache would add complexity and could introduce a
stale-path/TOCTOU regression without removing the need for fresh OS
resolution. `tests/exec_bridge.rs` covers relative/missing/directory/
non-executable path rejection at load, absolute and symlink acceptance, symlink
repointing, chmod/removal at spawn, immediate exit, timeout/cancel kill/reap
and node survival; `tests/resource_contract.rs` and `tests/resource_memory.rs`
remain the resource-contract tests.

**Safety boundary unchanged.** The executable remains a separate child process;
the node is `#![forbid(unsafe_code)]`, does not load native code, and uses no
FFI or `dlopen`. For sub-millisecond expressions, the in-process `expr` export
kind remains the correct choice. No protocol record, error code, timeout or
cancellation contract changed; the 5 ms maximum poll interval and the "at most
about 5 ms" cancellation bound are unchanged. THEMIS-DIST-001 sections 5.1
and 6.5 still describe a fixed "every 5 ms" poll; that wording is the
steady-state bound, and a spec wording update to "adaptive, at most 5 ms" is
left to the spec owner as a follow-up (spec/distributed is outside this
change's write scope).

## 6. Not implemented / limits and next steps

- Stage0 `--memory-limit`/default 85% budget is enforced for the driver process
  by the in-process RSS watchdog; task-66 additionally enforces per-module
  TIR/source reservation admission in `--separate` object builds (refusal,
  reduced concurrency and deterministic warnings). It does not set `RLIMIT`,
  sample clang/linker children, reserve the link step, or implement measured
  feedback/overrun cancellation (declared residuals in
  `docs/design/compiler-resource-manager.md` sections 4.4/5.7). Stage0 `--jobs`
  applies only to the `--separate` worker pool. The full module-graph
  coordinator, family accounting, link admission and per-child isolation remain
  R2/R3.
- Production host-runtime archive is opt-level=2/cgu1; archive-linked
  executable bytes change, so `tests/native/RESULTS.json` executable
  `stable_hashes` (e2e/opt/wp27) and release evidence citing them need refresh
  by their owners. Test-harness archive builds listed in section 3.4 remain at
  opt0 unless separately refreshed. Task-56 kept selfhost TIR/object pins
  identical on the v0.5.0 source and native outputs identical in the same
  worktree/archive environment; task-52 later changed selfhost source, and
  `perf_stage0_build_output_identity` expected digests are refreshed with the
  current baseline capture. Task-56 changed the `compiler/crates/llvm/src` C9c
  source digest (`0eac7bc4...` -> `3a0b7118...`), and task-66 changed it again
  to
  `43d86024adc1f8bcbcfe169ea01e83de92507d746a806727ccf989b7ce6fcc38`
  (including the parent external-enum/layout witness change in `948885d`); the
  four TCB manifests carrying the LLVM entries are refreshed each time, while
  release/assurance documents citing older C9c digests or 24/25-check
  runtime-perf counts remain owner refresh sites. Task-67's
  `host-runtime/src/macos.rs` change alters archive/linked-exe bytes and
  `tests/native/RESULTS.json` executable pins again; those are owned by the
  native/task-67 refresh, not silently updated here.
- PGO/LTO/SIMD/target-feature changes are not adopted; the opt-in experiment
  and TCB/reproducibility requirements are documented above.
- Task-24 left async/non-blocking I/O investigated only (no host-runtime/std
  source changed then); task-67 later landed the poll-based accept readiness
  and `TCP_NODELAY` in `host-runtime/src/macos.rs` and rejected TLS session
  reuse on verification-safety grounds (section 5.1). The exec-bridge adaptive
  poll and executable-path validation review landed separately (section 5.2)
  with no host-runtime or standard-library change.
- Baseline timings are single-host snapshots; a repeated/soak or cross-host
  matrix is future work.
- Next measurable targets (in priority order): (a) stage0 `themis-build
  --lib --tir` residual - clang `-S` plus one `-c` pass are ~71% of the
  21-22 s build; both are required for the assembly sidecar/object pipeline, so
  further gains need a different artifact pipeline, host-emitter work in
  `build.rs`/`emit.rs` (outside task-66 scope), or a compiler-binary LTO/PGO
  decision under section 4.2 with limited upside; (b) parallel `--separate`
  admission follow-ups: clang/linker child sampling, link reservation, measured
  feedback, larger module graphs and per-child isolation; (c) server-side
  keep-alive / connection pooling for TLS connection-per-request workloads (TLS
  session cache resumption is rejected for verification safety, section 5.1);
  (d) deterministic thin-LTO/PGO evaluation for the stage0 binary with
  TCB/reproducibility approval (candidate, not adopted).

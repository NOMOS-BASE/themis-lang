# Runtime task scheduler tests

Tests for the bounded worker-pool task scheduler of the Themis host runtime
(`compiler/crates/host-runtime/src/scheduler.rs`) and the structured task ABI
(`themis_rt_task_spawn`, `task_join`, `task_cancel`, `task_checkpoint`,
`task_set_deadline`). The design, semantics, resource policy, affinity/priority
probe and automatic-parallelization scope are in
[`docs/design/runtime-task-scheduler.md`](../../docs/design/runtime-task-scheduler.md).

## Layout

| Location | Kind | Covers |
|---|---|---|
| `compiler/crates/host-runtime/src/scheduler.rs` (`#[cfg(test)] mod tests`) | 16 Rust unit tests on local `Scheduler` instances | worker count policy, size/config parsing and precedence (canonical `THEMIS_RESOURCE_*` and legacy aliases), max-tasks/max-threads mapping and live-task admission cap, queue/memory admission bounds, worker-bound stress (200 tasks / 2 workers), single-worker nested spawn/join, all-workers-join, concurrent joiners, work stealing from a blocked worker, panic survival, 1000-task stress, affinity/priority best-effort fallback |
| `compiler/crates/host-runtime/src/resources.rs` (`#[cfg(test)] mod tests`) | 11 Rust unit tests | memory policy/ledger/validation, CPU rate allowance/sleep steps, process CPU reader monotonicity, CPU snapshot fields, CPU-budget zero rejection and auto/empty no-cap |
| `compiler/crates/host-runtime/tests/host_runtime.rs` | Existing ABI integration tests | The original 11 task tests (spawn validation, status propagation, join waiting, non-inline spawn, concurrent joins, panic status, cancel/deadline state machine, scope independence) |
| `compiler/crates/host-runtime/tests/scheduler_global.rs` | ABI integration tests on the default process pool | spawn burst bounded by the worker policy and default queue, nested task spawn/join through the ABI, cancel/deadline observations on pooled tasks |
| `compiler/crates/host-runtime/tests/scheduler_flags.rs` | Separate-process integration test | argv runtime flags override environment values and are consumed from the macOS process argument snapshot; application arguments remain visible |
| `compiler/crates/host-runtime/tests/scheduler_env.rs` | Separate-process integration test | environment-only configuration: workers, queue, memory, priority and affinity sources; MAX_TASKS/MAX_THREADS/CPU rate observability |
| `compiler/crates/host-runtime/tests/resource_limits.rs` | Separate-process parent/child integration tests | CPU budget checkpoint fail-fast (exit 71 + `RES-E-CPU-BUDGET`), CPU budget monitor fail-fast, explicit CPU-budget zero rejection (exit 2) and `auto` no-cap, cooperative CPU-rate throttling and default no-throttle, MAX_TASKS/MAX_THREADS admission and worker cap, task/queue refusal, core-env resource/scheduler config mirror |
| `compiler/crates/host-runtime/tests/resource_stress.rs` | Separate-process low-cap/soak stress (R3) | 16/17/64 MiB low-cap matrix, 15 MiB below-minimum exit 2, implicit allocation fail-fast exit 70 at 16 MiB with preserved stdout and no signal/abort, output-sink 64 KiB charge/refusal, 400-iteration soak over heap/arena/host-buffer/output-sink with zero ledger drift |
| `compiler/crates/{vm,post,dist}/tests/resource_contract.rs` | R3 interpreter contract tests | VM and post CPU-budget fail-fast exit 71 + contract validation exit 2; post MAX_TASKS/MAX_THREADS detached-task caps; dist invalid ambient contract usage exit 2, CPU-budget overrun -> `DIST-ERR-RESOURCE` with node staying alive |
| `compiler/crates/host-runtime/tests/zero_copy.rs`, `resources.rs`, `network*.rs`, `host_runtime.rs` | Existing runtime targets | Zero-copy direct-into reads plus the `fs_read` 1 MiB capacity bound, memory quota/checked allocator plus arena-owned host-buffer invalidation (`arena_destroy`/`finish_runtime`), network, and the 53 host-runtime ABI tests (including 11 task tests) |

Each integration test binary gets a fresh process, so the one-time scheduler
initialization in each test sees its own configuration. `scheduler_global.rs`
serializes its tests with a mutex and uses unique scope identifiers.

## Commands

Run the fast targeted set from the repository root:

```sh
python3 tests/runtime-tasks/run_runtime_tasks_suite.py
```

Or run the individual targets:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --lib scheduler::tests -- --test-threads=1
cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test host_runtime task -- --test-threads=1
cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test scheduler_global -- --test-threads=1
cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test scheduler_flags
cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test scheduler_env
```

The full regression gates that must stay green when the memory constraint
permits are:

```sh
python3 tests/stdlib/run_stdlib_suite.py          # 363 fixtures, includes std.sync.task and std.http.server drain
python3 tests/effects/run_effects_suite.py        # 42 cases
python3 tests/detached-tasks/run_detached_tasks_suite.py  # 28 cases, post runtime unchanged
python3 tests/runtime-evolution/run_runtime_evolution_suite.py  # 54 cases / 399 checks
python3 tests/native/run_native_suite.py          # e2e, opt, abi, debug, provenance, negative, wp12, wp27
```

The stdlib harness compiles `compiler/crates/host-runtime/src/lib.rs` directly
with `rustc` and no dependencies, so a missing `mod scheduler;` or a non-std
import also fails the stdlib suite build, not only these cargo targets.

## Automatic-parallelization Stage A (compiler-side)

The scheduler suite above covers explicit structured tasks only. The
compiler-side Stage A pure-total analysis described in
[`docs/design/runtime-task-scheduler.md`](../../docs/design/runtime-task-scheduler.md)
section 6.4.1 lives in
[`tests/auto-parallel/`](../auto-parallel/README.md) (run
`python3 tests/auto-parallel/run_auto_parallel_suite.py`). It is an opt-in,
report-only TIR analysis (`themis-parallel-analyze`) with candidate regions and
explicit do-not-parallelize reasons. It does not spawn tasks, emit code or
enable Stage B auto-parallelization; the scheduler and explicit task behavior
described here are unchanged.

## Runtime configuration flags

The application runtime has no global CLI; each compiled executable owns its
`argv`. The runtime recognizes its own namespace and consumes it:

| Flag | Canonical environment | Values | Default |
|---|---|---|---|
| `--themis-runtime-workers=N` | `THEMIS_RESOURCE_JOBS` (legacy alias `THEMIS_RUNTIME_WORKERS`) | `1..=256`, `auto` | `auto`: `clamp(min(usable, floor(85 * logical_cpus / 100)), 1, 256)` |
| `--themis-runtime-task-queue=N` | `THEMIS_RESOURCE_MAX_TASKS` (queue = `max(1, max_tasks - workers)`; legacy alias `THEMIS_RUNTIME_TASK_QUEUE`) | `1..=4096` live tasks | `clamp(max(64, 4 * workers), 1, 4096)` |
| `--themis-runtime-memory=SIZE` | `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` (decimal bytes; legacy alias `THEMIS_RUNTIME_TASK_MEMORY`) | `auto` or `<n>MB|MiB|GB|GiB` (bare = MiB) for the flag/alias | 85 percent of total RAM, else 128 MiB fallback |
| none | `THEMIS_RESOURCE_MAX_THREADS` | `1..=4096`; caps an automatic worker count at `max(1, max_threads - 2)` | no extra cap |
| `--themis-runtime-priority=CLASS` | `THEMIS_RUNTIME_TASK_PRIORITY` | `default`, `user_initiated`, `utility`, `background` | `default` |
| `--themis-runtime-affinity=auto\|off` | `THEMIS_RUNTIME_AFFINITY` | `auto`, `off` | `auto` |
| `--themis-runtime-scheduler-log=1` | `THEMIS_RUNTIME_SCHEDULER_LOG` | `0`, `1`, `true`, `false` | `0` (silent) |
| none (runtime resource manager) | `THEMIS_RESOURCE_CPU_BUDGET_US` | positive decimal microseconds; `auto`/empty/absent = no cap; explicit `0`/negative/malformed -> `RES-E-CPU-BUDGET-FORMAT` exit 2; positive budget fails fast with exit 71 + `RES-E-CPU-BUDGET` at checkpoints/monitor | `auto` (no cap) |
| none (runtime resource manager) | `THEMIS_RESOURCE_CPU_RATE_PERCENT` | `1..=100` percent of `THEMIS_RESOURCE_TOTAL_CORES`; cooperative throttle at checkpoints | `85` |

Precedence is argv flag, then environment, then the Rust
`scheduler_configure` API, then the automatic policy. Canonical
`THEMIS_RESOURCE_*` values are read first and are taken from the runtime
resource manager's effective `resources::config()` (`jobs`, `max_tasks`,
`max_threads`, `limit_bytes`), so the scheduler and the runtime memory quota
agree; the legacy `THEMIS_RUNTIME_*` aliases apply only when the canonical
variable is absent. `themis-run` writes the canonical contract (and, for
compatibility, the aliases). The resource manager validates the canonical
contract and fails fast (exit 2) on an invalid canonical value; malformed
scheduler-specific flags or environment values produce one
`themis-runtime-scheduler:` warning line and fall through to the next source.
`themis_host_runtime::scheduler_stats()` returns the effective values and
sources.

## Recorded run

On 1 January 2027, after the scheduler hook and the `resources::config()`
integration landed, the host-runtime crate targets recorded:

| Target | Result |
|---|---|
| `--lib scheduler::tests` | 16 passed, 0 failed |
| `--test host_runtime task` | 11 passed, 0 failed (42 filtered) |
| `--test scheduler_global` | 3 passed, 0 failed |
| `--test scheduler_env` | 1 passed, 0 failed |
| `--test scheduler_flags` | 1 passed, 0 failed |
| `--test resource_limits` | 17 passed, 0 failed (parent checks over child processes) |
| `--lib` (12 resources + 16 scheduler unit tests) | 28 passed, 0 failed |
| `--test resource_stress` (R3) | 8 passed, 0 failed |
| `--test host_runtime` (full target) | 53 passed, 0 failed |
| `--test network`, `--test network_closure`, `--test resources`, `--test zero_copy` | 16 + 14 + 1 + 10 passed, 0 failed |
| Full `cargo test -p themis-host-runtime` | 152 passed, 0 failed |

The stdlib, effect, detached, runtime-evolution and native suites remain
required gates and are recorded in their own `RESULTS.*` artifacts when run;
the targeted scheduler tests above are the focused evidence for this module.
The R2 run on 1 January 2027 added `tests/resource_limits.rs`; task-32 added
`tests/resource_stress.rs` and the VM/post/dist `resource_contract.rs` targets.
Full host-runtime is 151/151, all 6 scheduler commands pass, and the stdlib
suite is 367/367 after the zero-copy slot. Task-30 review fixes added the
core-env mirror, CPU-budget zero/auto contract, arena-owned host-buffer
invalidation and the `fs_read` 1 MiB capacity bound; `tests/runtime-resources`
records 26/26 checks against the wrapper's `auto` contract and its runner/docs
are owned by lang-runtime-dev (left at 26 checks for its R3 evidence follow-up).
VM/post/dist evidence: `cargo test -p themis-vm -p themis-post -p themis-dist`
(VM 35, post 23, dist 49); detached suite 28/28. Task-42 added conservative
explicit-contract memory accounting: VM module/frame/environment/value
estimates (15 MiB module under 16 MiB contract -> clean exit 70 with preserved
stdout; 200 evals -> ledger zero), post Env frame/value estimates (15 MiB text
binding -> exit 70 with preserved stdout; 100 runs -> ledger zero), dist
request/result payload accounting (15 MiB argument under 16 MiB contract ->
`DIST-ERR-RESOURCE`, node alive, ledger zero), host-runtime memory-pressure/
swap sampling at task checkpoints (decision unit-tested) and `try_reserve` for
`process_init` copies and handle-table growth. Exact per-allocation accounting
for VM/post maps/values, post replay traces/task records/report, dist parsed
JSON/HTTP buffers/temporary values, distributed per-invocation overrides and
the `DIST-ERR-RESOURCE` spec wording follow-up remain documented gaps in
`docs/design/runtime-resource-manager.md` sections 10.2.1, 11 and 12.
A stdlib run at `d30d838` passed 309 of 363, including all 11 `std.sync.task`
rows; the 54 failures were `launcher_link` failures for the four direct-into
symbols (`_themis_rt_net_recv_into`, `_themis_rt_net_udp_recv_into`,
`_themis_rt_net_resolve_addr_into`, `_themis_rt_fs_dir_name_into`) then pending
in the zero-copy slot; that run's `tests/stdlib/RESULTS.*` side effects were
restored. Zero-copy landed as `ccd4054`: the four symbols are in, the archive
exports all 69 symbols, full host-runtime tests are 120/120, the stdlib suite
is 367/367; at `ccd4054` (before R2) the then-5-command suite recorded all
passing, and after R2 the suite has 6 commands, all passing. `std.sync.task` and `std.http.server` wording was updated from "host
thread" to "pool worker or helping joiner"; `docs/design/post-v1-closure.md`
PV-4 still has the old wording (owned by the closure/audit docs follow-up).

## Notes and limits

- CPU budget enforcement is checkpointed and monitor-backed: `getrusage(RUSAGE_SELF)` (fallback `CLOCK_PROCESS_CPUTIME_ID`) is checked at task checkpoints/spawn/join/cancel/deadline calls, cached at most every 10 ms at allocating/blocking host calls, and by a 50 ms monitor thread when a budget is configured. The monitor is the second fixed runtime thread counted in `FIXED_THREADS = 2`; the worker cap reserves it. Exit 71 with `RES-E-CPU-BUDGET` is a normal exit status, not a signal. CPU rate is a cooperative checkpoint ceiling (1-5 ms bounded sleep steps, 100 ms per-checkpoint catch-up cap); it is not a hard real-time cap and cannot preempt a loop that never reaches a checkpoint.
- `THEMIS_RESOURCE_MAX_TASKS` bounds live tasks (running + queued): the queue capacity is `max(1, max_tasks - workers)` and admission refuses when `live_tasks >= max_tasks`; `THEMIS_RESOURCE_MAX_THREADS` bounds runtime threads including `FIXED_THREADS = 2` and caps even an explicit worker count to `max(1, max_threads - 2)`. Refusals still return 0 from `task_spawn` (no exit 72).
- No test asserts a child's OS thread identity relative to its parent or a
  joining thread: a child runs on a pool worker or on a joining thread as a
  helper. `task_children_execute_on_real_threads` asserts only that spawn does
  not run the body inline.
- Affinity is best effort. On the recorded macOS 27.3.1 arm64 host
  `THREAD_AFFINITY_POLICY` returns `KERN_NOT_SUPPORTED` (46); the test accepts
  `Applied` or `Unsupported` and checks the fallback is recorded and harmless.
  Priority uses `pthread_set_qos_class_self_np`; a failure is recorded as
  `Unsupported` and never fails a task.
- A blocked task body occupies a worker. Join helping resolves waits expressed
  through `task_join`; it does not preempt a body that busy-waits on another
  task or blocks in a host call.
- The post-V1 detached-task runtime (`compiler/crates/post`) keeps its
  specified thread-per-task model and is tested by `tests/detached-tasks`, not
  by this suite.

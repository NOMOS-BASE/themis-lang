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
| `compiler/crates/host-runtime/src/scheduler.rs` (`#[cfg(test)] mod tests`) | 15 Rust unit tests on local `Scheduler` instances | worker count policy, size/config parsing and precedence (canonical `THEMIS_RESOURCE_*` and legacy aliases), max-tasks/max-threads mapping, queue/memory admission bounds, worker-bound stress (200 tasks / 2 workers), single-worker nested spawn/join, all-workers-join, concurrent joiners, work stealing from a blocked worker, panic survival, 1000-task stress, affinity/priority best-effort fallback |
| `compiler/crates/host-runtime/tests/host_runtime.rs` | Existing ABI integration tests | The original 11 task tests (spawn validation, status propagation, join waiting, non-inline spawn, concurrent joins, panic status, cancel/deadline state machine, scope independence) |
| `compiler/crates/host-runtime/tests/scheduler_global.rs` | ABI integration tests on the default process pool | spawn burst bounded by the worker policy and default queue, nested task spawn/join through the ABI, cancel/deadline observations on pooled tasks |
| `compiler/crates/host-runtime/tests/scheduler_flags.rs` | Separate-process integration test | argv runtime flags override environment values and are consumed from the macOS process argument snapshot; application arguments remain visible |
| `compiler/crates/host-runtime/tests/scheduler_env.rs` | Separate-process integration test | environment-only configuration: workers, queue, memory, priority and affinity sources |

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
| `--lib scheduler::tests` | 15 passed, 0 failed |
| `--test host_runtime task` | 11 passed, 0 failed (42 filtered) |
| `--test scheduler_global` | 3 passed, 0 failed |
| `--test scheduler_env` | 1 passed, 0 failed |
| `--test scheduler_flags` | 1 passed, 0 failed |
| `--lib` (7 resources + 15 scheduler unit tests) | 22 passed, 0 failed |
| `--test host_runtime` (full target) | 53 passed, 0 failed |
| `--test network`, `--test network_closure`, `--test resources` | 16 + 14 + 1 passed, 0 failed |

The stdlib, effect, detached, runtime-evolution and native suites remain
required gates and are recorded in their own `RESULTS.*` artifacts when run;
the targeted scheduler tests above are the focused evidence for this module.
A stdlib run at `d30d838` passed 309 of 363, including all 11 `std.sync.task`
rows; the 54 failures were `launcher_link` failures for the four direct-into
symbols (`_themis_rt_net_recv_into`, `_themis_rt_net_udp_recv_into`,
`_themis_rt_net_resolve_addr_into`, `_themis_rt_fs_dir_name_into`) then pending
in the zero-copy slot; that run's `tests/stdlib/RESULTS.*` side effects were
restored. Zero-copy landed as `ccd4054`: the four symbols are in, the archive
exports all 69 symbols, full host-runtime tests are 120/120, the stdlib suite
is 367/367, and re-running this suite on `ccd4054` still records all 5 commands
passing. `std.sync.task` and `std.http.server` wording was updated from "host
thread" to "pool worker or helping joiner"; `docs/design/post-v1-closure.md`
PV-4 still has the old wording (owned by the closure/audit docs follow-up).

## Notes and limits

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

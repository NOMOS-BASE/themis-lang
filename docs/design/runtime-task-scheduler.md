# Runtime task scheduler: bounded worker pool, work stealing and automatic-parallelization scope

**Status:** Design and implementation record for the application task runtime
and the opt-in automatic-parallelization Stage A pure-total analysis (report
only; Stage B code generation/auto-spawn is not enabled). The design is
non-normative; the module, host-runtime hook, resource-manager integration, R2
CPU budget/rate and task/thread admission enforcement, the Stage A analyzer
(section 6.4.1) and test results are recorded in section 9.
**Date:** 1 January 2027; Stage A analysis added 2 January 2027
**Scope:** The owner requirement that application CPU and concurrency improve
without unbounded OS thread creation or unsound automatic parallelization. The
note covers the `themis_rt_task_*` structured task symbols of
[THEMIS-ABI-001 §3.4](../../spec/abi/themis-abi-arm64.md), the
`std.sync.task` module of
[THEMIS-STDLIB-001 §4](../../spec/stdlib/themis-stdlib.md), a bounded worker
pool with work stealing and join helping, the worker/queue/memory policy with
an 85 percent default cap, best-effort CPU affinity and priority on macOS
arm64, the conservative scope of automatic parallelization, observability, the
test plan and migration stages.

Related records: [compiler resource manager design](compiler-resource-manager.md),
[post-V1 runtime semantics](post-v1-runtime-semantics.md),
[post-V1 closure](post-v1-closure.md),
[THEMIS-LANG-LDS-001 §10](../../spec/language/themis-language-design-spec.md),
[THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md) and
[THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md).

## 0. Purpose, requirement and non-claims

The owner requirement is: the application runtime must use bounded CPU and
concurrency resources instead of creating one unbounded OS thread per task; it
must balance work across workers, apply CPU affinity and priority as far as the
platform permits (best effort on macOS arm64), expose a bounded-resource policy
with an 85 percent default cap and user overrides, and parallelize automatically
only where that is provably sound.

This note answers that requirement for the structured task runtime of the
`themis-host-runtime` crate. It is a policy and implementation layer around the
existing five ABI task symbols. It changes no ABI signature, no symbol name, no
return code, no grammar rule and no TIR instruction.

Non-claims, restated in section 10:

- Thread-per-task is replaced only for the structured task runtime bound to
  `themis_rt_task_spawn`. The post-V1 detached-task runtime in
  `compiler/crates/post` is a different runtime whose specification requires a
  real OS thread per detached task; it is unchanged by this note.
- A bounded worker pool cannot preempt a running task body. A task body that
  blocks in user code (a lock, a busy wait or a blocking host call) occupies
  one worker while it blocks. Join helping prevents the specific deadlocks that
  the structured scope itself creates (a worker joining its own child, or all
  workers joining queued children); it does not make arbitrary user-level
  waiting dependencies deadlock-free. Section 10 states the boundary.
- CPU affinity is a hint at most on macOS arm64. The measured macOS 27.3.1
  arm64 probe in section 5 records that `THREAD_AFFINITY_POLICY` returns
  `KERN_NOT_SUPPORTED` (46); the supported fallback is OS placement plus the
  QoS class of section 5.3. No pinning, P-core/E-core selection or hard
  affinity guarantee is claimed.
- Memory accounting bounds scheduler-owned memory (worker stacks, queue slots
  and a fixed per-task estimate). It does not meter the heap that a task body
  allocates through the process allocator, and it does not add a new memory
  effect or allocator hook. Section 4.4 states the residual.
- Automatic parallelization is a scope definition and a staged compiler plan,
  not a feature delivered by the scheduler module. The scheduler never splits
  a task body; section 6 defines what a compiler pass may parallelize soundly
  and what it must never parallelize. Stage A is implemented as an opt-in,
  report-only analyzer over TIR (`themis-parallel-analyze`, section 6.4.1); it
  reports candidates and do-not-parallelize reasons but never spawns, rewrites
  TIR or emits code. Stage B remains not enabled.
- No new ABI symbol is added. The existing five task symbols and their
  signatures stay exactly as published in THEMIS-ABI-001; the design sits in
  the ABI 0.6.0 context of 69 published symbols (including the runtime
  resource/allocator additions owned by that work) and changes none of them.
- No new diagnostics registry code is added. Runtime configuration warnings
  are prose lines on stderr prefixed `themis-runtime-scheduler:`; the task ABI
  keeps its numeric statuses (`0`, nonzero child status, `-1`, `-2`).

## 1. Current state and the gap

### 1.1 Current host-runtime task implementation

`compiler/crates/host-runtime/src/lib.rs` implements the five task symbols over
one `OnceLock<Mutex<Runtime>>` state and a handle table shared by arenas,
capabilities, files, directories, network streams, host buffers and tasks. The
task-specific state is:

| Item | Current implementation |
|---|---|
| `TaskData` | `completion: Arc<TaskCompletion>` plus `thread: Option<JoinHandle<()>>` |
| `TaskCompletion` | `Mutex<Option<i64>>` status and a `Condvar`; `finish` records the first status and wakes all joiners; `wait` blocks until the status exists |
| `ScopeData` | `cancelled: bool`, `deadline_ns: Option<i64>`, `tasks: Vec<i64>` (the scope task list is recorded but no runner consumes it) |
| `task_spawn` | Validates positive scope and positive `fn_ptr`, refuses a cancelled scope, allocates a handle, then calls `std::thread::Builder::new().name(format!("themis-task-{handle}")).spawn(...)` and returns the handle immediately |
| child body | Runs under `std::panic::catch_unwind(AssertUnwindSafe(...))`; a panic records status `-2` instead of tearing down the process |
| `task_join` | Takes the `JoinHandle` out of the handle entry, calls `thread.join()`, turns a join error into status `-2`, then waits on the completion cell and returns its status; idempotent and safe for concurrent joiners |
| `task_cancel` | Sets `cancelled = true` on the scope, auto-creating it; non-positive scope returns `1`; idempotent |
| `task_set_deadline` | Stores an absolute monotonic nanosecond deadline, replacing an earlier one, auto-creating the scope; non-positive scope or negative deadline returns `1` |
| `task_checkpoint` | Returns `1` for a cancelled scope (takes precedence), else `2` when a deadline is set and `clock_monotonic() >= deadline_ns`, else `0`; non-positive and unknown scopes return `0` |
| locking | The global `STATE` mutex is released before `thread.join()` and before the completion wait, so a blocking join never holds the runtime lock |

The gap against the owner requirement is direct:

- one OS thread is created per spawned task; there is no worker bound, no
  reuse, no queue and no admission limit, so a program that spawns N tasks asks
  the operating system for N threads plus their stacks;
- there is no load balancing or work sharing between tasks;
- there is no affinity, priority, worker count or memory policy;
- there is no scheduler diagnostics surface;
- automatic parallelization code generation does not exist; only explicit
  spawn creates concurrency. An opt-in Stage A analysis reports pure-total
  candidate regions but does not spawn or reorder work.

### 1.2 The semantics that must be preserved

`std/sync/task.themis` binds the five host symbols plus
`_themis_rt_clock_monotonic` and wraps them in `Result`-returning exports:
`scope_open`, `scope_spawn`, `scope_join`, `scope_cancel`, `scope_checkpoint`
and `scope_expired`. The runtime-visible contract of the task ABI is:

1. `task_spawn(scope, fn_ptr, env_ptr) -> handle`: a positive handle distinct
   from all other live handles, or `0` on refusal. Refusal includes non-positive
   scope, already-cancelled scope, non-positive `fn_ptr`, and a failed launch.
   The child body is not executed before `task_spawn` returns.
2. `task_join(handle) -> status`: `0` for success, the child status unchanged
   when nonzero, `-1` for an unknown or non-task handle, `-2` for a child
   panic. Repeated joins return the same status; concurrent joiners are safe.
3. `task_cancel(scope) -> 0|1`: sets the cooperative cancel token; non-positive
   scope is `1`; idempotent; auto-creates the scope; does not preempt a running
   child.
4. `task_set_deadline(scope, deadline_ns) -> 0|1`: absolute monotonic
   nanosecond deadline on the same basis as `task_checkpoint`; replaces any
   earlier deadline; auto-creates the scope; non-positive scope or negative
   deadline is `1`.
5. `task_checkpoint(scope) -> 0|1|2`: cancellation takes precedence over the
   deadline; no preemption; a queued or running child observes expiry only when
   it calls a checkpoint.
6. A child's body is a C-ABI function pointer `(env_ptr: i64) -> i64`. The
   `env_ptr` is passed through unchanged. The runtime never interprets the
   child status.
7. Scopes are independent: cancelling or expiring one scope does not affect
   another. Spawn on a cancelled scope is refused; tasks already spawned before
   cancellation still run to completion and are joined normally.
8. The task boundary is classified before the host call by `std.sync.task`
   (`STD-E-SYN-04` for classes 3 and 4); the runtime does not relax that.

The ABI does not promise a dedicated OS thread identity to a task. The current
implementation runs a child on a newly created thread, and the existing tests
assert that spawn does not execute the body inline; they do not assert that a
child runs on a thread different from a joining thread. Section 8 keeps that
distinction explicit.

### 1.3 Test surface and recorded baseline

The affected and regression-gate suites recorded in the tree are:

| Suite | Recorded scope | How it touches tasks |
|---|---|---|
| `compiler/crates/host-runtime/tests/host_runtime.rs` | 53 tests total in the target; 11 task tests | `task_spawn`, `task_join`, `task_cancel`, `task_checkpoint`, `task_set_deadline` direct Rust API and C-ABI wrappers |
| `tests/stdlib` | 363 fixtures (`tests/stdlib/RESULTS.md`) | `std.sync.task` has 11 fixture rows: 2 positive, 4 negative, 5 reloadable; `std.http.server/positive/drain_dynamic_body` spawns and joins a handler child under a scope deadline |
| `tests/effects` | 42 cases recorded | `e17_clause_spawns_task` exercises a task spawned from an effect-handler clause; the rest are compiler checks and lowerings |
| `tests/detached-tasks` | 28 cases recorded | Post-V1 detached tasks in `compiler/crates/post`, a different runtime; must stay green and unchanged |
| `tests/runtime-evolution` | 54 cases / 399 checks recorded | `task` is one reachability handle category in `themis-runtime`; no host-runtime task ABI is exercised |
| `tests/native` | e2e, opt, abi, debug, provenance, negative, wp12, wp27 groups | Compiled executables link the embedded host-runtime static archive; the archive must build and link with the scheduler module |

Baseline recorded on this tree on 1 January 2027 before any scheduler change
(targeted run, per the memory constraint):

```
cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime \
  --test host_runtime task -- --test-threads=1
running 11 tests
... 11 passed; 0 failed; 42 filtered out
```

The existing 11 task tests are:
`task_spawn_requires_positive_scope_and_gives_distinct_handles`,
`task_join_reports_status_and_rejects_other_handles`,
`task_join_waits_for_child_and_passes_env_ptr`,
`task_children_execute_on_real_threads`,
`task_join_is_safe_for_concurrent_joiners`,
`task_child_panic_is_reported_as_failure_status`,
`task_checkpoint_and_cancel_state_machine`,
`task_deadline_setter_expires_at_checkpoint`,
`task_child_observes_cancellation_and_deadline`,
`task_spawn_on_cancelled_scope_is_refused` and
`task_scopes_are_independent`.

Two of them constrain the design directly:

- `task_children_execute_on_real_threads` spawns a child that waits for a flag
  and sets the flag after `task_spawn` returns. The test fails if spawn runs the
  body inline. Enqueueing on a worker pool preserves it; a join-time helper may
  run the body after spawn returned.
- `task_join_waits_for_child_and_passes_env_ptr` requires `task_join` not to
  return before the child body finishes and to pass `env_ptr` unchanged. A
  queueing scheduler must keep the completion wait, not just mark the handle
  done at dequeue time.

### 1.4 Out of scope for this increment

- The post-V1 detached-task runtime (`compiler/crates/post`, `themis-post-run`)
  keeps its thread-per-task implementation because
  [THEMIS-LANG-LDS-001 §10](../../spec/language/themis-language-design-spec.md)
  and the post-V1 runtime semantics require a real OS thread per detached task
  and the detached suite asserts distinct real `ThreadId`s. Adopting a worker
  pool there would change specified behaviour and is a separate decision.
- The language, lexer, parser, type checker, TIR, TIR lowering and LLVM binding
  surfaces are unchanged. `std/host-bindings.json` and the LLVM host symbol list
  are unchanged because no ABI symbol is added or removed.
- The compiler resource manager
  ([design](compiler-resource-manager.md)) schedules compilation units; it is
  independent. The two designs share the 85 percent policy shape and the flag
  style but not state.
- Automatic parallelization Stage B (code generation/auto-spawn) is not
  implemented; an opt-in Stage A pure-total analysis of TIR is implemented as a
  report-only pass (section 6.4.1). The scheduler still executes only explicit
  spawns.

## 2. Requirements and invariants

| ID | Requirement | Verification |
|---|---|---|
| R1 | The structured task runtime creates a bounded pool of at most `N` worker OS threads, where `N` is the effective worker count of section 4. It creates no OS thread per spawned task. | Unit worker-bound test; `scheduler_stats().workers_started <= N`; distinct executing threads bounded |
| R2 | `task_spawn` never executes the child body before it returns; it either enqueues the body and returns a positive handle or returns `0`. | Existing `task_children_execute_on_real_threads`; new queue-bound tests |
| R3 | `task_join` returns only after the child body has finished (or panicked) and returns the same status for every repeated or concurrent join. | Existing join tests; new stress/nested tests |
| R4 | Structured scope semantics of section 1.2 are unchanged: cancellation, deadline, precedence, auto-creation, independence, child status propagation and panic status `-2`. | Existing 11 task tests; stdlib `std.sync.task` and HTTP drain fixtures |
| R5 | A child panic is contained as status `-2`; the worker survives and the pool keeps serving tasks. | Existing panic test; new pool-survival test |
| R6 | A join performed by a worker whose child is queued cannot deadlock the pool; nested spawn/join completes with `N = 1` and with all workers joining. | New single-worker nested and all-workers-joining tests |
| R7 | Task queues and admission are bounded; refusal returns `0` from spawn, never an unbounded allocation or an unbounded thread launch. | Queue and memory admission tests |
| R8 | The global runtime `STATE` mutex is not held while a task body runs or while a join blocks. | Code review; concurrent tests with many scopes and tasks |
| R9 | The published ABI is unchanged: same five symbols, same signatures, same numeric statuses, no new symbols. | ABI table diff empty; stdlib and native suites |
| R10 | Worker count and memory policy default to 85 percent of detected capacity, clamped to bounds, with explicit overrides and conservative detection fallbacks. | Policy unit tests; flag/env integration test |
| R11 | Affinity and priority are best effort: a platform or API failure never fails task spawn or task join; the fallback is recorded in diagnostics. | Affinity/priority test; probe evidence in section 5 |
| R12 | Effectful code is never parallelized automatically; automatic parallelization is restricted to the conservative pure subset of section 6. | Opt-in Stage A report-only analyzer: `tests/auto-parallel` (11 fixtures + 7 CLI checks; `cargo test -p themis-tir-opt` auto-parallel tests); every report records `auto_spawn: false`, `codegen_enabled: false`; `effects_memory_mutate`, `checked_arithmetic_trap`, `loop_not_bounded`, `recursion_factorial`, `structured_tasks` are rejected with explicit reasons; scheduler never splits a task body and no automatic split/codegen path is enabled |
| R13 | The absolute CPU budget (`THEMIS_RESOURCE_CPU_BUDGET_US`) fails fast with exit 71 and `RES-E-CPU-BUDGET` at task checkpoints/spawn/join/cancel/deadline, cached allocating/blocking host calls and the monitor thread; `THEMIS_RESOURCE_CPU_RATE_PERCENT` is a cooperative checkpoint rate ceiling per the resource manager design. | `resource_limits::cpu_budget_checkpoint_exits_71_cleanly`, `cpu_budget_monitor_exits_71_cleanly`, `cpu_rate_throttles_checkpoint_loop`, `cpu_rate_default_does_not_throttle_single_thread`; resource CPU unit tests; existing task tests under default rate |
| R14 | `THEMIS_RESOURCE_MAX_TASKS` bounds live tasks (running + queued), `THEMIS_RESOURCE_MAX_THREADS` bounds runtime threads including the main and monitor threads, refusals return `0` without exiting, and both are observable in `SchedulerStats`/`resources::cpu_snapshot`. | `scheduler::tests::max_tasks_caps_live_tasks_and_refuses_admission`, `resource_max_tasks_and_max_threads_map_to_scheduler_knobs`; `resource_limits::task_and_thread_limits_are_enforced`, `max_threads_caps_auto_workers`; `scheduler_env` stats assertions |

## 3. Scheduler architecture

### 3.1 Ownership and module boundary

The scheduler lives in a new file `compiler/crates/host-runtime/src/scheduler.rs`
with `mod scheduler;` in `lib.rs`. It uses only the Rust standard library, like
the rest of the crate: the stdlib QA harness compiles `host-runtime/src/lib.rs`
directly with `rustc --crate-type staticlib` and no dependencies
(`tests/stdlib/harness/src/launcher.rs`), and the LLVM build embeds the archive
built by the crate build script. No `Cargo.toml` dependency is added.

The split of responsibilities is:

| Owner | State and operations |
|---|---|
| `lib.rs` `Runtime` | Handle table, `ScopeData`, module metadata, capabilities and all non-task ABI state. `HandleEntry::Task` keeps only the completion cell; the `JoinHandle` field disappears. `task_spawn` validates scope and `fn_ptr`, checks the cancelled scope, allocates the handle, registers the handle and scope task list, and submits the job to the scheduler. `task_join` resolves the handle to its completion cell and delegates the wait to the scheduler. `task_cancel`, `task_set_deadline` and `task_checkpoint` are unchanged. |
| `scheduler.rs` | Worker pool, per-worker deques, admission and memory accounting, task lifetime, work stealing, join helping, affinity/priority setup, configuration parsing and `SchedulerStats`/`WorkerReport`. It knows nothing about scopes, capabilities, handles in the runtime table or other runtime state. |

`TaskCompletion` stays in `lib.rs` with its `finish`, `wait` and new
`try_status` methods; `TaskData` loses the `JoinHandle` field and keeps only
the completion cell. `scheduler.rs` takes `Arc<TaskCompletion>` and `TaskEntry`
from the crate root. The scheduler never calls back into `lib.rs` and never
locks the runtime `STATE` mutex. That separation is what makes R8 true by
construction.

A `Scheduler` value is also constructible directly with a resolved
configuration for unit tests. The process-wide scheduler is one
`OnceLock<Arc<Scheduler>>` initialized on the first `task_spawn`. The process
scheduler lives until process exit, like the runtime state; there is no
shutdown join at `themis_rt_fini` because the finalizers preserve task handles
and the process is exiting.

### 3.2 Task job and handle states

A queued task is one job:

```
struct Job {
    handle: i64,
    entry: TaskEntry,        // unsafe extern "C-unwind" fn(i64) -> i64
    env_ptr: i64,
    completion: Arc<TaskCompletion>,
}
```

A submitted job moves through `queued -> running -> complete`:

- `queued`: the job is in exactly one worker deque. `queued`, `committed` and
  admission counts include it.
- `running`: exactly one worker or one join helper has popped the job and is
  executing the body under `catch_unwind`. No other thread can pop it.
- `complete`: `TaskCompletion::finish(status)` has recorded the status. The
  completion cell keeps the status for later idempotent joins.

A job is never duplicated, never stolen after it was popped and never
re-enqueued. There is no separate "running set"; "running" is the number of
threads currently inside the body. A completion status is available only after
the body returns or panics; dequeue does not mark completion.

### 3.3 Spawn path

`task_spawn(scope, fn_ptr, env_ptr)` in `lib.rs` performs the following order:

1. Reject `scope <= 0` or `fn_ptr <= 0` with `0` (unchanged).
2. Lock `STATE`; if the scope exists and is cancelled, return `0` (unchanged).
3. If the scheduler is not initialized, resolve the configuration (section 4.5)
   and start the pool. If no worker could be started, record
   `refused_no_workers`, unlock and return `0`.
4. Allocate the handle (`alloc_handle`), create `Arc<TaskCompletion>`, and
   submit the job to the scheduler. Admission checks queue capacity and memory
   budget under the scheduler's admission lock and selects a worker deque. If
   admission fails, the handle is not inserted and the scope task list is not
   changed; `task_spawn` returns `0`.
5. On admission, push the job to the selected deque, insert
   `HandleEntry::Task(TaskData { completion })`, push the handle to
   `scope.tasks`, notify one sleeping worker, unlock `STATE`, and return the
   handle.

A handle allocated for a refused admission is simply unused; handles are
monotonic and never reused, so a gap has no observable effect. The scope is
auto-created only on a successful admission, matching the current behaviour
where an auto-created scope is observable only through later `task_checkpoint`
or `task_cancel` calls. `task_spawn` on a cancelled scope stays refused before
any allocation.

### 3.4 Worker loop, per-worker deques and work stealing

Each worker owns a `Mutex<VecDeque<Job>>` deque and a thread-local worker
index. The pool also has one `Mutex<PoolState>` for the sleep count, the
round-robin external cursor, the steal cursor and shutdown state, plus one
`Condvar` for wakeups. Submission always pushes into a worker deque:

- a task spawned from a worker thread is pushed to that worker's own deque and
  popped by the worker from the back (LIFO): children of the task the worker
  is running have locality on the same worker;
- a task spawned from a non-worker thread (usually the main thread) is pushed
  round-robin across worker deques (`next_worker` cursor), so external spawn
  bursts are balanced before any stealing is needed.

A worker loop is:

1. Pop from its own deque's back. If none, steal from the other workers'
   deque fronts in rotating order (`steal_cursor`), trying the other workers
   round-robin from its own index. A successful steal increments `stolen`.
2. If no job is available, lock `PoolState`, re-check all deques, increment the
   sleep count when still empty, and wait on the `Condvar`. Every successful
   admission notifies one sleeper when at least one worker is sleeping. A
   worker that wakes re-checks all deques before sleeping again, so a lost
   wakeup cannot strand a queued job.
3. Execute the popped job: increment `running` and its high-water mark, set the
   thread-local current task handle, run the body under `catch_unwind`, call
   `completion.finish(status)` where a panic becomes `-2`, decrement `running`
   and the committed task bytes, increment `completed` or `panicked`, and loop.

The victim selection prefers non-empty deques and records `stolen` separately
from `helped`. Because each job lives in one deque under its own mutex, a thief
and the victim cannot take the same job; a thief takes the oldest entry
(`pop_front`) while the victim takes the newest (`pop_back`).

### 3.5 Join and helping

`task_join(handle)` in `lib.rs` resolves the handle to its `Arc<TaskCompletion>`
under `STATE`, releases `STATE`, and calls the scheduler's join. The scheduler
join loop is:

```
while completion not done:
    if a queued job with the awaited handle exists:
        claim and run that job (target-first help)
    else if any queued job exists:
        claim and run one job (FIFO own front for a worker, steal front for a
        non-worker) and count it as helped
    else:
        wait on the completion condition variable
return completion.status()
```

Three properties make this the deadlock-avoidance mechanism for structured
tasks:

- **Target-first.** The joining thread first looks for its own child in the
  deques (own deque and every other worker deque). If the child is still
  queued, the joiner removes and runs it itself. This bounds join latency and
  makes a nested join deterministic when only one worker exists.
- **Helping.** If the child is already claimed by another worker, the joiner
  executes other queued jobs while it waits. A worker that would otherwise sit
  in a join therefore keeps consuming the queue, so a pool whose workers are
  all joining children still makes progress. A non-worker joiner (main thread)
  helps the same way; this is the only path by which the main thread executes a
  task body, and it happens after `task_spawn` returned.
- **Completion wait.** If no queued job exists, every queued job has been
  claimed by some thread. The joiner waits on the completion cell without
  holding any scheduler lock. The completion status is written before a worker
  decrements its running count, so a waiter that observes the status also
  observes the body's effects through the completion mutex.

Deadlock scenarios and their resolution:

| Scenario | Without helping | With target-first helping |
|---|---|---|
| `N = 1`; the only worker runs parent A, which spawns B and joins B | B sits queued behind the blocked worker; deadlock | The worker's join claims B from its own deque and runs B inline; nested levels repeat |
| `N = 2`; both workers run parents that each spawn a child and join it | Both children queued; both workers blocked; deadlock | Each joiner claims and runs its own child, or helps on the other queue; progress |
| Main thread spawns children and joins the first while all workers are busy | Main blocks until a worker frees | Main helps execute queued jobs, then waits only for the still-running target |
| Concurrent joiners of one task | Only the first joiner joins the OS thread; later joiners wait | One joiner claims or waits for the target; other joiners help with other work or wait on the completion cell; all receive the same status |
| `N = 1`; parent spawns B and C and joins B; B busy-waits on C through a user atomic | Thread-per-task runs B and C on separate threads; B eventually observes C | Target-first runs B inline, but B waits on C, which is still queued; there is no second worker to run C. This is a user-level dependency that helping cannot resolve; see section 10 |

The last row is the declared boundary: helping resolves waits expressed as
`task_join`; it does not preempt a task body that busy-waits on another task or
blocks in a host call. The default worker count (85 percent of logical CPUs,
8 on the 10-CPU reference machine) gives independent blocking tasks that many
concurrent slots; a program that needs more than that must use explicit
non-blocking structure or accept that a bounded pool can queue behind blocked
workers. This boundary is measured by task-67
(`tests/stdlib/network-perf`, commits `8faff0c`/`f83bf78`): with
`THEMIS_RESOURCE_JOBS=4` and four workers blocked in `net_recv_into`, a CPU
task submitted afterwards stayed queued for the full 150 ms observation window
(`blocked_completed=0`, `blocked_queued=1`) and completed only after the
sockets were unblocked; an idle-worker baseline CPU task took about 156 us.
Four-worker TLS loopback throughput was about 1,075 handshakes/s versus about
480/s with one task, and eight tasks on four workers about 1,058/s (saturated
at the pool). The [network I/O performance
design](network-io-performance.md) section 5 keeps blocking calls plus the
bounded pool for now and defers a reactor/readiness design until an
application profile shows worker saturation by idle sockets.

### 3.6 Cancellation, deadline, child failure and panic

The scheduler does not change any scope semantic:

- Cancellation is cooperative. `task_cancel` only sets the scope token; queued
  children still execute, and a child observes cancellation only at its next
  `task_checkpoint` call (`1`). Spawn after cancellation is refused by
  `lib.rs` before scheduling.
- Deadlines are absolute monotonic instants on the scope. They do not cancel or
  remove queued jobs; a child observes `2` at its next checkpoint after the
  clock reaches the deadline. Cancellation takes precedence over the deadline.
- Child failure is the numeric status returned by the body. The scheduler
  propagates it unchanged through `TaskCompletion`; `std.sync.task` maps any
  nonzero status to `STD-E-SYN-02`. No sibling cancellation runner is added
  here; the existing gap in `std.sync.task` (failure policy is carried but not
  applied) is unchanged.
- A child panic is caught at the body boundary. `catch_unwind` returning `Err`
  records `-2`; the worker loop continues with the next job. A panic cannot
  poison the pool: the scheduler's own mutexes recover from poisoning with
  `unwrap_or_else(|e| e.into_inner())`, matching the current runtime style.
- `task_checkpoint` allocates no scheduler state and takes only `STATE` for
  the scope lookup; a checkpoint from many workers does not contend on the
  task queues.

### 3.7 Locking and state ownership

Lock order is fixed: `Runtime::STATE` (in `lib.rs`) > `PoolState` > worker deque
and admission. The rules are:

1. `Runtime::STATE` may be held while locking scheduler admission or a worker
   deque during `task_spawn`; it is released before any join wait.
2. `PoolState` may be held while inspecting deques and admission in the sleep
   re-check; no path acquires `STATE` while holding `PoolState`.
3. A worker deque mutex is held only for a push, pop or steal and is never held
   while a body runs, while a completion is waited on, while admission is
   updated or while notifying a sleeper.
4. The admission lock is never held while acquiring `PoolState` or a deque: a
   submission updates admission, releases it, pushes to the deque, releases the
   deque and then notifies.
5. `TaskCompletion`'s mutex is held only to record or read a status and is
   never held together with `STATE`, `PoolState`, a deque or admission.

Workers, join helpers and completion writers never lock `STATE`; only the
`lib.rs` entry points that need the handle table or a scope do. Therefore a
join cannot invert the spawn lock order, and a task body can call back into any
runtime API (including `task_checkpoint`, `task_spawn` or `task_join`) without
holding a scheduler lock. `task_join` releases `STATE` before waiting, as it
does today.

## 4. Resource policy: workers, queue and memory

### 4.1 Capacity detection and fallbacks

| Input | macOS arm64 | Other targets in this increment | Fallback |
|---|---|---|---|
| `C_total` | `sysctlbyname("hw.logicalcpu", ...)`; fall back to `hw.ncpu`; record `hw.perflevel0.physicalcpu` and `hw.perflevel1.physicalcpu` for information and the affinity hint grouping | `std::thread::available_parallelism()` | `1` when detection fails |
| `C_usable` | equal to `C_total`; macOS exposes no process CPU affinity mask for ordinary processes | `std::thread::available_parallelism()` (same as total) | `C_total` |
| `T_total` | `sysctlbyname("hw.memsize", ...)` bytes | `/proc/meminfo` `MemTotal` where readable, otherwise unknown | `None`; memory policy uses the 128 MiB fallback and workers fall back to `1` |
| `A_avail` | not sampled directly by the scheduler. When the canonical `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` is present, the scheduler uses the runtime resource manager's effective `limit_bytes`, which is `min(A_avail, floor(85 * T_total / 100))` from its own detection; a direct launch without canonical configuration uses `floor(85 * T_total / 100)` (see 4.4) | not sampled directly | not applicable |

The macOS probes are declared as `extern "C"` in `scheduler.rs` behind
`#[cfg(all(target_arch = "aarch64", target_os = "macos"))]`; no `libc` crate is
added. The current hardware used for the recorded evidence is 10 logical CPUs
(4 performance + 6 efficiency physical CPUs per `hw.perflevel*`) and 16 GiB of
unified memory.

### 4.2 Worker count

```
C_policy = floor(85 * C_total / 100)
workers_policy = clamp(min(C_usable, C_policy), 1, 256)
```

Integer arithmetic is used so no floating-point rounding changes a boundary.
The 85 is a fixed numerator, not a tunable percentage flag. The minimum of `1`
is deliberate: a one-CPU machine or a sub-core quota runs one worker even though
`floor(0.85) = 0`. The hard maximum is `256`; an explicit worker count above
256 is invalid and ignored with a warning (section 4.5), not silently clamped.

| `C_total` with no usable-core reduction | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 10 | 12 | 16 | 20 | 24 | 32 | 48 | 64 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `workers_policy` | 1 | 1 | 2 | 3 | 4 | 5 | 5 | 6 | 8 | 10 | 13 | 17 | 20 | 27 | 40 | 54 |

On the 10-CPU reference machine the default is 8 workers. `--themis-runtime-workers=N`,
`THEMIS_RESOURCE_JOBS=N` (or the legacy `THEMIS_RUNTIME_WORKERS`), or
`SchedulerConfig::workers = Some(N)` replaces the policy value with
`1 <= N <= 256`; the policy value is recorded separately in `workers_policy`
and the chosen value in `workers_effective`. Every worker count, explicit or
automatic, is capped at `max(1, THEMIS_RESOURCE_MAX_THREADS - 2)` when
`THEMIS_RESOURCE_MAX_THREADS` is present, because runtime threads are the
workers plus `FIXED_THREADS = 2` (main thread and CPU monitor); an explicit
worker count that is lowered records a warning. A memory clamp (section 4.4)
can lower `workers_effective` further; it never raises it. `max_threads` is
reported in `SchedulerStats`; when the canonical variable is absent the default
is `workers_effective + 2`.

### 4.3 Queue capacity

Admission bounds the number of queued (not yet running) jobs:

```
Q_default = clamp(max(64, 4 * workers_effective), 1, 4096)
```

`Q_default` is 64 for every default worker count up to 16 workers and 256 at
the 64-worker example, so a small bounded queue covers ordinary programs
without a 4096-slot default. `--themis-runtime-task-queue=N` sets `1 <= Q <= 4096`;
`THEMIS_RESOURCE_MAX_TASKS=N` (or the legacy `THEMIS_RUNTIME_TASK_QUEUE`) sets a
live-task cap from which `Q = max(1, N - workers_effective)` is derived, so at
the 10-CPU default `max_tasks = 72` gives `Q = 64`. Values outside the range are
invalid and ignored with a warning. When the queue is full, `task_spawn`
returns `0` and increments `refused_capacity`; the caller maps `0` to
`STD-E-SYN-01` as today. Refusal is not a new error class.

`THEMIS_RESOURCE_MAX_TASKS` also bounds **live** tasks: the scheduler tracks
`outstanding = running + queued` (including jobs being executed by join
helpers) and refuses admission with `0` when `outstanding >= max_tasks`,
incrementing `refused_tasks`. Queue capacity is checked first, then the live
task cap, then the memory budget. When no canonical `max_tasks` is present the
live cap is `workers_effective + Q`; an explicit cap can be lower or higher
(up to 4096). `SchedulerStats` exposes `max_tasks`, `live_tasks`,
`peak_live_tasks` and `refused_tasks`, so the bound is observable.

At `workers = 8`, `Q = 64` bounds queued jobs; live tasks are additionally
bounded by `max_tasks` (72 by default). Helpers are existing application
threads, not new threads; they are bounded by the number of concurrent joins,
and the live-task cap still applies when helpers execute queued jobs while
workers are busy.

### 4.4 Memory budget and accounting

The scheduler accounts for the memory it owns. It does not meter arbitrary
heap use inside a task body.

```
WORKER_STACK_BYTES     = 2 MiB       (explicit thread stack for each worker)
QUEUE_SLOT_BYTES       = 64 bytes    (one Job slot estimate)
TASK_ESTIMATE_BYTES    = 64 KiB      (one outstanding task, queued or running)
FALLBACK_MEMORY_BYTES  = 128 MiB     (used when T_total is unknown)
fixed_reserve          = workers_effective * WORKER_STACK_BYTES + Q * QUEUE_SLOT_BYTES
memory_budget          = canonical THEMIS_RESOURCE_MEMORY_LIMIT_BYTES effective
                         limit_bytes when present; else explicit override;
                         else floor(85 * T_total / 100); else FALLBACK_MEMORY_BYTES
task_admission_budget  = max(0, memory_budget - fixed_reserve)
admit(job) iff queued < Q and committed + TASK_ESTIMATE_BYTES <= task_admission_budget
```

- When the canonical `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` is present, the
  scheduler consumes the runtime resource manager's effective
  `resources::config().limit_bytes` (the resource manager validates the
  contract, clamps to the machine's hard ceiling and applies its own
  `min(A_avail, 85 percent)` policy); this is the normal `themis-run` path.
  A direct launch without canonical configuration uses
  `floor(85 * T_total / 100)` with the 128 MiB fallback, as stated in the
  table. On the 16 GiB reference machine 85 percent is about 13.6 GiB; the
  fixed reserve is 16 MiB + 4 KiB and the admission budget is effectively the
  remainder.
- The budget is the ceiling for scheduler-owned memory: worker stacks, deque
  slots, completion cells and the fixed per-outstanding-task estimate. The
  per-task estimate is charged at admission and released when the body
  completes, so `committed` and `peak_committed` track outstanding tasks.
- An explicit budget above `T_total` is clamped to `T_total` when `T_total`
  is known, with a warning; requested and effective values are recorded.
- When `fixed_reserve + TASK_ESTIMATE_BYTES` exceeds the budget, the worker
  count is lowered first (never below 1, with a warning; a default `Q` is
  recomputed from the new worker count) and then the queue capacity is lowered
  (never below 1) so that one task can always be admitted. If even one worker
  and one queue slot do not fit, the budget is raised to that minimum with a
  warning. On any machine able to run the runtime this reduction does not
  trigger; it makes the policy total for extreme explicit limits.
- If `T_total` detection fails, the budget is 128 MiB and, when no explicit
  worker count is given, the worker count falls back to `1` (mirroring the
  compiler resource manager's conservative fallback); `config_fallback` is
  set and the run may continue. An explicit worker count still applies under
  the 128 MiB budget, and the 85 percent cap is never treated as unlimited.
- The stack reservation is virtual address space, not resident memory: each
  worker stack is committed by the OS as it is touched. The 2 MiB value is the
  same size Rust uses for a default spawned thread in the current
  thread-per-task implementation, so stack depth available to a task body is
  not reduced.
- A queue slot refusal (`refused_capacity`) and a memory admission refusal
  (`refused_memory`) both return `0` from `task_spawn`; they are counted
  separately so a log or test can tell which bound was reached.

Residual, stated as a non-claim: heap allocated inside a task body through an
explicit Themis allocator or a host call is not charged to `committed`. Making
that allocation fallible or globally metered would need an allocator hook, a
`memory_mutate`/allocation effect path or process isolation, none of which is
introduced here. The budget bounds scheduler creation and guarantees that a
task-spawn burst cannot create unbounded threads or unbounded queued slots.

### 4.5 Configuration surface and precedence

There are three ways to configure the process scheduler; they all resolve to
one immutable `ResolvedConfig` at first initialization:

| Knob | Command-line flag (argv) | Canonical environment variable | Values | Default |
|---|---|---|---|---|
| Workers | `--themis-runtime-workers=N` or `=auto` | `THEMIS_RESOURCE_JOBS` (legacy alias `THEMIS_RUNTIME_WORKERS`) | `1..=256`, `auto` | `auto` (section 4.2 policy) |
| Queue capacity | `--themis-runtime-task-queue=N` | `THEMIS_RESOURCE_MAX_TASKS` (queue = `max(1, max_tasks - workers_effective)`; legacy alias `THEMIS_RUNTIME_TASK_QUEUE`) | `1..=4096` live tasks; derived queue `1..=4096` | `max(64, 4 * workers_effective)`, capped at 4096 |
| Memory budget | `--themis-runtime-memory=SIZE` or `=auto` | `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` (decimal bytes; legacy alias `THEMIS_RUNTIME_TASK_MEMORY`, size syntax) | `auto` or `<integer><suffix>` for the flag/alias; positive decimal bytes for the canonical variable | `auto` (85 percent of total RAM, else 128 MiB fallback) |
| Worker thread cap | none | `THEMIS_RESOURCE_MAX_THREADS` | `3..=4096`; caps every worker count at `max(1, max_threads - 2)` so workers + main + monitor <= max_threads | no additional cap (`workers + 2`) |
| Live task cap | none | `THEMIS_RESOURCE_MAX_TASKS` | `1..=4096` live (running + queued) tasks; queue derived as `max(1, max_tasks - workers_effective)` | `workers_effective + queue_capacity` |
| Priority | `--themis-runtime-priority=CLASS` | `THEMIS_RUNTIME_TASK_PRIORITY` | `default`, `user_initiated`, `utility`, `background` | `default` |
| Affinity mode | `--themis-runtime-affinity=auto\|off` | `THEMIS_RUNTIME_AFFINITY` | `auto`, `off` | `auto` |
| Scheduler log | `--themis-runtime-scheduler-log=1` | `THEMIS_RUNTIME_SCHEDULER_LOG` | `0`, `1`, `true`, `false` | `0` |

Size syntax follows the compiler resource manager: case-insensitive suffix
`MB` (1,000,000 bytes), `MiB` (1,048,576), `GB` (1,000,000,000), `GiB`
(1,073,741,824), or a bare integer meaning MiB; digits only, no sign, fraction,
underscore, exponent or internal space; arithmetic is checked for overflow.
`auto` is accepted only for workers and memory. `THEMIS_RESOURCE_CPU_BUDGET_US`,
`THEMIS_RESOURCE_CPU_RATE_PERCENT`, `THEMIS_RESOURCE_TOTAL_CORES` and
`THEMIS_RESOURCE_USABLE_CORES` are owned by the runtime resource manager's CPU
enforcement (section 4.7); the scheduler does not parse them itself, but its
`SchedulerStats` mirrors the effective budget, rate and total cores, and
`resources::cpu_snapshot()` reports the live CPU evidence.

Precedence, highest first:

1. argv runtime flag (`--themis-runtime-*`);
2. environment variable;
3. programmatic `scheduler_configure(SchedulerConfig)` call;
4. automatic policy.

`SchedulerConfig` is a public Rust API of the host-runtime crate. Every field
is optional so a source can set one knob without overriding lower-precedence
sources for the others: `workers: Option<usize>`, `queue_capacity:
Option<usize>`, `max_tasks: Option<usize>` (canonical live-task cap; derives
queue capacity), `max_threads: Option<usize>` (canonical thread cap; caps all
worker counts), `memory_budget_bytes: Option<u64>`, `priority:
Option<WorkerPriority>`, `affinity: Option<AffinityMode>`, `log: Option<bool>`.
It is not a C-ABI symbol. `scheduler_configure` returns `AlreadyInitialized`
when the scheduler is already initialized or initialization has begun, and
`Invalid` when a workers, queue, max-tasks, max-threads or zero-memory value is
outside its range; a later call does not change a running pool. The integration
test for flags uses a fresh process per test binary, because initialization is
once per process.

argv flags are parsed by `_themis_rt_process_init`, which every compiled
executable's startup glue and the stdlib harness launcher call before invoking
entries. On macOS the captured `ProcessSnapshot` stores the argument list
**with recognized `--themis-runtime-*` flags removed**, so `std.os.process`
does not observe runtime configuration flags as application arguments.
Recognized flags are consumed even when their value is invalid; an unrecognized
`--themis-runtime-*` name stays in the snapshot as an application argument. On
targets without the macOS process snapshot, `_themis_rt_process_init` parses
the flags from `std::env::args_os()` and keeps no snapshot; the removal rule is
inapplicable. A value error, a duplicate of the same knob in the same source
and an out-of-range value are recorded as a warning line on stderr
(`themis-runtime-scheduler: ignoring ...`), and that knob falls through to the
next source in precedence. Invalid configuration never fails process
initialization, never changes a task status and never prevents a default task
from running.

The environment-variable channel exists because a compiled Themis application
owns its own `argv`; the runtime flags use the `--themis-runtime-*` namespace so
an application's own flags are not captured. The compiler resource manager
deliberately avoids environment configuration for reproducible builds; an
application runtime has no build-reproducibility contract for its worker count,
and the effective values are recorded in `SchedulerStats` and the optional log
line so the configuration remains observable.

The application resource wrapper `themis-run` of the
[runtime resource manager design](runtime-resource-manager.md) section 3.2
writes the canonical `THEMIS_RESOURCE_*` contract, including
`THEMIS_RESOURCE_JOBS`, `THEMIS_RESOURCE_MAX_TASKS`,
`THEMIS_RESOURCE_MAX_THREADS` and `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`. The
scheduler consumes those canonical names through the runtime resource
manager's effective `resources::config()` values as the source of truth:
workers come from `THEMIS_RESOURCE_JOBS`; every worker count is capped by
`max(1, THEMIS_RESOURCE_MAX_THREADS - 2)`; queue capacity comes from
`max(1, THEMIS_RESOURCE_MAX_TASKS - workers_effective)` (the default
`max(64, 4 * workers)`) and the same value bounds live tasks; memory budget
comes from the effective byte count of `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`. The resource manager validates the
canonical contract and fails fast (exit 2) on an invalid canonical value before
the scheduler reads it; malformed scheduler-specific flags or environment
values are warned and fall through as described above. When a canonical
variable is absent, the legacy `THEMIS_RUNTIME_WORKERS`,
`THEMIS_RUNTIME_TASK_QUEUE` and `THEMIS_RUNTIME_TASK_MEMORY` aliases are
accepted as a fallback; when both are present, the canonical value wins. The scheduler-owned memory budget is its
total scheduler budget (worker stacks, queue slots and task estimates), not a
second independent pool; the canonical runtime-wide limit remains owned by the
resource manager. The scheduler's fixed stack/queue reserve sits inside the
runtime overhead reserve and the 85 percent headroom, so the scheduler view and
the runtime-wide heap quota are conservative rather than additive: the
scheduler accounts only scheduler-owned memory while the resource manager owns
the process-wide budget. The lead coordination decision of 1 January 2027 fixes
this name order: `THEMIS_RESOURCE_*` is canonical and the `THEMIS_RUNTIME_*`
aliases are optional compatibility only. `themis-run` is the recommended
interface for a launched application; a direct launch may still pass the
`--themis-runtime-*` argv flags of section 4.5.

### 4.6 No ABI change

The five task symbols keep their signatures and status conventions under ABI
0.6.0 (69 published symbols; the new allocator/checked-allocation symbols of
the runtime resource work are outside this module). No scheduler symbol is
exported with `#[no_mangle]`; `scheduler_stats`,
`scheduler_worker_reports`, `scheduler_configure` and `SchedulerConfig` are
Rust APIs only. `std/host-bindings.json`, `compiler/crates/llvm/src/host_bindings.rs`
and the ABI table are untouched. A future ABI revision may add an explicit
`task_set_priority` or a stat query symbol if a first-class language surface is
wanted; this increment does not.

### 4.7 CPU budget, rate ceiling and monitor thread (R2)

CPU enforcement lives in `resources.rs` and is shared by all host-runtime entry
points:

- **Absolute budget.** `THEMIS_RESOURCE_CPU_BUDGET_US` must be a positive
  decimal microsecond count; `auto`, empty or absent mean no cap, and an
  explicit `0`/negative/malformed value is rejected with
  `RES-E-CPU-BUDGET-FORMAT` and exit 2. A positive budget is total process CPU
  time (user + system, all threads) measured in-process from
  `getrusage(RUSAGE_SELF)` with a `CLOCK_PROCESS_CPUTIME_ID` fallback; it is
  compared with the budget directly (process lifetime, matching the wrapper's
  `RLIMIT_CPU` backstop). When `observed_cpu_us > budget_us`, the runtime
  writes `themis-runtime: RES-E-CPU-BUDGET: ...` (observed and configured
  microseconds, origin) to stderr, flushes stderr/stdout and exits with status
  `71`; this is a normal exit, not a signal.
- **Where checked.** `task_checkpoint` and the task spawn/join/cancel/deadline
  entry points call `resources::cpu_checkpoint()`; allocating/blocking host
  calls (`rt_alloc`, `rt_alloc_checked`, `output_append`, file and network I/O,
  TLS handshake) call `resources::cpu_check_cached()`, which refreshes the CPU
  reading at most every 10 ms; when a budget is configured, a small
  `themis-resource-monitor` thread (128 KiB stack, 50 ms period) checks the
  budget independently so a loop that never reaches a checkpoint still exits
  71. The monitor is the second fixed runtime thread counted in
  `FIXED_THREADS = 2`; the worker cap reserves it.
- **Rate ceiling.** `THEMIS_RESOURCE_CPU_RATE_PERCENT` (1..=100, default 85)
  is a cooperative ceiling: at checkpoints the runtime compares CPU time since
  CPU-accounting initialization with `rate / 100 * THEMIS_RESOURCE_TOTAL_CORES
  * elapsed_wall_time`; when ahead it sleeps in bounded 1..=5 ms increments
  chosen to earn back the deficit, capped at 100 ms of catch-up per checkpoint
  call (`rate_sleep_step_us`, `rate_allowance_us`, `throttle_capped` counter).
  It never raises worker/task caps, does not throttle at host-call cached
  checks, and cannot preempt a loop that never reaches a checkpoint; it is best
  effort, not a hard real-time cap.
- **Observability.** `resources::cpu_snapshot()` returns budget, rate, total
  cores, observed process CPU, rate CPU baseline delta, elapsed wall,
  allowance, check/throttle counters, monitor state and reader source
  (`getrusage` or `clock_gettime`); `SchedulerStats` mirrors effective
  `cpu_budget_us`, `cpu_rate_percent`, `cpu_total_cores`, `max_tasks`,
  `max_threads`, `live_tasks`, `peak_live_tasks` and `refused_tasks`. The
  optional scheduler log line includes the caps and CPU budget/rate; the
  summary includes `refused_tasks` and `peak_live_tasks`.
- **Failure modes.** No CPU reader available (non-macOS/Linux) degrades to no
  enforcement and never fails a task; a monitor thread spawn failure is
  recorded (`monitor_started: false`) and checkpoint checks still apply. Task
  and thread admission refusals return `0` from `task_spawn` and never exit
  72.

## 5. CPU affinity and priority (best effort, macOS arm64)

### 5.1 Exact APIs, limits and measured behaviour

The scheduler applies worker placement from inside each worker thread at
startup. The relevant platform APIs and their limits, with the probe recorded
on macOS 27.3.1 arm64 (10 logical CPUs, 16 GiB), are:

| Facility | Declaration / constants | What it actually does | Probe result | Use in this design |
|---|---|---|---|---|
| Mach affinity policy | `thread_policy_set(mach_port_t thread, thread_policy_flavor_t flavor, thread_policy_t policy, mach_msg_type_number_t count)`; `flavor = THREAD_AFFINITY_POLICY` (4); `thread_affinity_policy_data_t { integer_t affinity_tag; }`; `THREAD_AFFINITY_POLICY_COUNT` (1); `pthread_mach_thread_np(pthread_self())` gives the current thread port without creating a new send right | The header calls the policy experimental and a **hint**: threads with the same tag are scheduled to share an L2 cache "if possible"; it does not pin a thread to a CPU, does not select performance or efficiency cores and may be ignored by the scheduler | `thread_policy_set(..., THREAD_AFFINITY_POLICY, {tag=1}, 1)` returned `46` (`KERN_NOT_SUPPORTED`) on this macOS arm64 host | Attempt once per worker when affinity mode is `auto`; on any nonzero return record `AffinityStatus::Unsupported` with the return code and fall back to OS placement; never fail spawn |
| QoS class | `pthread_set_qos_class_self_np(qos_class_t, int relative_priority)` and `pthread_get_qos_class_np(pthread_t, qos_class_t *, int *)`; classes in `sys/qos.h`: `QOS_CLASS_USER_INTERACTIVE` 0x21, `QOS_CLASS_USER_INITIATED` 0x19, `QOS_CLASS_DEFAULT` 0x15, `QOS_CLASS_UTILITY` 0x11, `QOS_CLASS_BACKGROUND` 0x09, `QOS_CLASS_UNSPECIFIED` 0x00 | Sets the thread's quality-of-service class and a relative priority offset (0 or negative; 0 is the maximum of the class). This is the supported macOS scheduling hint and influences which core class and scheduling band the OS uses; it is not a hard real-time priority | On a plain pthread: `set_qos_class_self_np(QOS_CLASS_UTILITY, 0)` returned `0` and `get_qos_class_np` observed `0x11`; a thread created with `pthread_attr_set_qos_class_np(USER_INITIATED)` and then asked to set itself to `DEFAULT` returned `1` (`EPERM`), so a failure is treated as a fallback, not fatal | Primary priority control. Workers are started by `std::thread::Builder` (no custom pthread attribute); each worker calls `pthread_set_qos_class_self_np(requested_class, 0)` at startup and reads back `pthread_get_qos_class_np` for diagnostics |
| Darwin per-thread background priority | `setpriority(int which, id_t who, int prio)` with `PRIO_DARWIN_THREAD` (3), `who = 0`, `PRIO_DARWIN_BG` (0x1000) | Puts the current thread into Darwin background state; this is only a background/foreground distinction, not a graded priority | `setpriority(PRIO_DARWIN_THREAD, 0, PRIO_DARWIN_BG)` returned `0`; after it, `pthread_get_qos_class_np` reported `QOS_CLASS_UNSPECIFIED` (0x00), so it opts the thread out of the QoS class view | Documented fallback for `background` when the QoS call fails; not the primary path |
| Mach background policy | `THREAD_BACKGROUND_POLICY` (5), `THREAD_BACKGROUND_POLICY_DARWIN_BG` (0x1000), `thread_background_policy_data_t` | Per-thread background state through `thread_policy_set` | `thread_policy_set(..., THREAD_BACKGROUND_POLICY, ...)` returned `4` (`KERN_INVALID_ARGUMENT`) on this host | Not used; `setpriority(PRIO_DARWIN_THREAD, ...)` is the working background fallback |
| Mach precedence policy | `THREAD_PRECEDENCE_POLICY` (3), `thread_precedence_policy_data_t { integer_t importance; }` | Relative importance "compared to the other threads in the task"; the scale and interaction with QoS are not specified in the header | `thread_policy_set(..., THREAD_PRECEDENCE_POLICY, ...)` returned `0` for importance `0` and `-5` | Not used for the default tier; a future opt-in may set it only after documenting a scale |

The important conclusions for the design:

- **Affinity is best effort and may be unsupported.** On the recorded macOS
  arm64 host the only affinity API returns `KERN_NOT_SUPPORTED`. There is no
  public macOS API to pin a thread to a particular logical CPU or to force a
  performance or efficiency core. The scheduler therefore attempts the L2
  sharing hint and records the outcome; `AffinityStatus::Unsupported` is a
  normal, non-fatal state.
- **Priority is a QoS class, not a real-time guarantee.** The supported,
  measured path is `pthread_set_qos_class_self_np`. QoS classes influence the
  OS scheduler; the runtime does not claim deterministic core placement or
  latency.
- **No new framework or dependency is required.** All symbols are in
  `libSystem` (already linked by Rust `std` and by the TLS provider's
  Security/CoreFoundation link line). No extra `-framework` flag is added to
  the stdlib launcher or the LLVM link line.

### 5.2 Affinity policy

When affinity mode is `auto` and the target is macOS arm64:

1. The scheduler reads `hw.perflevel0.physicalcpu` and
   `hw.perflevel1.physicalcpu` once at detection when available (4 and 6 on
   the reference host).
2. Each worker `i` computes an affinity tag: workers `0 .. perflevel0_count-1`
   get tag `1`; workers from `perflevel0_count` onward get tag `2`. When
   `hw.perflevel*` is unavailable, every worker gets tag `1`. The tag expresses
   a locality group hint only: the first group is intended to share the
   performance-cluster L2 and the second the efficiency-cluster L2 if the
   platform honours tags.
3. The worker calls `thread_policy_set(pthread_mach_thread_np(pthread_self()),
   THREAD_AFFINITY_POLICY, &tag, THREAD_AFFINITY_POLICY_COUNT)` once at
   startup. `KERN_SUCCESS` (0) records `AffinityStatus::Applied`; any other
   return records `AffinityStatus::Unsupported` with the raw return code. When
   affinity mode is `off`, the call is skipped and the status is `Disabled`.

The tag grouping is an unverified heuristic on this host because the call
returns `KERN_NOT_SUPPORTED`; tests assert only that the attempt is recorded
and that the fallback never fails a task. No test or claim depends on actual
core placement. A future macOS release that honours affinity tags would use
the same grouping without an ABI change.

### 5.3 Priority policy

| Setting | Requested QoS class | Relative priority | Fallback when the call fails |
|---|---|---|---|
| `default` (default) | `QOS_CLASS_DEFAULT` (0x15) | 0 | none needed: workers normally inherit or start at `DEFAULT`; failure records `PriorityStatus::Unsupported` |
| `user_initiated` | `QOS_CLASS_USER_INITIATED` (0x19) | 0 | record `Unsupported`; keep inherited class |
| `utility` | `QOS_CLASS_UTILITY` (0x11) | 0 | record `Unsupported`; keep inherited class |
| `background` | `QOS_CLASS_BACKGROUND` (0x09) | 0 | if the QoS call fails, call `setpriority(PRIO_DARWIN_THREAD, 0, PRIO_DARWIN_BG)` and record `PriorityStatus::BackgroundFallback` |

The default is `QOS_CLASS_DEFAULT`; the runtime does not silently raise worker
priority above the application's main thread. An application that wants
compute workers above the default class can set `user_initiated`; an
application that wants background work can set `utility` or `background`.
Priority is a pool-wide setting, not a per-task setting: `task_spawn` has no
priority argument and adding one would change the ABI. Per-task priority is
listed as an open decision in section 10.

At startup each worker records the requested class, the return code of
`pthread_set_qos_class_self_np`, the observed class and relative priority from
`pthread_get_qos_class_np`. `PriorityStatus::Applied` requires the call return
to be `0`; if the observed class is `QOS_CLASS_UNSPECIFIED` the report keeps
the raw observed value so a debugger or test can see that another mechanism
took precedence. Priority failure is never fatal.

### 5.4 Fallbacks and reporting

| Target or condition | Affinity | Priority |
|---|---|---|
| macOS arm64, API succeeds | `Applied` with tag and raw code `0` | `Applied` with requested and observed class |
| macOS arm64, API fails (as measured for affinity: code 46) | `Unsupported` with raw code; OS places threads | `Unsupported` with raw code; inherited class remains; `background` may use the `PRIO_DARWIN_BG` fallback |
| macOS arm64, mode `off` | `Disabled` | still applied per configuration |
| Non-macOS or non-arm64 target | `UnsupportedPlatform`; no-op | `UnsupportedPlatform`; no-op |
| Any failure | never changes task status, spawn/join result, queue admission or scope semantics | same |

`SchedulerStats` carries the pool-level mode and status, and
`scheduler_worker_reports()` returns one record per started worker with the
index, tag, raw return codes and observed QoS. The optional scheduler log line
(section 7.2) prints the summary when enabled.

## 6. Conservative automatic-parallelization scope

### 6.1 Soundness criterion

A compiler transformation that moves work to another worker is admissible only
if the transformed program has the same observable behaviour as the sequential
program for every scheduling interleaving. Observable behaviour includes:

- the result value and the order and content of every effect (filesystem,
  network, log, clock, random, `task_control`, `cancel`, `memory_mutate`,
  capability use and any handler discharge);
- which trap, panic or runtime-check failure is reported first when two
  computations can fail, and the point at which cancellation or a deadline is
  observed;
- the structured scope tree, child handles, join results, failure policy and
  cancellation state visible to the program;
- the memory and resource limits of section 4 (a scheduling choice must not
  starve a checkpoint or change a refusal).

If any of these can differ with scheduling, the transformation is unsound and
must not be applied. Effectful code is parallelized only when the program
itself created a structured scope and child tasks; the runtime never invents
concurrency for effectful code.

### 6.2 What can be safely auto-parallelized

The following candidates are ordered from most conservative to least; the
first implementation stage (section 9) includes none of them.

| Candidate | Required proof / side conditions | Why it is sound |
|---|---|---|
| 1. Argument expressions of a pure call whose arguments are independent, total pure expressions | Every argument has effect set exactly `none`; no capability, allocator, region mutation, atomic, host call, handler operation, task/scope construct or function value; and the argument is **total**: no checked arithmetic that can overflow, no division by zero, no partial match/cast, no unbounded recursion, no allocation and no panic path | Pure total expressions have no effects and cannot fail, so evaluation order and scheduling are unobservable |
| 2. Independent pure `let`/binding right-hand sides in straight-line code | Same total-pure conditions as candidate 1 for each RHS; no binding reads a binding defined by another RHS in the same group; each RHS is above a cost threshold | Result values are identical; no effect or trap order is observable |
| 3. A pure reduction over a fixed, compile-time-known finite range | The body is total pure (candidate 1 conditions), the range has a known finite length, the combining operation is pure and associative with a pure identity, no loop-carried state other than the reduction, no early exit from the body, no mutable place and no runtime-check failure; enough independent work to amortize a task | Associativity and purity make the result schedule-independent; a fixed finite range bounds the work and avoids cancellation/deadline divergence |
| 4. Explicit structured `scope`/`spawn` regions | This is **explicit** concurrency, not automatic; the ownership/data-race and effect checks of the verified subset gate it, and the scheduler executes the user's children | It is already part of the language semantics; the compiler does not add or remove children |

Even for candidates 1 to 3, the compiler must prove the conditions from TIR
effects, ownership/race analysis, runtime-check obligations and a termination
argument; where the information is absent, the answer is "do not parallelize".
A cost threshold and a tree-size threshold are heuristics to avoid scheduling
overhead on trivial expressions; they may disable a transformation, never
enable an unsound one. A synthesized parallel pure computation must not
create user-visible task handles or alter the user's scope cancellation or
deadline; if the runtime cannot execute a pure thunk without exposing a handle,
the transformation waits for the compiler/runtime support described in 6.4.

### 6.3 What must never be auto-parallelized

The following constructs are excluded, with no exceptions in the first
automatic stage:

- any expression or callee whose effect set is not exactly `none`, including
  `filesystem`, `network`, `process_control`, `task_control`, `cancel`,
  `clock`, `random`, `memory_mutate`, `log`, handler operations, `perform`,
  `resume`, `handle`/`abort` and capability operations;
- any host call, FFI call, extern boundary, capability check, allocator or
  region mutation, atomic operation, lock acquisition or shared mutable place
  read/write;
- any computation that can trap or panic (checked integer overflow, division
  or remainder by zero, invalid shift, out-of-bounds access, failed runtime
  check, stack overflow, explicit panic) or that can diverge;
- any call whose callee is unknown, dynamic (function value, `call_indirect`,
  callback), imported without a verified pure-total interface, or reachable
  from a handler clause with replay semantics;
- effect handlers and handler bodies: `perform`/`resume` replay must remain
  sequential and replay-safe; the replay-purity rule already rejects
  task-spawning handled bodies, and automatic parallelization must not add
  concurrency to a handler path;
- detached tasks, structured `scope` blocks, `spawn`, `join`, `join_tasks`,
  `sleep` and any task-control construct: these are explicit concurrency or
  blocking operations and are not pure;
- loops with an unknown or data-dependent trip count, loop-carried state
  beyond an associative pure reduction, early `break`/`return`, or bodies with
  any effect or trap; parallelizing them without the proof of candidate 3 is
  forbidden;
- statements whose order is observable across effects (for example an effect
  followed by a pure computation that reads data the effect produced, or two
  effects separated by a pure computation);
- code inside the selfhost compiler, the bootstrap launcher or any unverified
  boundary, and code generated from the post-V1 forbidden forms;
- any speculative execution that could run an effect twice, run an effect that
  the sequential program would not run, or suppress an effect that the
  sequential program would run.

"The function is pure in practice" or "the effect annotation is absent because
the analysis was skipped" is not a proof; the pass must treat missing
information as "do not parallelize".

### 6.4 Gating and staged enablement

Automatic parallelization is a compiler pass over TIR, not runtime behaviour:

1. **This increment (M1/M2):** none. The scheduler executes only explicit
   `task_spawn` calls. A task body is never split and never auto-spawned.
2. **Compiler stage A (implemented opt-in, report only, 2 January 2027):**
   a pure-total analysis over TIR that proves the candidate conditions of 6.2
   from effect sets, value/type analysis, runtime-check obligations and a
   call-graph termination summary. The pass is disabled by default and is
   invoked explicitly through the separate `themis-parallel-analyze` binary
   (section 6.4.1); it emits a deterministic report and never spawns, rewrites
   TIR or emits code. Bounded-loop/bounded-recursion proofs and reductions are
   not part of this Stage A slice.
3. **Future compiler stage B (not enabled):** code generation for pure thunks. The compiler
   may synthesize a scope-less internal thunk that uses the same bounded
   scheduler without creating a user-visible handle, or may restrict the first
   release to pure reductions with a dedicated explicit parallel-for form.
   Either choice is a language/compiler change owned outside this design and
   requires its own specification and ABI review if a new symbol is needed.
4. **Never:** automatic parallelization of effectful code, handler replay,
   traps or structured task bodies.

The runtime scheduler's contribution to this scope is negative and testable:
it does not spawn tasks on its own, does not steal work out of a task body
(the body is an opaque function pointer), and does not reorder effects inside a
body. The scheduling of explicitly spawned tasks remains the program's
scheduling choice, with the ownership/race checker as the gate.

### 6.4.1 Stage A analysis implementation (2 January 2027)

**Surface and gating.** The Stage A analysis is exposed as:

```text
themis-parallel-analyze <tir.json> [--out <report.json>] [--min-cost <N>]
themis-parallel-analyze --version
```

It is also available as library functions
`themis_tir_opt::parallel::{analyze_document, analyze_bytes, analyze_json}` in
`compiler/crates/tir-opt/src/parallel.rs`. The binary is a separate, explicit
opt-in target; the existing `tir-opt` CLI/lib default paths, `themis-build`,
the scheduler and the host runtime are unchanged. No grammar, TIR schema, ABI,
host-runtime or LLVM emission change accompanies this analysis. Every report
records `analysis.stage: "A"`, `analysis.auto_spawn: false` and
`analysis.codegen_enabled: false`; Stage B is not enabled and no task is
spawned or reordered.

**Report.** The canonical JSON report has `schema_version:
"themis.auto_parallel_report.v1"`, `record_kind: "auto_parallel_analysis"`,
`analysis` (pass ID/version, stage, auto-spawn/codegen flags), `options`
(`min_cost`), `tir` (TIR versions, module identity, source revision), `summary`
(counts), `candidates`, `do_not_parallelize` and `functions`. Candidates carry
`region_id`, `region_kind` (`independent_let_rhs` or `call_arguments`),
function/block/instruction identifiers, `bindings` or `arguments`, `cost` and a
`proof` object (`effects: "none"`, `pure/total/non_trapping: true`,
termination/call depth, callees, shared read-only inputs, proven runtime-check
IDs, call target for call arguments, and explicit `facts`). Rejected functions
and rejected candidate-shaped regions appear in `do_not_parallelize` with
explicit `{code, detail}` reasons; per-function `facts` and `checks` expose the
analysis evidence (including `proven_safe`/`unproven` check statuses). Reports
contain no host path and are byte-identical for repeated runs of the same TIR
and options; `--out` writes canonical JCS bytes without a trailing newline and
stdout prints the same canonical report plus one newline.

**Candidate scope.** Only candidates 1 and 2 of section 6.2 are analyzed:
independent pure-total `let` right-hand sides in straight-line code and
independent pure-total argument computations of a pure call. Candidate 3
(fixed-range pure reductions) and loops are not analyzed; candidate 4 is
explicit structured concurrency and is never auto-parallelized. The enclosing
function must itself be pure-total. A candidate-shaped region in a non-pure
function is reported as rejected with `function_not_pure_total` alongside its
specific reasons.

**Proof conditions enforced (conservative; missing information rejects):**

- **Effects and coverage.** Declared `effects` must be empty. The function
  `coverage.effects`, `coverage.capabilities` and `coverage.regions` markers
  must each be `absent` (or `present` only for declared effects on an
  already-rejected function); `incomplete` and positive/partial coverage
  markers reject. `coverage.obligations: "partial"` and `low_level: true`
  reject. A direct callee must itself be pure-total and effect-free.
- **Pure values and constructs.** Arguments, return type, block-parameter types
  and instruction result types may contain only pure value types (`i64`,
  `bool`, `unit`, `f64`, `text`, `bytes`, and pure `result`/`option`/`tuple`/
  `record`/`enum`/`array` values). Capability, region, arena, allocator,
  borrow, atomic, linear, slice, function types and generic `param` types
  reject, as do non-plain parameter modifiers (`move`, `allocator`, `grant`,
  `region`, `cancel`) and `requires` rights. Capability instructions,
  allocation/region/borrow instructions, atomics, explicit `move`, panic,
  result propagation/conversion, unsupported constructs, match payload
  projections and unknown instruction kinds all reject with reasons.
- **Calls and termination.** Only direct local calls to non-generic functions
  (`callee: "f<n>"`) are considered; `dispatch`, `dispatch_external`,
  `call_indirect`, `fn_ref`, specialization/unknown callees, generic functions
  and impl/trait methods reject. The local call graph is checked for cycles;
  any recursive cycle rejects (`recursion`), and callers of non-pure-total
  callees reject with propagated reasons. Acyclic functions get a bounded call
  depth, and a function-level `resource_quota` call-depth check is proven when
  that depth is at most the module recursion budget
  (`metadata.recursion_budget`, default 1024 when absent). Stage A has no
  bounded-recursion or bounded-loop proof: all call cycles and all CFG cycles
  or `loop_body` regions reject.
- **Checked arithmetic and runtime checks.** i64 `add`, `sub`, `mul`, `div`,
  `rem` are accepted only when every operand is a compile-time i64 constant
  (through `const`, `let` aliases, `const_ref` and pure constant operations)
  and the checked operation is proven in range, with a defined non-zero
  divisor for `div`/`rem`. Its associated `overflow`/`divide_by_zero`
  runtime-check records are then proven safe; such a check is reported as
  `proven_safe` with the constant proof. Any other checked i64 arithmetic is
  rejected with `checked_arithmetic_potential_trap` or
  `division_or_remainder_potential_trap` and the associated check IDs in the
  reason; the check remains `unproven`. `f64` arithmetic is accepted as total
  because TIR emits no overflow or divide-by-zero runtime-check obligation for
  it (the backend emits IEEE `fadd`/`fsub`/`fmul`/`fdiv`); any check record
  attached to an f64 instruction is still rejected as unproven. Every runtime
  check other than the call-depth `resource_quota` and constant-proven
  arithmetic checks makes the function non-pure-total; missing check records
  also reject.
- **Independence.** For each binding RHS and call argument, a backward SSA
  slice is computed from the defining instruction value, stopping at function
  arguments, block parameters and `let` bindings. A `let` group must be
  contiguous straight-line binding statements (new RHS instructions start
  after the previous `let`), RHS slices must be pairwise disjoint, and no
  binding may read a `let` defined by another RHS in the same group (a
  dependency splits the group; a pair that cannot form an independent group is
  rejected with `dependent_let_rhs`). For call arguments, backward slices stop
  at `let` bindings, argument computation slices must be pairwise disjoint,
  and overlapping computations reject with
  `shared_computation_between_arguments`. Values read from outside the slices
  (arguments, earlier bindings, block parameters) are read-only SSA inputs and
  are listed in the proof as `shared_read_only_inputs`. There is no mutable
  state, capability use or effect in a candidate function.
- **Cost heuristic.** Work units are 1 per non-call instruction in a slice and
  `4 + min(inline_units(callee), 64)` for a direct local call, where
  `inline_units` counts the callee body's instructions and weights nested
  calls as 4. The default `min_cost` is 4; each binding RHS or non-trivial
  argument computation must reach the threshold and at least two computations
  are required. Trivial arguments with an empty slice are read-only inputs and
  do not count as parallel work. The threshold is only a heuristic: it can
  disable work, never make an unsound region a candidate. `--min-cost` changes
  the threshold and the chosen value is recorded in the report.

**Explicit reason codes.** Every rejection is reported as `{code, detail}`;
the stable codes are grouped here:

| Group | Reason codes |
|---|---|
| Effects and coverage | `declared_effects`, `effectful_callee`, `incomplete_coverage`, `coverage_not_negative`, `low_level_unchecked`, `obligations_partial` |
| Traps and checks | `checked_arithmetic_potential_trap`, `division_or_remainder_potential_trap`, `runtime_check_not_proven`, `call_depth_exceeds_recursion_budget`, `unresolved_runtime_check`, `explicit_panic`, `panic_or_result_propagation` |
| Loops, recursion and calls | `loop_or_back_edge`, `recursion`, `call_to_non_pure_total_callee`, `specialized_or_unknown_callee` |
| Tasks, capabilities and memory | `structured_task_or_scope`, `capability_or_resource_parameter`, `capability_or_region_value`, `capability_operation`, `allocation_or_region_mutation`, `atomic_or_memory_mutation`, `linear_or_ownership_operation` |
| Dynamic/generic/unsupported | `dynamic_or_external_call`, `indirect_call_or_function_value`, `generic_or_impl_function`, `lifetime_or_region_parameter`, `partial_projection_or_match_payload`, `unsupported_construct`, `unknown_instruction_kind` |
| Region independence and heuristic | `function_not_pure_total`, `dependent_let_rhs`, `shared_computation_between_arguments`, `below_cost_threshold` |

Proof fact codes include `declared_effects_empty`, `coverage_complete`,
`no_loop_or_back_edge`, `call_graph_acyclic`, `call_depth_bounded`,
`local_calls_pure_total`, `call_closure_pure_total`,
`runtime_checks_proven_safe`, `no_capability_region_or_task_construct`,
`no_dynamic_or_external_calls`, `no_generic_or_impl_scope`,
`pure_value_parameters_and_results`,
`checked_arithmetic_proven_safe_by_constants`,
`f64_arithmetic_total_without_runtime_check`, `independent_let_rhs`,
`independent_call_arguments`, `independence_disjoint_ssa_slices`,
`cost_threshold_met` and `call_target_pure_total`.

**Limits and non-claims.** Stage A is analysis evidence only: it is not wired
into `themis-build`, the scheduler, package builds or artifact emission; it
does not change default output bytes and is not a published specification
artifact. It analyzes only the enclosing-module TIR given to it (no
interprocedural summaries beyond the local call graph's purity/recursion and
runtime-check propagation), has no bounded-loop/bounded-recursion proof, no
fixed-range reduction candidate, no parallel-for form, no runtime loader and no
package/import-aware interface proof. i64 arithmetic is proven only for
constants, not for ranges inferred from path conditions or callers. The
cost model is a deterministic heuristic, not a latency measurement. Stage B
(auto-spawn/codegen) remains disabled and unimplemented, and explicit
structured tasks/scopes are unchanged.

**Tests and evidence.** `tests/auto-parallel/` records 11 fixtures and 7 CLI
checks: positive fixtures `pure_lets`, `pure_call_args`,
`pure_const_arithmetic` and `pure_float_arithmetic`; negative fixtures
`effects_memory_mutate`, `checked_arithmetic_trap`, `loop_not_bounded`
(derived from `spec/tir/fixtures/TIR-27.json`), `recursion_factorial`,
`structured_tasks` (derived from `TIR-39.json`), `dependent_let_pair` and
`below_threshold`. The runner asserts canonical/deterministic report bytes,
`--out`, `--min-cost`, fail-closed invalid input, proof facts and explicit
reason codes. `compiler/crates/tir-opt/tests/auto_parallel.rs` adds 9
integration tests (golden reports, determinism, proof facts, trap/effect/loop/
recursion/task rejection, independence/threshold, invalid inputs and CLI
`--version`/`--out`). Existing `tir-opt` tests remain in
`cargo test -p themis-tir-opt`; the manifest/TCB tests there depend on the
`themis-llvm` source tree and the `TCB-TIR-OPT` source digest, which this slice
does not refresh (adding `src/parallel.rs` changes that source file set/count;
the tracked `tcb-manifest.*.json` files are owned by the lead/preservation
workstream). The lead/preservation refresh must bind the new TIR-OPT and LLVM
source digests together.

### 6.5 Examples

Safe candidate shape (Stage A reports it as a candidate only after the
pure-total proof; Stage B code generation/auto-spawn is not enabled):

```themis
// f is verified effects none and total; a and b are independent pure totals.
let x: Int = f(expensive_pure(a))
let y: Int = f(expensive_pure(b))
```

Unsafe and forbidden:

```themis
let x: Int = file_read(cap, handle_a)   // filesystem effect
let y: Int = file_read(cap, handle_b)   // effect order is observable
// The two reads must stay sequential; use an explicit scope if concurrency is
// intended and the capability/ownership rules admit it.
```

```themis
// Even though g declares effects none, checked arithmetic can trap:
let x: Int = g(a)   // potential overflow trap
let y: Int = g(b)   // potential overflow trap
// Parallel evaluation could report either trap first; do not parallelize
// unless the compiler proves both arguments cannot trap.
```

## 7. Observability and diagnostics

### 7.1 Public Rust diagnostics API

The host-runtime crate exports these Rust-only items (no C symbol, no ABI
change):

- `scheduler_stats() -> SchedulerStats`: a snapshot of the process scheduler.
  Before initialization it reports `initialized: false` and the auto-policy
  values derived from detection; after initialization it reports one consistent
  snapshot under the admission lock and atomics.
- `scheduler_worker_reports() -> Vec<WorkerReport>`: one entry per started
  worker, in worker index order, written by the worker at startup.
- `scheduler_configure(SchedulerConfig) -> Result<(), SchedulerConfigError>`:
  sets the programmatic configuration before initialization. The error variant
  is `AlreadyInitialized` when the pool is running, `Invalid` for a value
  outside the ranges of section 4.5, and `Config` for an unreadable conflict
  (no such conflict exists in the current fields; the variant is reserved for
  future fields).
- `scheduler_is_initialized() -> bool`.

`SchedulerStats` fields:

| Field | Meaning |
|---|---|
| `initialized` | Whether the process scheduler has started |
| `workers_policy` | The section 4.2 policy result from detected CPUs |
| `workers_effective` | Effective worker count after explicit override, fallback and memory clamp |
| `workers_started` | Worker threads that actually started (may be lower than effective on spawn failure) |
| `worker_stack_bytes` | Per-worker stack reservation (2 MiB) |
| `queue_capacity` | Effective `Q` |
| `max_tasks`, `max_threads` | Effective live-task cap (running + queued) and runtime-thread budget including the main and monitor threads |
| `queued`, `live_tasks`, `peak_live_tasks`, `running`, `peak_running` | Current queued jobs, current live tasks (running + queued), live-task high-water mark, currently executing jobs (workers plus helpers), and high-water mark of `running` |
| `refused_tasks` | Cumulative spawn refusals caused by the live-task cap (`max_tasks`) |
| `submitted`, `completed`, `panicked` | Cumulative jobs admitted, jobs finished (including panics), and the subset finished through a caught panic (`-2`); `completed` includes `panicked` |
| `stolen`, `helped` | Cumulative steals from another worker's deque and jobs executed by a joining thread while waiting |
| `refused_capacity`, `refused_tasks`, `refused_memory`, `refused_no_workers` | Cumulative spawn refusals by cause (queue bound, live-task cap, memory admission, no worker); scope refusals remain counted by `lib.rs` semantics and are not scheduler refusals |
| `memory_budget_bytes` | Effective total scheduler memory budget |
| `fixed_reserve_bytes` | `workers_effective * stack + Q * slot` |
| `task_admission_budget_bytes` | `max(0, memory_budget - fixed_reserve)` |
| `committed_task_bytes`, `peak_committed_task_bytes` | Current and high-water per-task estimate charge |
| `cpu_total`, `cpu_usable` | Detected CPU counts |
| `cpu_budget_us`, `cpu_rate_percent`, `cpu_total_cores` | Effective runtime resource CPU budget, rate ceiling and total cores used by the rate allowance (from `resources::config()`) |
| `total_ram_bytes` | `Some(T_total)` when detected, else `None`; `fallback` is true when memory or CPU detection failed |
| `workers_source`, `queue_source`, `memory_source`, `priority_source`, `affinity_source` | Which precedence layer supplied each knob (`Auto`, `Api`, `Env`, `Argv`); used by the flag test and the log line |
| `priority`, `affinity` | Configured `WorkerPriority` and `AffinityMode` |
| `affinity_status`, `priority_status` | Pool-level outcome (`Pending` before any worker report, then `Applied`, `Unsupported`, `Disabled`, `UnsupportedPlatform`, `BackgroundFallback` as applicable) |
| `config_fallback` | True when a detection fallback (128 MiB / 1 worker) is in effect |
| `warnings` | Count of invalid-value, clamp and fallback warnings emitted or pending |

`WorkerReport` fields: `index`, `affinity_tag`, `affinity_requested`,
`affinity_rc`, `affinity_status`, `qos_requested`, `qos_rc`, `qos_observed`,
`qos_relative`, `priority_status`.

### 7.2 Optional log line and thread names

When `THEMIS_RUNTIME_SCHEDULER_LOG=1` or `--themis-runtime-scheduler-log=1` is
set in the selected configuration, initialization writes one line to stderr:

```
themis-runtime-scheduler: workers=8/8 policy=8 started=8 queue=64 max_tasks=72 max_threads=10 memory_budget=14602888806 fixed_reserve=16781312 cpu=10 usable=10 cpu_budget_us=0 cpu_rate=85 priority=default affinity=auto/unsupported
```

`finish_runtime` calls `scheduler::log_summary_if_enabled()` once when the log
is enabled and the scheduler initialized; the summary line starts with
`themis-runtime-scheduler: summary` and carries submitted, completed, panicked,
stolen, helped, refusals (including `refused_tasks`), peak running, peak live
tasks and peak committed task bytes. With the
default configuration the runtime writes nothing, so existing fixtures that
assert clean stderr are unaffected. Warning lines are written for invalid or
clamped configuration regardless of the log flag; a valid default run produces
none.

Worker threads are named `themis-worker-0` through `themis-worker-{N-1}` so a
sampler, crash report or debugger shows pool identity. The current task handle
is kept in a thread-local for diagnostics only; it is not exposed in the ABI.
The per-task `themis-task-{handle}` name disappears because a task no longer
owns a thread.

### 7.3 No new registry codes or ABI symbols

The scheduler does not add `THEMIS-DIAG-001` registry codes. Configuration
warnings are not diagnostics with source spans and are not written through
`log_write_record`; they are plain stderr lines prefixed
`themis-runtime-scheduler:`. Task refusals keep the existing `0` handle and
`STD-E-SYN-01` mapping; panics keep `-2` and `STD-E-SYN-02`; timeouts keep
`STD-E-SYN-03`. The diagnostics registry, `spec/abi/themis-abi-arm64.md` and
the host bindings table are unchanged.

## 8. Test plan

### 8.1 Existing gates

All existing suites stay green; this increment does not relax any test.

| Gate | Command (repository root) | Expected |
|---|---|---|
| Host-runtime task tests | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test host_runtime task -- --test-threads=1` | 11 passed (baseline recorded in 1.3), then new task tests added to the target |
| Host-runtime crate tests | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime` | All existing 53 tests in `host_runtime`, plus network tests and the new scheduler test targets green |
| Standard library suite | `python3 tests/stdlib/run_stdlib_suite.py` | 363 of 363; `std.sync.task` 11 rows and `std.http.server/positive/drain_dynamic_body` pass |
| Effect suite | `python3 tests/effects/run_effects_suite.py` | 42 cases; unchanged compiler paths |
| Detached tasks | `python3 tests/detached-tasks/run_detached_tasks_suite.py` | 28 cases; `themis-post` runtime is unchanged, so this gate proves the scope boundary |
| Runtime evolution | `python3 tests/runtime-evolution/run_runtime_evolution_suite.py` | 54 cases / 399 checks; `task` reachability category unaffected |
| Native suite | `python3 tests/native/run_native_suite.py` | e2e, opt, abi, debug, provenance, negative, wp12, wp27; executables link the scheduler archive and run |

The stdlib harness compiles the host runtime directly from
`compiler/crates/host-runtime/src/lib.rs` with `rustc` and no dependencies; a
missing `mod scheduler;`, a non-std import or a cfg-gated symbol error surfaces
there as a fixture build failure, not only as a cargo failure.

The recorded counts are from the tree's result records and the baseline run in
1.3. The hook and resources integration recorded on this tree on 1 January 2027
ran the host-runtime crate targets (not the heavy full suites, per the memory
constraint):

| Target | Result |
|---|---|
| `--lib scheduler::tests` | 16 passed, 0 failed (R2 added `max_tasks_caps_live_tasks_and_refuses_admission`) |
| `--test host_runtime task` | 11 passed, 0 failed (42 filtered) |
| `--test scheduler_global` | 3 passed, 0 failed |
| `--test scheduler_env` | 1 passed, 0 failed |
| `--test scheduler_flags` | 1 passed, 0 failed |
| `--test resource_limits` (R2 + task-30) | 17 passed, 0 failed (parent checks over child processes) |
| `--test host_runtime` (full target) | 53 passed, 0 failed |
| `--lib` (11 resources + 16 scheduler unit tests) | 27 passed, 0 failed |
| `--test network`, `--test network_closure`, `--test resources`, `--test zero_copy` | 16 + 14 + 1 + 10 passed, 0 failed |
| Full `cargo test -p themis-host-runtime` | 143 passed, 0 failed |

The stdlib, effect, detached, runtime-evolution and native suites stay required
gates; run them under their own runners when the memory constraint permits and
record their results in the same `RESULTS.*` artifacts. Full suites are heavy;
run the targeted task tests first.

A stdlib run at `d30d838` recorded 309 of 363 fixtures passing, including all
11 `std.sync.task` rows; the 54 failures were all `launcher_link` failures for
the four direct-into symbols (`_themis_rt_net_recv_into`,
`_themis_rt_net_udp_recv_into`, `_themis_rt_net_resolve_addr_into`,
`_themis_rt_fs_dir_name_into`) that the runtime resource manager's stdlib
allocator rebindings reference. That run's `tests/stdlib/RESULTS.*` side
effects were restored.

The zero-copy slot landed as `ccd4054` and closed that gap: the four symbols
are in `lib.rs`, the archive test `host_runtime_archive_exports_exact_abi_names`
passes with all 69 symbols, full host-runtime tests are 120/120 (lib 22,
host_runtime 53, network 16, network_closure 14, resources 1, scheduler_env 1,
scheduler_flags 1, scheduler_global 3, zero_copy 9), and the stdlib suite is
367/367. At `ccd4054` (before R2) the then-5-command
`run_runtime_tasks_suite.py` recorded all 15 unit, 11 task, 3 global, 1 flags
and 1 env tests passing; after R2 it has six commands and all pass. The `std.sync.task` and `std.http.server` wording was
updated from "host thread" to "pool worker or helping joiner" in that slot.

### 8.2 New scheduler unit tests

Unit tests live in `compiler/crates/host-runtime/src/scheduler.rs` under
`#[cfg(test)]`. They construct a local `Scheduler` with an explicit
`ResolvedConfig`, so they do not share the process-global pool and can set
`workers = 1`, small queues and small memory budgets without process-wide
environment mutation. Child bodies are `extern "C-unwind" fn(i64) -> i64`
functions that record thread identities, atomics and timing.

| Test | What it proves |
|---|---|
| `worker_policy_uses_85_percent_and_clamps` | Pure `workers_for_cpus` table: 1->1, 2->1, 3->2, 4->3, 5->4, 6->5, 7->5, 8->6, 10->8, 16->13, 20->17, 24->20, 32->27, 48->40, 64->54; cap 256; explicit values outside ranges rejected |
| `size_parser_accepts_documented_units` | `MB`, `MiB`, `GB`, `GiB`, bare MiB, `auto`; rejects fractions, signs, spaces, unknown suffixes and overflow |
| `resolve_config_precedence_and_fallbacks` | argv > env > API > auto; invalid value falls through with warning; memory fallback 128 MiB with 1 worker; fixed reserve and admission budget arithmetic |
| `parse_env_and_argv_recognize_flags_and_warn` | Canonical `THEMIS_RESOURCE_JOBS`/`MAX_TASKS`/`MAX_THREADS`/`MEMORY_LIMIT_BYTES` win over legacy aliases; aliases still work when canonical names are absent; invalid values warn and leave the knob unset; argv flags are consumed, unknown `--themis-runtime-*` names and application arguments remain, duplicate flags warn |
| `resource_max_tasks_and_max_threads_map_to_scheduler_knobs` | `max_tasks` converts to `Q = max(1, max_tasks - workers)` and reports the live cap; `max_threads` caps automatic and explicit worker counts at `max_threads - 2`; lowering an explicit count warns |
| `max_tasks_caps_live_tasks_and_refuses_admission` | workers 1, Q 8, max_tasks 2; a running blocker and one queued job fill the live cap; the third spawn returns `SubmitError::Tasks`, `refused_tasks == 1`, `live_tasks == peak_live_tasks == 2`; after release the counts drain |
| `worker_bound_stress_many_tasks_two_workers` | `workers = 2`, `Q = 256`, 200 tasks each recording `ThreadId`; wait for completion without joining; assert `workers_started == 2`, distinct executing threads `<= 2`, `completed == 200`, `helped == 0`, `peak_running <= 2` |
| `single_worker_nested_spawn_join_does_not_deadlock` | `workers = 1`; parent spawns child, child spawns grandchild, each joins; completes within a bounded wait (`recv_timeout`) and returns expected status |
| `all_workers_join_their_children` | `workers = 2`; two parents each spawn and join a child; all complete within timeout; `helped > 0` or target-first execution recorded |
| `join_is_idempotent_and_concurrent_joiners_agree` | multiple threads and a worker join one completed/slow child; same status; repeat joins stable |
| `queue_bound_refuses_spawn_without_unbounded_growth` | `workers = 1`, `Q = 2`; occupy the worker with a blocked child; two queued jobs admitted; next spawn refused (`refused_capacity == 1`); release and join all; `queued == 0` |
| `memory_budget_refuses_admission` | `workers = 1`, `Q = 8`, total memory budget set to `fixed_reserve + 2 * TASK_ESTIMATE_BYTES`; one running + one queued admitted; third refused with `refused_memory == 1`; after completion another job is admitted |
| `work_stealing_moves_queued_jobs_from_a_blocked_worker` | `workers = 2`; blocker occupies worker 0; short jobs are round-robin queued; worker 1 steals and completes them while worker 0 remains blocked; `stolen > 0`; release blocker and join |
| `panic_is_reported_and_worker_pool_survives` | panic child returns `-2`; later job on same pool succeeds; `panicked == 1`; running count returns to zero |
| `affinity_and_priority_are_best_effort` | on macOS arm64: `workers = 2`, priority `utility`; each worker report has affinity status `Applied` or `Unsupported` with raw rc; if QoS return is 0 then observed class is `0x11`, else status is `Unsupported`; no spawn/join failure; on non-macOS status is `UnsupportedPlatform` |
| `stress_spawn_join_tasks_with_panics` | 4 workers, `Q = 1024`, 1000 tasks of which 100 panic; spawn all, join all, assert per-handle status (`-2` for panic tasks, `9` for others), `panicked == 100`, `completed == 1000`, `queued == 0`, `running == 0`; cancel/deadline scope semantics are covered by the existing `host_runtime` task tests and `scheduler_global::global_pool_cancel_and_deadline_still_observe_scope_state` |

### 8.3 New integration and configuration tests

- `compiler/crates/host-runtime/tests/scheduler_global.rs` (one test binary,
  shared default pool; unique scope IDs; does not change the existing
  `host_runtime.rs` target): `global_pool_spawn_burst_is_bounded_and_completes`
  (spawn in batches bounded by the default queue capacity, join all, assert
  `workers_started <= workers_policy`, `workers_started >= 1`, `completed`
  reaches the batch total, zero queued/running after joins),
  `global_pool_nested_scope_jobs_complete` (a task body spawns and joins its
  own child through the public ABI), and
  `global_pool_cancel_and_deadline_still_observe_scope_state` (queued and running
  children observe `1` and `2`; cancel still refuses a later spawn).
- `compiler/crates/host-runtime/tests/scheduler_flags.rs` (one test per process,
  because the scheduler initializes once): set canonical
  `THEMIS_RESOURCE_JOBS=2`, `THEMIS_RESOURCE_MAX_TASKS=9`,
  `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES=536870912`, priority `utility`; call
  `_themis_rt_process_init` with a synthetic argv containing
  `--themis-runtime-workers=3`, `--themis-runtime-task-queue=7`,
  `--themis-runtime-memory=256MiB`, `--themis-runtime-priority=background`,
  `--themis-runtime-affinity=off` and an application argument; spawn one task;
  assert argv wins (effective 3, queue 7, background), the application argument
  is still visible through the process snapshot while the runtime flags are
  not, and the scheduler log is off.
- `compiler/crates/host-runtime/tests/scheduler_env.rs` (its own process):
  canonical `THEMIS_RESOURCE_JOBS=2`, `MAX_TASKS=7`, `MAX_THREADS=4`,
  `MEMORY_LIMIT_BYTES=536870912`, `TOTAL_CORES=10`, `USABLE_CORES=10` with
  conflicting legacy aliases and an application-only argv; spawn one task;
  assert canonical wins (effective 2, queue 5, max_tasks 7, max_threads 4,
  budget 512 MiB, priority `utility`, affinity off), sources `Env`, and
  `live_tasks == 0`, `peak_live_tasks == 1`, `cpu_budget_us == 0`,
  `cpu_rate_percent == 85`, `cpu_total_cores == 10`.
- `compiler/crates/host-runtime/tests/resource_limits.rs` (R2 + task-30; parent
  tests re-exec the test binary as child processes so fail-fast exits are
  observed):
  `task_and_thread_limits_are_enforced` (JOBS=4, MAX_TASKS=6, MAX_THREADS=4:
  workers capped to 2, queue 4, 2 blockers + 4 queued = 6 live, seventh spawn
  refused, all joined, live tasks drain), `max_threads_caps_auto_workers`
  (MAX_THREADS=3: auto policy 8 lowered to 1 worker so main + monitor + worker
  = 3), `cpu_budget_checkpoint_exits_71_cleanly` (busy checkpoint loop exits 71
  with `themis-runtime: RES-E-CPU-BUDGET` and observed/configured microseconds),
  `cpu_budget_monitor_exits_71_cleanly` (busy loop with no runtime call; monitor
  exits 71 with `detected at monitor`), `cpu_rate_throttles_checkpoint_loop`
  (1 percent of 10 cores: throttled > 0, >= 150 ms wall for 20 ms CPU), and
  `cpu_rate_default_does_not_throttle_single_thread` (85 percent of 10 cores:
  throttled == 0), `core_env_mirrors_resources_config` (only
  `TOTAL_CORES`/`USABLE_CORES` set: scheduler `workers_effective`,
  `workers_policy`, `workers_source`, `max_threads`, `max_tasks`,
  `queue_capacity`, `cpu_total_cores`, `cpu_total` and `cpu_usable` equal the
  resources-derived values), `cpu_budget_zero_is_rejected_as_config_error`
  (exit 2, `RES-E-CPU-BUDGET-FORMAT`, "must be positive") and
  `cpu_budget_auto_is_accepted_as_no_cap`.
- Runtime review regressions outside the scheduler files:
  `tests/resources.rs::memory_budget_ledger_and_checked_allocator_statuses`
  reads an arena-owned host buffer after `arena_destroy` (and covers
  `finish_runtime`): `buf_len`/`buf_copy`/`buf_release` return `-1` and no freed
  block is read; `tests/zero_copy.rs::fs_read_into_capacity_bound_rejects_zero_and_too_large`
  proves `_themis_rt_fs_read` rejects zero and `>1_048_576` capacities with
  `-4` before reading (no partial write, no file-offset advance), accepts
  exactly 1 MiB, and keeps the zero-copy counters.
- A pure `take_runtime_flags` unit test covers flag recognition, consumption
  and preservation of unknown/application arguments; it does not depend on
  process state.
- The `tests/runtime-tasks/` directory holds a README and FEATURE-MAP that map
  requirements R1 to R14 and the new tests to the existing suites;
  `run_runtime_tasks_suite.py` drives the six cargo commands (unit, task,
  global, flags, env, resource_limits) and reports the pass/fail table. The Rust
  tests are the executable source of truth.

### 8.4 What the new tests must not assume

- No test asserts a specific OS thread identity for a child relative to its
  parent or to a joining thread. A child runs on a pool worker or on a joining
  thread as a helper; the existing `task_children_execute_on_real_threads`
  test asserts only that spawn does not run the body inline.
- No test asserts that a particular schedule (FIFO, LIFO, which worker) is
  used. Tests use atomics, barriers, channel timeouts and `recv_timeout` to
  coordinate; they do not sleep-and-hope where a deterministic barrier is
  possible.
- No test asserts that affinity or priority is applied on a host where the
  API returns an error; the test accepts `Applied` or `Unsupported` and checks
  that the fallback is recorded and harmless.
- Stress tests use bounded waits (for example `recv_timeout` of 10 seconds) so
  a deadlock fails fast instead of hanging the suite.

### 8.5 Pass criteria

1. The 11 existing host-runtime task tests pass under the pool without
   modification of their assertions.
2. All new scheduler unit and integration tests pass, and the worker-bound
   test shows `workers_started <= N` while 200 tasks execute.
3. The single-worker nested test and the all-workers-join test complete, and
   the stress test finishes with zero queued and zero running jobs.
4. The stdlib 363, effect 42, detached 28, runtime-evolution 54 and native
   suites remain green when run under the recorded memory constraint.
5. ABI diff is empty for the five task symbols; no new `#[no_mangle]` symbol
   exists in the host runtime.
6. The targeted suite runs show no new stderr output in default mode and the
   optional log line is produced only when enabled.

## 9. Migration stages

| Stage | Work | Exit criteria |
|---|---|---|
| M0 | This design note; baseline of the 11 host-runtime task tests and the recorded suite counts; macOS arm64 API probe (section 5.1) | Design reviewed; no source change in this stage |
| M1 | Add `scheduler.rs` (pool, deques, admission, completion, join helping, stats, config parser, detection, worker count/queue/memory policy). Hook `lib.rs`: replace `task_spawn` and `task_join`, drop `TaskData.thread`, add `TaskCompletion::try_status`; `task_cancel`, `task_set_deadline`, `task_checkpoint` unchanged. Add `mod scheduler;` and Rust re-exports. | 11 existing task tests green; new local scheduler tests for worker bound, nested single worker, queue/memory bound, stealing, panic survival and stress green; host-runtime crate tests green; no ABI change |
| M2 | Add worker startup affinity attempt and QoS priority setting; add per-worker reports; add `process_init` flag consumption (including `macos::process_init` filtering of the captured snapshot) and `SchedulerConfig`/`scheduler_configure`; add flag/env integration tests and worker reports test; optional scheduler log line and `finish_runtime` summary hook | Flag test green (argv > env > API > auto); affinity/priority test records fallback; 11 task tests still green; default runs silent |
| M3 | Run the full regression gates when the memory constraint permits: stdlib 363, effect 42, detached 28, runtime-evolution 54, native groups; record results; update the closure/semantics wording that says a child runs on "its own host thread" to say a pool worker or a helping joiner (a documentation follow-up owned by the lead, since those files are outside this task's write scope) | All gates green; results recorded; stale thread-per-task wording removed in the owning docs |
| M4 | Compiler automatic-parallelization of section 6.4, behind an explicit flag and separate specification/TIR review | Stage A opt-in report-only analysis landed 2 January 2027 (section 6.4.1: `themis-parallel-analyze`, 11 fixtures, 7 CLI checks, 9 Rust tests); Stage B code generation/auto-spawn is not enabled and requires separate specification/TIR/ABI review |

Landed status (1 January 2027):

- `035f87c` added `scheduler.rs`, the 15 local scheduler unit tests, the three
  scheduler integration test targets, `tests/runtime-tasks/` and this design.
  The scheduler module's globals and API are re-exported from the host-runtime
  crate; no new C symbol is exported and scheduler.rs contains no
  `#[no_mangle]` item.
- The host-runtime hook (`mod scheduler;` and re-exports, `TaskData` without a
  `JoinHandle`, `TaskCompletion::try_status`, delegation of `task_spawn` and
  `task_join`, `process_init` flag consumption and the macOS snapshot filter,
  the `finish_runtime` summary hook) is present in `lib.rs`/`macos.rs` in
  commit `410394b` (the runtime resource manager commit that landed while the
  hook was being wired). It changes no ABI symbol; the archive still exports
  the same 65 `themis_rt_*` symbols (the 61 published symbols plus the
  bootstrap-private output sink and checked allocation symbol), with the four
  direct-into symbols of the zero-copy work still pending in `lib.rs`.
- The scheduler consumes `crate::resources::config()` for the canonical
  `THEMIS_RESOURCE_*` shared knobs (`jobs`, `max_tasks`, `max_threads`,
  `limit_bytes`) so the runtime resource manager and scheduler agree on the
  effective values; the legacy `THEMIS_RUNTIME_*` aliases remain fallback only.
- Archive evidence: at `d30d838` a staticlib build of
  `compiler/crates/host-runtime/src/lib.rs` exported 65 `_themis_rt_*` `T`
  symbols (the 69-entry list minus the four direct-into symbols then pending).
  At `ccd4054` the four direct-into symbols are in and
  `host_runtime_archive_exports_exact_abi_names` passes with all 69 archive
  symbols; `scheduler.rs` contains no `#[no_mangle]` item.
- Task-30 review fixes landed on top of R2:
  `arena_destroy`/`finish_runtime` invalidate every host-buffer handle whose
  `heap` is the arena before the blocks are freed (and `finish_runtime` does not
  separately free an arena-owned buffer); `resource_env_config` mirrors
  `resources::config()` effective `jobs`/`max_threads`/`max_tasks` whenever
  `TOTAL_CORES`/`USABLE_CORES` are authoritative and the scheduler takes its
  CPU counts from the resource manager; explicit
  `THEMIS_RESOURCE_CPU_BUDGET_US=0` is rejected (`RES-E-CPU-BUDGET-FORMAT`,
  exit 2) while `auto`/empty/absent mean no cap; `_themis_rt_fs_read` enforces
  the closed `1..=1_048_576` capacity bound (zero/negative/over-large and a
  non-positive pointer return `-4` before any read). The archive still exports
  the same 69 symbols; no ABI change was required (the direct-into convention
  in THEMIS-ABI-001 already stated the file bound and the host-buffer
  convention already required released handles to return `-1`).
- R2 (CPU budget/rate and task/thread admission) landed after `ccd4054`:
  `resources.rs` gained in-process `getrusage(RUSAGE_SELF)` CPU accounting with
  a `CLOCK_PROCESS_CPUTIME_ID` fallback, `cpu_checkpoint` (task checkpoint and
  spawn/join/cancel/deadline calls), `cpu_check_cached` (allocating and
  blocking host calls, 10 ms refresh), the 50 ms `themis-resource-monitor`
  thread when a budget is configured, the cooperative rate throttle helpers
  and `cpu_snapshot`; `lib.rs`/`macos.rs` call the checks; `scheduler.rs`
  enforces `THEMIS_RESOURCE_MAX_TASKS` as a live-task cap and
  `THEMIS_RESOURCE_MAX_THREADS` as a worker cap for all worker counts, exposes
  the new stats fields and consumes `resources::config()` CPU values;
  `tests/resource_limits.rs` covers exit 71 at checkpoint and from the monitor,
  rate throttling/no-throttle, MAX_TASKS/MAX_THREADS admission and worker caps,
  core-env mirroring and the CPU-budget zero/auto contract. Full
  `cargo test -p themis-host-runtime` is 143/143 and the runtime-tasks runner is
  6/6 commands; `tests/runtime-resources` records 26/26 checks against the
  wrapper's `auto` contract.
- M3 full regression gates: stdlib is 367/367 after `ccd4054` (309/363 at
  `d30d838` with the 54 link failures described in section 8.1); full
  host-runtime tests are 143/143 after task-30. Effect 42, detached 28, runtime-evolution 54
  and native suites remain required gates not run by this task; they are
  unaffected by the host-runtime task code (detached is the separate post
  runtime; effects are compiler-only; native links the archive via build.rs
  tracking). The `std.sync.task` and `std.http.server` "own host thread" wording
  was updated in `ccd4054`; `docs/design/post-v1-closure.md` PV-4 still says
  "its own host thread" and is owned by the closure/audit docs follow-up.

Rollout and rollback:

- The change is one new module plus a small hook in `lib.rs`. The ABI, the
  handle numbering shape, the numeric statuses and the scope state format do
  not change, so a rollback is a revert of those commits; no persisted state
  or artifact format needs migration.
- `compiler/target` and the stdlib harness build use a `rustc` invocation over
  `lib.rs`; the scheduler module must compile in that mode. The LLVM build
  script's `libthemis_host_runtime.a` is rebuilt automatically from the crate.
- The stdlib harness has an embedded archive path
  `tests/stdlib/harness/src/modes.rs`; it reads the runtime source and builds an
  archive at test time, so no generated archive is committed.
- A temporary legacy thread-per-task mode is deliberately not kept: maintaining
  two join models would keep unbounded thread creation reachable and double the
  semantic surface. The ABI is stable enough to revert the commit if needed.
- Stage A automatic-parallelization analysis landed 2 January 2027 in
  `compiler/crates/tir-opt/src/parallel.rs` and the separate report-only
  `themis-parallel-analyze` binary, with `tests/auto-parallel/` evidence
  (11 fixtures, 7 CLI checks, 9 Rust integration tests). It is opt-in and
  report-only: no host-runtime, scheduler, ABI, TIR schema, LLVM emission or
  default output change; every report records `auto_spawn: false` and
  `codegen_enabled: false`. Stage B auto-spawn/codegen is not implemented.

## 10. Declared limitations and open decisions

### 10.1 Limitations

- **Blocked task bodies occupy workers.** A task body that blocks on a user
  lock, a busy wait or a long blocking host call holds its worker until it
  returns. Join helping covers waits expressed through `task_join` and the
  structured scope; it does not preempt a body. Applications that need more
  concurrent blocking operations than `workers_effective` must structure them
  with non-blocking operations or a larger explicit worker count (up to 256).
  Measured task-67 evidence (`tests/stdlib/network-perf`, commits
  `8faff0c`/`f83bf78`): with `THEMIS_RESOURCE_JOBS=4` and four workers blocked
  in `net_recv_into`, a submitted CPU task remained queued for the full 150 ms
  window and ran only after unblocking (idle-worker baseline about 156 us);
  TLS loopback scaled from about 480 handshakes/s with one task to about 1,075/s
  with four tasks and saturated at about 1,058/s with eight tasks on four
  workers. A dedicated reactor/readiness protocol is a separate design
  ([network I/O performance](network-io-performance.md) section 5); it is not
  part of this scheduler increment.
- **Auto-parallelization code generation is not implemented.** Stage A is an
  opt-in, report-only pure-total analysis over TIR (section 6.4.1); it reports
  candidates and explicit do-not-parallelize reasons but never spawns or
  reorders work. Stage B auto-spawn/codegen is not enabled; the scheduler only
  executes explicit spawns, and loops/recursion are always rejected by Stage A
  because bounded-loop/bounded-recursion proofs are not implemented.
- **CPU budget is checkpointed and monitor-backed, not preemptive.** A loop that
  never reaches a checkpoint, an allocating/blocking host call or the monitor
  interval can run past a sub-second budget until one of those points; the
  monitor period is 50 ms and the wrapper's one-second `RLIMIT_CPU` backstop is
  independent. The cooperative rate ceiling only slows checkpoint-reaching
  work, caps catch-up at 100 ms per checkpoint call, and does not throttle
  cached host-call checks or preempt a loop without checkpoints. `getrusage`
  reports process-lifetime CPU (all threads) and is the primary reader; the
  `CLOCK_PROCESS_CPUTIME_ID` fallback is used only when it fails. No reader on
  other platforms means no CPU enforcement, not a task failure.
- **Task refusal is still status 0.** `THEMIS_RESOURCE_MAX_TASKS` and
  `THEMIS_RESOURCE_MAX_THREADS` refuse admission by returning `0` from
  `task_spawn` (mapped to `STD-E-SYN-01`/`STD-E-SYN-02` by the stdlib); exit 72
  remains reserved and unused.
- **Heap memory inside a task body is not metered.** The memory budget bounds
  worker stacks, queue slots and the fixed per-task estimate. A task body can
  still drive the process allocator to its limit; the runtime does not add a
  global allocator hook or process isolation.
- **Available memory is not re-sampled by the scheduler.** When the canonical
  `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES` is present (the `themis-run` path), the
  scheduler budget is the resource manager's effective `limit_bytes`, which
  already applies `min(available, 85 percent)` at its own detection. A direct
  launch without canonical configuration uses 85 percent of total physical
  memory (minus the fixed reserve) and does not sample available pages; a
  low-memory machine can therefore admit more scheduler bookkeeping than the
  85 percent of currently free memory would allow, though the queue bound and
  fixed per-task estimate are small and the scheduler-owned memory is only
  stacks, queue slots and task estimates. Neither path re-samples available
  memory during the run.
- **Affinity is unsupported on the measured macOS arm64 host.** The
  `THREAD_AFFINITY_POLICY` attempt returns `KERN_NOT_SUPPORTED`; the fallback
  is OS placement plus QoS. P-core/E-core selection and hard pinning are not
  possible through a public macOS API and are not claimed.
- **Priority is pool-wide.** There is no per-task priority or per-scope
  priority argument in the ABI. Adding one is an ABI change for a future
  revision.
- **Task handles and scope records are retained for process lifetime.** As
  today, completed handles keep their completion status for idempotent joins
  and scopes keep their task lists; the handle table and scope map are not
  reclaimed by the scheduler. The bounded change is in OS threads and queued
  slots, not in historical handle records.
- **Detached tasks are separate.** `compiler/crates/post` keeps its specified
  thread-per-task model; adopting the pool there would require changing the
  post-V1 specification and tests.
- **Platform coverage.** Affinity/priority are implemented only for macOS
  arm64; other targets get recorded no-ops and the portable pool. Linux
  `sched_setaffinity`/`setpriority` and cgroup limits are future work.

### 10.2 Open decisions

| Decision | Proposed default | Owner to confirm |
|---|---|---|
| Whether argv `--themis-runtime-*` flags are consumed from `ProcessSnapshot` (as designed) or left visible to applications | consume recognized flags; leave unknown `--themis-runtime-*` names visible | lead and ABI/process owner |
| Whether the environment-variable channel is acceptable for the app runtime given the compiler resource manager's no-env stance | accept env as a lower-precedence runtime override; record source | lead |
| Whether the scheduler log summary at `finish_runtime` is wanted or the init line alone is enough | init line plus one summary line only when enabled | lead and release evidence owners |
| Whether `THREAD_PRECEDENCE_POLICY` gets an opt-in tier after a documented scale is agreed | no; QoS classes only for now | runtime owner |
| Per-task priority or per-scope priority | not in this increment; requires an ABI revision and language surface | lead and ABI owner |
| Whether automatic parallelization first targets pure arguments or a pure parallel-for form | pure arguments first behind a flag; separate specification. Stage A currently analyzes pure call arguments and independent let RHS only, as a report-only pass; reductions/parallel-for and Stage B codegen remain future | lead and compiler owners |
| Whether low-memory detection should sample available pages and use `min(available, 85 percent)` | future M2/M3 if measurements justify the probe | runtime owner |
| Follow-up wording in `docs/design/post-v1-closure.md`, `std/sync/task.themis` and `std/http/server.themis` ("own host thread") | update to "pool worker or helping joiner" in the owning files | lead (outside this task's write scope) |
| `THEMIS_RESOURCE_*` versus `THEMIS_RUNTIME_*` env name family | **Decided (lead, 1 January 2027):** `THEMIS_RESOURCE_*` is canonical; the scheduler reads the canonical names first and keeps the `THEMIS_RUNTIME_*` aliases only as fallback when canonical names are absent | resolved |

## 11. Related documents

- [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) section 3.4: the closed
  host runtime symbol table and the five task symbols whose contracts this
  design preserves.
- [THEMIS-STDLIB-001 §4](../../spec/stdlib/themis-stdlib.md): the
  `std.sync.task` structured scope, error codes and conformance IDs.
- [THEMIS-LANG-LDS-001 §10](../../spec/language/themis-language-design-spec.md):
  structured scope, explicit task creation and cooperative cancellation.
- [THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md):
  reloadable units and the `task` reachability handle category; the scheduler
  adds no unload path and preserves the generation-local task handle contract.
- [Compiler resource manager](compiler-resource-manager.md): the 85 percent
  policy, size syntax, detection fallbacks and admission accounting that this
  design mirrors for the application runtime.
- [Network I/O performance](network-io-performance.md): task-67 measurements of
  blocking network/TLS calls on the bounded worker pool and the section 5
  recommendation to keep blocking calls plus the pool until an application
  profile shows idle-socket worker saturation.
- [Post-V1 runtime semantics](post-v1-runtime-semantics.md) and
  [post-V1 closure](post-v1-closure.md): the detached-task runtime and the
  recorded PV-4 task-runtime claim whose thread wording this design supersedes
  for the structured host-runtime ABI.
- [Operator manual](../manual.md): the `themis-check`, `themis-lower` and
  `themis-build` commands and the existing runtime symbol surface.

## 12. Revision history

| Version | Date | Change |
|---|---|---|
| 0.0.1 | 1 January 2027 | Initial design proposal: current thread-per-task state and tests, bounded worker pool with per-worker deques, work stealing and target-first join helping, 85 percent worker/memory policy with flags and fallbacks, measured macOS arm64 affinity/QoS probe and best-effort policy, conservative automatic-parallelization scope, observability, test plan and M0-M4 migration stages. |
| 0.0.2 | 2 January 2027 | Stage A opt-in automatic-parallelization analysis landed: `themis-parallel-analyze` and `themis_tir_opt::parallel`, `themis.auto_parallel_report.v1`, conservative pure-total candidates/reasons, cost and `--min-cost` heuristic, 11 fixtures + 7 CLI checks + 9 Rust tests in `tests/auto-parallel`; Stage B codegen/auto-spawn not enabled; scheduler/ABI/TIR/host-runtime unchanged. |
| 0.0.3 | 2 January 2027 | Record task-67 measured blocking-I/O evidence (`tests/stdlib/network-perf`, commits `8faff0c`/`f83bf78`): four workers blocked in `net_recv_into` keep a submitted CPU task queued for the full 150 ms window; idle baseline about 156 us; TLS loopback 480/s (1 task) -> 1,075/s (4 tasks) -> 1,058/s (8 tasks on 4 workers); link the network I/O performance design section 5 recommendation. No scheduler code or ABI change. |

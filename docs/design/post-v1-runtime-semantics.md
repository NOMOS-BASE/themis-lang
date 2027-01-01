# Post-V1 runtime semantics: effect handlers and detached tasks

Status: implemented runtime design for the post-V1 expansion, non-normative
working design. The runtime is `themis-post` (`compiler/crates/post`), whose
binary is `themis-post-run`. The language surface is described by
`docs/design/post-v1-language-syntax.md`; the bounded post-V1 language semantics
live in `spec/language/themis-post-v1-extensions.md`. This document states
exactly what the runtime does, what it refuses, and what it does not cover.

The runtime is **std-only**: no third-party crate, no `unsafe` (`forbid`), no
FFI. It consumes the `themis_parser` AST directly and does not depend on TIR,
the VM, LLVM or the typechecker.

## 1. Why a separate post-V1 runtime

User-defined effect declarations, `perform`, `handler`, `resume` and detached
tasks are outside the closed V1 supported subset and have no TIR
representation. The static tier treats them conservatively and partially:
`themis-check` accepts the forms with partial typing and IFC walking (§2.1),
while `themis-lower` still rejects modules that contain effect declarations,
detached tasks or other post-V1 forms with explicit "unsupported post-V1
construct in V1 TIR lowering" errors.
`themis-post-run` is the executable semantics for exactly those forms on a
declared pure/structured subset, so effect handlers and detached tasks have a
genuine execution path and conformance evidence instead of a textual-only claim.
It is not a V1 compiler tier and does not lower to TIR; TIR lowering of the
post-V1 forms is explicitly out of scope (the parser AST is the input). The
runtime does not call `themis-check`/`themis-typeck`, and a module does not have
to be `themis-check`-clean to execute; §2.1 states what the static tier does and
does not verify.

## 2. Declared executable subset

Supported module items and forms:

| Area | Supported | Notes |
| --- | --- | --- |
| Items | `fn` (top level and inside `low_level`), `export version N fn ...`, `effect NAME do fn OP(...) -> T effects ... end end` | Other items (`record`, `enum`, `trait`, `impl`, `capability`, `grant`, `const`, non-fn `low_level`) are rejected with `POST-RUN-UNSUPPORTED` when the module is built. |
| Statements | `let`, `let mut`, `x = expr` (single identifier), `ret expr`, `expr` statements, `detached task NAME do ... end` | `scope`, `task`, `region`, `checkpoint`, `load`, `unload` and field assignment are rejected with `POST-RUN-UNSUPPORTED`. A detached task body must return Unit (`ret expr` there must be Unit, `POST-RUN-TASK-RET` otherwise). A second `let` of the same name in one block is `POST-RUN-DUPLICATE-DECL`; shadowing a parameter is allowed. |
| Expressions | `Int`, `Bool`, `Text`, `Unit`, identifiers, `( ... )`, `move`, tuples, infix `add/sub/mul/div/rem/eq/ne/lt/le/gt/ge/and/or`, `not`, `if ... then ... else ...`, `match` over wildcard/identifier/int/string/bool patterns, calls, function values, `panic CLASS expr`, `handler`, `perform`, `resume` | `Float`, records, arrays, borrow, atomics/alloc/load/store/cas, `dispatch`, field access, `propagate`, `attenuate`, `convert_to`, `declassify` are rejected when reached (`POST-RUN-UNSUPPORTED`). |
| Host builtins | `join_tasks() -> Int`, `sleep_ms(Int) -> Unit`, `thread_id() -> Int`, `yield_now() -> Unit` | Declared runtime surface; see §6. |
| Entry | `fn main() -> T` (or `--entry NAME`), no parameters | A module without the entry function fails with `POST-RUN-NO-ENTRY` before executing anything. |

Types are dynamic at runtime: the checks the runtime itself performs before or
during execution are effect-structure validation (§3), the replay-safety check
(§4.4), dynamic type checks and the block-scope/task rules below. The runtime is
the execution tier, not a typechecker, and does not invoke `themis-typeck`.
Integer arithmetic is checked `i64` (`POST-RUN-OVERFLOW`, `POST-RUN-DIV-ZERO`);
`and`/`or` short-circuit. Function parameters are assignable; a local `let`
binding needs `let mut` to be assigned (`POST-RUN-ASSIGN-IMMUTABLE` otherwise). A
`let` that redeclares a name already introduced by a `let` in the same block is
`POST-RUN-DUPLICATE-DECL`; shadowing a parameter or a name from an enclosing
environment is allowed, matching the static tier.

Unsupported constructs are reported when execution reaches them, so an
unreached unsupported branch does not fail a run. Effect-structure errors are
checked over every function body at module load (§3).

### 2.1 Relationship to the static tier (`themis-check` / `themis-lower`)

`themis-check` no longer rejects the post-V1 forms with `TYP-UNSUPPORTED`; its
support is conservative and partial:

- **Effect declarations** (`effect NAME do ... end`) are accepted; the
  declaration itself is recorded. `perform` does not resolve the operation
  signature: its arguments are checked and its result type is left open
  (`Ty::Error`), so it unifies with any expected type.
- **`handler ... with { ... }`**: the handled body is checked; the `return`
  clause determines the type of the handler expression; each operation clause
  is checked with its parameters bound to fresh opaque inference variables and
  its body checked without an expected type. Because the operation signature is
  not resolved at the clause, arithmetic or other typed operators on a clause
  parameter can draw `TYP-OPERATOR-MISMATCH` even though the runtime executes
  the program correctly. Without a `return` clause the body type is used.
- **`resume(expr)`**: the argument is checked; the result type is open.
- **`detached task NAME do ... end`**: the body is checked with return type
  Unit, like a structured `task` body, so a non-unit `ret` is
  `TYP-RETURN-MISMATCH` statically.
- **IFC** is enforced in `themis-check` and walks handler/perform/resume and
  detached-task forms.
- **Not checked statically by the current tier**: whether a `perform` or handler
  clause names a declared effect/operation, operation arity agreement, handler
  presence for an operation (an unhandled `perform`), and the replay-purity
  precondition. Those are runtime validations in this document
  (`POST-RUN-UNKNOWN-EFFECT*`, `POST-RUN-*-ARITY`, `POST-RUN-AMBIGUOUS-EFFECT-OP`,
  `POST-RUN-UNHANDLED-PERFORM`, `POST-RUN-REPLAY-UNSAFE`).
- **Runtime builtins are not in the static value namespace**: `join_tasks`,
  `sleep_ms`, `thread_id` and `yield_now` are provided by the runtime subset and
  are reported as `TYP-UNKNOWN-NAME` by `themis-check`. A fixture that uses them
  is parse-valid and runtime-valid but not `themis-check`-clean.

`themis-lower` still has no V1 TIR representation for these forms: it exits with
an explicit `unsupported post-V1 construct in V1 TIR lowering: ...` error for a
module with an effect declaration (`user-defined effect declaration ...`) or a
detached task (`detached task ...`), and likewise for handler/perform/resume
forms that reach lowering. Consequently the
runtime conformance suites check every fixture with `themis-parse --json --check`
and execute it with `themis-post-run`; they deliberately do not require
`themis-check` success. Some runtime-valid fixtures (builtins; arithmetic on
handler-clause parameters) draw conservative static diagnostics, and
conversely the runtime does not prove the static type/IFC properties — it
performs its own dynamic checks and the effect-structure/replay checks above.

## 3. Effect declarations, operations and handlers

An effect is declared as `effect E do fn OP(p1: T1, ...) -> R effects ... end ... end`.
The runtime records the declared operation name and arity per effect and
validates, before executing any function:

- effect names and function names are unique in a module; operation names are
  unique within one effect;
- every `perform OP(args)` or `perform E.OP(args)` names a declared effect
  (when qualified) and a declared operation; a qualified perform's effect must
  declare that operation; an unqualified perform is ambiguous when several
  effects declare the same operation name and must be qualified
  (`POST-RUN-AMBIGUOUS-EFFECT-OP`);
- the argument count of `perform` equals the declared operation arity
  (`POST-RUN-EFFECT-ARITY`);
- every handler clause names a declared operation (`POST-RUN-UNKNOWN-EFFECT-OP`),
  binds exactly the declared arity (`POST-RUN-HANDLER-ARITY`), and no operation
  clause is duplicated in one handler (`POST-RUN-DUPLICATE-HANDLER-CLAUSE`);
- a handler has at least one clause and at most one `return` clause (the parser
  already enforces the upper bound).

Operation matching is **by operation name**: handler clauses have no effect
qualifier in the surface syntax. A qualified `perform E.OP(args)` therefore
matches a clause `OP(...)` regardless of which effect declared `OP` (the effect
qualifier is checked against the declarations, not against the clause). For an
unqualified perform the runtime requires the operation name to be declared by
exactly one effect. The declared result types and effect sets of operations are
recorded by the parser but are not statically checked against handler clauses;
handler results are typed dynamically at runtime. Region handling, capability
parameters and effect-row subtyping are not implemented.

## 4. Handler semantics

### 4.1 Deep, replay-based handlers

`handler BODY with { return x -> R, OP(p...) -> C, ... }` evaluates `BODY` under
a fresh handler frame. The implementation is a **deep handler** (an operation's
continuation includes the handler itself) with **multi-shot resumption** by
**replay**:

1. `BODY` is evaluated normally. A `perform OP(args)` that reaches this frame
   records a trace entry `(effect?, OP, args)` at the next trace index and is
   dispatched to the frame's matching clause; the clause is evaluated in the
   handler's lexical environment (captured at the `handler` expression) with
   the operation arguments bound to the clause parameters. The handler frame is
   **not** on the dynamic handler stack while the clause runs: operations the
   clause performs are handled by enclosing handlers, as in standard deep
   handler semantics.
2. If the clause calls `resume(v)`, the runtime pushes a replay level
   `{ prefix_len = idx, value = v }` and re-evaluates `BODY` from its start.
   For each operation at trace index `i`:
   - `i < idx`: the recorded result for index `i` is returned without running
     the handler clause (a recorded return; the runtime verifies the operation
     name, effect qualifier and arguments match the trace, otherwise
     `POST-RUN-REPLAY-DIVERGED` is raised);
   - `i == idx`: `v` is returned;
   - `i > idx`: the operation is dispatched live, appending a new trace entry,
     and its clause may itself call `resume` (a nested replay level with its own
     prefix).
3. When a replayed `BODY` returns normally with value `r`, the frame's
   `return` clause is applied (`return x -> R` evaluates `R` with `x = r`) and
   the result is what `resume` returns to the clause that called it. A body
   without a `return` clause returns `r` unchanged.
4. The value of the handler expression is the value of the last clause that
   handled an operation: after `resume(v)` returns, the clause continues and
   its final value is the result of the handled expression. A clause that never
   calls `resume` aborts the handled computation; its own value is the result of
   the handled expression and the `return` clause is **not** applied (an abort
   is counted in `stats.handler_aborts`). Because a nested non-resuming clause
   simply produces the value of the enclosing `resume`, deep-handler abort
   composes as in the formal deep-handler semantics: it is not an exception that
   skips enclosing clauses.

Trace management: entering `resume` at index `idx` truncates the trace to
`idx + 1` and records `result[idx] = v`; subsequent live operations append at
`idx + 1, idx + 2, ...`. A second `resume` from the same clause truncates back
to `idx + 1` and re-runs the continuation from the captured operation, so a
clause may resume any number of times and each resumption is an independent
multi-shot invocation. Resumptions of the same handler nested inside one
another use nested replay levels and are independent.

Worked examples (all covered by `tests/effect-handlers`):

- `handler (10 add perform ask()) with { return x -> x, ask() -> resume(5) }`
  evaluates to `15`.
- `handler (perform flip() add perform flip() mul 2) with { return x -> x, flip() -> resume(0) add resume(1) }`
  enumerates all four branches `0, 2, 1, 3` and returns `6`; trace entries
  recorded before the second resumption are returned without re-running clauses
  (`stats.replay_recorded_returns > 0`).
- `handler (10 add perform fail()) with { return x -> x, fail() -> 99 }`
  evaluates to `99` without resuming.
- `handler (if perform ask() eq 0 then 1 else 10) with { return x -> x add 100, ask() -> resume(0) add resume(5) }`
  returns `211`, showing that replay re-executes the control flow, not a cached
  suffix.
- An operation performed by a clause is handled by the enclosing handler, and
  `resume` inside a clause returns the final handled result including the
  `return` clause.

### 4.2 What "resume" returns and clause values

`resume(v)` evaluates to the result of re-running `BODY` to completion with the
return clause applied. The clause then continues from that value; the value of
the clause (and hence of the handler expression) is whatever the clause finally
evaluates to. This is the deep-handler convention `op(args, k) -> e` where
`k(v)` is the handled computation's final result and `e`'s value is the result
of handling the operation.

### 4.3 Nested handlers, tasks and threads

- A handler body may contain nested `handler` expressions, calls to functions
  containing handlers, `perform` for operations handled by an enclosing handler,
  and `perform` for operations handled by a nested handler. The dynamic handler
  stack resolves each operation to the innermost frame with a matching clause.
- An operation performed inside a handled body that the frame itself does not
  claim is **forwarded** to the innermost enclosing handler with a matching
  clause. Replaying the body re-executes that forwarded dispatch, so forwarding
  is accepted only through replay-pure enclosing clauses (§4.4). With a
  replay-pure enclosing clause the inner replay re-dispatches only pure work and
  preserves the deep-handler value (`e20_forwarded_outer_pure_clause`: the
  forwarded `outer_op` resumes 7, the inner `inner_op` resumes 10 and 20 to give
  17 + 27 = 44). With an impure enclosing clause — one that spawns a detached
  task, directly or through a helper — the inner handler is refused before its
  body runs (`n21_forwarded_outer_impure_clause`: `POST-RUN-REPLAY-UNSAFE`, zero
  tasks spawned, zero dispatches, zero resumes). A replay-pure enclosing clause
  that forwards further out to an impure clause does not launder the side
  effect; the chain is checked transitively (`n22_forwarded_chain_impure_clause`).
- A handler frame is per-thread and per-evaluation. A `perform`/`resume` cannot
  cross a thread: a detached task starts with an empty handler stack and an
  empty resume stack, so a task that performs an operation with no handler in
  the task fails with `POST-RUN-UNHANDLED-PERFORM`, and `resume` in a task fails
  with `POST-RUN-RESUME-OUTSIDE-HANDLER`. Effect operations are thread-local.
- `resume` resolves to the innermost active operation-clause context. A
  `return` clause and a handled body never see a clause's `resume` context
  (the runtime clears the resume stack while evaluating them), so `resume` at
  those positions is `POST-RUN-RESUME-OUTSIDE-HANDLER`. `resume` may be called
  from a helper function invoked by a clause, because the context is dynamic
  within the clause evaluation.

### 4.4 Replay-purity precondition (enforced statically)

Replay is a valid implementation of deep multi-shot handlers only if
re-executing `BODY` is observationally pure with respect to state outside the
replay: a body that spawns tasks or joins them again on every replay would
duplicate or observe those actions, which continuation-capturing semantics would
not do. Before a handler expression runs, the runtime checks its body and its
`return` clause against a conservative static predicate (`replay_safe`):

A handled body is replay-safe when it contains no `detached task`, no
structured `scope`/`task`/`region` statement, no `join_tasks()` call, no
indirect call and no use of a function value; every function it calls directly
must itself be replay-safe (checked transitively over the module call graph,
with recursion handled), and any nested `handler` expression inside the body
must have a replay-safe body and replay-safe clauses. The handler's own
operation clauses are **not** required to be replay-safe: they run once per
live operation and are not re-executed by a replay (though a clause may itself
call `resume`, which replays the body). The handler's `return` clause **is**
required to be replay-safe because it runs on every completion of the body,
including replay completions.

If the check fails the handler raises `POST-RUN-REPLAY-UNSAFE` before
evaluating its body. This is an enforced precondition, not a warning. The
consequence is that a handled body may read the enclosing function's bindings
(including mutable cells), call pure helpers, perform operations, and contain
nested pure handlers, but may not spawn or join tasks, call `join_tasks`, or
pass/call function values. Handler clauses may spawn and join tasks (they are
not replayed) and may read enclosing bindings; handler clauses cannot assign
because clause bodies are expressions and the subset has no expression-level
assignment.

**Forwarded operations.** A `perform` in the handled body that this frame does
not claim is claimed by an enclosing handler and would be dispatched to that
enclosing clause again on every replay. The runtime therefore resolves every
`perform` reachable from the handled body and from the `return` clause to the
handler that would claim it (`resolve_performs`, then
`check_forwarded_perform_replay_safe` in `eval_handler`). The walk follows
direct calls to module functions transitively (recursion is cut by an
in-progress set), enters nested `handler` expressions (their clause names are in
scope only while their body is evaluated, not while their own clauses run), and
resolves each `perform` against the innermost candidate first:

- `Own`: claimed by this frame. Replay answers trace entries itself
  (recorded returns, the resumed index, or a live dispatch beyond the prefix),
  so the frame's own clauses stay exempt as above.
- `Nested`: claimed by a nested `handler` expression inside the handled body.
  `replay_safe` on that nested expression already requires its body and its
  clauses to be replay-pure, so re-dispatching it on an outer replay cannot
  duplicate observable work.
- `Enclosing`: claimed by an enclosing frame. Its matching clause must be
  **effect-safe**: the clause body passes `replay_safe`, and every operation
  that clause forwards to a frame further out is itself claimed by an
  effect-safe clause (checked recursively with a visited set; a cycle of
  replay-pure clauses is safe, and any impure clause in a chain is caught on its
  own visit). This is the transitive rule.
- `Unhandled`: no handler claims the operation; it fails with
  `POST-RUN-UNHANDLED-PERFORM` and cannot duplicate effects.

If an enclosing clause is not effect-safe, the handler raises
`POST-RUN-REPLAY-UNSAFE` before its body runs. No body or `return`-clause code
executes, so the forwarded dispatch cannot repeat the enclosing clause's side
effects (for example, spawning a detached task through a helper on each inner
resume). The `return` clause is checked with this frame's own clauses excluded,
because a frame is off the dynamic handler stack while its `return` clause runs;
its operations can only be claimed by enclosing handlers or be unhandled.

This is a **conservative refusal**: the replay implementation has no
continuation-capture or outer-frame replay-window mechanism that would run an
impure forwarded clause exactly once while resuming an inner handler. The
unsafe case is refused with a diagnostic instead of being silently re-dispatched
or approximated. Programs that forward to replay-pure enclosing clauses remain
supported and keep deep-handler values; programs that forward to an enclosing
clause with side effects must move the side effect out of the replayed dispatch
or handle the operation in the inner frame.

Because the body is deterministic under this predicate, replay cannot diverge;
the `POST-RUN-REPLAY-DIVERGED` check (trace entry name/effect/argument mismatch
or a missing recorded result) and the trace-order guard are defensive
invariants that remain in the interpreter so a future change cannot silently
return a wrong replay result. They are not reachable for an accepted module in
the current subset.

### 4.5 Why replay rather than heap-captured continuations

Alternatives considered:

- **One-shot continuation capture (CPS/CEK machine)**: captures the exact
  remainder in one pass and supports one-shot `resume` without a purity
  precondition only for one-shot use; multi-shot requires either a persistent
  machine or copying/rollback of the store. A full CPS rewrite of the
  evaluator for the declared subset would also have to integrate detached task
  threads, which do not share a continuation stack.
- **Threads-as-continuations** (run the body on a thread, block at `perform`,
  hand the continuation over a channel): natural one-shot semantics but no
  multi-shot, heavy per handler, and a blocking `perform` would interact with
  detached task threads and join ordering.
- **Replay (chosen)**: the evaluator stays a direct tree-walking interpreter;
  multi-shot is supported by re-execution with a recorded trace; the cost is
  the enforced replay-purity precondition of §4.4 and re-execution work
  (bounded by `max_steps`, `max_trace`, `max_resumes`). The precondition is
  checked statically and violations are explicit errors, so the runtime never
  silently gives a body semantics it cannot honour.

### 4.6 Handler evidence counters

The report's `stats` record real interpreter actions, not estimates:

| Counter | Meaning |
| --- | --- |
| `handler_frames` | handler expressions entered |
| `handler_dispatches` | operation clauses dispatched live (initial or later operations) |
| `handler_aborts` | clauses that completed without resuming |
| `resumes` | `resume` calls executed |
| `replay_runs` | body re-executions started by a `resume` |
| `replay_recorded_returns` | operations answered from the trace during replay (no clause run) |

## 5. Detached task semantics

`detached task NAME do ... end` executes as a real concurrency step:

1. **Spawn.** At the statement, the runtime allocates a task sequence number,
   checks the task budget (`max_tasks` total spawns per run), creates a task
   record and calls `std::thread::Builder::new().name("themis-task-N").spawn(...)`.
   The task runs on a new OS thread with a fresh interpreter state (empty handler
   and resume stacks, its own call depth and step budget). Its logical thread id
   is allocated at spawn time in spawn order: main is 1 and the first spawned
   task is 2, the next 3, and so on (so the id is deterministic even when thread
   start order varies). A failed `spawn` is `POST-RUN-TASK-SPAWN`.
2. **Environment.** The task receives the spawner's lexical environment at the
   spawn point: an immutable chain of scopes whose bindings are
   `Arc<Mutex<Value>>` cells. Bindings present at spawn are shared by cell, so
   the task and the spawner observe and mutate the same variables. Bindings
   introduced by the spawner after the spawn are not visible to the task,
   matching lexical capture: a task that names a binding declared only after its
   spawn fails with `POST-RUN-UNBOUND-IDENT` (not dynamic lookup). Bindings
   introduced inside the task are local to it.
3. **No join at scope exit.** The detached task outlives the statement and the
   spawning function; `detached` is not a structured scope. There is no
   `join NAME` surface form. A task is joined only by a real
   `JoinHandle::join`:
   - `join_tasks()` (builtin) joins every task the calling thread spawned and
     returns the number joined; a failed task makes it fail with
     `POST-RUN-JOIN-FAILED` after every handle has been joined;
   - a task thread joins its own children before its body is recorded as
     finished, so a completed task implies its descendants are joined;
   - when the entry function returns, the runtime joins every outstanding task
     spawned by the entry thread before producing the report (program exit is
     the detached lifetime boundary). A failed task then makes the run fail
     with `POST-RUN-JOIN-FAILED` even if the entry returned a value normally;
     the reported result is `null` in that case.
4. **Result.** A detached task body returns Unit: `ret expr` there must yield
   Unit (`POST-RUN-TASK-RET` otherwise, matching the static tier's Unit return
   type for task bodies), and falling off the end yields unit. `detached task`
   is a statement with no value, and there is no join/await surface, so a task
   result is not readable by the program. The main program communicates with a
   task through shared mutable captured variables and `join_tasks()`, and
   observes task records in the report (`result` is `null` for a completed task;
   `state`, `joined`, thread identity and timings are the recorded evidence).
5. **Failure.** A runtime error inside a task (unhandled `perform`, panic,
   assignment to an immutable binding, non-unit return, unbound identifier,
   duplicate `let`, step/call-depth limit, resume outside a handler, ...) marks
   the task failed with its error code and message. The
   failure is propagated by the next real join of that task: by `join_tasks()`,
   by the parent task's join at its exit, or by the entry thread's join at
   program exit. A failed task is never silently dropped. A Rust panic inside
   the interpreter thread is caught (`catch_unwind` with `AssertUnwindSafe`) and
   recorded as `POST-RUN-TASK-PANIC`.
6. **No fake join.** Every count in `stats.tasks_joined`, every `joined: true`
   record, and every `join_tasks()` return value comes from executing
   `JoinHandle::join` on the real handle; `stats.task_joins_called` counts
   `join_tasks()` invocations. The runner additionally asserts distinct real
   thread identities (from `std::thread::ThreadId`) between the entry thread and
   each task and overlapping start/finish intervals for concurrent tasks, so a
   sequential fake join cannot pass.

Recorded per-task evidence (`tasks[]`): `seq`, `name`, `parent` (`main` or the
spawner task label `name#seq`), `logical_thread`, `thread` (`ThreadId(N)`),
`state` (`completed`/`failed`), `result` (null/unit for a completed task),
`error`, `joined`, `started_us`, `finished_us` (microseconds since run start). The report also carries
`main_thread` (`ThreadId` of the entry thread), `stats` and `elapsed_us`.

The memory model of the subset is **mutual exclusion per variable**: every
shared cell read and write takes its mutex; there is no data race in the
runtime, and there is no weak-memory or atomic-ordering surface. A compound
read-modify-write such as `shared = shared add 1` is **not atomic**: it reads
the cell and writes it back as two separately locked operations, so concurrent
read-modify-write tasks can lose updates. Programs that need a deterministic
result must not race compound updates on one cell (the suite's concurrent cases
write distinct cells, or a single writer per cell, and use joins/sleeps to order
observation). This is a runtime-level model for the post-V1 subset, not the V1
`atomic`/aliasing model, and no Send/Sync, ownership, linearity or capability
check is performed on task boundaries.

## 6. Host builtins

| Builtin | Semantics |
| --- | --- |
| `join_tasks() -> Int` | Real join of all tasks spawned by the calling thread; returns how many completed successfully. Fails with `POST-RUN-JOIN-FAILED` if any joined task failed (all handles are joined first). A second call returns `0`. |
| `sleep_ms(n: Int) -> Unit` | Real `std::thread::sleep`; `n` must be `0 <= n <= max_sleep_ms` (`POST-RUN-BAD-ARGUMENT` / `POST-RUN-SLEEP-LIMIT`). |
| `thread_id() -> Int` | Runtime logical thread id: main is 1; each spawned task is assigned 2, 3, ... at spawn time in spawn order. This is distinct from the real `ThreadId` recorded in task records. |
| `yield_now() -> Unit` | `std::thread::yield_now`. |

`join_tasks` is intentionally **replay-unsafe** (it observes/joins real tasks),
so a handled body that directly or transitively calls it is rejected with
`POST-RUN-REPLAY-UNSAFE`. `sleep_ms`, `thread_id` and `yield_now` are
replay-safe; a replayed body may sleep again (the step budget still applies).

## 7. Declared limits

All limits are reported in every run report under `limits` and can be lowered
per invocation with the CLI flags listed. Defaults:

| Limit | Default | Flag | Exceeded error |
| --- | --- | --- | --- |
| steps per thread (expression/statement evaluations, replay included) | 5,000,000 | `--max-steps` | `POST-RUN-STEP-LIMIT` |
| detached tasks spawned per run | 64 | `--max-tasks` | `POST-RUN-TASK-LIMIT` |
| call depth per thread | 256 | `--max-call-depth` | `POST-RUN-CALL-DEPTH` |
| nested handler frames per thread | 64 | `--max-handler-depth` | `POST-RUN-HANDLER-DEPTH` |
| trace entries per handler frame | 100,000 | `--max-trace` | `POST-RUN-TRACE-LIMIT` |
| total `resume` executions per run | 65,536 | `--max-resumes` | `POST-RUN-RESUME-LIMIT` |
| `sleep_ms` argument | 10,000 ms | `--max-sleep-ms` | `POST-RUN-SLEEP-LIMIT` |

`--entry NAME` selects the entry function (default `main`). Limits are checked
at the point of use; there is no global wall-clock timeout and a `join_tasks`
or program-exit join blocks until the joined thread finishes (tasks that
deadlock by user construction block forever, as with any real thread join).

## 8. Output, exit codes and errors

`themis-post-run [OPTIONS] FILE|-` prints a human summary, or one JSON report
with `--json`:

```json
{"ok": true, "phase": "run", "schema_version": "0.1.0", "runtime": "themis-post-run",
 "module": {"name": "m", "id": "themis.post.example"}, "entry": "main",
 "result": 240, "error": null, "diagnostics": [], "parse_diagnostics": [],
 "main_thread": "ThreadId(1)", "tasks": [], "stats": {...}, "limits": {...}, "elapsed_us": 1234}
```

Exit codes: `0` ok, `1` parse or runtime failure (a JSON report is still
printed with `--json`), `2` usage/I/O error. A parse failure is
`phase: "parse"` with `parse_diagnostics` holding the parser's own
`SYN-*` diagnostics and no runtime error. Every runtime/validation error has a
`POST-RUN-*` code; `diagnostics` contains the single run error (when any) with
its `span` when available. `error.code` is the machine-checked field in the
suites; `error.message` is prose and may change.

Error code families:

- structure/validation: `POST-RUN-DUPLICATE-FN`, `POST-RUN-DUPLICATE-EFFECT`,
  `POST-RUN-DUPLICATE-EFFECT-OP`, `POST-RUN-UNKNOWN-EFFECT`,
  `POST-RUN-UNKNOWN-EFFECT-OP`, `POST-RUN-AMBIGUOUS-EFFECT-OP`,
  `POST-RUN-EFFECT-ARITY`, `POST-RUN-HANDLER-ARITY`,
  `POST-RUN-DUPLICATE-HANDLER-CLAUSE`, `POST-RUN-HANDLER-SHAPE`,
  `POST-RUN-NO-ENTRY`, `POST-RUN-ENTRY-ARITY`, `POST-RUN-UNSUPPORTED`;
- handlers: `POST-RUN-UNHANDLED-PERFORM`, `POST-RUN-RESUME-OUTSIDE-HANDLER`,
  `POST-RUN-REPLAY-UNSAFE`, `POST-RUN-REPLAY-DIVERGED`,
  `POST-RUN-RESUME-LIMIT`, `POST-RUN-TRACE-LIMIT`, `POST-RUN-HANDLER-DEPTH`;
- tasks: `POST-RUN-TASK-LIMIT`, `POST-RUN-TASK-SPAWN`, `POST-RUN-TASK-PANIC`,
  `POST-RUN-TASK-RET`, `POST-RUN-JOIN-FAILED`;
- evaluation: `POST-RUN-UNBOUND-IDENT`, `POST-RUN-DUPLICATE-DECL`,
  `POST-RUN-CALL-ARITY`, `POST-RUN-TYPE`, `POST-RUN-ASSIGN-IMMUTABLE`,
  `POST-RUN-DIV-ZERO`, `POST-RUN-OVERFLOW`,
  `POST-RUN-MISSING-RETURN`, `POST-RUN-NON-EXHAUSTIVE-MATCH`,
  `POST-RUN-LITERAL`, `POST-RUN-PANIC`, `POST-RUN-STEP-LIMIT`,
  `POST-RUN-CALL-DEPTH`, `POST-RUN-SLEEP-LIMIT`, `POST-RUN-BAD-ARGUMENT`,
  `POST-RUN-INTERNAL` (defensive invariant, expected never to be observed).

## 9. Declared limitations (not covered)

- **Static checks for the post-V1 forms are conservative and partial, and the
  runtime does not require or run them.** `themis-check` now gives the forms
  partial static support (effect declarations accepted; handler typed from the
  `return` clause with opaque operation-clause parameters; `perform`/`resume`
  results open; detached task bodies checked with return type Unit; IFC walks
  the forms), but it does not check effect/operation existence, clause names,
  arity agreement, handler presence or replay purity, and its clause-parameter
  and builtin handling is conservative (§2.1). This runtime does its own dynamic
  type checks and the effect-structure/replay checks, and not the static type or
  IFC proof; it has **no integration** with `themis-check`/`themis-typeck` and
  no command invokes the typechecker. A statically accepted program can still
  fail at runtime (unknown/ambiguous operation, arity mismatch, unhandled
  perform, replay-unsafe body); a runtime-valid program can draw conservative
  static diagnostics (builtins `TYP-UNKNOWN-NAME`; arithmetic on handler-clause
  parameters `TYP-OPERATOR-MISMATCH`). Operation result types, handler clause
  typing and effect-row inclusion are not statically proven for execution.
- **No TIR lowering, no VM/LLVM/native execution, no verifier obligation
  coverage** for effect handlers or detached tasks. `themis-lower` rejects
  modules with effect declarations or detached tasks with explicit
  "unsupported post-V1 construct in V1 TIR lowering" errors; the runtime
  interprets the parser AST.
- **Replay-based handlers require replay-pure bodies and replay-pure forwarded
  clauses** (§4.4, enforced). A body that spawns/joins tasks or uses function
  values/indirect calls is refused for any handler, even a handler whose clauses
  never resume. An operation that the handled body forwards to an enclosing
  handler is accepted only when that handler's matching clause is replay-pure
  (transitively over operations that clause forwards). If the enclosing clause
  spawns/joins tasks — directly or through a helper — the handler is refused
  with `POST-RUN-REPLAY-UNSAFE` before its body runs instead of repeating the
  forwarded dispatch on every replay. There is no continuation-capture or
  outer-frame replay-window implementation that would let an impure forwarded
  clause run exactly once.
- **No mutable handler-local state construct beyond the enclosing function's
  bindings.** Handler clause bodies are expressions: they cannot assign
  variables, and there are no local `let` blocks inside clauses. Cross-operation
  state in the subset is expressed via the enclosing function's bindings or
  nested handlers; clauses cannot update them directly (a helper function cannot
  capture caller bindings). Consequently stateful handlers (e.g. a mutable
  state cell mutated by `put`) are not expressible in the current subset; the
  multi-shot/nondeterminism/abort/reader-style handlers of the suite are.
- **Thread-local effects.** A detached task has its own handler stack; a task
  cannot perform into, or resume from, a handler on another thread. Tasks cannot
  be cancelled, time-limited or interrupted at checkpoints; no scope/cancel
  token integration.
- **No structured concurrency.** `scope`/`task`/`join` statements, cancellation
  and timeout are outside the subset. Detached tasks are fire-and-forget with
  real join only at `join_tasks()`, parent-task exit or program exit.
- **Memory model is per-cell mutex mutual exclusion, and compound updates are
  not atomic.** No atomics, no fetch-add/compare-exchange, no
  Send/Sync/ownership/linearity/capability checks across task boundaries; a
  read-modify-write like `x = x add 1` by two tasks can lose an update (see §5).
  No protection against user-constructed deadlocks (a blocking join can wait
  forever) or nondeterministic scheduling (programs that race on read/write
  ordering observe scheduling-dependent values; the suite uses explicit sleeps
  and joins and never races a compound update).
- **No IFC, refinement, dependent-type, specialization, record/enum/array,
  allocator/region, dispatch, capability or grant semantics are implemented.**
  Type annotations are ignored by the runtime: `let`, parameter and return types
  (including `secret T` and `refine T where ...`) do not affect execution, a
  refinement predicate is never evaluated, IFC is not enforced, and a
  `dependent fn` marker has no effect. `declassify` is outside the subset and
  fails with `POST-RUN-UNSUPPORTED` when reached, as do value-level constructs
  outside the subset (records, enums, arrays, allocators/regions, `dispatch`,
  borrows, atomics). Capability, grant, const, record, enum, trait and `impl`
  module items (including `impl special`) are rejected when the module is built
  with `POST-RUN-UNSUPPORTED`.
- **Process/OS limits**: a run spawns at most `max_tasks` OS threads; task
  threads are not daemonized and program exit join waits for them. Task records
  are in-memory only.
- **Not a conformance claim for V1.** V1 suites and gates do not depend on this
  runtime; it is the executable post-V1 extension path. The V1 supported subset
  is unchanged.

## 10. Tests and evidence

Two std-library-only Python runners build the release binaries
(`cargo build --release -p themis-parser -p themis-post`), verify each fixture
with `themis-parse --json --check`, execute `themis-post-run --json`, and check
the JSON report against the fixture's `expected.json` (result, error code,
stats lower bounds, task records, distinct real thread identities, overlapping
task intervals and minimum task durations):

```
python3 tests/effect-handlers/run_effect_handlers_suite.py
python3 tests/detached-tasks/run_detached_tasks_suite.py
```

Recorded results are in `tests/effect-handlers/RESULTS.md` /
`tests/effect-handlers/RESULTS.json` and `tests/detached-tasks/RESULTS.md` /
`tests/detached-tasks/RESULTS.json`; `tests/effect-handlers/FEATURE-MAP.md` and
`tests/detached-tasks/FEATURE-MAP.md` map the specification requirements to the
cases and crate tests, and each runner fails when a case is missing from its
map. Recorded on this tree: effect suite `ALL 42 CASES PASS` (20 positive,
22 negative); detached suite `ALL 28 CASES PASS` (14 positive, 14 negative);
`cargo test -p themis-post` passes 13 tests, including one asserting that
`secret`/`refine` type annotations and a `dependent fn` marker are inert at
runtime while `declassify` is `POST-RUN-UNSUPPORTED`, and one asserting the
forwarded-operation replay-safety rule. The effect suite covers resume
transforms, multi-shot nondeterminism, abortive clauses, return clauses, nested
handlers, operation arguments, recorded-return replay, repeated-operation
traces, conditional replay, qualified effects, clause lexical capture/helpers,
`resume` through a helper called by a clause, outer-handler dispatch from
clauses, forwarded operations to enclosing handlers (replay-pure clause keeps
the deep-handler value `e20`; impure enclosing clause `n21` and a transitive
impure chain `n22` are refused before the body runs with zero tasks), handler-
inside-task, and negative effect-structure/replay-safety/limit/resume cases. The
detached suite covers real concurrent execution (overlapping OS threads),
shared captured state, `join_tasks`, exit-time join, nested tasks, spawn-
environment capture (including a late binding being unbound in the task),
cross-thread visibility, task failure/panic propagation through join, task
bodies that must return Unit, same-block redeclaration, per-thread limits and
handler use inside a task.

Static-tier survey (informational, not a suite gate): on this tree
`themis-check --json` is clean on 33 of the 70 fixtures. The other 37 are
accounted for by the conservative/partial static tier of §2.1: 30 fixtures use
the runtime builtins (`TYP-UNKNOWN-NAME`; this includes negative fixtures that
intentionally carry runtime-only errors, and the forwarded-operation negatives
`n21`/`n22`, whose helper spawns a task); 5 pure-effect fixtures draw
`TYP-OPERATOR-MISMATCH` from arithmetic on opaque handler-clause parameters;
and negative fixtures whose static diagnostic agrees with the runtime rule
(n08 immutable assignment, n13 duplicate `let`, n19 parse-negative; n08 and
n12/n14 also use builtins). The runners therefore gate on `themis-parse`
acceptance plus `themis-post-run` behaviour, not on `themis-check` diagnostics.

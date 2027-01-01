# Runtime task scheduler feature map

Maps the requirements of
[`docs/design/runtime-task-scheduler.md`](../../docs/design/runtime-task-scheduler.md)
section 2 to the tests and regression gates that evidence them.

| ID | Requirement | Tests / gates |
|---|---|---|
| R1 | Bounded worker pool of at most `N` OS threads; no thread per task | `scheduler::tests::worker_bound_stress_many_tasks_two_workers`, `scheduler::tests::worker_policy_uses_85_percent_and_clamps`, `scheduler_global::global_pool_spawn_burst_is_bounded_and_completes` |
| R2 | `task_spawn` never runs the body inline; refusal returns `0` | `host_runtime::task_children_execute_on_real_threads`, `scheduler::tests::queue_bound_refuses_spawn_without_unbounded_growth`, `scheduler::tests::memory_budget_refuses_admission` |
| R3 | Join waits for completion; repeated and concurrent joins return the same status | `host_runtime::task_join_waits_for_child_and_passes_env_ptr`, `host_runtime::task_join_is_safe_for_concurrent_joiners`, `scheduler::tests::join_is_idempotent_and_concurrent_joiners_agree` |
| R4 | Scope/join/cancel/deadline/child-failure semantics unchanged | `host_runtime::task_*` (11 tests), `scheduler_global::global_pool_cancel_and_deadline_still_observe_scope_state`, stdlib `std.sync.task` (11 rows) and `std.http.server/positive/drain_dynamic_body` |
| R5 | Child panic is status `-2`; worker pool survives | `host_runtime::task_child_panic_is_reported_as_failure_status`, `scheduler::tests::panic_is_reported_and_worker_pool_survives` |
| R6 | Join helping avoids pool deadlock for nested spawn/join and all-workers-joining | `scheduler::tests::single_worker_nested_spawn_join_does_not_deadlock`, `scheduler::tests::all_workers_join_their_children`, `scheduler_global::global_pool_nested_scope_jobs_complete` |
| R7 | Queue and admission are bounded; refusal returns `0` | `scheduler::tests::queue_bound_refuses_spawn_without_unbounded_growth`, `scheduler::tests::memory_budget_refuses_admission`, `scheduler::tests::resolve_config_precedence_and_fallbacks` |
| R8 | Global runtime `STATE` is not held while a body runs or a join blocks | Code review of `task_spawn`/`task_join`; `scheduler_global` serialized stress; `scheduler::tests::join_is_idempotent_and_concurrent_joiners_agree` |
| R9 | ABI unchanged (five symbols, signatures, statuses, no new symbols) | ABI table and `std/host-bindings.json` diff empty; `host_runtime` task tests; stdlib and native gates |
| R10 | Worker/memory policy defaults to 85 percent, bounds and fallbacks; explicit overrides; canonical `THEMIS_RESOURCE_*` env resolved through `resources::config()` with legacy aliases | `scheduler::tests::worker_policy_uses_85_percent_and_clamps`, `scheduler::tests::size_parser_accepts_documented_units`, `scheduler::tests::resolve_config_precedence_and_fallbacks`, `scheduler::tests::parse_env_and_argv_recognize_flags_and_warn`, `scheduler::tests::resource_max_tasks_and_max_threads_map_to_scheduler_knobs`, `scheduler_env::env_flags_configure_pool_without_argv_flags`, `scheduler_flags::argv_flags_override_env_and_are_consumed_from_process_snapshot` |
| R11 | Affinity/priority best effort; failures are recorded and harmless | `scheduler::tests::affinity_and_priority_are_best_effort`; design section 5 probe (macOS 27.3.1 arm64: affinity rc 46, QoS utility observed 0x11) |
| R12 | No automatic parallelization of effectful code; conservative pure scope; explicit tasks unchanged | Design section 6 and section 6.4.1; opt-in Stage A report-only analyzer evidence in `tests/auto-parallel` (11 fixtures + 7 CLI checks: pure candidates vs effects, checked-arithmetic traps, loops, recursion, structured tasks and cost/dependency rejections; every report records `auto_spawn: false`, `codegen_enabled: false`); `scheduler::tests::worker_bound_stress_many_tasks_two_workers` and `scheduler::tests::stress_spawn_join_tasks_with_panics` show only explicit spawns create jobs; Stage B codegen/auto-spawn not enabled |
| R13 | CPU budget fail-fast (exit 71 + `RES-E-CPU-BUDGET`) at checkpoints, cached host calls and monitor; cooperative CPU rate ceiling per design; explicit zero budget rejected, `auto`/empty/absent no-cap | `resources::tests::rate_allowance_and_sleep_steps_are_bounded`, `process_cpu_reader_reports_monotonic_time`, `cpu_snapshot_reports_config_and_rate_fields`, `cpu_budget_auto_empty_and_absent_mean_no_cap_zero_is_rejected`; `resource_limits::cpu_budget_checkpoint_exits_71_cleanly`, `cpu_budget_monitor_exits_71_cleanly`, `cpu_budget_zero_is_rejected_as_config_error`, `cpu_budget_auto_is_accepted_as_no_cap`, `cpu_rate_throttles_checkpoint_loop`, `cpu_rate_default_does_not_throttle_single_thread`; existing task tests under default rate |
| R14 | MAX_TASKS live-task admission and MAX_THREADS worker/thread cap enforced and observable; resource-derived jobs/max_threads/max_tasks mirrored when only TOTAL_CORES/USABLE_CORES are set | `scheduler::tests::max_tasks_caps_live_tasks_and_refuses_admission`, `resource_max_tasks_and_max_threads_map_to_scheduler_knobs`; `resource_limits::task_and_thread_limits_are_enforced`, `max_threads_caps_auto_workers`, `core_env_mirrors_resources_config`; `scheduler_env` stats assertions |
| R15 | Runtime review regressions: arena-owned host-buffer handles invalidated on arena_destroy/finish_runtime; `_themis_rt_fs_read` closed 1..=1048576 capacity bound with no partial read | `resources::memory_budget_ledger_and_checked_allocator_statuses` (read-after-destroy and finish_runtime cases); `zero_copy::fs_read_into_capacity_bound_rejects_zero_and_too_large` |
| R16 | R3 low-cap/soak stress and VM/post/dist contract slice: 16 MiB minimum, clean exit 70, output-sink charge, zero-drift soak; VM/post CPU budget exit 71; post MAX_TASKS/MAX_THREADS caps; dist CPU budget -> `DIST-ERR-RESOURCE` with node alive | `resource_stress` (8 tests); `themis-vm` `resource_contract` (9); `themis-post` `resource_contract` (10); `themis-dist` `resource_contract` (2) + `resource_memory` (1); shared `themis_runner::runtime_contract` unit tests |
| R17 | R3 memory accounting and pressure: VM module/frame/env/value, post env/frame/value, dist request/result payload; clean exit 70 with preserved stdout for VM/post; mapped `DIST-ERR-RESOURCE` for dist; host-runtime memory-pressure/swap decision + `try_reserve` for argument/env copies and handle table | `themis-vm::resource_contract::{low_cap_memory_fail_fast_exits_70_and_preserves_stdout, small_module_fits_16mib_contract_and_releases_charges}`; `themis-post::resource_contract::{low_cap_memory_fail_fast_exits_70_and_preserves_stdout, small_program_fits_16mib_contract_and_releases_charges}`; `themis-dist::resource_memory::low_cap_invocation_refused_with_dist_err_resource_and_node_stays_alive`; `resources::tests::memory_pressure_decision_is_bounded`; existing low-cap native stress |

## Integration notes

- The canonical `THEMIS_RESOURCE_*` values (`JOBS`, `MAX_TASKS`,
  `MAX_THREADS`, `MEMORY_LIMIT_BYTES`) are read through
  `themis_host_runtime`'s `resources::config()`, so the scheduler sees the same
  effective `jobs`, `max_tasks`, `max_threads` and `limit_bytes` as the runtime
  memory quota. Invalid canonical values are rejected fail-fast by the resource
  manager (exit 2) before scheduler initialization; scheduler-specific flags and
  legacy aliases warn and fall through.
- Stage A automatic-parallelization analysis is compiler-side and report-only:
  `compiler/crates/tir-opt/src/parallel.rs`, the `themis-parallel-analyze` binary
  and `tests/auto-parallel/`. It is opt-in and does not alter the scheduler,
  host-runtime ABI, TIR schema or explicit task behavior; Stage B auto-spawn/
  codegen is not enabled.
- The hook (`mod scheduler;` + re-exports, `task_spawn`/`task_join` delegation,
  `process_init` flag consumption, macOS snapshot filtering, `finish_runtime`
  summary) is in `compiler/crates/host-runtime/src/{lib,macos}.rs` in commit
  `410394b`; the module and tests were added in `035f87c` and the
  `resources::config()` integration follows in `d30d838`.
- R2 CPU budget/rate: `resources.rs` exposes `cpu_checkpoint` (task
  checkpoint/spawn/join/cancel/deadline), `cpu_check_cached` (allocating and
  blocking host calls, 10 ms refresh), `ensure_cpu_monitor` (50 ms monitor when
  `THEMIS_RESOURCE_CPU_BUDGET_US > 0`), `cpu_snapshot`, `process_cpu_us` and
  the rate helpers; `task_checkpoint`/task calls in `lib.rs` and blocking
  calls in `macos.rs`/`rt_alloc` call the checks. Fail-fast diagnostic is
  `themis-runtime: RES-E-CPU-BUDGET: ...` with exit 71.
- R2 task/thread admission: `THEMIS_RESOURCE_MAX_TASKS` bounds live tasks and
  maps to queue `max(1, max_tasks - workers)`; `THEMIS_RESOURCE_MAX_THREADS`
  caps workers to `max(1, max_threads - FIXED_THREADS)` even when workers are
  explicit; refusals return 0 from `task_spawn`. `SchedulerStats` exposes
  `max_tasks`, `max_threads`, `live_tasks`, `peak_live_tasks`,
  `refused_tasks`, `cpu_budget_us`, `cpu_rate_percent` and
  `cpu_total_cores`; `resources::cpu_snapshot()` exposes observed CPU,
  allowance, throttles and monitor state.
- Task-30 review fixes: `resource_env_config` mirrors `resources::config()`
  effective `jobs`, `max_threads` and `max_tasks` when `TOTAL_CORES` /
  `USABLE_CORES` are authoritative (and the scheduler takes its CPU counts from
  the resource manager); `_themis_rt_fs_read` enforces the closed
  `1..=1_048_576` capacity bound; arena-owned host-buffer handles are removed
  before arena blocks are freed in `arena_destroy` and `finish_runtime`.
- Task-32 R3 slice: native `resource_stress` low-cap/soak target; shared
  `themis_runner::runtime_contract` safe contract/CPU reader; VM and post
  startup validation + CPU budget/rate checkpoints (fail-fast 71); post
  MAX_TASKS/MAX_THREADS detached-task caps; dist startup validation (usage exit
  2) + CPU budget overrun mapped to `DIST-ERR-RESOURCE` with node alive.
  Unaccounted Rust allocation inventory and remaining VM/post/dist heap and
  per-invocation gaps are recorded in
  `docs/design/runtime-resource-manager.md` sections 10.2.1, 11 and 12. The zero-copy slot
  `ccd4054` added the four direct-into symbols, so the archive test passes with
  all 69 symbols and the stdlib gate is 367/367; the scheduler adds no C symbol
  and its targeted suite still passes on `ccd4054`.

## Regression gates

| Gate | Command |
|---|---|
| Host-runtime task tests | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test host_runtime task -- --test-threads=1` |
| Scheduler unit tests | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --lib scheduler::tests -- --test-threads=1` |
| Scheduler global pool tests | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test scheduler_global -- --test-threads=1` |
| Scheduler flag tests | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test scheduler_flags` |
| Scheduler env tests | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test scheduler_env` |
| CPU budget/rate and task/thread limits | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test resource_limits -- --test-threads=1` |
| Arena host-buffer lifetime | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test resources` |
| fs_read direct-into bound | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test zero_copy` |
| Low-cap/soak stress (R3) | `cargo test --manifest-path compiler/Cargo.toml -p themis-host-runtime --test resource_stress -- --test-threads=1` |
| VM/post/dist resource contracts (R3) | `cargo test --manifest-path compiler/Cargo.toml -p themis-vm -p themis-post -p themis-dist` |
| Standard library | `python3 tests/stdlib/run_stdlib_suite.py` |
| Effects | `python3 tests/effects/run_effects_suite.py` |
| Detached tasks | `python3 tests/detached-tasks/run_detached_tasks_suite.py` |
| Runtime evolution | `python3 tests/runtime-evolution/run_runtime_evolution_suite.py` |
| Native | `python3 tests/native/run_native_suite.py` |

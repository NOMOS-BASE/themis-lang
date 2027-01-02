# Runtime-resources suite feature map

Maps the owner requirement for runtime resource management, as designed in
[`docs/design/runtime-resource-manager.md`](../../docs/design/runtime-resource-manager.md),
to the wrapper checks in `run_runtime_resources_suite.py`, the crate tests of
`compiler/crates/runner`, and the planned native host-runtime cases (R1). The
runner checks that every check name below appears in this file.

| Requirement | Design section | Suite checks / crate tests | Status |
|---|---|---|---|
| Default use of free resources up to 85 percent of total capacity: jobs = min(usable cores, floor(0.85 * total online cores)), memory = min(available RAM, floor(0.85 * total RAM)), swap excluded | 2 | `res_default_policy_auto`; crate tests `policy::tests::default_jobs_table_matches_the_owner_formula`, `default_memory_is_min_of_available_and_85_percent_total`, `fallback_detection_uses_conservative_values`, `detect::tests::*` | wrapper implemented; runtime enforcement R1 |
| Detection on macOS Apple Silicon (sysctl, host_statistics64, getloadavg, vm.swapusage) and portable Linux/cgroup path | 2.1 | `res_default_policy_auto`; crate tests `detect::tests::*` and `live_detection_is_bounded_and_sane` | implemented in the wrapper crate |
| Flags `--jobs`/`-j`, `--tasks`, `--threads`, `--memory-limit`, `--cpu-budget`, `--cpu-rate`, `--resource-config`, `--resource-report`, `--verbose`, help/version | 3.1 | `res_explicit_flags_env_contract`, `res_flag_validation`, `res_pass_through_and_exit`, `res_help_and_version`; crate tests `flags::tests::*` | wrapper implemented |
| Environment contract `THEMIS_RESOURCE_*`, effective value translation, stale value removal, preservation of unrelated environment | 3.2 | `res_explicit_flags_env_contract`, `res_env_sanitization`; crate tests `env::tests::*` | wrapper implemented |
| Precedence flags > environment > config > policy; explicit auto; bad config/environment exit 2 before spawn | 3.3, 3.4 | `res_precedence`; crate tests `config::tests::*`, `run::tests::merge_prefers_flags_then_environment_then_config` | wrapper implemented |
| Canonical `THEMIS_RESOURCE_*` contract consumed by the scheduler; optional transitional `THEMIS_RUNTIME_WORKERS`, `THEMIS_RUNTIME_TASK_QUEUE`, `THEMIS_RUNTIME_TASK_MEMORY` aliases | 3.2, 9.5 | `res_scheduler_aliases`, `res_explicit_flags_env_contract`; crate tests `env::tests::effective_pairs_cover_the_contract` | canonical decided; aliases transitional; scheduler consumption after GO |
| Memory limit clamps: explicit above hard ceiling clamped with `RES-W-MEMORY-CLAMPED`; minimum 16 MiB; low budget refused | 2.3, 2.4, 3.5 | `res_memory_clamp_warning`, `res_flag_validation`; crate tests `policy::tests::explicit_below_the_minimum_is_a_usage_error`, `derived_below_the_minimum_is_a_resource_refusal`, `explicit_flags_override_but_never_exceed_the_hard_ceiling` | wrapper implemented |
| Non-zero application exit status and runtime fail-fast statuses 70/71/72 pass through unchanged | 3.5, 5.3 | `res_pass_through_and_exit`, `res_runtime_fail_fast_statuses` | wrapper implemented |
| Run record `themis.runtime_resources.v1` on success and failure; unwritable report is `RES-E-IO` | 8.1 | `res_report_schema`; crate tests `record::tests::renders_stable_fields_and_escapes_strings` | wrapper implemented |
| Signal handling: application signal reported as 128 + signal with `RES-E-APP-SIGNAL`; SIGINT forwarded and wrapper exits 130 | 3.5, 6.3, 7 | `res_app_signal_mapping`, `res_sigint_forwarding`; crate test `child_killed_by_signal_is_reported`, `sigint_is_forwarded_to_the_application_process_group` | wrapper implemented |
| Wrapper memory watchdog on the direct child; clean status 70 and `RES-E-MEMORY-QUOTA` | 6.1, 7 | `res_watchdog_memory`; crate test `watchdog_terminates_a_memory_hog_with_clean_status` | wrapper implemented |
| CPU budget backstop: `RLIMIT_CPU`/SIGXCPU maps to exit 71 and `RES-E-CPU-BUDGET` | 5.4, 6.1, 7 | `res_cpu_backstop`; crate test `watchdog_terminates_a_cpu_hog_with_clean_status`; runtime checkpoint/monitor evidence in `tests/runtime-tasks` (`resource_limits`) and `cargo test -p themis-host-runtime` | wrapper implemented; R2 runtime CPU budget/rate enforcement landed in `363eb07` |
| Spawn errors: missing program exit 127 with `RES-E-SPAWN` | 3.5 | `res_spawn_error`; crate test `missing_program_is_a_spawn_error` | wrapper implemented |
| Memory quota accounting for default heap, arenas and host buffers (charge before allocate, credit on free/arena destroy/buffer release/finish) | 4.1, 4.2, 4.4 | `res_native_default_allocation`, `res_native_arena_credit`, `res_native_host_buffer_credit`, `res_native_host_buffer_quota_error`; host-runtime crate test `memory_budget_ledger_and_checked_allocator_statuses` (`tests/resources.rs`, includes arena/host-buffer/output-sink credits and `-11` refusal) | implemented in R1 |
| Explicit allocator APIs return `STD-E-MEM-01`/`-02`/`-03`/`-04` instead of terminating | 4.3, 5.1, 5.2 | `res_native_explicit_allocate_error`, `res_native_region_codes`, `res_native_arena_credit`; host-runtime crate test `memory_budget_ledger_and_checked_allocator_statuses` (`ALLOC_STATUS_INVALID`/`EXHAUSTED`/`DEAD_ALLOCATOR`) | implemented in R1 |
| Allocator bindings in the stdlib: all five `rt_alloc_raw` bindings rebound to `_themis_rt_alloc_checked` (std.mem.allocator, std.mem.region, std.core.collections, std.fs.file, std.crypto.random); negative statuses never used/freed, existing Result codes kept (STD-E-COR-02, STD-E-FS-04, STD-E-CRY-03) | 4.3, 5.2, 9.1 | `res_native_collections_alloc_error`, `res_native_fs_read_alloc_error`, `res_native_random_alloc_error`; `res_native_explicit_allocate_error` and `res_native_region_codes` cover `std.mem.allocator`/`std.mem.region` | implemented in R1 (lead option A) |
| ABI 0.6.0 closed set is 69 published symbols (61 + 4 direct-into + alloc_checked + 3 output-sink); binding layer `HOST_SYMBOLS` 69, artifact 0.6.0, harness manifest 0.6.0 and count 69 | 5.2, 9.1 | native fixtures compile with `--host-bindings std/host-bindings.json` at artifact 0.6.0; binding layer verified by `cargo test -p themis-llvm` and the stdlib harness | implemented in R1 (A landed 69/0.6.0; five bindings rebound here) |
| Implicit allocations fail fast with clean diagnostic and exit 70/71, no abort/segfault, output before failure preserved | 5.3, 6.4 | `res_native_implicit_text_fail_fast` (both wrapper 16MiB and direct-env launch; prior stdout preserved; no signal status); wrapper `res_runtime_fail_fast_statuses` exercises status pass-through with the probe; runtime CPU budget fail-fast evidence in `tests/runtime-tasks` (`resource_limits`) and host-runtime tests | R1 text_concat fail-fast and R2 CPU budget fail-fast implemented (`363eb07`); invalid-argument implicit fail-fast covered by host-runtime tests |
| Task/thread limits: `task_spawn` refuses beyond `max_tasks`/`max_threads` without crashing | 2.2, 9.1, 9.5 | host-runtime tests (`resource_limits`, `scheduler_*`, `host_runtime` task cases); scheduler suite `tests/runtime-tasks` (`resource_limits`) and `docs/design/runtime-task-scheduler.md`; this suite does not duplicate them | R2 live task/thread admission landed in `363eb07` (scheduler `d30d838` wired worker/queue limits to `resources::config()`) |
| Safe no-crash and no-swap layers; declared residual unaccounted allocations | 6, 6.4 | wrapper status checks; R2 CPU/task/live-admission coverage in `tests/runtime-tasks` and host-runtime `resource_limits`; R3 low-cap/soak stress in host-runtime `tests/resource_stress.rs` (8 tests: 16/17/64 MiB matrix, below-minimum exit 2, clean implicit exit 70 with preserved stdout/no signal, output-sink charge/refusal, 400-iteration zero-drift soak) — evidence in Rust targets, not duplicated in this Python suite | wrapper + R1 memory fail-fast + R2 CPU/task enforcement + R3 low-cap/soak slice (`faf76e7`); swap-exclusion stress, VM/post/dist heap accounting and unaccounted-Rust-allocation residual remain open |
| Native/VM/post/dist integration with the same environment contract | 9 | wrapper checks above; R3 VM/post/dist contract + memory slice: task-32 `faf76e7` (VM/post validate `THEMIS_RESOURCE_*`, CPU budget exit 71, post `MAX_TASKS`/`MAX_THREADS` detached caps; dist ambient validation usage exit 2 + `DIST-ERR-RESOURCE` with node alive) and task-42 `ff04900` (conservative VM/post memory accounting, dist request/result payload accounting, low-cap exit-70 tests, host memory-pressure decision); VM/post/dist tests + shared `themis-runner::runtime_contract`; evidence in design sections 9.2-9.4/10.2.1/11 and their suites, not duplicated here | R3 contract/CPU/memory-estimate slice landed (`faf76e7` + `ff04900`); remaining gaps: exact per-allocation `try_reserve`, post replay/task/parser/report growth and dist temporaries unaccounted, dist per-invocation overrides/refusal records, spec/design drift wording, extended low-cap/soak matrix |
| Help and version | 3.1 | `res_help_and_version` | wrapper implemented |
| Host-memory preflight after the S33 incident: `--memory-preflight` accepts `off`, `warn` or `refuse` (default `off`), ambient wrapper-only `THEMIS_RESOURCE_HOST_PREFLIGHT`, config `host_memory_preflight` (flag > env > config > off), `--host-min-free-percent` (15), `--host-min-swap-free-mb` (256; swap condition only while host memory is below 25%), fresh macOS/Linux host sample, explicit-limit headroom plus reserve, `RES-E-HOST-MEMORY` exit 73 with no child in `refuse`, `RES-W-HOST-MEMORY` warning in `warn`, additive `preflight` report fields and verbose line | 3.6, 8.1, 8.2 | Not exercised by this Python suite at this record (suite not rerun; still 26 checks). Crate tests: `host_memory::tests::*`, `preflight::tests::*`, `flags::tests::*`, `env::tests::host_preflight_env_is_parsed_but_is_not_a_runtime_contract_variable`, `config::tests::host_memory_preflight_accepts_three_modes_auto_and_null`, `record::tests::renders_stable_fields_and_escapes_strings`, `renders_preflight_refusal_reasons_and_off_mode_nulls`, `run::tests::memory_preflight_precedence_is_flag_then_env_then_config_then_default`; black-box `memory_preflight_*` tests in `compiler/crates/runner/tests/runner.rs` (`--memory-preflight refuse` pass + record, headroom refusal with no child side effect and nonexistent-program precedence, forced 100% floor, `warn` + exit passthrough, env/config precedence and wrapper-only env, invalid flag/env/config, default `off` unchanged) | implemented in the wrapper (`cargo test -p themis-runner`: 77 lib + 27 integration); Python suite record not rerun |

## Not covered by this suite at this record

- The S33b host-memory preflight is covered by the runner crate tests listed
  above and design section 3.6, not by this Python suite: the suite was not
  rerun for that slice and remains at its recorded 26 checks. Its defaults are
  `off`, so existing cases are unaffected; the preflight thresholds and the
  `RES-E-HOST-MEMORY` exit 73 are not yet driven by `run_runtime_resources_suite.py`.
- The wrapper CPU backstop is covered by `res_cpu_backstop`. R2 runtime CPU
  budget/rate and task/thread admission (`363eb07`) and the R3 low-cap/soak
  stress target (`faf76e7`, `tests/resource_stress.rs`) are evidenced in their
  own Rust targets; this suite does not duplicate them. Low-cap/soak matrix
  extensions across VM/post/dist and memory-pressure/swap checks remain open.
- VM, `themis-post-run` and `themis-dist` resource-contract/CPU slices landed in
  R3 `faf76e7`, and task-42 `ff04900` adds conservative VM/post memory estimates,
  dist request/result payload accounting and low-cap exit-70 tests; exact
  per-allocation `try_reserve`, post replay/task/parser/report growth, dist
  temporaries/per-invocation overrides/refusal records remain open and are
  documented in `docs/design/runtime-resource-manager.md` sections 9.2-9.4/11.
- The stdlib read error mappings of `-11` to `STD-E-MEM-01` and the four
  direct-into reads landed in zero-copy slot `ccd4054` (preserving R1's five
  allocator rebindings and producer `-11`); the R1 checks here prove the
  runtime producer status and allocator bindings/error codes, while the read
  mappings and direct-into behavior are evidenced in `tests/stdlib` and
  `tests/zero-copy`.
- The wrapper watchdog samples only the direct child; descendants are not
  covered.
- The declared residuals of design section 6.4 (unaccounted Rust allocation
  abort, OS OOM SIGKILL, stack overflow, non-preemptive CPU budget) are not
  clean-exit claims and have no pass/fail assertion here.
- `host_runtime_archive_exports_exact_abi_names` now passes 13/13: zero-copy
  `ccd4054` exports all 69 ABI 0.6.0 symbols (the R1 `410394b` split and
  allocator rebindings are preserved).

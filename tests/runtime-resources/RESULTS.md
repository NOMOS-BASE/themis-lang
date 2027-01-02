# tests/runtime-resources -- run results

## Replay

```
python3 tests/runtime-resources/run_runtime_resources_suite.py
```

## Result

```
ALL 26 CHECKS PASS
```

- **Not rerun for the S33b host-memory preflight slice.** This Python suite was not rerun on the recovering host, so the 26 recorded checks above (and `RESULTS.json`) remain the last recorded run and are unchanged. The launch-time host-memory preflight (`--memory-preflight off|warn|refuse`, `THEMIS_RESOURCE_HOST_PREFLIGHT`, config `host_memory_preflight`, `--host-min-free-percent`, `--host-min-swap-free-mb`, `RES-E-HOST-MEMORY` exit 73 with no child, `RES-W-HOST-MEMORY`, additive `preflight` report object) is covered by `cargo test -p themis-runner`: **77 library unit tests and 27 `tests/runner.rs` black-box tests**, all passing at the S33b record (design `docs/design/runtime-resource-manager.md` section 3.6). This suite's runner flags (`res_default_policy_auto`, `res_report_schema`, etc.) were not extended for the preflight flags; the default is `off` and existing cases are unaffected.
- Binaries: `themis-run` and the probe fixture `themis-run-probe` (package `themis-runner`, std-only) and `themis-build` (package `themis-llvm`), built release by this runner from `compiler/Cargo.toml`.
- Scope of this record: the implemented wrapper slice and the R1 native memory-quota slice of `docs/design/runtime-resource-manager.md`. Wrapper checks cover policy, detection, flags/env/config precedence, environment translation, pass-through, exit mapping, signals, run record, memory watchdog and CPU backstop. Native R1 checks build real Themis fixtures with `themis-build` against `std/host-bindings.json` artifact 0.6.0 and link the host runtime: explicit `STD-E-MEM-01/02/03/04` paths, arena credits, host-buffer producer `HOST-E-RESOURCE` (`-11`) and release credit, implicit `text_concat` fail-fast exit 70 with preserved stdout, and the default policy.
- Cases are Python-driven checks recorded below; the wrapper's own Rust tests run with `cargo test -p themis-runner` (35 unit + 16 black-box at the R1 record; 77 unit + 27 black-box at the S33b preflight record), and the host-runtime suite runs with `cargo test -p themis-host-runtime` (120/120 at the post-zero-copy record, including the R1 resources tests); they are not duplicated here.
- CPU budget/rate enforcement at runtime checkpoints, low-cap stress, VM/post/dist quota and the unaccounted-allocation residual are R2/R3 and are not claimed by this record. Scheduler slot `d30d838` wired task/thread admission to `resources::config()` (evidence in `tests/runtime-tasks`); zero-copy slot `ccd4054` landed the four direct-into reads, the stdlib read mappings of `-11` to `STD-E-MEM-01` and 9 read bindings (std/host-bindings.json 149 bindings), preserving R1's allocator rebindings; `themis-llvm --test host_bindings` is 13/13 with all 69 symbols exported.
- `FEATURE-MAP.md` maps the owner requirement to these checks; the runner fails when a check is missing from the map.

| check | expected | observed | status |
| --- | --- | --- | --- |
| `res_default_policy_auto` | policy auto; jobs 1..=256; threads=jobs+2; tasks=jobs+max(64,4*jobs); rate 85; budget 0; memory>=16MiB | jobs=8 tasks=72 threads=10 memory=5584240640 rate=85 policy=auto | pass |
| `res_explicit_flags_env_contract` | nine effective env values; program args --jobs 9 pass through | jobs=2 tasks=8 threads=4 memory=67108864 budget=5000000 rate=50 policy=explicit args=['--jobs', '9'] | pass |
| `res_scheduler_aliases` | THEMIS_RUNTIME_WORKERS=2 THEMIS_RUNTIME_TASK_QUEUE=8 THEMIS_RUNTIME_TASK_MEMORY=96MiB | THEMIS_RUNTIME_WORKERS=2 THEMIS_RUNTIME_TASK_QUEUE=8 THEMIS_RUNTIME_TASK_MEMORY=96MiB | pass |
| `res_flag_validation` | 13 validation cases exit 2 with their RES-E-* code | 13/13 validations matched | pass |
| `res_precedence` | flags > environment > config > policy; bad config/env exit 2 before spawn | precedence, auto suppression, bad config and bad env checked | pass |
| `res_pass_through_and_exit` | args after program pass through; -- form; exit 42; stdio inherited | rc=0,42,0,0,0 as expected | pass |
| `res_runtime_fail_fast_statuses` | runtime fail-fast statuses 70/71/72 pass through with their diagnostics | 70,71,72 observed | pass |
| `res_report_schema` | themis.runtime_resources.v1 schema 1.0 fields, failure record, unwritable report exit 1 | schema and failure record checked | pass |
| `res_app_signal_mapping` | child SIGABRT exits 134 with RES-E-APP-SIGNAL and SIGABRT | exit 134 | pass |
| `res_sigint_forwarding` | wrapper exits 130 after forwarding SIGINT | exit 130 | pass |
| `res_watchdog_memory` | 96 MiB allocation under 32 MiB budget is killed with exit 70 and RES-E-MEMORY-QUOTA | exit 70 in 0.06s | pass |
| `res_cpu_backstop` | busy loop under 100ms CPU budget is stopped with exit 71 and RES-E-CPU-BUDGET | exit 71 in 1.06s | pass |
| `res_env_sanitization` | stale THEMIS_RESOURCE_* removed; unrelated environment preserved | stale removed, THEMIS_KEEP_ME=kept | pass |
| `res_spawn_error` | missing program exits 127 with RES-E-SPAWN | exit 127 | pass |
| `res_help_and_version` | --help lists flags and 85 percent default; --version prints themis-run 0.0.1 | help and version checked | pass |
| `res_memory_clamp_warning` | 1024GiB request is clamped with RES-W-MEMORY-CLAMPED and effective memory below the request | memory=5431050240 warning present | pass |
| `res_native_default_allocation` | 8MiB default-heap alloc/release completes under the runtime-detected default and wrapper default | direct and wrapper defaults exit 0 | pass |
| `res_native_explicit_allocate_error` | allocate 16MiB under a 16MiB budget returns STD-E-MEM-01; 8MiB alloc+release succeeds; invalid alignment returns STD-E-MEM-02; zero size returns STD-E-MEM-01 | wrapper and direct-env runs exit 0 with no stderr | pass |
| `res_native_region_codes` | unknown/dead arena -> STD-E-MEM-03, capacity overrun -> STD-E-MEM-04, bad alignment -> STD-E-MEM-02, checked quota refusal -> STD-E-MEM-01 | wrapper and direct-env runs exit 0 | pass |
| `res_native_arena_credit` | 8MiB in arena1; 8MiB in arena2 refused with STD-E-MEM-01 under 16MiB/14MiB capacity; after arena_destroy(arena1) arena2's 8MiB succeeds | wrapper and direct-env runs exit 0 | pass |
| `res_native_collections_alloc_error` | seq_push under a full 14MiB capacity returns err(STD-E-COR-02) and never frees/uses a negative pointer | exit 0 under 16MiB | pass |
| `res_native_fs_read_alloc_error` | file_read under a full 14MiB capacity returns err(STD-E-FS-04) without using/freeing a negative pointer | exit 0 under 16MiB | pass |
| `res_native_random_alloc_error` | rand_bytes under a full 14MiB capacity returns err(STD-E-CRY-03) without using/freeing a negative pointer | exit 0 under 16MiB | pass |
| `res_native_host_buffer_quota_error` | fs_read_bytes host-buffer producer at full capacity returns -11 (HOST-E-RESOURCE) without terminating | exit 0 (program observed h == -11) under 16MiB | pass |
| `res_native_host_buffer_credit` | after reading a 5-byte host buffer and releasing it, a full 14MiB allocation succeeds under the 16MiB budget (would fail-fast exit 70 if the 8-byte host buffer was not credited) | exit 0 under 16MiB | pass |
| `res_native_implicit_text_fail_fast` | text_concat doubling on the default heap under 16MiB exits 70 with RES-E-MEMORY-QUOTA (not SIGABRT/SIGSEGV), preserves prior stdout, and completes under the default budget | wrapper and direct-env 16MiB runs exit 70 with diagnostic + preserved stdout; default exits 0 with result 268435456 | pass |

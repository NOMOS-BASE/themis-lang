# tests/runtime-resources -- run results

## Replay

```
python3 tests/runtime-resources/run_runtime_resources_suite.py
```

## Result

```
ALL 16 CHECKS PASS
```

- Wrapper: `themis-run` and the probe fixture `themis-run-probe` (package `themis-runner`, std-only), built release by this runner from `compiler/Cargo.toml`.
- Scope of this record: the implemented wrapper slice of `docs/design/runtime-resource-manager.md` (policy, detection, flags/env/config precedence, environment translation, pass-through, exit mapping, signals, run record, memory watchdog, CPU backstop). The native host-runtime memory-quota cases (explicit `STD-E-MEM-01/03/04`, arena/host-buffer credits, implicit fail-fast exit 70) are R1 in that design and are added to this suite after the host-runtime change lands; this record does not claim them.
- Cases are Python-driven checks recorded below; the wrapper's own 35 unit and 16 black-box Rust tests are run with `cargo test -p themis-runner` and are not duplicated here.
- `FEATURE-MAP.md` maps the owner requirement to these checks and the planned R1 cases; the runner fails when a check is missing from the map.

| check | expected | observed | status |
| --- | --- | --- | --- |
| `res_default_policy_auto` | policy auto; jobs 1..=256; threads=jobs+2; tasks=jobs+max(64,4*jobs); rate 85; budget 0; memory>=16MiB | jobs=8 tasks=72 threads=10 memory=4828790784 rate=85 policy=auto | pass |
| `res_explicit_flags_env_contract` | nine effective env values; program args --jobs 9 pass through | jobs=2 tasks=8 threads=4 memory=67108864 budget=5000000 rate=50 policy=explicit args=['--jobs', '9'] | pass |
| `res_scheduler_aliases` | THEMIS_RUNTIME_WORKERS=2 THEMIS_RUNTIME_TASK_QUEUE=8 THEMIS_RUNTIME_TASK_MEMORY=96MiB | THEMIS_RUNTIME_WORKERS=2 THEMIS_RUNTIME_TASK_QUEUE=8 THEMIS_RUNTIME_TASK_MEMORY=96MiB | pass |
| `res_flag_validation` | 13 validation cases exit 2 with their RES-E-* code | 13/13 validations matched | pass |
| `res_precedence` | flags > environment > config > policy; bad config/env exit 2 before spawn | precedence, auto suppression, bad config and bad env checked | pass |
| `res_pass_through_and_exit` | args after program pass through; -- form; exit 42; stdio inherited | rc=0,42,0,0,0 as expected | pass |
| `res_runtime_fail_fast_statuses` | runtime fail-fast statuses 70/71/72 pass through with their diagnostics | 70,71,72 observed | pass |
| `res_report_schema` | themis.runtime_resources.v1 schema 1.0 fields, failure record, unwritable report exit 1 | schema and failure record checked | pass |
| `res_app_signal_mapping` | child SIGABRT exits 134 with RES-E-APP-SIGNAL and SIGABRT | exit 134 | pass |
| `res_sigint_forwarding` | wrapper exits 130 after forwarding SIGINT | exit 130 | pass |
| `res_watchdog_memory` | 96 MiB allocation under 32 MiB budget is killed with exit 70 and RES-E-MEMORY-QUOTA | exit 70 in 0.05s | pass |
| `res_cpu_backstop` | busy loop under 100ms CPU budget is stopped with exit 71 and RES-E-CPU-BUDGET | exit 71 in 1.02s | pass |
| `res_env_sanitization` | stale THEMIS_RESOURCE_* removed; unrelated environment preserved | stale removed, THEMIS_KEEP_ME=kept | pass |
| `res_spawn_error` | missing program exits 127 with RES-E-SPAWN | exit 127 | pass |
| `res_help_and_version` | --help lists flags and 85 percent default; --version prints themis-run 0.0.1 | help and version checked | pass |
| `res_memory_clamp_warning` | 1024GiB request is clamped with RES-W-MEMORY-CLAMPED and effective memory below the request | memory=5215043584 warning present | pass |
